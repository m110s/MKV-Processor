// dialogs.rs — About i Preferences.
//
// Preferences: četiri stranice (General / Processing / Streams / Languages).
// Pri otvaranju se pravi SAMO prva stranica; ostale tek kad ih korisnik otvori
// (`add_lazy_page`). Ranije su se sve pravile i raspoređivale u frejmu u kom
// kreće animacija otvaranja → 1–3 propuštena frejma ("seckanje").
//
// Svaka izmena se odmah snima (settings.json); gde postoji, ažurira se i
// trenutni AppState da bi važila bez ponovnog učitavanja fajla.

use gtk4::prelude::*;
use gtk4::{Align, Button, CheckButton};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::app::prefs_lists;
use crate::app::{config::ConfigManager, MkvProcessorApp};
use crate::settings;
use crate::ui::catalog_combo::{self, CatalogKind};
use crate::utils::open_folder_dialog;

type App = Rc<RefCell<MkvProcessorApp>>;

pub fn show_about_dialog(app_instance: App) {
    let window = app_instance.borrow().window.clone();

    let about_dialog = adw::AboutDialog::builder()
        .application_name("MKV Processor")
        .version(env!("CARGO_PKG_VERSION"))
        .copyright("© 2024–2026")
        .license_type(gtk4::License::Gpl30)
        .comments("Remux, embed subtitles and add external audio to MKV and MP4 files with FFmpeg or MKVToolNix")
        .developers(vec!["Milos".to_string(), "Claude.ai".to_string()])
        .application_icon("io.github.m110s.MkvProcessor")
        .build();

    about_dialog.present(Some(&window));
}

pub fn show_config_dialog(app_instance: App) {
    let window = app_instance.borrow().window.clone();

    let dialog = adw::PreferencesDialog::new();
    dialog.set_title("Preferences");
    dialog.set_content_width(650);

    // Visina kao kad su sve stranice bile napravljene odjednom: najviša stranica
    // (Streams/Languages) je viša od prozora, pa je dijalog bio visok koliko
    // prozor dozvoljava. Sa lenjim stranicama pri otvaranju postoji samo General
    // — zato se visina traži eksplicitno (AdwDialog je sam smanji da stane u prozor).
    dialog.set_content_height(window.height());

    let general = create_general_page(app_instance.clone());
    natural_page_layout(&general);
    dialog.add(&general);
    {
        let app = app_instance.clone();
        add_lazy_page(&dialog, "Processing", "applications-multimedia-symbolic", move |page| {
            fill_processing_page(page, app)
        });
    }
    {
        let app = app_instance.clone();
        let weak_dialog = dialog.downgrade();
        add_lazy_page(&dialog, "Streams", "view-list-bullet-symbolic", move |page| {
            if let Some(dialog) = weak_dialog.upgrade() {
                fill_streams_page(page, &dialog, app);
            }
        });
    }
    {
        let weak_dialog = dialog.downgrade();
        add_lazy_page(&dialog, "Languages", "preferences-desktop-locale-symbolic", move |page| {
            if let Some(dialog) = weak_dialog.upgrade() {
                fill_languages_page(page, &dialog);
            }
        });
    }

    // Posle zatvaranja: liste u padajućim menijima + engine indikator
    let app_clone_for_refresh = app_instance.clone();
    dialog.connect_closed(move |_| {
        refresh_all_dropdowns(app_clone_for_refresh.clone());
        crate::app::application::update_engine_indicator(app_clone_for_refresh.clone());
    });

    dialog.present(Some(&window));
}

/// Posle zatvaranja Preferences: ponovo učitaj liste u glavnim combo-ima
/// (zadržava izabranu vrednost, ne indeks)
fn refresh_all_dropdowns(app_instance: App) {
    if let Ok(app_ref) = app_instance.try_borrow() {
        catalog_combo::reload(&app_ref.encoding_combo, CatalogKind::SubtitleEncoding);
        catalog_combo::reload(&app_ref.language_combo, CatalogKind::Language);
        catalog_combo::reload(&app_ref.external_audio_language_combo, CatalogKind::Language);
    }
}

// ── Pomoćne funkcije ───────────────────────────────────────────────────────

