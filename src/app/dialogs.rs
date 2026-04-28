use gtk4::prelude::*;
use gtk4::{
    Button, CheckButton, Label, ToggleButton, Orientation, Align, ListBox,
    ScrolledWindow, PolicyType, DragSource, DropTarget, gdk::{DragAction, ContentProvider},
    glib, Widget
};
use gtk4::{Box as GtkBox};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::app::{MkvProcessorApp, config::ConfigManager};
use crate::utils::open_folder_dialog;

pub fn show_about_dialog(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    let window = app_instance.borrow().window.clone();

    let about_dialog = adw::AboutDialog::builder()
        .application_name("MKV Processor")
        .version("1.0.0")
        .copyright("© 2024")
        .license_type(gtk4::License::MitX11)
        .website("https://github.com/your-repo")
        .comments("A GTK4/Libadwaita application for processing MKV and MP4 video files")
        .developers(vec!["Milos".to_string(), "Claude.ai".to_string()])
        .application_icon("com.example.MkvProcessor")
        .build();

    about_dialog.present(Some(&window));
}

pub fn show_config_dialog(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    let window = app_instance.borrow().window.clone();
    
    let dialog = adw::PreferencesDialog::new();
    dialog.set_title("Preferences");
    dialog.set_content_width(650);

    // General preferences page
    let general_page = create_general_page(app_instance.clone());
    dialog.add(&general_page);

    // Encoding preferences page
    let encoding_page = create_encoding_page(app_instance.clone());
    dialog.add(&encoding_page);

    // Language preferences page
    let language_page = create_language_page(app_instance.clone());
    dialog.add(&language_page);

    // Refresh dropdown meniji kad se dialog zatvara
    let app_clone_for_refresh = app_instance.clone();
    dialog.connect_closed(move |_| {
        println!("🔄 Settings dialog closing - refreshing dropdowns...");
        refresh_all_dropdowns(app_clone_for_refresh.clone());

        crate::app::application::update_engine_indicator(app_clone_for_refresh.clone());
        println!("🔧 Engine indicator refreshed after settings change");
    });

    dialog.present(Some(&window));
}

// NOVO: Refresh all dropdown menus in the main UI
fn refresh_all_dropdowns(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    if let Ok(app_ref) = app_instance.try_borrow() {
        // Refresh SRT encoding dropdown
        refresh_combo_row_with_order(&app_ref.encoding_combo, &ConfigManager::load_encoding_order());
        
        // Refresh SRT language dropdown
        refresh_combo_row_with_order(&app_ref.language_combo, &ConfigManager::load_language_order());
        
        // Refresh external audio language dropdown
        refresh_combo_row_with_order(&app_ref.external_audio_language_combo, &ConfigManager::load_language_order());
        
        println!("✅ All dropdowns refreshed with new order!");
    }
}

// Helper function to refresh a ComboRow with new order
fn refresh_combo_row_with_order(combo_row: &adw::ComboRow, new_order: &[String]) {
    use gtk4::StringList;

    let string_refs: Vec<&str> = new_order.iter().map(|s| s.as_str()).collect();
    let new_list = StringList::new(&string_refs);

    let current_selection = combo_row.selected();
    combo_row.set_model(Some(&new_list));

    if current_selection < new_order.len() as u32 {
        combo_row.set_selected(current_selection);
    } else {
        combo_row.set_selected(0);
    }
}

