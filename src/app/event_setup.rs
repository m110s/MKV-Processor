use gtk4::prelude::*;
use gtk4::{gio, glib};
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;

use crate::app::{MkvProcessorApp, config::ConfigManager, dialogs::{show_about_dialog, show_config_dialog}};
use crate::app::handlers::*;
use crate::ui::drag_drop::*;
use crate::ui::recent_files::create_recent_files_popover;
use crate::utils::open_file_dialog;

pub fn setup_all_handlers(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    setup_clear_button_handler(app_instance.clone(), app_instance.borrow().clear_button_bottom.clone());
    // Izbor reda u listi stream-ova → panel sa podešavanjima eksternog stream-a
    setup_stream_selection(app_instance.clone());

    // Klik na oznaku engine-a (gore desno) menja engine
    setup_engine_toggle(app_instance.clone());

    setup_external_audio_combo_handlers(app_instance.clone());
    setup_external_title_handlers(app_instance.clone());
    setup_external_audio_delay_handler(app_instance.clone(), app_instance.borrow().external_audio_delay_input.clone());
    
    // NOVO: Setup Extract button handler
    setup_extract_button_handler(app_instance.clone(), app_instance.borrow().extract_button.clone());
    
    setup_encoding_combo_handler(app_instance.clone(), app_instance.borrow().encoding_combo.clone());
    setup_language_combo_handler(app_instance.clone(), app_instance.borrow().language_combo.clone());
    setup_process_button_handler(app_instance.clone(), app_instance.borrow().process_button.clone());
    
    // Setup title handlers
    setup_title_handlers(app_instance.clone());
    
    // Setup recent files popover
    setup_recent_files_popover(app_instance.clone());
    
    // NOVO: Setup SRT recent files popover
    setup_srt_recent_files_popover(app_instance.clone());

}


/// Naslov MKV fajla: svaka izmena odmah ide u state i označava naslov kao
/// ručno menjan; ↺ vraća naslov izveden iz imena fajla
pub fn setup_title_handlers(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    let (title_row, reset) = {
        let app = app_instance.borrow();
        (app.title_row.clone(), app.title_reset_button.clone())
    };

    let app = app_instance.clone();
    let reset_for_change = reset.clone();
    title_row.connect_changed(move |row| {
        if crate::app::file_operations::title_is_programmatic() {
            return;
        }
        let Ok(app_ref) = app.try_borrow() else { return };
        // Programsko postavljanje (učitavanje fajla) dolazi dok je state pozajmljen
        let Ok(mut st) = app_ref.state.try_borrow_mut() else { return };
        let text = row.text().to_string();
        if text == st.mkv_title {
            return;
        }
        st.mkv_title = text;
        st.mkv_title_custom = true;
        reset_for_change.set_visible(st.input_file.is_some());
    });

    let app = app_instance.clone();
    reset.connect_clicked(move |button| {
        let Ok(app_ref) = app.try_borrow() else { return };
        let title = {
            let Ok(mut st) = app_ref.state.try_borrow_mut() else { return };
            let Some(input) = st.input_file.clone() else { return };
            let name = crate::utils::get_filename_from_path(&input);
            st.mkv_title = crate::utils::parse_mkv_title_from_filename(&name);
            st.mkv_title_custom = false;
            st.mkv_title.clone()
        };
        crate::app::file_operations::set_title_programmatically(&app_ref.title_row, &title);
        button.set_visible(false);
        clear_text_focus(&app_ref.window);
    });

    // Klik bilo gde van polja za unos skida fokus i označavanje teksta
    // (inače ostaje označeno dok se ne klikne na nešto što prima fokus)
    let window = app_instance.borrow().window.clone();
    let click = gtk4::GestureClick::new();
    click.set_propagation_phase(gtk4::PropagationPhase::Capture);
    click.set_button(0);
    click.connect_pressed(|gesture, _, x, y| {
        if let Some(window) = gesture.widget().and_downcast::<adw::ApplicationWindow>() {
            clear_text_focus_if_outside(&window, x, y);
        }
    });
    window.add_controller(click);
}

/// Klik na (x, y) u prozoru: ako je fokus u polju za unos, a klik van njega —
/// skini fokus i označavanje
pub fn clear_text_focus_if_outside(window: &adw::ApplicationWindow, x: f64, y: f64) {
    {
        let Some(focus) = gtk4::prelude::GtkWindowExt::focus(window) else { return };
        let Some(text) = focus.downcast_ref::<gtk4::Text>().cloned() else { return };
        // Polje kome tekst pripada (EntryRow/Entry) — klik unutar njega ne dira fokus
        let field = text
            .ancestor(adw::EntryRow::static_type())
            .or_else(|| text.ancestor(gtk4::Entry::static_type()))
            .or_else(|| text.ancestor(gtk4::SpinButton::static_type()))
            .unwrap_or_else(|| text.clone().upcast());
        let inside = window
            .pick(x, y, gtk4::PickFlags::DEFAULT)
            .is_some_and(|w| w == field || w.is_ancestor(&field));
        if !inside {
            clear_text_focus(window);
        }
    }
}

