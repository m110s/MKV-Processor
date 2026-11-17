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

    setup_external_audio_combo_handlers(app_instance.clone());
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


// Title handlers sa TextView
pub fn setup_title_handlers(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    let title_edit_button = app_instance.borrow().title_edit_button.clone();
    let title_textview = app_instance.borrow().title_textview.clone();
    
    // Edit button handler
    let app_clone_edit = app_instance.clone();
    title_edit_button.connect_clicked(move |button| {
        let app_ref = app_clone_edit.borrow();
        let textview = &app_ref.title_textview;
        
        if textview.is_editable() {
            // Save mode - završi editovanje
            textview.set_editable(false);
            textview.set_cursor_visible(false);
            textview.set_can_focus(false);
            button.set_icon_name("edit-symbolic");
            button.set_tooltip_text(Some("Edit title"));
            
            // Sačuvaj title direktno iz textview-a
            let title_text = app_ref.extract_title_from_textview();
            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                state_ref.mkv_title = title_text.clone();
                state_ref.mkv_title_custom = true;
                println!("💾 Custom title saved: {}", state_ref.mkv_title);
            }
        } else {
            // Edit mode - omogući editovanje
            textview.set_can_focus(true);
            textview.set_editable(true);
            textview.set_cursor_visible(true);
            textview.grab_focus();
            
            // Selektuj ceo tekst
            let buffer = textview.buffer();
            let start_iter = buffer.start_iter();
            let end_iter = buffer.end_iter();
            buffer.select_range(&start_iter, &end_iter);
            
            button.set_icon_name("checkmark-symbolic");
            button.set_tooltip_text(Some("Save title"));
            
            println!("✏️ Title edit mode activated");
        }
    });
    
    // Buffer text change handler (za real-time update)
    let app_clone_text = app_instance.clone();
    let buffer = title_textview.buffer();
    buffer.connect_changed(move |buffer| {
        if let Ok(app_ref) = app_clone_text.try_borrow() {
            if app_ref.title_textview.is_editable() {
                // Ažuriraj state direktno sa buffer tekstom
                if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                    let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
                    state_ref.mkv_title = text.to_string();
                }
            }
        }
    });
    
    // Key press handler za Enter (završi editovanje)
    let app_clone_key = app_instance.clone();
    let key_controller = gtk4::EventControllerKey::new();
    key_controller.connect_key_pressed(move |_, key, _, _| {
        if key == gtk4::gdk::Key::Return || key == gtk4::gdk::Key::KP_Enter {
            let app_ref = app_clone_key.borrow();
            if app_ref.title_textview.is_editable() {
                // Simuliraj click na edit button da završi editovanje
                app_ref.title_edit_button.emit_clicked();
                return glib::Propagation::Stop;
            }
        }
        glib::Propagation::Proceed
    });
    title_textview.add_controller(key_controller);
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

    // Add Video action
    let add_video_action = gio::SimpleAction::new("add-video", None);
    let app_clone_video = app_instance.clone();
    add_video_action.connect_activate(move |_, _| {
        let window = app_clone_video.borrow().window.clone();
        let app_for_callback = app_clone_video.clone();
        open_file_dialog(
            &window,
            "Choose video file for processing",
            &[
                ("Video files", &["*.mkv", "*.mp4"]),
                ("MKV files", &["*.mkv"]),
                ("MP4 files", &["*.mp4"]),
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