fn create_general_page(app_instance: Rc<RefCell<MkvProcessorApp>>) -> adw::PreferencesPage {
    let general_page = adw::PreferencesPage::new();
    general_page.set_title("General");
    general_page.set_icon_name(Some("preferences-system-symbolic"));
    
    // Theme group
    let theme_group = adw::PreferencesGroup::new();
    theme_group.set_title("Appearance");
    theme_group.set_description(Some("Customize the look and feel"));
    
    // Theme selector row
    let theme_row = adw::ActionRow::new();
    theme_row.set_title("Application Theme");
    theme_row.set_subtitle("Choose light, dark, or follow system");
    
    let theme_buttons_box = GtkBox::new(Orientation::Horizontal, 8);
    theme_buttons_box.set_margin_top(8);
    theme_buttons_box.set_margin_bottom(8);
    theme_buttons_box.set_margin_start(8);  
    theme_buttons_box.set_margin_end(8); 
    theme_buttons_box.set_halign(Align::Fill);
    theme_buttons_box.set_homogeneous(true);
    
    // Theme toggle buttons
    let light_button = ToggleButton::with_label("Light");
    let auto_button = ToggleButton::with_label("Auto");
    let dark_button = ToggleButton::with_label("Dark");
    
    light_button.add_css_class("flat");
    auto_button.add_css_class("flat");
    dark_button.add_css_class("flat");
    
    light_button.set_hexpand(true);
    auto_button.set_hexpand(true);
    dark_button.set_hexpand(true);
    
    auto_button.set_group(Some(&light_button));
    dark_button.set_group(Some(&light_button));
    
    // Set current theme
    let style_manager = adw::StyleManager::default();
    match style_manager.color_scheme() {
        adw::ColorScheme::ForceLight => light_button.set_active(true),
        adw::ColorScheme::ForceDark => dark_button.set_active(true),
        _ => auto_button.set_active(true),
    }
    
    theme_buttons_box.append(&light_button);
    theme_buttons_box.append(&auto_button);
    theme_buttons_box.append(&dark_button);
    
    theme_row.set_child(Some(&theme_buttons_box));
    theme_group.add(&theme_row);
    
    // ⭐ NOVA SEKCIJA: File Browser Initial Path
    let file_browser_group = adw::PreferencesGroup::new();
    file_browser_group.set_title("File Browser");
    file_browser_group.set_description(Some("Configure file browser behavior"));

    // Red 1: Prikaz trenutne putanje sa custom layout
    let current_path_row = adw::ActionRow::new();
    current_path_row.set_activatable(false);

    // Custom container za 1/3 + 2/3 layout
    let path_container = GtkBox::new(Orientation::Horizontal, 12);
    path_container.set_hexpand(true);

    // 1/3 - Title label
    let title_label = Label::new(Some("Current Initial Folder"));
    title_label.set_halign(gtk4::Align::Start);
    title_label.set_valign(gtk4::Align::Center);
    title_label.set_size_request(150, -1); // Fixed width za 1/3

    // 2/3 - Path label
    let current_initial_path = ConfigManager::load_file_browser_initial_path()
        .unwrap_or_else(|| dirs::video_dir()
            .or_else(|| dirs::home_dir())
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "/".to_string()));

    let path_label = Label::new(Some(&current_initial_path));
    path_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    path_label.set_tooltip_text(Some(&current_initial_path));
    path_label.set_halign(gtk4::Align::End);
    path_label.set_valign(gtk4::Align::Center);
    path_label.set_hexpand(true); // Uzima ostatak prostora
    path_label.set_markup(&format!("<b>{}</b>", &current_initial_path)); // Bold tekst

    path_container.append(&title_label);
    path_container.append(&path_label);
    path_container.set_margin_start(0);
    path_container.set_margin_end(16);
    current_path_row.set_child(Some(&path_container));
    current_path_row.set_size_request(-1, 54); // Fiksna visina prvog reda

    // Red 2: Dugme za izmenu
    let button_row = adw::ActionRow::new();
    button_row.set_title("Change Initial Folder");
    button_row.set_subtitle("Choose a different default folder");

    let folder_button = Button::with_label("Choose Folder");
    folder_button.add_css_class("suggested-action");
    folder_button.set_valign(gtk4::Align::Center);
    folder_button.set_size_request(-1, 32); // Fiksna visina dugmeta

    // Setup folder selection
    let app_clone = app_instance.clone();
    let path_label_clone = path_label.clone();
    folder_button.connect_clicked(move |_| {
        let window = app_clone.borrow().window.clone();
        let path_label_for_cb = path_label_clone.clone();

        open_folder_dialog(
            &window,
            "Choose Initial Folder",
            move |path| {
                if let Some(folder_path) = path {
                    path_label_for_cb.set_text(&folder_path);
                    path_label_for_cb.set_tooltip_text(Some(&folder_path));

                    // Snimi u config
                    ConfigManager::save_file_browser_initial_path(folder_path.clone());
                    println!("✅ File browser initial path saved: {}", folder_path);
                }
            },
        );
    });
    button_row.set_margin_start(4);
    button_row.set_margin_end(0);
    button_row.add_suffix(&folder_button);

    file_browser_group.add(&current_path_row);
    file_browser_group.add(&button_row);
    
    // Output location group
    let output_group = adw::PreferencesGroup::new();
    output_group.set_title("Output Location");
    output_group.set_description(Some("Choose where processed files will be saved"));
    
    let same_source_row = adw::ActionRow::new();
    same_source_row.set_title("Same as source");
    same_source_row.set_subtitle("Save in the same folder as the original file");
    let same_source_radio = CheckButton::new();
    same_source_row.add_suffix(&same_source_radio);
    same_source_row.set_activatable_widget(Some(&same_source_radio));
    
    let custom_location_row = adw::ActionRow::new();
    custom_location_row.set_title("Custom location");
    custom_location_row.set_subtitle("Choose a specific folder");
    let custom_location_radio = CheckButton::new();
    custom_location_radio.set_group(Some(&same_source_radio));
    custom_location_row.add_suffix(&custom_location_radio);
    custom_location_row.set_activatable_widget(Some(&custom_location_radio));
    
    // Folder picker row
    let folder_picker_row = adw::ActionRow::new();
    folder_picker_row.set_activatable(false);
    
    let folder_button = Button::with_label("Choose folder");
    folder_button.add_css_class("suggested-action");
    folder_button.set_size_request(140, 40);
    folder_button.set_margin_top(8);
    folder_button.set_margin_bottom(8);
    
    let folder_label = Label::new(Some("No folder selected"));
    folder_label.add_css_class("dim-label");
    folder_label.set_halign(Align::Start);
    folder_label.set_hexpand(true);
    folder_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    folder_label.set_margin_start(16);
    
    let folder_content_box = GtkBox::new(Orientation::Horizontal, 12);
    folder_content_box.set_margin_start(8);
    folder_content_box.set_margin_end(8);
    folder_content_box.append(&folder_button);
    folder_content_box.append(&folder_label);
    
    folder_picker_row.set_child(Some(&folder_content_box));
    folder_picker_row.set_visible(false);
    
    output_group.add(&same_source_row);
    output_group.add(&custom_location_row);
    output_group.add(&folder_picker_row);
    
    // Set current values
    let current_state = app_instance.borrow().state.borrow().clone();
    if current_state.output_location_mode == "same_as_source" {
        same_source_radio.set_active(true);
    } else {
        custom_location_radio.set_active(true);
        folder_picker_row.set_visible(true);
        
        if let Some(path) = &current_state.custom_output_path {
            folder_label.set_text(path);
            folder_label.remove_css_class("dim-label");
        }
    }
    
    // Theme handlers
    light_button.connect_toggled(move |button| {
        if button.is_active() {
            let style_manager = adw::StyleManager::default();
            style_manager.set_color_scheme(adw::ColorScheme::ForceLight);
            ConfigManager::save_theme(adw::ColorScheme::ForceLight);
            println!("🌞 Theme set to Light");
        }
    });
    
    let auto_button_clone = auto_button.clone();
    auto_button_clone.connect_toggled(move |button| {
        if button.is_active() {
            let style_manager = adw::StyleManager::default();
            style_manager.set_color_scheme(adw::ColorScheme::Default);
            ConfigManager::save_theme(adw::ColorScheme::Default);
            println!("🔄 Theme set to Auto (Follow System)");
        }
    });
    
    dark_button.connect_toggled(move |button| {
        if button.is_active() {
            let style_manager = adw::StyleManager::default();
            style_manager.set_color_scheme(adw::ColorScheme::ForceDark);
            ConfigManager::save_theme(adw::ColorScheme::ForceDark);
            println!("🌙 Theme set to Dark");
        }
    });
    
    // Output location handlers
    let app_clone_same = app_instance.clone();
    let folder_picker_row_clone = folder_picker_row.clone();
    same_source_radio.connect_toggled(move |radio| {
        if radio.is_active() {
            folder_picker_row_clone.set_visible(false);
            if let Ok(app_ref) = app_clone_same.try_borrow() {
                if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                    state_ref.output_location_mode = "same_as_source".to_string();
                    ConfigManager::save_settings(&state_ref.output_location_mode, state_ref.custom_output_path.as_ref());
                    println!("📁 Output mode: same as source");
                }
            }
        }
    });
    
    let app_clone_custom = app_instance.clone();
    let folder_picker_row_clone2 = folder_picker_row.clone();
    custom_location_radio.connect_toggled(move |radio| {
        if radio.is_active() {
            folder_picker_row_clone2.set_visible(true);
            if let Ok(app_ref) = app_clone_custom.try_borrow() {
                if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                    state_ref.output_location_mode = "custom".to_string();
                    ConfigManager::save_settings(&state_ref.output_location_mode, state_ref.custom_output_path.as_ref());
                    println!("📁 Output mode: custom location");
                }
            }
        }
    });
    
    let app_clone_folder = app_instance.clone();
    let folder_label_clone = folder_label.clone();
    folder_button.connect_clicked(move |_| {
        let window = app_clone_folder.borrow().window.clone();
        let app_for_callback = app_clone_folder.clone();
        let folder_label_clone2 = folder_label_clone.clone();

        open_folder_dialog(
            &window,
            "Choose output folder",
            move |path| {
                if let Some(p) = path {
                    folder_label_clone2.set_text(&p);
                    folder_label_clone2.remove_css_class("dim-label");

                    if let Ok(app_ref) = app_for_callback.try_borrow() {
                        if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                            state_ref.custom_output_path = Some(p.clone());
                            ConfigManager::save_settings(&state_ref.output_location_mode, state_ref.custom_output_path.as_ref());
                            println!("📁 Custom output path set: {}", p);
                        }
                    }
                }
            },
        );
    });   
    
    // 🎯 NOVO: Processing Engine group
    let engine_group = adw::PreferencesGroup::new();
    engine_group.set_title("Processing Engine");
    engine_group.set_description(Some("Choose the backend tool for video processing"));
    
    // 🎯 FIXED: Get current engine without borrowing issues
    let current_engine = {
        let app_ref = app_instance.borrow();
        let state_ref = app_ref.state.borrow();
        state_ref.processing_engine.clone()
    };
    
    // Get available engines
    let available_engines = ConfigManager::get_available_engines();
    let mut engine_radios: Vec<CheckButton> = Vec::new();
    
    for (i, (engine_id, engine_display)) in available_engines.iter().enumerate() {
        let engine_row = adw::ActionRow::new();
        engine_row.set_title(engine_display);
        
        // Add subtitle with engine info
        let subtitle = match engine_id.as_str() {
            "ffmpeg" => "Versatile tool, supports all features",
            "mkvmerge" => "Specialized for MKV, better metadata handling",
            _ => "Unknown engine",
        };
        engine_row.set_subtitle(subtitle);
        
        let engine_radio = CheckButton::new();
        
        // Group radio buttons (all group to the first one)
        if i > 0 && !engine_radios.is_empty() {
            engine_radio.set_group(Some(&engine_radios[0]));
        }
        
        // Set active if this is current engine
        if *engine_id == current_engine {
            engine_radio.set_active(true);
        }
        
        engine_row.add_suffix(&engine_radio);
        engine_row.set_activatable_widget(Some(&engine_radio));
        
        // Handler for engine selection
        let app_clone_engine = app_instance.clone();
        let engine_id_clone = engine_id.clone();
        engine_radio.connect_toggled(move |radio| {
            if radio.is_active() {
                println!("🔧 Engine selected: {}", engine_id_clone);
                
                // Update state
                if let Ok(app_ref) = app_clone_engine.try_borrow() {
                    if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                        state_ref.processing_engine = engine_id_clone.clone();
                        
                        // Save to config
                        ConfigManager::save_processing_engine(&engine_id_clone);
                        
                        // Check if current operation is supported
                        if !state_ref.is_operation_supported() {
                            println!("⚠️ Current operation '{}' not supported by {}, switching to remux", 
                                    state_ref.operation, engine_id_clone);
                            state_ref.operation = "remux".to_string();
                        }
                    }
                }
            }
        });
        
        // Check availability and disable if not available
        if !ConfigManager::is_engine_available(engine_id) {
            engine_radio.set_sensitive(false);
            engine_row.set_sensitive(false);
            engine_row.add_css_class("dim-label");
        }
        
        engine_radios.push(engine_radio);
        engine_group.add(&engine_row);
    }
    
    // Add warning if no engines available
    if available_engines.iter().all(|(id, _)| !ConfigManager::is_engine_available(id)) {
        let warning_row = adw::ActionRow::new();
        warning_row.set_title("⚠️ No processing engines detected");
        warning_row.set_subtitle("Please install FFmpeg or MKVToolNix to use this application");
        warning_row.add_css_class("error");
        engine_group.add(&warning_row);
    }

    // ── Rename panel folder group ────────────────────────────────────────────
    let rename_folder_group = adw::PreferencesGroup::new();
    rename_folder_group.set_title("Rename Panel — Default Folder");
    rename_folder_group.set_description(Some("Which folder to scan when opening the Rename Files panel"));

    let sidebar_row = adw::ActionRow::new();
    sidebar_row.set_title("Same as sidebar");
    sidebar_row.set_subtitle("Use the folder currently open in the Files tab");
    let sidebar_radio = CheckButton::new();
    sidebar_row.add_suffix(&sidebar_radio);
    sidebar_row.set_activatable_widget(Some(&sidebar_radio));

    let video_row = adw::ActionRow::new();
    video_row.set_title("Same as video");
    video_row.set_subtitle("Use the folder of the loaded video (or first in queue)");
    let video_radio = CheckButton::new();
    video_radio.set_group(Some(&sidebar_radio));
    video_row.add_suffix(&video_radio);
    video_row.set_activatable_widget(Some(&video_radio));

    let custom_rename_row = adw::ActionRow::new();
    custom_rename_row.set_title("Custom folder");
    custom_rename_row.set_subtitle("Always open the same specific folder");
    let custom_rename_radio = CheckButton::new();
    custom_rename_radio.set_group(Some(&sidebar_radio));
    custom_rename_row.add_suffix(&custom_rename_radio);
    custom_rename_row.set_activatable_widget(Some(&custom_rename_radio));

    // Folder picker row for custom
    let rename_folder_picker_row = adw::ActionRow::new();
    rename_folder_picker_row.set_activatable(false);

    let rename_folder_button = Button::with_label("Choose folder");
    rename_folder_button.add_css_class("suggested-action");
    rename_folder_button.set_size_request(140, 40);
    rename_folder_button.set_margin_top(8);
    rename_folder_button.set_margin_bottom(8);

    let rename_folder_label = Label::new(Some("No folder selected"));
    rename_folder_label.add_css_class("dim-label");
    rename_folder_label.set_halign(Align::Start);
    rename_folder_label.set_hexpand(true);
    rename_folder_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    rename_folder_label.set_margin_start(16);

    let rename_folder_content = GtkBox::new(Orientation::Horizontal, 12);
    rename_folder_content.set_margin_start(8);
    rename_folder_content.set_margin_end(8);
    rename_folder_content.append(&rename_folder_button);
    rename_folder_content.append(&rename_folder_label);

    rename_folder_picker_row.set_child(Some(&rename_folder_content));
    rename_folder_picker_row.set_visible(false);

    rename_folder_group.add(&sidebar_row);
    rename_folder_group.add(&video_row);
    rename_folder_group.add(&custom_rename_row);
    rename_folder_group.add(&rename_folder_picker_row);

    // Set current values
    {
        let (mode, custom_path) = {
            let app_ref = app_instance.borrow();
            let state = app_ref.state.borrow();
            (state.rename_folder_mode.clone(), state.rename_custom_folder.clone())
        };
        match mode.as_str() {
            "video" => video_radio.set_active(true),
            "custom" => {
                custom_rename_radio.set_active(true);
                rename_folder_picker_row.set_visible(true);
                if let Some(p) = custom_path {
                    rename_folder_label.set_text(&p);
                    rename_folder_label.remove_css_class("dim-label");
                }
            }
            _ => sidebar_radio.set_active(true),
        }
    }

    // Handlers
    {
        let app_c = app_instance.clone();
        let picker_c = rename_folder_picker_row.clone();
        sidebar_radio.connect_toggled(move |r| {
            if r.is_active() {
                picker_c.set_visible(false);
                if let Ok(app_ref) = app_c.try_borrow() {
                    if let Ok(mut s) = app_ref.state.try_borrow_mut() {
                        s.rename_folder_mode = "sidebar".to_string();
                        ConfigManager::save_rename_folder_settings("sidebar", None);
                    }
                }
            }
        });
    }
    {
        let app_c = app_instance.clone();
        let picker_c = rename_folder_picker_row.clone();
        video_radio.connect_toggled(move |r| {
            if r.is_active() {
                picker_c.set_visible(false);
                if let Ok(app_ref) = app_c.try_borrow() {
                    if let Ok(mut s) = app_ref.state.try_borrow_mut() {
                        s.rename_folder_mode = "video".to_string();
                        ConfigManager::save_rename_folder_settings("video", None);
                    }
                }
            }
        });
    }
    {
        let app_c = app_instance.clone();
        let picker_c = rename_folder_picker_row.clone();
        custom_rename_radio.connect_toggled(move |r| {
            if r.is_active() {
                picker_c.set_visible(true);
                if let Ok(app_ref) = app_c.try_borrow() {
                    if let Ok(mut s) = app_ref.state.try_borrow_mut() {
                        s.rename_folder_mode = "custom".to_string();
                        ConfigManager::save_rename_folder_settings("custom", s.rename_custom_folder.as_ref());
                    }
                }
            }
        });
    }
    {
        let app_c = app_instance.clone();
        let label_c = rename_folder_label.clone();
        rename_folder_button.connect_clicked(move |_| {
            let window = app_c.borrow().window.clone();
            let app_cc = app_c.clone();
            let label_cc = label_c.clone();
            open_folder_dialog(&window, "Choose default rename folder", move |path| {
                if let Some(p) = path {
                    label_cc.set_text(&p);
                    label_cc.remove_css_class("dim-label");
                    if let Ok(app_ref) = app_cc.try_borrow() {
                        if let Ok(mut s) = app_ref.state.try_borrow_mut() {
                            s.rename_custom_folder = Some(p.clone());
                            ConfigManager::save_rename_folder_settings("custom", Some(&p));
                        }
                    }
                }
            });
        });
    }

    // ── Queue Quality Check group ─────────────────────────────────────────
    let qc_group = adw::PreferencesGroup::new();
    qc_group.set_title("Queue Quality Check");
    qc_group.set_description(Some(
        "Run pre-process checks before queue starts. \
         If any check is enabled, a summary popup is shown for confirmation."));

    let qc_settings = crate::queue_qc::load_settings();

    let qc_name_row = adw::SwitchRow::new();
    qc_name_row.set_title("Verify subtitle name matches video");
    qc_name_row.set_subtitle("Flag entries where attached subtitle stem differs from the video stem.");
    qc_name_row.set_active(qc_settings.check_name_match);

    let qc_subpresent_row = adw::SwitchRow::new();
    qc_subpresent_row.set_title("Verify subtitle is attached");
    qc_subpresent_row.set_subtitle("Flag queue entries that have no external subtitle file attached.");
    qc_subpresent_row.set_active(qc_settings.check_subtitle_present);

    let qc_series_row = adw::SwitchRow::new();
    qc_series_row.set_title("Check series episode continuity");
    qc_series_row.set_subtitle("For series in the queue, report missing episodes, gaps, and the last episode added.");
    qc_series_row.set_active(qc_settings.check_series_continuity);

    {
        let series_row_clone = qc_series_row.clone();
        let subpresent_row_clone = qc_subpresent_row.clone();
        qc_name_row.connect_active_notify(move |row| {
            let s = crate::queue_qc::QcSettings {
                check_name_match: row.is_active(),
                check_series_continuity: series_row_clone.is_active(),
                check_subtitle_present: subpresent_row_clone.is_active(),
            };
            crate::queue_qc::save_settings(&s);
        });
    }
    {
        let name_row_clone = qc_name_row.clone();
        let series_row_clone = qc_series_row.clone();
        qc_subpresent_row.connect_active_notify(move |row| {
            let s = crate::queue_qc::QcSettings {
                check_name_match: name_row_clone.is_active(),
                check_series_continuity: series_row_clone.is_active(),
                check_subtitle_present: row.is_active(),
            };
            crate::queue_qc::save_settings(&s);
        });
    }
    {
        let name_row_clone = qc_name_row.clone();
        let subpresent_row_clone = qc_subpresent_row.clone();
        qc_series_row.connect_active_notify(move |row| {
            let s = crate::queue_qc::QcSettings {
                check_name_match: name_row_clone.is_active(),
                check_series_continuity: row.is_active(),
                check_subtitle_present: subpresent_row_clone.is_active(),
            };
            crate::queue_qc::save_settings(&s);
        });
    }

    qc_group.add(&qc_name_row);
    qc_group.add(&qc_subpresent_row);
    qc_group.add(&qc_series_row);

    general_page.add(&engine_group);
    general_page.add(&theme_group);
    general_page.add(&file_browser_group);  // ⭐ NOVA GRUPA
    general_page.add(&output_group);
    general_page.add(&rename_folder_group);
    general_page.add(&qc_group);

    general_page
}

