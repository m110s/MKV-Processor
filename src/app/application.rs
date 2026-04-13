use gtk4::prelude::*;
use gtk4::{
    Button, Label, ListBox, TextView, Entry, Frame,
    ProgressBar, ToggleButton, gio,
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
    pub title_textview: TextView,
    pub title_edit_button: Button,
    pub streams_listbox: ListBox,
    pub streams_frame: Frame,
    pub remux_radio: ToggleButton,
    pub embed_radio: ToggleButton,
    pub advanced_radio: ToggleButton,
    pub srt_section: GtkBox,
    pub advanced_section: GtkBox,
    pub srt_file_label: Label,
    pub encoding_combo: adw::ComboRow,
    pub language_combo: adw::ComboRow,

    // External Audio komponente
    pub external_audio_file_label: Label,
    pub external_audio_file_button: Button,
    pub external_audio_language_combo: adw::ComboRow,
    pub external_audio_volume_combo: adw::ComboRow,
    pub external_audio_quality_combo: adw::ComboRow,
    pub external_audio_format_combo: adw::ComboRow,
    pub external_audio_delay_input: Entry,
    pub external_audio_file_box: GtkBox,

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
    pub cancel_flag_for_button: Option<Arc<AtomicBool>>,
    pub output_file_for_cleanup: Option<String>,
    pub toast_overlay: adw::ToastOverlay,
    pub srt_file_button: Button,
    pub file_section: GtkBox,
    pub srt_file_box: GtkBox,
    pub recent_button: gtk4::MenuButton,
    pub srt_recent_button: gtk4::MenuButton,
    pub srt_overlap_label: Label,

    // 🎯 NOVO: Engine indicator
    pub engine_indicator_label: Label,

    // File browser state for refresh after processing
    pub file_browser_list_store: Option<gio::ListStore>,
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
            .icon_name("com.example.MkvProcessor")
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

        let drag_drop_page = create_drag_drop_page();
        main_stack.add_named(&drag_drop_page, Some("drag_drop"));

        let (processing_page, ui_components) = create_processing_page();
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
            title_textview: ui_components.title_textview,
            title_edit_button: ui_components.title_edit_button,
            streams_listbox: ui_components.streams_listbox,
            streams_frame: ui_components.streams_frame,
            remux_radio: ui_components.remux_radio,
            embed_radio: ui_components.embed_radio,
            advanced_radio: ui_components.advanced_radio,
            srt_section: ui_components.srt_section,
            advanced_section: ui_components.advanced_section,
            srt_file_label: ui_components.srt_file_label,
            encoding_combo: ui_components.encoding_combo,
            language_combo: ui_components.language_combo,

            // External Audio komponente
            external_audio_file_label: ui_components.external_audio_file_label,
            external_audio_file_button: ui_components.external_audio_file_button,
            external_audio_language_combo: ui_components.external_audio_language_combo,
            external_audio_volume_combo: ui_components.external_audio_volume_combo,
            external_audio_quality_combo: ui_components.external_audio_quality_combo,
            external_audio_format_combo: ui_components.external_audio_format_combo,
            external_audio_delay_input: ui_components.external_audio_delay_input,
            external_audio_file_box: ui_components.external_audio_file_box,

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
            cancel_flag_for_button: None,
            output_file_for_cleanup: None,
            toast_overlay,
            srt_file_button: ui_components.srt_file_button,
            file_section: ui_components.file_section,
            srt_file_box: ui_components.srt_file_box,
            recent_button,
            srt_recent_button: ui_components.srt_recent_button,
            srt_overlap_label: ui_components.srt_overlap_label,

            // 🎯 NOVO: Engine indicator
            engine_indicator_label,

            file_browser_list_store: None,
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

            // 🆕 Rename toggle button handler
            {
                let overlay_c = rename_overlay.clone();
                let panel_c = rename_panel.current_folder.clone();
                let panel_folder_label_c = rename_panel.folder_label.clone();
                let panel_pairs_listbox_c = rename_panel.pairs_listbox.clone();
                let panel_rename_button_c = rename_panel.rename_button.clone();
                let panel_summary_label_c = rename_panel.summary_label.clone();
                let panel_pairs_c = rename_panel.pairs.clone();
                let app_clone2 = app_clone.clone();

                rename_toggle_btn.connect_clicked(move |_| {
                    let currently_shown = overlay_c.shows_sidebar();
                    if currently_shown {
                        overlay_c.set_show_sidebar(false);
                    } else {
                        // Determine default folder
                        let folder = {
                            let app_ref = app_clone2.borrow();
                            // Priority 1: Files tab current folder
                            if let Some(path_rc) = &app_ref.file_browser_current_path {
                                Some(path_rc.borrow().clone())
                            // Priority 2: Folder of loaded input file
                            } else if let Some(input_file) = &app_ref.state.borrow().input_file {
                                std::path::Path::new(input_file).parent().map(|p| p.to_path_buf())
                            } else {
                                None
                            }
                        };

                        // Set folder if we found one and panel doesn't already have one
                        if let Some(path) = folder {
                            let current = panel_c.borrow().clone();
                            if current.is_none() {
                                // Set folder label + scan
                                *panel_c.borrow_mut() = Some(path.clone());
                                let display = path.to_string_lossy().to_string();
                                panel_folder_label_c.set_text(&display);
                                panel_folder_label_c.set_tooltip_text(Some(&display));
                                crate::sidebar::rename_panel::scan_folder_and_refresh(
                                    &path,
                                    &panel_pairs_listbox_c,
                                    &panel_rename_button_c,
                                    &panel_summary_label_c,
                                    &panel_pairs_c,
                                );
                            }
                        }

                        overlay_c.set_show_sidebar(true);
                    }
                });
            }

            // Store rename_overlay and rename_panel in app_instance
            {
                let mut app_ref = app_clone.borrow_mut();
                app_ref.rename_overlay = rename_overlay.clone();
                // We can't move rename_panel into app_ref here since it's already borrowed
                // We'll use a temporary approach below
                drop(app_ref);
            }

            // Set new content to window
            window_clone.set_content(Some(&rename_overlay));

            // Store rename_panel in app_instance after window setup
            app_clone.borrow_mut().rename_panel = rename_panel;
        }

        app_instance.borrow().window.present();
        app_instance
    }
}