/// Skini fokus sa polja za unos i poništi označen tekst
fn clear_text_focus(window: &adw::ApplicationWindow) {
    if let Some(text) = gtk4::prelude::GtkWindowExt::focus(window).and_downcast::<gtk4::Text>() {
        let pos = text.position();
        text.select_region(pos, pos);
    }
    gtk4::prelude::GtkWindowExt::set_focus(window, None::<&gtk4::Widget>);
}

fn setup_recent_files_popover(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    let recent_button = app_instance.borrow().recent_button.clone();
    let popover = create_recent_files_popover(app_instance);
    recent_button.set_popover(Some(&popover));
}

// NOVA FUNKCIJA: Setup SRT recent files popover
fn setup_srt_recent_files_popover(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    let srt_recent_button = app_instance.borrow().srt_recent_button.clone();
    let popover = crate::ui::recent_files::create_srt_recent_files_popover(app_instance);
    srt_recent_button.set_popover(Some(&popover));
}

pub fn setup_all_drag_and_drop(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    // Setup main drag & drop on drag_drop_page
    setup_main_drag_and_drop(app_instance.clone(), app_instance.borrow().drag_drop_page.clone());
    
    // Setup file section drag & drop (for replacing video file)
    let file_section = app_instance.borrow().file_section.clone();
    setup_file_section_drag_and_drop(app_instance.clone(), file_section);
    
    // Titlovi / audio / novi video: spuštanje bilo gde na listu stream-ova
    let streams_frame = app_instance.borrow().streams_frame.clone();
    setup_streams_drop(app_instance.clone(), streams_frame);
}

/// Tabela stream-ova: izbor reda → panel izabranog eksternog stream-a;
/// izmena (checkbox, redosled, uklanjanje) → process dugme, režim, paneli
fn setup_stream_selection(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    let (table, on_changed) = {
        let app = app_instance.borrow();
        (app.streams_table.clone(), app.create_streams_update_callback())
    };
    table.set_on_changed(on_changed);
    table.set_on_select(move |index| {
        if let Ok(app_ref) = app_instance.try_borrow() {
            app_ref.on_stream_selected(index);
        }
    });
}