fn create_encoding_page(_app_instance: Rc<RefCell<MkvProcessorApp>>) -> adw::PreferencesPage {
    let encoding_page = adw::PreferencesPage::new();
    encoding_page.set_title("Encoding");
    encoding_page.set_icon_name(Some("accessories-character-map-symbolic"));
    
    let encoding_group = adw::PreferencesGroup::new();
    encoding_group.set_title("Subtitle Encodings");
    encoding_group.set_description(Some("Configure available subtitle encodings for the application"));
    
    // Twin panel container
    let twin_panel_row = adw::ActionRow::new();
    twin_panel_row.set_activatable(false);
    
    let twin_panel = create_twin_panel_widget(
        get_sorted_available_encodings(),
        ConfigManager::load_encoding_order(),
        "Available Encodings",
        "Active Encodings",
        true, // is_encoding
    );
    
    twin_panel_row.set_child(Some(&twin_panel));
    encoding_group.add(&twin_panel_row);
    
    encoding_page.add(&encoding_group);
    
    let info_group = adw::PreferencesGroup::new();
    info_group.set_description(Some("These encodings will appear in the dropdown menu when processing subtitles"));
    info_group.set_margin_top(4);
    info_group.set_margin_bottom(4);
    encoding_page.add(&info_group);
    
    encoding_page
}