/// Stranica čiji se sadržaj pravi tek kad prvi put postane vidljiva
fn add_lazy_page(
    dialog: &adw::PreferencesDialog,
    title: &str,
    icon: &str,
    build: impl FnOnce(&adw::PreferencesPage) + 'static,
) {
    let page = adw::PreferencesPage::builder().title(title).icon_name(icon).build();
    natural_page_layout(&page);
    dialog.add(&page);

    let pending: RefCell<Option<Box<dyn FnOnce(&adw::PreferencesPage)>>> = RefCell::new(Some(Box::new(build)));
    let page_weak = page.downgrade();
    dialog.connect_visible_page_notify(move |d| {
        let Some(page) = page_weak.upgrade() else { return };
        if d.visible_page().as_ref() == Some(&page) {
            if let Some(build) = pending.borrow_mut().take() {
                build(&page);
            }
        }
    });
}

/// Sadržaj stranice dobija PRIRODNU visinu i stranica skroluje. Podrazumevano
/// (`vscroll-policy = minimum`) GTK, kad stranica ne staje, sabija decu na
/// minimalnu visinu — liste sa scroll-om tada padnu na jedan red.
fn natural_page_layout(page: &adw::PreferencesPage) {
    fn find(w: &gtk4::Widget) -> Option<gtk4::Scrollable> {
        if let Ok(s) = w.clone().dynamic_cast::<gtk4::Scrollable>() {
            return Some(s);
        }
        let mut child = w.first_child();
        while let Some(c) = child {
            if let Some(s) = find(&c) {
                return Some(s);
            }
            child = c.next_sibling();
        }
        None
    }
    if let Some(scrollable) = find(page.upcast_ref()) {
        scrollable.set_vscroll_policy(gtk4::ScrollablePolicy::Natural);
    }
}

fn group(title: &str, description: Option<&str>) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::new();
    g.set_title(title);
    g.set_description(description);
    g
}

fn switch_row(title: &str, subtitle: &str, active: bool, on_change: impl Fn(bool) + 'static) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder().title(title).subtitle(subtitle).active(active).build();
    row.connect_active_notify(move |r| on_change(r.is_active()));
    row
}

fn combo_row(title: &str, subtitle: &str, items: &[&str], selected: u32) -> adw::ComboRow {
    let row = adw::ComboRow::builder()
        .title(title)
        .subtitle(subtitle)
        .model(&gtk4::StringList::new(items))
        .build();
    row.set_selected(selected);
    row
}

/// Red sa putanjom foldera (subtitle) i dugmetom za izbor; ceo red je aktivan
fn folder_row(title: &str, path: Option<&str>, empty: &str, on_pick: impl Fn(String) + 'static) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(title)
        .subtitle(path.unwrap_or(empty))
        .subtitle_lines(1)
        .use_markup(false)
        .build();
    if let Some(p) = path {
        row.set_tooltip_text(Some(p));
    }
    let button = Button::builder()
        .icon_name("folder-open-symbolic")
        .tooltip_text("Choose Folder")
        .valign(Align::Center)
        .css_classes(["flat"])
        .build();
    row.add_suffix(&button);
    row.set_activatable_widget(Some(&button));

    let on_pick = Rc::new(on_pick);
    let row_weak = row.downgrade();
    let dialog_title = format!("Choose {}", title);
    button.connect_clicked(move |b| {
        let Some(window) = b.root().and_downcast::<gtk4::Window>() else { return };
        let row_weak = row_weak.clone();
        let on_pick = on_pick.clone();
        open_folder_dialog(&window, &dialog_title, move |picked| {
            if let Some(p) = picked {
                if let Some(row) = row_weak.upgrade() {
                    row.set_subtitle(&p);
                    row.set_tooltip_text(Some(&p));
                }
                on_pick(p);
            }
        });
    });
    row
}

// ── General ────────────────────────────────────────────────────────────────