pub fn setup_menu_actions(app_instance: Rc<RefCell<MkvProcessorApp>>, app: &adw::Application) {
    // Settings action
    let settings_action = gio::SimpleAction::new("settings", None);
    let app_clone_settings = app_instance.clone();
    settings_action.connect_activate(move |_, _| {
        show_config_dialog(app_clone_settings.clone());
    });
    app.add_action(&settings_action);
    
    // About action
    let about_action = gio::SimpleAction::new("about", None);
    let app_clone_about = app_instance.clone();
    about_action.connect_activate(move |_, _| {
        show_about_dialog(app_clone_about.clone());
    });
    app.add_action(&about_action);

    // Keyboard Shortcuts
    let shortcuts_action = gio::SimpleAction::new("shortcuts", None);
    let app_clone_shortcuts = app_instance.clone();
    shortcuts_action.connect_activate(move |_, _| {
        crate::app::dialogs::show_shortcuts_dialog(app_clone_shortcuts.clone());
    });
    app.add_action(&shortcuts_action);

    app.set_accels_for_action("app.shortcuts", &["<Control>question"]);
    app.set_accels_for_action("app.settings", &["<Control>comma"]);
    app.set_accels_for_action("app.add-video", &["<Control>o"]);
    // Ctrl+T (titl) / Ctrl+M (muzika) — ne sudaraju se sa prečicama tekstualnih polja
    app.set_accels_for_action("app.add-subtitle", &["<Control>t"]);
    app.set_accels_for_action("app.add-audio", &["<Control>m"]);
    app.set_accels_for_action("app.apply-to-folder", &["<Shift><Control>a"]);
    // Akcija se registruje u application.rs (posle pravljenja rename panela)
    app.set_accels_for_action("app.rename-processed", &["<Shift><Control>r"]);

    // Apply to Folder (headerbar): setup učitanog videa na ostale videe iz foldera → queue
    let apply_folder_action = gio::SimpleAction::new("apply-to-folder", None);
    let app_clone_apply = app_instance.clone();
    apply_folder_action.connect_activate(move |_, _| {
        crate::app::apply_folder_dialog::show(app_clone_apply.clone());
    });
    app.add_action(&apply_folder_action);

    // Add Video action
    let add_video_action = gio::SimpleAction::new("add-video", None);
    let app_clone_video = app_instance.clone();
    add_video_action.connect_activate(move |_, _| {
        let video_patterns = crate::utils::file_types::video_patterns();
        let window = app_clone_video.borrow().window.clone();
        let app_for_callback = app_clone_video.clone();
        open_file_dialog(
            &window,
            "Choose video file for processing",
            &[
                ("Video files", &video_patterns.iter().map(String::as_str).collect::<Vec<_>>()),
                ("All files", &["*"]),
            ],
            None,
            move |path| {
                if let Some(p) = path {
                    println!("📁 Selected file: {}", p);
                    app_for_callback.borrow_mut().load_video_file(p);
                }
            },
        );
    });
    app.add_action(&add_video_action);

    // Add Audio action
    let add_audio_action = gio::SimpleAction::new("add-audio", None);
    let app_clone_audio = app_instance.clone();
    add_audio_action.connect_activate(move |_, _| {
        let window = app_clone_audio.borrow().window.clone();
        let app_for_callback = app_clone_audio.clone();
        let initial_folder = app_clone_audio.borrow().state.borrow().input_file.as_ref()
            .and_then(|f| std::path::Path::new(f).parent().map(|p| p.to_string_lossy().to_string()));
        open_file_dialog(
            &window,
            "Choose Audio file",
            &[
                ("Audio files", &["*.mp3", "*.aac", "*.ac3", "*.flac", "*.wav", "*.ogg", "*.m4a"]),
                ("All files", &["*"]),
            ],
            initial_folder.as_deref(),
            move |path| {
                if let Some(p) = path {
                    app_for_callback.borrow_mut().set_external_audio_file(p);
                }
            },
        );
    });
    app.add_action(&add_audio_action);

    // Add Subtitle action
    let add_subtitle_action = gio::SimpleAction::new("add-subtitle", None);
    let app_clone_sub = app_instance.clone();
    add_subtitle_action.connect_activate(move |_, _| {
        let window = app_clone_sub.borrow().window.clone();
        let app_for_callback = app_clone_sub.clone();
        let initial_folder = app_clone_sub.borrow().state.borrow().input_file.as_ref()
            .and_then(|f| std::path::Path::new(f).parent().map(|p| p.to_string_lossy().to_string()));
        open_file_dialog(
            &window,
            "Choose SRT file",
            &[("SRT files", &["*.srt"]), ("All files", &["*"])],
            initial_folder.as_deref(),
            move |path| {
                if let Some(p) = path {
                    app_for_callback.borrow_mut().set_srt_file(p);
                }
            },
        );
    });
    app.add_action(&add_subtitle_action);
}

pub fn setup_window_size_tracking(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    let window = app_instance.borrow().window.clone();
    
    window.connect_default_width_notify(|window| {
        let width = window.default_width();
        let height = window.default_height();
        ConfigManager::save_window_size(width, height);
    });
    
    window.connect_default_height_notify(|window| {
        let width = window.default_width();
        let height = window.default_height();
        ConfigManager::save_window_size(width, height);
    });
    
    window.connect_close_request(|window| {
        let width = window.default_width();
        let height = window.default_height();
        ConfigManager::save_window_size(width, height);
        println!("👋 Window closing - dimensions saved");
        glib::Propagation::Proceed
    });
}

/// Oznaka engine-a u zaglavlju: klik prebacuje FFmpeg ↔ MKVMerge (isto kao
/// izbor u Preferences › Processing — snima se i važi odmah)
fn setup_engine_toggle(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    let label = app_instance.borrow().engine_indicator_label.clone();
    label.set_cursor_from_name(Some("pointer"));
    let click = gtk4::GestureClick::new();
    click.connect_released(move |gesture, _, _, _| {
        gesture.set_state(gtk4::EventSequenceState::Claimed);
        let Ok(app) = app_instance.try_borrow() else { return };
        let current = app.state.borrow().processing_engine.clone();
        let (next, name) = if current == "mkvmerge" { ("ffmpeg", "FFmpeg") } else { ("mkvmerge", "MKVMerge") };
        if !ConfigManager::is_engine_available(next) {
            let toast = adw::Toast::builder()
                .title(format!("{} is not installed", name))
                .timeout(3)
                .build();
            app.toast_overlay.add_toast(toast);
            return;
        }
        ConfigManager::save_processing_engine(next);
        app.state.borrow_mut().processing_engine = next.to_string();
        crate::app::file_operations::update_engine_indicator_for_app(&app);
    });
    label.add_controller(click);
}

