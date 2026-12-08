use gtk4::prelude::*;
use gtk4::{
    Button, Label, Frame,
    ProgressBar,
    Box as GtkBox, Stack,
};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::models::AppState;
use crate::app::config::ConfigManager;
use crate::app::ui_creation::create_processing_page;
use crate::app::event_setup::*;
use crate::ui::{setup_css, create_drag_drop_page};
use crate::sidebar::create_sidebar;

pub struct MkvProcessorApp {
    pub state: Rc<RefCell<AppState>>,
    pub window: adw::ApplicationWindow,
    pub file_label: Label,
    pub title_row: adw::EntryRow,
    pub title_reset_button: Button,
    pub streams_table: Rc<crate::ui::stream_table::StreamTable>,
    pub streams_frame: Frame,
    pub srt_section: GtkBox,
    pub advanced_section: GtkBox,
    pub srt_file_label: Label,
    pub encoding_combo: adw::ComboRow,
    pub language_combo: adw::ComboRow,
    pub srt_title_row: adw::EntryRow,
    pub srt_title_reset: Button,
    pub external_audio_title_row: adw::EntryRow,
    pub external_audio_title_reset: Button,
    pub track_panel: Rc<crate::ui::track_panel::TrackPanel>,

    // External Audio komponente
    pub external_audio_file_label: Label,
    pub external_audio_language_combo: adw::ComboRow,
    pub external_audio_volume_combo: adw::ComboRow,
    pub external_audio_quality_combo: adw::ComboRow,
    pub external_audio_format_combo: adw::ComboRow,
    pub external_audio_delay_input: adw::SpinRow,

    // Extract komponente
    pub extract_button: Button,

    pub progress_bar: ProgressBar,
    pub process_button: Button,
    pub status_label: Label,
    pub cancel_processing: Arc<AtomicBool>,
    pub main_stack: Stack,
    pub drag_drop_page: GtkBox,
    pub clear_button_bottom: Button,
    pub cancel_mode: Option<Arc<AtomicBool>>,
    pub toast_overlay: adw::ToastOverlay,
    pub file_section: GtkBox,
    pub recent_button: gtk4::MenuButton,
    pub srt_recent_button: gtk4::MenuButton,
    pub srt_overlap_label: Label,

    // 🎯 NOVO: Engine indicator
    pub engine_indicator_label: Label,

    // File browser state for refresh after processing
    pub file_browser: Option<Rc<crate::sidebar::components::FileBrowser>>,
    pub file_browser_current_path: Option<Rc<RefCell<std::path::PathBuf>>>,

    // Rename panel
    pub rename_overlay: adw::OverlaySplitView,
    pub rename_panel: crate::sidebar::rename_panel::RenamePanel,
}