fn create_language_page(_app_instance: Rc<RefCell<MkvProcessorApp>>) -> adw::PreferencesPage {
    let language_page = adw::PreferencesPage::new();
    language_page.set_title("Language");
    language_page.set_icon_name(Some("preferences-desktop-locale-symbolic"));
    
    let language_group = adw::PreferencesGroup::new();
    language_group.set_title("Subtitle Languages");
    language_group.set_description(Some("Configure available subtitle languages for the application"));
    
    // Twin panel container
    let twin_panel_row = adw::ActionRow::new();
    twin_panel_row.set_activatable(false);
    
    let twin_panel = create_twin_panel_widget(
        get_sorted_available_languages(),
        ConfigManager::load_language_order(),
        "Available Languages", 
        "Active Languages",
        false, // is_encoding
    );
    
    twin_panel_row.set_child(Some(&twin_panel));
    language_group.add(&twin_panel_row);
    
    language_page.add(&language_group);
    
    let info_group = adw::PreferencesGroup::new();
    info_group.set_description(Some("These languages will appear in the dropdown menu when processing subtitles"));
    info_group.set_margin_top(4);
    info_group.set_margin_bottom(4);
    language_page.add(&info_group);
    
    language_page
}

fn create_twin_panel_widget(
    available_items: Vec<String>,
    active_items: Vec<String>,
    available_title: &str,
    active_title: &str,
    is_encoding: bool,
) -> GtkBox {
    let main_box = GtkBox::new(Orientation::Vertical, 12);
    main_box.set_margin_top(8);
    main_box.set_margin_bottom(8);
    main_box.set_margin_start(8);
    main_box.set_margin_end(8);
    
    let twin_panel = GtkBox::new(Orientation::Horizontal, 16);
    twin_panel.set_size_request(-1, 520);
    
    // Available panel
    let available_panel = GtkBox::new(Orientation::Vertical, 8);
    available_panel.set_hexpand(true);
    
    let available_header = Label::new(Some(available_title));
    available_header.add_css_class("heading");
    available_header.add_css_class("available-panel-header");
    available_header.set_halign(Align::Center);
    
    let available_wrapper = GtkBox::new(Orientation::Vertical, 0);
    available_wrapper.add_css_class("boxed-list");
    available_wrapper.add_css_class("available-panel-list");
    available_wrapper.add_css_class("twin-panel-wrapper");
    available_wrapper.set_vexpand(true);
    available_wrapper.set_hexpand(true);
    available_wrapper.set_size_request(-1, 420);
    
    let available_scroll = ScrolledWindow::new();
    available_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    available_scroll.set_vexpand(true);
    available_scroll.set_hexpand(true);
    available_scroll.set_margin_top(8);
    available_scroll.set_margin_bottom(8);
    available_scroll.set_margin_start(8);
    available_scroll.set_margin_end(8);
    
    let available_list = ListBox::new();
    available_list.set_selection_mode(gtk4::SelectionMode::Single);
    
    for item in available_items {
        let row = adw::ActionRow::new();
        row.set_title(&item);
        available_list.append(&row);
    }
    
    available_scroll.set_child(Some(&available_list));
    available_wrapper.append(&available_scroll);
    available_panel.append(&available_header);
    available_panel.append(&available_wrapper);
    
    // Controls
    let controls_box = GtkBox::new(Orientation::Vertical, 8);
    controls_box.set_valign(Align::Center);
    
    let add_button = Button::new();
    add_button.set_icon_name("go-next-symbolic");
    add_button.set_tooltip_text(Some("Add to active"));
    add_button.add_css_class("circular");
    add_button.add_css_class("twin-panel-button");
    add_button.set_size_request(40, 36);
    
    let remove_button = Button::new();
    remove_button.set_icon_name("go-previous-symbolic");
    remove_button.set_tooltip_text(Some("Remove from active"));
    remove_button.add_css_class("circular");
    remove_button.add_css_class("twin-panel-button");
    remove_button.set_size_request(40, 36);
    
    controls_box.append(&add_button);
    controls_box.append(&remove_button);
    
    // Active panel - SA DRAG & DROP! 🚀
    let active_panel = GtkBox::new(Orientation::Vertical, 8);
    active_panel.set_hexpand(true);
    
    let active_header = Label::new(Some(active_title));
    active_header.add_css_class("heading");
    active_header.add_css_class("active-panel-header");
    active_header.set_halign(Align::Center);
    
    let active_wrapper = GtkBox::new(Orientation::Vertical, 0);
    active_wrapper.add_css_class("boxed-list");
    active_wrapper.add_css_class("active-panel-list");
    active_wrapper.add_css_class("twin-panel-wrapper");
    active_wrapper.set_vexpand(true);
    active_wrapper.set_hexpand(true);
    active_wrapper.set_size_request(-1, 420);
    
    let active_scroll = ScrolledWindow::new();
    active_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    active_scroll.set_vexpand(true);
    active_scroll.set_hexpand(true);
    active_scroll.set_margin_top(8);
    active_scroll.set_margin_bottom(8);
    active_scroll.set_margin_start(8);
    active_scroll.set_margin_end(8);
    
    let active_list = ListBox::new();
    active_list.set_selection_mode(gtk4::SelectionMode::Single);
    
    // NOVO: Populate active list sa drag & drop rows! 🎯
    for item in &active_items {
        let draggable_row = create_draggable_row(item, &active_list, is_encoding, 
                                                 available_wrapper.clone(), active_wrapper.clone());
        active_list.append(&draggable_row);
    }
    
    // NOVO: Dodaj "ghost" row na kraj za drop na poslednje mesto
    let end_drop_row = create_end_drop_target(&active_list, is_encoding,
                                              available_wrapper.clone(), active_wrapper.clone());
    active_list.append(&end_drop_row);
    
    // NOVO: Dodaj dodatni padding za lakši drop
    let padding_row = adw::ActionRow::new();
    padding_row.set_title("");
    padding_row.set_sensitive(false);
    padding_row.set_size_request(-1, 20);
    padding_row.add_css_class("end-padding");
    active_list.append(&padding_row);
    
    active_scroll.set_child(Some(&active_list));
    
    // NOVO: Dodaj drop target na ceo scroll za drop na prazan prostor
    let scroll_drop_target = DropTarget::new(glib::Type::STRING, DragAction::MOVE);
    let active_list_for_scroll = active_list.clone();
    let available_wrapper_for_scroll = available_wrapper.clone();
    let active_wrapper_for_scroll = active_wrapper.clone();
    scroll_drop_target.connect_drop(move |_, value, _, y| {
        if let Ok(dragged_title) = value.get::<String>() {
            println!("📦 SCROLL DROP: Dropped '{}' on scroll area at y={}", dragged_title, y);
            
            // Ako je y blizu dna scroll-a, trettiraj kao "move to end"
            move_to_end(&active_list_for_scroll, &dragged_title, is_encoding,
                       available_wrapper_for_scroll.clone(), active_wrapper_for_scroll.clone());
            return true;
        }
        false
    });
    
    // Visual feedback za scroll drop
    let active_wrapper_for_enter = active_wrapper.clone();
    scroll_drop_target.connect_enter(move |_, _, _| {
        println!("🎯 SCROLL DROP: Mouse entered scroll area");
        active_wrapper_for_enter.add_css_class("scroll-drop-active");
        DragAction::MOVE
    });
    
    let active_wrapper_for_leave = active_wrapper.clone();
    scroll_drop_target.connect_leave(move |_| {
        println!("🚶 SCROLL DROP: Mouse left scroll area");
        active_wrapper_for_leave.remove_css_class("scroll-drop-active");
    });
    
    active_scroll.add_controller(scroll_drop_target);
    
    active_wrapper.append(&active_scroll);
    active_panel.append(&active_header);
    active_panel.append(&active_wrapper);
    
    // Setup handlers
    let available_wrapper_clone = available_wrapper.clone();
    let active_wrapper_clone = active_wrapper.clone();
    let active_list_clone = active_list.clone();
    
    available_list.connect_row_selected(move |_, row| {
        if row.is_some() {
            active_list_clone.unselect_all();
            available_wrapper_clone.remove_css_class("available-panel-list");
            available_wrapper_clone.add_css_class("active-panel-list");
            active_wrapper_clone.remove_css_class("active-panel-list");
            active_wrapper_clone.add_css_class("available-panel-list");
        }
    });
    
    let available_wrapper_clone2 = available_wrapper.clone();
    let active_wrapper_clone2 = active_wrapper.clone();
    let available_list_clone2 = available_list.clone();
    active_list.connect_row_selected(move |_, row| {
        if row.is_some() {
            available_list_clone2.unselect_all();
            active_wrapper_clone2.remove_css_class("available-panel-list");
            active_wrapper_clone2.add_css_class("active-panel-list");
            available_wrapper_clone2.remove_css_class("active-panel-list");
            available_wrapper_clone2.add_css_class("available-panel-list");
        }
    });
    
    // Button handlers
    let available_list_clone3 = available_list.clone();
    let active_list_clone3 = active_list.clone();
    let is_encoding_clone = is_encoding;
    // 🎯 NOVO: Dodaj wrapper reference za focus switching
    let available_wrapper_for_add = available_wrapper.clone();
    let active_wrapper_for_add = active_wrapper.clone();
    
    add_button.connect_clicked(move |_| {
        if let Some(selected_row) = available_list_clone3.selected_row() {
            if let Some(action_row) = selected_row.downcast_ref::<adw::ActionRow>() {
                let title = action_row.title().to_string();
                
                // Add to active list sa drag & drop! 🎯
                let draggable_row = create_draggable_row(&title, &active_list_clone3, is_encoding_clone,
                                                         available_wrapper_for_add.clone(), active_wrapper_for_add.clone());
                
                // Insert before end drop target
                let end_target_position = get_end_target_position(&active_list_clone3);
                active_list_clone3.insert(&draggable_row, end_target_position);
                
                // Remove from available list
                available_list_clone3.remove(&selected_row);
                
                // 🎯 NOVO: Auto-switch focus to Active panel after successful add
                available_wrapper_for_add.remove_css_class("active-panel-list");
                available_wrapper_for_add.add_css_class("available-panel-list");
                active_wrapper_for_add.remove_css_class("available-panel-list");
                active_wrapper_for_add.add_css_class("active-panel-list");
                
                // Save order
                save_current_order(&active_list_clone3, is_encoding_clone);
                
                println!("➡️ Moved '{}' to active - switched focus to Active panel", title);
            }
        }
    });
    
    let available_list_clone4 = available_list.clone();
    let active_list_clone4 = active_list.clone();
    let is_encoding_clone2 = is_encoding;
    remove_button.connect_clicked(move |_| {
        if let Some(selected_row) = active_list_clone4.selected_row() {
            if let Some(action_row) = selected_row.downcast_ref::<adw::ActionRow>() {
                let title = action_row.title().to_string();
                
                // Don't remove end drop target
                if title.is_empty() {
                    return;
                }
                
                // Add to available list (will be sorted automatically)
                let new_row = adw::ActionRow::new();
                new_row.set_title(&title);
                available_list_clone4.append(&new_row);
                
                // Remove from active list
                active_list_clone4.remove(&selected_row);
                
                // Save order
                save_current_order(&active_list_clone4, is_encoding_clone2);
                
                // Re-sort available list
                sort_available_list(&available_list_clone4);
                
                println!("⬅️ Moved '{}' to available", title);
            }
        }
    });
    
    twin_panel.append(&available_panel);
    twin_panel.append(&controls_box);
    twin_panel.append(&active_panel);
    
    main_box.append(&twin_panel);
    main_box
}