// 🎯 NOVA FUNKCIJA: Update engine indicator
pub fn update_engine_indicator(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    let app_ref = app_instance.borrow();
    let state_ref = app_ref.state.borrow();
    let current_engine = &state_ref.processing_engine;
    let read_engine = &state_ref.read_engine;

    // Update label text and CSS class
    match current_engine.as_str() {
        "ffmpeg" => {
            app_ref.engine_indicator_label.set_text("FFmpeg");
            app_ref.engine_indicator_label.remove_css_class("engine-mkvmerge");
            app_ref.engine_indicator_label.add_css_class("engine-ffmpeg");
        }
        "mkvmerge" => {
            app_ref.engine_indicator_label.set_text("MKVMerge");
            app_ref.engine_indicator_label.remove_css_class("engine-ffmpeg");
            app_ref.engine_indicator_label.add_css_class("engine-mkvmerge");
        }
        _ => {
            app_ref.engine_indicator_label.set_text("Unknown");
        }
    }

    // 🎯 Comprehensive tooltip with read + processing info
    let tooltip_text = format!(
        "File Analysis: {}\nProcessing: {}\n\n{}\n\nClick Settings to change engine",
        match read_engine.as_str() {
            "mkvmerge" => "MKVMerge (optimal for MKV)",
            "ffmpeg" => "FFmpeg (universal support)",
            _ => "Unknown"
        },
        match current_engine.as_str() {
            "ffmpeg" => "FFmpeg",
            "mkvmerge" => "MKVMerge",
            _ => "Unknown"
        },
        match current_engine.as_str() {
            "ffmpeg" => "• Universal format support\n• Advanced audio features\n• All operations supported",
            "mkvmerge" => "• Optimized for MKV files\n• Better metadata handling\n• Smaller output files",
            _ => "• Unknown engine capabilities"
        }
    );

    app_ref.engine_indicator_label.set_tooltip_text(Some(&tooltip_text));

    println!("🔧 Engine indicator updated: read={}, process={}", read_engine, current_engine);
}