fn create_general_page(app: App) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder()
        .title("General")
        .icon_name("preferences-system-symbolic")
        .build();
    let cfg = settings::get();

    // Appearance: AdwToggleGroup (Light / Auto / Dark) direktno u grupi — 40px
    // grupa sa 34px toggle-ovima (.theme-toggle-group u styles.rs), isto kao u
    // gsubtitler-u i flacsmith-u
    let appearance = group("Appearance", None);
    let theme_toggle = adw::ToggleGroup::builder().homogeneous(true).hexpand(true).build();
    theme_toggle.add_css_class("theme-toggle-group");
    for (name, label) in [("light", "Light"), ("auto", "Auto"), ("dark", "Dark")] {
        theme_toggle.add(adw::Toggle::builder().name(name).label(label).build());
    }
    theme_toggle.set_active_name(Some(match adw::StyleManager::default().color_scheme() {
        adw::ColorScheme::ForceLight => "light",
        adw::ColorScheme::ForceDark => "dark",
        _ => "auto",
    }));
    theme_toggle.connect_active_name_notify(|g| {
        let scheme = match g.active_name().as_deref() {
            Some("light") => adw::ColorScheme::ForceLight,
            Some("dark") => adw::ColorScheme::ForceDark,
            _ => adw::ColorScheme::Default,
        };
        adw::StyleManager::default().set_color_scheme(scheme);
        ConfigManager::save_theme(scheme);
    });
    appearance.add(&theme_toggle);
    page.add(&appearance);

    // Files
    let files = group("Files", None);
    let default_browser_path = dirs::video_dir()
        .or_else(dirs::home_dir)
        .map(|p| p.to_string_lossy().to_string());
    let browser_path = cfg.file_browser_initial_path.clone().or(default_browser_path);
    files.add(&folder_row(
        "Files Tab Start Folder",
        browser_path.as_deref(),
        "Not set",
        |p| ConfigManager::save_file_browser_initial_path(p),
    ));

    let rename_modes = ["sidebar", "video", "custom"];
    let rename_combo = combo_row(
        "Rename Panel Folder",
        "Folder scanned when the Rename Files panel opens",
        &["Files tab folder", "Loaded video folder", "Custom folder"],
        rename_modes.iter().position(|m| *m == cfg.rename_folder_mode).unwrap_or(0) as u32,
    );
    let rename_folder = {
        let app = app.clone();
        folder_row("Custom Rename Folder", cfg.rename_custom_folder.as_deref(), "No folder selected", move |p| {
            ConfigManager::save_rename_folder_settings("custom", Some(&p));
            if let Ok(a) = app.try_borrow() {
                a.state.borrow_mut().rename_custom_folder = Some(p);
            }
        })
    };
    rename_folder.set_visible(cfg.rename_folder_mode == "custom");
    {
        let app = app.clone();
        let rename_folder = rename_folder.clone();
        rename_combo.connect_selected_notify(move |c| {
            let mode = rename_modes[(c.selected() as usize).min(2)];
            rename_folder.set_visible(mode == "custom");
            ConfigManager::save_rename_folder_settings(mode, None);
            if let Ok(a) = app.try_borrow() {
                a.state.borrow_mut().rename_folder_mode = mode.to_string();
            }
        });
    }
    files.add(&rename_combo);
    files.add(&rename_folder);
    page.add(&files);

    // Queue Quality Check
    let qc = group(
        "Queue Quality Check",
        Some("Checks run before the queue starts. If any is enabled, a summary is shown for confirmation."),
    );
    let q = cfg.queue_qc;
    qc.add(&switch_row(
        "Subtitle Name Matches Video",
        "Flag entries whose subtitle file name differs from the video",
        q.check_name_match,
        |v| settings::update(|s| s.queue_qc.check_name_match = v),
    ));
    qc.add(&switch_row(
        "Subtitle Is Attached",
        "Flag entries without an external subtitle",
        q.check_subtitle_present,
        |v| settings::update(|s| s.queue_qc.check_subtitle_present = v),
    ));
    qc.add(&switch_row(
        "Series Episode Continuity",
        "Report missing episodes, gaps and the last episode in the queue",
        q.check_series_continuity,
        |v| settings::update(|s| s.queue_qc.check_series_continuity = v),
    ));
    page.add(&qc);

    page
}

// ── Processing ─────────────────────────────────────────────────────────────