// 🚀 NOVA FUNKCIJA: Kreiraj draggable row sa drag & drop funkcionalnosti!
fn create_draggable_row(title: &str, parent_listbox: &ListBox, is_encoding: bool,
                        available_wrapper: GtkBox, active_wrapper: GtkBox) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    row.set_title(title);
    
    // 🎯 1. SETUP DRAG SOURCE - šta se vuče
    let drag_source = DragSource::new();
    drag_source.set_actions(DragAction::MOVE);
    
    // Kreiraj content provider sa title
    let title_for_drag = title.to_string();
    let content = ContentProvider::for_value(&title_for_drag.to_value());
    drag_source.set_content(Some(&content));
    
    // 🎨 Visual feedback tokom drag-a
    let row_clone_for_drag = row.clone();
    drag_source.connect_drag_begin(move |_, _| {
        row_clone_for_drag.add_css_class("dragging-row");
        println!("🎯 Started dragging: {}", row_clone_for_drag.title());
    });
    
    let row_clone_for_drag_end = row.clone();
    drag_source.connect_drag_end(move |_, _, _| {
        row_clone_for_drag_end.remove_css_class("dragging-row");
        println!("🏁 Finished dragging: {}", row_clone_for_drag_end.title());
    });
    
    // 🎯 2. SETUP DROP TARGET - gde može da se dropuje
    let drop_target = DropTarget::new(glib::Type::STRING, DragAction::MOVE);
    
    let parent_listbox_clone = parent_listbox.clone();
    let row_clone_for_drop = row.clone();
    let available_wrapper_clone = available_wrapper.clone();
    let active_wrapper_clone = active_wrapper.clone();
    drop_target.connect_drop(move |_, value, _, _| {
        if let Ok(dragged_title) = value.get::<String>() {
            println!("📦 Dropped '{}' onto '{}'", dragged_title, row_clone_for_drop.title());
            
            // Pronađi dragged row
            if let Some(_dragged_row) = find_row_by_title(&parent_listbox_clone, &dragged_title) {
                let target_title = row_clone_for_drop.title().to_string();
                
                // Reorder - pomeri dragged_row ispred target_row
                reorder_items(&parent_listbox_clone, &dragged_title, &target_title, is_encoding,
                             available_wrapper_clone.clone(), active_wrapper_clone.clone());
                
                return true;
            }
        }
        false
    });
    
    // 🎨 Visual feedback za drop zone
    let row_clone_for_enter = row.clone();
    drop_target.connect_enter(move |_, _, _| {
        row_clone_for_enter.add_css_class("drop-target-active");
        DragAction::MOVE
    });
    
    let row_clone_for_leave = row.clone();
    drop_target.connect_leave(move |_| {
        row_clone_for_leave.remove_css_class("drop-target-active");
    });
    
    // Dodaj controllers na row
    row.add_controller(drag_source);
    row.add_controller(drop_target);
    
    row
}

