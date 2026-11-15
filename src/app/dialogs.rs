use gtk4::prelude::*;
use gtk4::{Button, CheckButton, Label, Orientation, Align};
use gtk4::{Box as GtkBox};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::app::{MkvProcessorApp, config::ConfigManager};
use crate::app::prefs_lists;
use crate::ui::catalog_combo::{self, CatalogKind};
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

    // Languages & encodings page
    dialog.add(&create_languages_page(&dialog));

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

/// Posle zatvaranja Preferences: ponovo učitaj liste u glavnim combo-ima
/// (zadržava izabranu vrednost, ne indeks)
fn refresh_all_dropdowns(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    if let Ok(app_ref) = app_instance.try_borrow() {
        catalog_combo::reload(&app_ref.encoding_combo, CatalogKind::SubtitleEncoding);
        catalog_combo::reload(&app_ref.language_combo, CatalogKind::Language);
        catalog_combo::reload(&app_ref.external_audio_language_combo, CatalogKind::Language);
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
    
    // Theme: AdwToggleGroup (Light / Auto / Dark) — standardna kontrola direktno u
    // grupi (bez kartice), 40px grupa sa 34px toggle-ovima (.theme-toggle-group u
    // styles.rs) — isto kao u gsubtitler-u i flacsmith-u.
    let theme_toggle = adw::ToggleGroup::builder()
        .homogeneous(true)
        .hexpand(true)
        .build();
    theme_toggle.add_css_class("theme-toggle-group");
    for (name, label) in [("light", "Light"), ("auto", "Auto"), ("dark", "Dark")] {
        theme_toggle.add(adw::Toggle::builder().name(name).label(label).build());
    }
    let style_manager = adw::StyleManager::default();
    theme_toggle.set_active_name(Some(match style_manager.color_scheme() {
        adw::ColorScheme::ForceLight => "light",
        adw::ColorScheme::ForceDark => "dark",
        _ => "auto",
    }));
    theme_group.add(&theme_toggle);
    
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
    
    // Theme handler
    theme_toggle.connect_active_name_notify(|g| {
        let scheme = match g.active_name().as_deref() {
            Some("light") => adw::ColorScheme::ForceLight,
            Some("dark") => adw::ColorScheme::ForceDark,
            _ => adw::ColorScheme::Default,
        };
        adw::StyleManager::default().set_color_scheme(scheme);
        ConfigManager::save_theme(scheme);
        println!("🎨 Theme set to {:?}", scheme);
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

/// Jezici + encoding-i: liste sa redosledom (redosled = redosled u padajućem
/// meniju, prvi = podrazumevani). Dodavanje ide preko podstranice sa pretragom.
fn create_languages_page(dialog: &adw::PreferencesDialog) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::new();
    page.set_title("Languages");
    page.set_icon_name(Some("preferences-desktop-locale-symbolic"));

    page.add(&prefs_lists::create_sortable_group(
        dialog,
        CatalogKind::Language,
        "Languages",
        "Offered for external subtitles and audio, in this order. \
         The first one is the default for new streams. Drag to reorder.",
    ));
    page.add(&prefs_lists::create_sortable_group(
        dialog,
        CatalogKind::SubtitleEncoding,
        "Subtitle Encodings",
        "Offered for external subtitle files. The first one is the fallback \
         when automatic detection is not confident. Drag to reorder.",
    ));

    page
}