fn fill_processing_page(page: &adw::PreferencesPage, app: App) {
    let cfg = settings::get();

    // Engine
    let engine = group("Engine", Some("Tool used to create the output file"));
    let current_engine = app.borrow().state.borrow().processing_engine.clone();
    let mut first_radio: Option<CheckButton> = None;
    for (id, title, subtitle) in [
        ("ffmpeg", "FFmpeg", "Universal; can change volume and convert external audio"),
        ("mkvmerge", "MKVMerge", "MKVToolNix; native Matroska muxing and full language tags"),
    ] {
        let available = ConfigManager::is_engine_available(id);
        let row = adw::ActionRow::builder()
            .title(title)
            .subtitle(if available { subtitle } else { "Not installed" })
            .build();
        let radio = CheckButton::builder().valign(Align::Center).active(id == current_engine).build();
        if let Some(first) = &first_radio {
            radio.set_group(Some(first));
        } else {
            first_radio = Some(radio.clone());
        }
        row.add_prefix(&radio);
        row.set_activatable_widget(Some(&radio));
        row.set_sensitive(available);
        let app = app.clone();
        radio.connect_toggled(move |r| {
            if r.is_active() {
                ConfigManager::save_processing_engine(id);
                if let Ok(a) = app.try_borrow() {
                    a.state.borrow_mut().processing_engine = id.to_string();
                }
            }
        });
        engine.add(&row);
    }
    page.add(&engine);

    // Output
    let output = group("Output", None);
    let location = combo_row(
        "Save To",
        "Where processed files are written",
        &["Same folder as source", "Custom folder"],
        if cfg.output_location_mode == "custom" { 1 } else { 0 },
    );
    let output_folder = {
        let app = app.clone();
        folder_row("Output Folder", cfg.custom_output_path.as_deref(), "No folder selected", move |p| {
            if let Ok(a) = app.try_borrow() {
                let mut st = a.state.borrow_mut();
                st.custom_output_path = Some(p.clone());
                ConfigManager::save_settings(&st.output_location_mode, Some(&p));
            }
        })
    };
    output_folder.set_visible(cfg.output_location_mode == "custom");
    {
        let app = app.clone();
        let output_folder = output_folder.clone();
        location.connect_selected_notify(move |c| {
            let mode = if c.selected() == 1 { "custom" } else { "same_as_source" };
            output_folder.set_visible(mode == "custom");
            ConfigManager::save_settings(mode, None);
            if let Ok(a) = app.try_borrow() {
                a.state.borrow_mut().output_location_mode = mode.to_string();
            }
        });
    }
    output.add(&location);
    output.add(&output_folder);

    // Šablon imena: EntryRow + primer ispod
    let pattern_row = adw::EntryRow::builder()
        .title("File Name ({name}, {n})")
        .text(&cfg.output_name_pattern)
        .show_apply_button(true)
        .build();
    let example_row = adw::ActionRow::builder().title("Example").use_markup(false).build();
    example_row.add_css_class("property");
    let reset = Button::builder()
        .icon_name("edit-undo-symbolic")
        .tooltip_text("Reset to Default")
        .valign(Align::Center)
        .css_classes(["flat"])
        .build();
    pattern_row.add_suffix(&reset);

    let update_example = {
        let example_row = example_row.clone();
        let reset = reset.clone();
        move |text: &str| {
            let pattern = settings::sanitize_name_pattern(text);
            let first = crate::processing::render_name(&pattern, "Movie", 1);
            let second = crate::processing::render_name(&pattern, "Movie", 2);
            example_row.set_subtitle(&format!("{}.mkv, then {}.mkv", first, second));
            reset.set_visible(pattern != settings::DEFAULT_OUTPUT_NAME_PATTERN);
        }
    };
    update_example(&cfg.output_name_pattern);
    {
        let update_example = update_example.clone();
        pattern_row.connect_changed(move |r| update_example(&r.text()));
    }
    pattern_row.connect_apply(|r| {
        let pattern = settings::sanitize_name_pattern(&r.text());
        r.set_text(&pattern);
        settings::update(|s| s.output_name_pattern = pattern);
    });
    {
        let pattern_row = pattern_row.clone();
        reset.connect_clicked(move |_| {
            pattern_row.set_text(settings::DEFAULT_OUTPUT_NAME_PATTERN);
            settings::update(|s| s.output_name_pattern = settings::DEFAULT_OUTPUT_NAME_PATTERN.to_string());
        });
    }
    output.add(&pattern_row);
    output.add(&example_row);
    page.add(&output);

    // Tracks
    let tracks = group("Tracks", None);
    tracks.add(&switch_row(
        "Remove Video Track Name",
        "Clear the title of video tracks in the output",
        cfg.clear_video_track_name,
        |v| settings::update(|s| s.clear_video_track_name = v),
    ));
    tracks.add(&switch_row(
        "Default Audio Fallback",
        "Mark the first audio track as default when none is marked",
        cfg.fallback_default_audio,
        |v| settings::update(|s| s.fallback_default_audio = v),
    ));
    page.add(&tracks);
}

// ── Streams ────────────────────────────────────────────────────────────────