impl MkvProcessorApp {
    pub fn new(app: &adw::Application) -> Rc<RefCell<Self>> {
        let state = Rc::new(RefCell::new(AppState::default()));

        // Load settings at startup
        let (output_mode, custom_path) = ConfigManager::load_settings();
        {
            let mut state_ref = state.borrow_mut();
            state_ref.output_location_mode = output_mode;
            state_ref.custom_output_path = custom_path;
        }

        // Load rename folder settings
        let (rename_mode, rename_custom) = ConfigManager::load_rename_folder_settings();
        {
            let mut state_ref = state.borrow_mut();
            state_ref.rename_folder_mode = rename_mode;
            state_ref.rename_custom_folder = rename_custom;
        }

        // Load and apply saved theme
        let saved_theme = ConfigManager::load_theme();
        let style_manager = adw::StyleManager::default();
        style_manager.set_color_scheme(saved_theme);

        let (window_width, window_height) = ConfigManager::load_window_size();

        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("MKV Processor")
            .default_width(window_width)
            .default_height(window_height.max(850))
            .icon_name("io.github.m110s.MkvProcessor")
            .build();

        let header_bar = adw::HeaderBar::new();
        header_bar.set_title_widget(Some(&adw::WindowTitle::new("MKV Processor", "")));

        // 🎯 Load processing engine at startup
        let saved_engine = ConfigManager::load_processing_engine();
        {
            let mut state_ref = state.borrow_mut();
            state_ref.processing_engine = saved_engine.clone();
        }

        // 🎯 Validate engine availability and fallback if needed
        if !ConfigManager::is_engine_available(&saved_engine) {
            println!("⚠️ Saved engine '{}' not available, checking alternatives", saved_engine);

            let available_engines = ConfigManager::get_available_engines();
            if let Some((fallback_engine, _)) = available_engines.first() {
                if ConfigManager::is_engine_available(fallback_engine) {
                    println!("🔧 Falling back to available engine: {}", fallback_engine);
                    {
                        let mut state_ref = state.borrow_mut();
                        state_ref.processing_engine = fallback_engine.clone();
                    }
                    ConfigManager::save_processing_engine(fallback_engine);
                }
            } else {
                println!("❌ No processing engines available on system!");
            }
        } else {
            println!("✅ Processing engine loaded: {}", saved_engine);
        }

        // 🎯 NOVO: Engine indicator label
        let engine_indicator_label = Label::new(Some("FFmpeg"));
        engine_indicator_label.add_css_class("engine-indicator");
        engine_indicator_label.add_css_class("engine-ffmpeg");
        engine_indicator_label.set_tooltip_text(Some("Current processing engine\nClick Settings to change"));
        engine_indicator_label.set_margin_end(8);
        // Ista širina za oba naziva (inače se oznaka širi/skuplja na klik)
        engine_indicator_label.set_width_chars(10);
        engine_indicator_label.set_xalign(0.5);

        // Create Recent files button
        let recent_button = gtk4::MenuButton::new();
        recent_button.set_label("Recent");
        recent_button.add_css_class("flat");
        recent_button.set_tooltip_text(Some("Recent files"));
        header_bar.pack_start(&recent_button);

        // 🎯 Header layout - Recent | Title | Engine
        header_bar.pack_end(&engine_indicator_label);

        let main_container = GtkBox::new(gtk4::Orientation::Vertical, 0);
        main_container.append(&header_bar);

        let main_stack = Stack::new();
        main_stack.set_transition_type(gtk4::StackTransitionType::SlideLeftRight);
        main_stack.set_transition_duration(300);

        let (drag_drop_scroll, drag_drop_page) = create_drag_drop_page();
        main_stack.add_named(&drag_drop_scroll, Some("drag_drop"));

        let (processing_page, ui_components) = create_processing_page();
        ui_components.streams_table.set_state(state.clone());
        ui_components.track_panel.set_state(state.clone());
        {
            // Izmena u panelu trake → tabela (jezik / naslov) se osveži posle idle-a
            let table = ui_components.streams_table.clone();
            ui_components.track_panel.set_on_changed(move || {
                let table = table.clone();
                gtk4::glib::idle_add_local_once(move || table.refresh());
            });
        }
        main_stack.add_named(&processing_page, Some("processing"));
        main_stack.set_visible_child_name("drag_drop");

        let toast_overlay = adw::ToastOverlay::new();
        toast_overlay.set_child(Some(&main_stack));

        main_container.append(&toast_overlay);
        window.set_content(Some(&main_container));

        // Setup CSS
        setup_css();

        let app_instance = Rc::new(RefCell::new(Self {
            state,
            window,
            file_label: ui_components.file_label,
            title_row: ui_components.title_row,
            title_reset_button: ui_components.title_reset_button,
            streams_table: ui_components.streams_table.clone(),
            streams_frame: ui_components.streams_frame,
            srt_section: ui_components.srt_section,
            advanced_section: ui_components.advanced_section,
            srt_file_label: ui_components.srt_file_label,
            encoding_combo: ui_components.encoding_combo,
            language_combo: ui_components.language_combo,
            srt_title_row: ui_components.srt_title_row,
            srt_title_reset: ui_components.srt_title_reset,
            external_audio_title_row: ui_components.external_audio_title_row,
            external_audio_title_reset: ui_components.external_audio_title_reset,
            track_panel: ui_components.track_panel.clone(),

            // External Audio komponente
            external_audio_file_label: ui_components.external_audio_file_label,
            external_audio_language_combo: ui_components.external_audio_language_combo,
            external_audio_volume_combo: ui_components.external_audio_volume_combo,
            external_audio_quality_combo: ui_components.external_audio_quality_combo,
            external_audio_format_combo: ui_components.external_audio_format_combo,
            external_audio_delay_input: ui_components.external_audio_delay_input,

            // Extract komponente
            extract_button: ui_components.extract_button,

            progress_bar: ui_components.progress_bar,
            process_button: ui_components.process_button,
            status_label: ui_components.status_label,
            clear_button_bottom: ui_components.clear_button_bottom,
            cancel_processing: Arc::new(AtomicBool::new(false)),
            main_stack,
            drag_drop_page,
            cancel_mode: None,
            toast_overlay,
            file_section: ui_components.file_section,
            recent_button,
            srt_recent_button: ui_components.srt_recent_button,
            srt_overlap_label: ui_components.srt_overlap_label,

            // 🎯 NOVO: Engine indicator
            engine_indicator_label,

            file_browser: None,
            file_browser_current_path: None,

            // Placeholders — replaced in sidebar setup block below
            rename_overlay: adw::OverlaySplitView::new(),
            rename_panel: crate::sidebar::rename_panel::RenamePanel::build(),
        }));

        setup_all_handlers(app_instance.clone());
        setup_menu_actions(app_instance.clone(), app);
        setup_all_drag_and_drop(app_instance.clone());
        setup_window_size_tracking(app_instance.clone());

        // 🎯 NOVO: Initial engine indicator update
        update_engine_indicator(app_instance.clone());

        // 🆕 SETUP SIDEBAR - Add NavigationSplitView wrapped in OverlaySplitView
        {
            let app_clone = app_instance.clone();
            let window_clone = app_clone.borrow().window.clone();

            // Remove existing content from window
            window_clone.set_content(None::<&gtk4::Widget>);

            // Create NavigationSplitView
            let navigation_split_view = adw::NavigationSplitView::new();
            navigation_split_view.set_show_content(true);
            navigation_split_view.set_sidebar_width_fraction(0.3);
            navigation_split_view.set_min_sidebar_width(365.0);
            navigation_split_view.set_max_sidebar_width(600.0);

            // Create sidebar (returns nav_page + rename toggle button)
            let (sidebar, rename_toggle_btn) = create_sidebar(app_clone.clone());
            navigation_split_view.set_sidebar(Some(&sidebar));

            // 🎯 FIX: Get toast_overlay and remove from its current parent
            let main_content = app_clone.borrow().toast_overlay.clone();
            if let Some(parent) = main_content.parent() {
                parent.downcast::<gtk4::Box>().unwrap().remove(&main_content);
            }

            // 🎯 FIX: Create main HeaderBar sa existing components
            let main_header_bar = adw::HeaderBar::new();
            main_header_bar.set_title_widget(Some(&gtk4::Label::new(Some("Processing"))));

            // 🎯 PREBACI postojeće komponente iz starog header_bar-a (BEZBEDNO)
            let recent_button = app_clone.borrow().recent_button.clone();
            let engine_indicator_label = app_clone.borrow().engine_indicator_label.clone();

            // Bezbedno uklanjanje iz parent-a
            if let Some(parent) = recent_button.parent() {
                if let Ok(header_parent) = parent.clone().downcast::<adw::HeaderBar>() {
                    header_parent.remove(&recent_button);
                } else if let Ok(box_parent) = parent.downcast::<gtk4::Box>() {
                    box_parent.remove(&recent_button);
                }
            }

            if let Some(parent) = engine_indicator_label.parent() {
                if let Ok(header_parent) = parent.clone().downcast::<adw::HeaderBar>() {
                    header_parent.remove(&engine_indicator_label);
                } else if let Ok(box_parent) = parent.downcast::<gtk4::Box>() {
                    box_parent.remove(&engine_indicator_label);
                }
            }

            // Dodaj u novi main HeaderBar
            main_header_bar.pack_start(&recent_button);

            // „Batch…“ (Apply to Folder) — kratka labela, objašnjenje u tooltip-u; vidljivo samo dok je video učitan (stranica "processing")
            let apply_button = Button::builder()
                .label("Batch…")
                .action_name("app.apply-to-folder")
                .tooltip_text("Apply to Folder (Ctrl+Shift+A)\nUse this video's setup — tracks, flags, added subtitles — on the other videos in its folder and add them to the queue")
                .css_classes(["flat"])
                .visible(false)
                .build();
            main_header_bar.pack_start(&apply_button);
            {
                let main_stack = app_clone.borrow().main_stack.clone();
                // Akcija (meni, Ctrl+Shift+A) radi samo dok je video učitan — isto kao dugme
                let apply_action = app
                    .lookup_action("apply-to-folder")
                    .and_then(|a| a.downcast::<gtk4::gio::SimpleAction>().ok());
                let sync = move |stack: &Stack| {
                    let loaded = stack.visible_child_name().as_deref() == Some("processing");
                    apply_button.set_visible(loaded);
                    if let Some(action) = &apply_action {
                        action.set_enabled(loaded);
                    }
                };
                sync(&main_stack);
                main_stack.connect_visible_child_name_notify(sync);
            }
            main_header_bar.pack_end(&engine_indicator_label);
            let main_toolbar_view = adw::ToolbarView::new();
            main_toolbar_view.add_top_bar(&main_header_bar);
            main_toolbar_view.set_content(Some(&main_content));

            // 🎯 FIX: Wrap main area in NavigationPage with ToolbarView
            let main_nav_page = adw::NavigationPage::new(&main_toolbar_view, "Processing");
            navigation_split_view.set_content(Some(&main_nav_page));

            // 🆕 Build rename panel
            let rename_panel = crate::sidebar::rename_panel::RenamePanel::build();

            // 🆕 Wrap NavigationSplitView in OverlaySplitView — isti pattern kao gsubtitler log panel
            let rename_overlay = adw::OverlaySplitView::builder()
                .sidebar_position(gtk4::PackType::End)
                .show_sidebar(false)
                .collapsed(true)
                .min_sidebar_width(550.0)
                .max_sidebar_width(550.0)
                .sidebar(&rename_panel.widget)
                .content(&navigation_split_view)
                .build();

            // 🆕 Rename Processed Files: akcija `app.rename-processed` (dugme u sidebar-u,
            // hamburger meni, Ctrl+Shift+R) — otvara panel, drugi put ga zatvara
            {
                let overlay_c = rename_overlay.clone();
                let app_clone2 = app_clone.clone();

                rename_toggle_btn.set_action_name(Some("app.rename-processed"));
                let rename_action = gtk4::gio::SimpleAction::new("rename-processed", None);
                rename_action.connect_activate(move |_, _| {
                    if overlay_c.shows_sidebar() {
                        overlay_c.set_show_sidebar(false);
                        return;
                    }

                    let app_ref = app_clone2.borrow();

                    let (mode, custom_folder) = {
                        let state = app_ref.state.borrow();
                        (state.rename_folder_mode.clone(), state.rename_custom_folder.clone())
                    };

                    let folder: Option<std::path::PathBuf> = match mode.as_str() {
                        "video" => {
                            // Use folder of loaded video, or first entry in queue
                            let state = app_ref.state.borrow();
                            if let Some(input_file) = &state.input_file {
                                std::path::Path::new(input_file).parent().map(|p| p.to_path_buf())
                            } else {
                                None
                            }
                        }
                        "custom" => custom_folder.map(std::path::PathBuf::from),
                        _ => {
                            // "sidebar" — use Files tab current path
                            if let Some(path_rc) = &app_ref.file_browser_current_path {
                                Some(path_rc.borrow().clone())
                            } else if let Some(input_file) = &app_ref.state.borrow().input_file {
                                std::path::Path::new(input_file).parent().map(|p| p.to_path_buf())
                            } else {
                                None
                            }
                        }
                    };

                    if let Some(path) = folder {
                        app_ref.rename_panel.set_folder(&path);
                    } else {
                        app_ref.rename_panel.rescan();
                    }

                    drop(app_ref);
                    overlay_c.set_show_sidebar(true);
                });
                app.add_action(&rename_action);
            }

            // Set window content
            window_clone.set_content(Some(&rename_overlay));

            // Store both in app_instance
            let mut app_ref = app_clone.borrow_mut();
            app_ref.rename_overlay = rename_overlay;
            app_ref.rename_panel = rename_panel;
        }

        app_instance.borrow().window.present();
        app_instance
    }
}

/// Osveži engine indikator (i kontrole koje zavise od engine-a)
pub fn update_engine_indicator(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    crate::app::file_operations::update_engine_indicator_for_app(&app_instance.borrow());
}