// 🎯 NOVA FUNKCIJA: Kreiraj "ghost" row za drop na poslednje mesto
fn create_end_drop_target(parent_listbox: &ListBox, is_encoding: bool,
                          available_wrapper: GtkBox, active_wrapper: GtkBox) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    row.set_title(""); // Prazan title
    row.set_subtitle("Drop items here to add at end");
    row.set_sensitive(false); // Ne može da se selektuje
    row.add_css_class("end-drop-target");
    row.set_size_request(-1, 50); // Veća visina za lakši drop
    
    // Setup drop target
    let drop_target = DropTarget::new(glib::Type::STRING, DragAction::MOVE);
    
    let parent_listbox_clone = parent_listbox.clone();
    let available_wrapper_clone = available_wrapper.clone();
    let active_wrapper_clone = active_wrapper.clone();
    drop_target.connect_drop(move |_, value, _, _| {
        if let Ok(dragged_title) = value.get::<String>() {
            println!("📦 END DROP: Dropped '{}' at END of list", dragged_title);
            
            // Move to end - samo dodaj na poslednje mesto
            move_to_end(&parent_listbox_clone, &dragged_title, is_encoding,
                       available_wrapper_clone.clone(), active_wrapper_clone.clone());
            
            return true;
        }
        println!("❌ END DROP: Failed to get dragged title");
        false
    });
    
    // Visual feedback
    let row_clone_for_enter = row.clone();
    drop_target.connect_enter(move |_, _, _| {
        println!("🎯 END DROP: Mouse entered end drop zone");
        row_clone_for_enter.add_css_class("end-drop-active");
        row_clone_for_enter.set_subtitle("Release to add at end");
        DragAction::MOVE
    });
    
    let row_clone_for_leave = row.clone();
    drop_target.connect_leave(move |_| {
        println!("🚶 END DROP: Mouse left end drop zone");
        row_clone_for_leave.remove_css_class("end-drop-active");
        row_clone_for_leave.set_subtitle("Drop items here to add at end");
    });
    
    row.add_controller(drop_target);
    row
}