fn fill_streams_page(page: &adw::PreferencesPage, dialog: &adw::PreferencesDialog, app: App) {
    let cfg = settings::get();

    // Eksterni titlovi — flagovi za NOVE stream-ove (AppState se ažurira odmah)
    let subs = group("External Subtitles", Some("Flags for newly added subtitle files"));
    {
        let app = app.clone();
        subs.add(&switch_row("Default", "Players show this subtitle automatically", cfg.srt_default, move |v| {
            settings::update(|s| s.srt_default = v);
            if let Ok(a) = app.try_borrow() {
                a.state.borrow_mut().srt_default = v;
            }
        }));
    }
    {
        let app = app.clone();
        subs.add(&switch_row("Forced", "Players show this subtitle even when subtitles are off", cfg.srt_forced, move |v| {
            settings::update(|s| s.srt_forced = v);
            if let Ok(a) = app.try_borrow() {
                a.state.borrow_mut().srt_forced = v;
            }
        }));
    }
    subs.add(&switch_row(
        "Clear Flags on Existing Subtitles",
        "Remove Default and Forced from the file's subtitles when one is added",
        cfg.srt_clear_existing_flags,
        |v| settings::update(|s| s.srt_clear_existing_flags = v),
    ));
    page.add(&subs);

    let audio = group("External Audio", Some("Flags for newly added audio files"));
    {
        let app = app.clone();
        audio.add(&switch_row("Default", "Players play this audio track automatically", cfg.external_audio_default, move |v| {
            settings::update(|s| s.external_audio_default = v);
            if let Ok(a) = app.try_borrow() {
                a.state.borrow_mut().external_audio_default = v;
            }
        }));
    }
    page.add(&audio);

    // Auto-selekcija pri učitavanju fajla
    let auto = group(
        "Automatic Selection",
        Some("Applied when a file is loaded. Video tracks, fonts and chapters are always selected."),
    );
    auto.add(&switch_row(
        "Default Audio Track",
        "Select the audio track marked as default in the file",
        cfg.auto_select_default_audio,
        |v| settings::update(|s| s.auto_select_default_audio = v),
    ));
    auto.add(&switch_row(
        "Skip Commentary",
        "Never select tracks whose title mentions commentary",
        cfg.auto_select_skip_commentary,
        |v| settings::update(|s| s.auto_select_skip_commentary = v),
    ));
    page.add(&auto);

    page.add(&prefs_lists::create_sortable_group(
        dialog,
        CatalogKind::AutoSelectAudio,
        "Audio Languages",
        "Audio tracks in these languages are selected",
    ));
    page.add(&prefs_lists::create_sortable_group(
        dialog,
        CatalogKind::AutoSelectSubtitle,
        "Subtitle Languages",
        "Subtitle tracks in these languages are selected",
    ));
}

// ── Languages ──────────────────────────────────────────────────────────────

/// Jezici + encoding-i: liste sa redosledom (redosled = redosled u padajućem
/// meniju, prvi = podrazumevani). Dodavanje ide preko podstranice sa pretragom.
fn fill_languages_page(page: &adw::PreferencesPage, dialog: &adw::PreferencesDialog) {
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
}

/// Prozor "Keyboard Shortcuts" (Ctrl+?) — AdwShortcutsDialog (libadwaita 1.8)
pub fn show_shortcuts_dialog(app_instance: App) {
    let window = app_instance.borrow().window.clone();
    let dialog = adw::ShortcutsDialog::new();

    let section = |title: &str, items: &[(&str, &str)]| {
        let section = adw::ShortcutsSection::new(Some(title));
        for (name, accel) in items {
            section.add(adw::ShortcutsItem::new(name, accel));
        }
        section
    };

    dialog.add(section("General", &[
        ("Add Video", "<Control>o"),
        ("Add Subtitle", "<Control>t"),
        ("Add Audio Track", "<Control>m"),
        ("Apply to Folder", "<Shift><Control>a"),
        ("Rename Processed Files", "<Shift><Control>r"),
        ("Preferences", "<Control>comma"),
        ("Keyboard Shortcuts", "<Control>question"),
    ]));
    dialog.add(section("Files", &[
        ("Open", "Return"),
        ("Parent Folder", "BackSpace <Alt>Up"),
        ("Clear Selection / Parent Folder", "Escape"),
        ("Select All", "<Control>a"),
        ("Cut", "<Control>x"),
        ("Copy", "<Control>c"),
        ("Paste", "<Control>v"),
        ("Rename", "F2"),
        ("New Folder", "<Shift><Control>n"),
        ("Copy Path", "<Shift><Control>c"),
        ("Move to Trash", "Delete"),
        ("Delete Permanently", "<Shift>Delete"),
        ("Refresh", "F5"),
        ("Context Menu", "Menu <Shift>F10"),
    ]));
    dialog.add(section("Bookmarks", &[
        ("Open", "Return"),
        ("Remove", "Delete"),
        ("Context Menu", "Menu <Shift>F10"),
    ]));
    dialog.add(section("Lists", &[
        ("Previous / Next Stream or Queue Entry", "Up Down"),
    ]));

    dialog.present(Some(&window));
}