// 🔍 Helper funkcija: pronađi row po title
fn find_row_by_title(listbox: &ListBox, title: &str) -> Option<Widget> {
    let mut child = listbox.first_child();
    while let Some(current_child) = child {
        if let Ok(action_row) = current_child.clone().downcast::<adw::ActionRow>() {
            if action_row.title() == title {
                return Some(current_child);
            }
        }
        child = current_child.next_sibling();
    }
    None
}

// 🔍 Helper funkcija: pronađi poziciju end drop target-a
fn get_end_target_position(listbox: &ListBox) -> i32 {
    let mut position = 0;
    let mut child = listbox.first_child();
    while let Some(current_child) = child {
        if let Ok(action_row) = current_child.clone().downcast::<adw::ActionRow>() {
            if action_row.title().is_empty() {
                return position;
            }
        }
        position += 1;
        child = current_child.next_sibling();
    }
    position
}

// 🔄 NOVA FUNKCIJA: Reorder items u listbox
fn reorder_items(listbox: &ListBox, dragged_title: &str, target_title: &str, is_encoding: bool,
                 available_wrapper: GtkBox, active_wrapper: GtkBox) {
    println!("🔄 Reordering: move '{}' before '{}'", dragged_title, target_title);
    
    // 1. Collect current order (without end-drop-target)
    let mut current_order = Vec::new();
    let mut child = listbox.first_child();
    while let Some(current_child) = child {
        if let Ok(action_row) = current_child.clone().downcast::<adw::ActionRow>() {
            let title = action_row.title().to_string();
            if !title.is_empty() { // Skip end-drop-target
                current_order.push(title);
            }
        }
        child = current_child.next_sibling();
    }
    
    // 2. Calculate new order
    let mut new_order = Vec::new();
    for item in &current_order {
        if item == dragged_title {
            continue; // Skip dragged item for now
        }
        if item == target_title {
            new_order.push(dragged_title.to_string()); // Insert dragged before target
        }
        new_order.push(item.clone());
    }
    
    // Edge case: if target is last, append dragged at end
    if !new_order.contains(&dragged_title.to_string()) {
        new_order.push(dragged_title.to_string());
    }
    
    println!("📋 New order: {:?}", new_order);
    
    // 3. Rebuild listbox with new order
    rebuild_listbox_with_order(listbox, &new_order, is_encoding, available_wrapper.clone(), active_wrapper.clone());
    
    // 🎯 NOVO: Auto-switch focus to Active panel after successful DnD
    available_wrapper.remove_css_class("active-panel-list");
    available_wrapper.add_css_class("available-panel-list");
    active_wrapper.remove_css_class("available-panel-list");
    active_wrapper.add_css_class("active-panel-list");
    
    // 4. Save to config
    if is_encoding {
        ConfigManager::save_encoding_order(&new_order);
    } else {
        ConfigManager::save_language_order(&new_order);
    }
    
    println!("✅ Reorder completed, saved, and focus switched to Active panel!");
}

// 🔄 NOVA FUNKCIJA: Move item to end of list
fn move_to_end(listbox: &ListBox, dragged_title: &str, is_encoding: bool,
               available_wrapper: GtkBox, active_wrapper: GtkBox) {
    println!("🔄 Moving '{}' to end of list", dragged_title);
    
    // 1. Collect current order (without end-drop-target)
    let mut current_order = Vec::new();
    let mut child = listbox.first_child();
    while let Some(current_child) = child {
        if let Ok(action_row) = current_child.clone().downcast::<adw::ActionRow>() {
            let title = action_row.title().to_string();
            if !title.is_empty() { // Skip end-drop-target
                current_order.push(title);
            }
        }
        child = current_child.next_sibling();
    }
    
    // 2. Calculate new order - move dragged item to end
    let mut new_order = Vec::new();
    for item in &current_order {
        if item != dragged_title {
            new_order.push(item.clone());
        }
    }
    new_order.push(dragged_title.to_string()); // Add at end
    
    println!("📋 New order (moved to end): {:?}", new_order);
    
    // 3. Rebuild listbox with new order + end drop target
    rebuild_listbox_with_order(listbox, &new_order, is_encoding, available_wrapper.clone(), active_wrapper.clone());
    
    // 🎯 NOVO: Auto-switch focus to Active panel after successful DnD
    available_wrapper.remove_css_class("active-panel-list");
    available_wrapper.add_css_class("available-panel-list");
    active_wrapper.remove_css_class("available-panel-list");
    active_wrapper.add_css_class("active-panel-list");
    
    // 4. Save to config
    if is_encoding {
        ConfigManager::save_encoding_order(&new_order);
    } else {
        ConfigManager::save_language_order(&new_order);
    }
    
    println!("✅ Moved to end completed, saved, and focus switched to Active panel!");
}

// 🏗️ Helper funkcija: rebuild listbox sa novim redom
fn rebuild_listbox_with_order(listbox: &ListBox, new_order: &[String], is_encoding: bool,
                              available_wrapper: GtkBox, active_wrapper: GtkBox) {
    // Clear existing items
    while let Some(child) = listbox.first_child() {
        listbox.remove(&child);
    }
    
    // Add items in new order with drag & drop
    for item in new_order {
        let draggable_row = create_draggable_row(item, listbox, is_encoding,
                                                 available_wrapper.clone(), active_wrapper.clone());
        listbox.append(&draggable_row);
    }
    
    // Add end drop target
    let end_drop_row = create_end_drop_target(listbox, is_encoding,
                                              available_wrapper.clone(), active_wrapper.clone());
    listbox.append(&end_drop_row);
    
    // Add padding for easier drop
    let padding_row = adw::ActionRow::new();
    padding_row.set_title("");
    padding_row.set_sensitive(false);
    padding_row.set_size_request(-1, 20);
    padding_row.add_css_class("end-padding");
    listbox.append(&padding_row);
}

// NOVO: Save current order to config - ISPRAVLJENA VERZIJA
fn save_current_order(listbox: &ListBox, is_encoding: bool) {
    let mut current_order = Vec::new();
    
    // Collect titles using different approach to avoid borrowing issues
    let mut child_option = listbox.first_child();
    while let Some(child) = child_option {
        let next_sibling = child.next_sibling();
        
        // Try to downcast to ActionRow
        if child.type_().name() == "AdwActionRow" {
            // Use GObject property to get title instead of downcast
            if let Some(title) = child.property::<Option<String>>("title") {
                if !title.is_empty() { // Skip end-drop-target
                    current_order.push(title);
                }
            }
        }
        
        child_option = next_sibling;
    }
    
    if is_encoding {
        ConfigManager::save_encoding_order(&current_order);
    } else {
        ConfigManager::save_language_order(&current_order);
    }
}

// NOVO: Sort available list alphabetically - ISPRAVLJENA VERZIJA
fn sort_available_list(listbox: &ListBox) {
    let mut titles = Vec::new();
    
    // Collect all titles using safer approach
    let mut child_option = listbox.first_child();
    while let Some(child) = child_option {
        let next_sibling = child.next_sibling();
        
        if child.type_().name() == "AdwActionRow" {
            if let Some(title) = child.property::<Option<String>>("title") {
                titles.push(title);
            }
        }
        
        child_option = next_sibling;
    }
    
    // Sort alphabetically
    titles.sort();
    
    // Clear and rebuild
    while let Some(child) = listbox.first_child() {
        listbox.remove(&child);
    }
    
    for title in titles {
        let row = adw::ActionRow::new();
        row.set_title(&title);
        listbox.append(&row);
    }
}

// Helper functions for default data
fn get_sorted_available_encodings() -> Vec<String> {
    let mut encodings = vec![
        "UTF-8 (recommended)".to_string(),
        "CP1250 (Windows-1250)".to_string(),
        "CP1251 (Windows Cyrillic)".to_string(),
        "CP1252 (Windows Latin)".to_string(),
        "ISO-8859-1 (Latin-1)".to_string(),
        "ISO-8859-2 (Latin-2)".to_string(),
        "ISO-8859-5 (Cyrillic)".to_string(),
        "KOI8-R (Russian)".to_string(),
        "KOI8-U (Ukrainian)".to_string(),
        "ASCII".to_string(),
        "UTF-16".to_string(),
        "UTF-32".to_string(),
    ];
    
    // Remove items that are already in active list
    let active_encodings = ConfigManager::load_encoding_order();
    encodings.retain(|item| !active_encodings.contains(item));
    
    // Sort alphabetically
    encodings.sort();
    encodings
}

fn get_sorted_available_languages() -> Vec<String> {
    let mut languages = vec![
        // Balkanski jezici
        "Croatian (hrv)".to_string(),
        "Bosnian (bos)".to_string(),
        "Montenegrin (cnr)".to_string(),
        "Slovenian (slv)".to_string(),
        "Bulgarian (bul)".to_string(),
        "Macedonian (mkd)".to_string(),
        "Albanian (alb)".to_string(),
        "Greek (gre)".to_string(),
        "Romanian (rum)".to_string(),
        
        // Zapadnoevropski jezici
        "Spanish (spa)".to_string(),
        "Italian (ita)".to_string(),
        "Portuguese (por)".to_string(),
        "Dutch (dut)".to_string(),
        "Swedish (swe)".to_string(),
        "Norwegian (nor)".to_string(),
        "Danish (dan)".to_string(),
        "Finnish (fin)".to_string(),
        "Icelandic (ice)".to_string(),
        
        // Centralnoevropski jezici
        "Polish (pol)".to_string(),
        "Czech (cze)".to_string(),
        "Slovak (slo)".to_string(),
        "Hungarian (hun)".to_string(),
        
        // Istočnoevropski jezici
        "Russian (rus)".to_string(),
        "Ukrainian (ukr)".to_string(),
        "Belarusian (bel)".to_string(),
        
        // Ostali svetski jezici
        "Japanese (jpn)".to_string(),
        "Korean (kor)".to_string(),
        "Chinese (chi)".to_string(),
        "Arabic (ara)".to_string(),
        "Hebrew (heb)".to_string(),
        "Hindi (hin)".to_string(),
        "Thai (tha)".to_string(),
        "Vietnamese (vie)".to_string(),
    ];
    
    // Remove items that are already in active list
    let active_languages = ConfigManager::load_language_order();
    languages.retain(|item| !active_languages.contains(item));
    
    // Sort alphabetically
    languages.sort();
    languages
}
