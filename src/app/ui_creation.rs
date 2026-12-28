use gtk4::prelude::*;
use gtk4::{
    Button, Frame, Label, ListBox,
    Orientation, ProgressBar,
    Align, Box as GtkBox, SelectionMode,
    StringList, SignalListItemFactory, ListItem, StringObject,
};
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::ui::catalog_combo::{self, CatalogKind};

pub struct UIComponents {
    pub file_label: Label,
    pub title_row: adw::EntryRow,
    pub title_reset_button: Button,
    pub streams_table: std::rc::Rc<crate::ui::stream_table::StreamTable>,
    pub streams_frame: Frame,
    pub srt_section: GtkBox,
    pub advanced_section: GtkBox,
    pub srt_file_label: Label,
    pub encoding_combo: adw::ComboRow,
    pub language_combo: adw::ComboRow,
    /// Naslov eksternog titla / audija (podrazumevano naziv jezika)
    pub srt_title_row: adw::EntryRow,
    pub srt_title_reset: Button,
    pub external_audio_title_row: adw::EntryRow,
    pub external_audio_title_reset: Button,
    /// Panel izabrane UGRAĐENE trake (jezik, naslov, kodna strana titla)
    pub track_panel: std::rc::Rc<crate::ui::track_panel::TrackPanel>,

    // NOVO: External Audio komponente
    pub external_audio_file_label: Label,
    pub external_audio_language_combo: adw::ComboRow,
    pub external_audio_volume_combo: adw::ComboRow,
    pub external_audio_quality_combo: adw::ComboRow,
    pub external_audio_format_combo: adw::ComboRow,
    pub external_audio_delay_input: adw::SpinRow,

    // NOVO: Extract komponente
    pub extract_button: Button,

    pub progress_bar: ProgressBar,
    pub process_button: Button,
    pub status_label: Label,
    pub clear_button_bottom: Button,
    pub file_section: GtkBox,
    pub srt_recent_button: gtk4::MenuButton,
    pub srt_overlap_label: Label,
}

pub fn create_processing_page() -> (GtkBox, UIComponents) {
    let processing_page = GtkBox::new(Orientation::Vertical, 16);
    processing_page.set_margin_top(16);
    processing_page.set_margin_bottom(16);
    processing_page.set_margin_start(16);
    processing_page.set_margin_end(16);

    // File section
    let file_section = GtkBox::new(Orientation::Horizontal, 12);
    file_section.set_valign(Align::Center);
    file_section.add_css_class("file-drop-area");

    let file_label = Label::new(Some("No file selected"));
    file_label.set_halign(Align::Center);
    file_label.set_valign(Align::Center);
    file_label.set_hexpand(true);
    file_label.set_margin_start(8);
    file_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    file_label.set_has_tooltip(true);

    file_section.append(&file_label);

    // Naslov MKV fajla: AdwEntryRow (izmena važi odmah); ↺ vraća naslov iz
    // imena fajla — vidljivo samo kad je naslov ručno menjan
    let title_row = adw::EntryRow::new();
    title_row.set_title("Title");
    let title_reset_button = Button::from_icon_name("edit-undo-symbolic");
    title_reset_button.add_css_class("flat");
    title_reset_button.set_valign(Align::Center);
    title_reset_button.set_tooltip_text(Some("Reset to title from file name"));
    title_reset_button.set_visible(false);
    title_row.add_suffix(&title_reset_button);

    let title_list = ListBox::new();
    title_list.set_selection_mode(SelectionMode::None);
    title_list.add_css_class("boxed-list");
    // Ista ivica kao GtkFrame oko liste stream-ova (senka je ista, .card)
    title_list.add_css_class("frame");
    title_list.set_margin_start(8);
    title_list.set_margin_end(8);
    title_list.append(&title_row);

    // Streams: zaglavlje (Extract, Recent titlovi, Add ▾) + lista
    let streams_frame = Frame::new(None);
    streams_frame.add_css_class("view");
    streams_frame.add_css_class("card");
    streams_frame.set_margin_start(8);
    streams_frame.set_margin_end(8);
    streams_frame.set_margin_top(4);
    streams_frame.set_margin_bottom(4);
    streams_frame.set_vexpand(true);

    let (streams_header, extract_button, srt_recent_button) = create_streams_header();

    let streams_table = crate::ui::stream_table::StreamTable::new();

    let streams_box = GtkBox::new(Orientation::Vertical, 0);
    streams_box.append(&streams_header);
    streams_box.append(&streams_table.widget);
    streams_frame.set_child(Some(&streams_box));

    // Paneli sa podešavanjima IZABRANOG eksternog stream-a (vidljivi samo kad
    // je titl odnosno audio izabran u listi — vidi update_detail_panels)
    let (srt_section, srt_file_label, encoding_combo, language_combo, srt_overlap_label, (srt_title_row, srt_title_reset)) =
        create_srt_section();
    let (advanced_section, advanced_components) = create_audio_section();
    let track_panel = crate::ui::track_panel::TrackPanel::new();

    // Progress and status
    // Mesto za traku je UVEK rezervisano: skriva se providnošću, ne `visible`,
    // da se lista stream-ova ne skuplja i ne širi kad obrada počne / završi
    let progress_bar = ProgressBar::new();
    progress_bar.set_opacity(0.0);

    let status_label = Label::new(Some("Ready for processing"));
    status_label.add_css_class("dim-label");

    // Bottom buttons
    let bottom_buttons_box = GtkBox::new(Orientation::Horizontal, 16);
    bottom_buttons_box.set_halign(Align::Center);
    bottom_buttons_box.set_margin_top(8);
    bottom_buttons_box.set_homogeneous(true);
    bottom_buttons_box.set_valign(Align::Center);

    let clear_button_bottom = Button::with_label("Remove file");
    clear_button_bottom.add_css_class("destructive-action");
    clear_button_bottom.set_size_request(250, 40);
    clear_button_bottom.set_hexpand(true);
    clear_button_bottom.set_visible(false);

    let process_button = Button::with_label("Process file");
    process_button.set_size_request(250, 40);
    process_button.set_hexpand(true);
    process_button.add_css_class("suggested-action");
    process_button.set_sensitive(false);

    bottom_buttons_box.append(&clear_button_bottom);
    bottom_buttons_box.append(&process_button);

    // Add all to processing page
    processing_page.append(&file_section);
    processing_page.append(&title_list);
    processing_page.append(&streams_frame);
    processing_page.append(&srt_section);
    processing_page.append(&advanced_section);
    processing_page.append(&track_panel.widget);
    processing_page.append(&progress_bar);
    processing_page.append(&status_label);
    processing_page.append(&bottom_buttons_box);

    let ui_components = UIComponents {
        file_label,
        title_row,
        title_reset_button,
        streams_table,
        streams_frame,
        srt_section,
        advanced_section,
        srt_file_label,
        encoding_combo,
        language_combo,
        srt_title_row,
        srt_title_reset,
        external_audio_title_row: advanced_components.title_row,
        external_audio_title_reset: advanced_components.title_reset,
        track_panel,

        // Advanced komponente
        external_audio_file_label: advanced_components.external_audio_file_label,
        external_audio_language_combo: advanced_components.external_audio_language_combo,
        external_audio_volume_combo: advanced_components.external_audio_volume_combo,
        external_audio_quality_combo: advanced_components.external_audio_quality_combo,
        external_audio_format_combo: advanced_components.external_audio_format_combo,
        external_audio_delay_input: advanced_components.external_audio_delay_input,
        extract_button,

        progress_bar,
        process_button,
        status_label,
        clear_button_bottom,
        file_section,
        srt_recent_button,
        srt_overlap_label,
    };

    (processing_page, ui_components)
}

/// Zaglavlje liste: naslov + Extract… + Recent titlovi + Add ▾
fn create_streams_header() -> (GtkBox, Button, gtk4::MenuButton) {
    let header = GtkBox::new(Orientation::Horizontal, 6);
    header.set_margin_top(8);
    header.set_margin_bottom(4);
    header.set_margin_start(12);
    header.set_margin_end(8);

    let title = Label::new(Some("Streams"));
    title.add_css_class("heading");
    title.set_halign(Align::Start);
    title.set_hexpand(true);

    // Extract radi nad čekiranim trakama — zato stoji uz listu
    let extract_button = Button::with_label("Extract…");
    extract_button.add_css_class("flat");
    extract_button.set_tooltip_text(Some("Extract checked streams to separate files"));

    // Isti stil kao "Recent ▾" za video u zaglavlju prozora: ravno dugme sa tekstom
    let srt_recent_button = gtk4::MenuButton::new();
    srt_recent_button.set_label("Recent");
    srt_recent_button.add_css_class("flat");
    srt_recent_button.set_tooltip_text(Some("Recent subtitles"));

    let add_menu = gtk4::gio::Menu::new();
    add_menu.append(Some("Subtitle…"), Some("app.add-subtitle"));
    add_menu.append(Some("Audio Track…"), Some("app.add-audio"));
    let add_button = gtk4::MenuButton::new();
    add_button.set_label("Add");
    add_button.add_css_class("flat");
    add_button.set_menu_model(Some(&add_menu));
    // Prečice (Ctrl+T / Ctrl+M) se prikazuju same — akcije imaju accel u aplikaciji;
    // klasa daje meniju istu širinu/razmak kao glavni (hamburger) meni
    if let Some(popover) = add_button.popover() {
        popover.add_css_class("add-stream-menu");
    }
    add_button.set_tooltip_text(Some("Add subtitle or audio track (or drop files on the list)"));

    // Recent levo — širok popover ostaje u prozoru
    header.append(&title);
    header.append(&srt_recent_button);
    header.append(&extract_button);
    header.append(&add_button);
    (header, extract_button, srt_recent_button)
}

/// Naslov panela: ikonica + ime fajla izabranog stream-a
fn panel_header(icon: &str) -> (GtkBox, Label) {
    let header = GtkBox::new(Orientation::Horizontal, 8);
    header.set_margin_start(12);
    header.set_margin_end(12);
    header.set_margin_bottom(6);
    let image = gtk4::Image::from_icon_name(icon);
    image.add_css_class("accent");
    let label = Label::new(None);
    label.add_css_class("heading");
    label.set_halign(Align::Start);
    label.set_hexpand(true);
    label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    header.append(&image);
    header.append(&label);
    (header, label)
}

fn panel(header: &GtkBox, list: &ListBox) -> GtkBox {
    let section = GtkBox::new(Orientation::Vertical, 0);
    section.set_margin_start(8);
    section.set_margin_end(8);
    section.set_margin_top(4);
    section.append(header);
    section.append(list);
    section.set_visible(false);
    section
}

// Komponente panela za eksterni audio
struct AudioComponents {
    external_audio_file_label: Label,
    external_audio_language_combo: adw::ComboRow,
    external_audio_volume_combo: adw::ComboRow,
    external_audio_quality_combo: adw::ComboRow,
    external_audio_format_combo: adw::ComboRow,
    external_audio_delay_input: adw::SpinRow,
    title_row: adw::EntryRow,
    title_reset: Button,
}

/// Panel izabranog eksternog audija: jezik, delay; konverzija (retko) je sklopljena
fn create_audio_section() -> (GtkBox, AudioComponents) {
    let list = ListBox::new();
    list.set_selection_mode(SelectionMode::None);
    list.add_css_class("boxed-list");
    list.add_css_class("frame");

    let language_combo = adw::ComboRow::new();
    language_combo.set_title("Language");
    catalog_combo::setup(&language_combo, CatalogKind::Language);

    let delay_input = adw::SpinRow::with_range(-60_000.0, 60_000.0, 10.0);
    delay_input.set_title("Delay (ms)");
    delay_input.set_subtitle("Positive = later, negative = earlier");
    delay_input.set_value(0.0);
    delay_input.set_digits(0);
    let delay_row = delay_input.clone();

    let combo = |title: &str, items: &[&str]| {
        let row = adw::ComboRow::new();
        row.set_title(title);
        row.set_model(Some(&StringList::new(items)));
        row.set_selected(0);
        setup_combo_row_factory(&row);
        row
    };
    let volume_combo = combo("Volume", &[
        "No change (100%)", "Quiet (50%)", "Lower (75%)", "Louder (125%)", "Much louder (150%)",
    ]);
    let quality_combo = combo("Quality", &[
        "Copy original (recomm.)", "High quality (320k)", "Good quality (256k)", "Standard quality (192k)",
    ]);
    let format_combo = combo("Format", &[
        "Keep original format", "Convert to AAC", "Convert to AC3", "Convert to MP3",
    ]);

    // Retko korišćeno — sklopljeno; podnaslov kaže da li je nešto promenjeno
    let conversion = adw::ExpanderRow::new();
    conversion.set_title("Conversion");
    conversion.add_row(&volume_combo);
    conversion.add_row(&quality_combo);
    conversion.add_row(&format_combo);
    let update_summary = {
        let conversion = conversion.clone();
        let (v, q, f) = (volume_combo.clone(), quality_combo.clone(), format_combo.clone());
        move || {
            let changed = v.selected() != 0 || q.selected() != 0 || f.selected() != 0;
            conversion.set_subtitle(if changed { "Audio will be re-encoded" } else { "Keep original" });
        }
    };
    update_summary();
    for c in [&volume_combo, &quality_combo, &format_combo] {
        let update_summary = update_summary.clone();
        c.connect_selected_notify(move |_| update_summary());
    }

    let (title_row, title_reset) = crate::ui::track_panel::title_row("Back to the language name");
    list.append(&language_combo);
    list.append(&title_row);
    list.append(&delay_row);
    list.append(&conversion);

    let (header, file_label) = panel_header("audio-x-generic-symbolic");
    let section = panel(&header, &list);

    (section, AudioComponents {
        external_audio_file_label: file_label,
        external_audio_language_combo: language_combo,
        external_audio_volume_combo: volume_combo,
        external_audio_quality_combo: quality_combo,
        external_audio_format_combo: format_combo,
        external_audio_delay_input: delay_input,
        title_row,
        title_reset,
    })
}

/// Panel izabranog eksternog titla: jezik, encoding, provera preklapanja
type TitleRow = (adw::EntryRow, Button);

fn create_srt_section() -> (GtkBox, Label, adw::ComboRow, adw::ComboRow, Label, TitleRow) {
    let list = ListBox::new();
    list.set_selection_mode(SelectionMode::None);
    list.add_css_class("boxed-list");
    list.add_css_class("frame");

    let language_combo = adw::ComboRow::new();
    language_combo.set_title("Language");
    catalog_combo::setup(&language_combo, CatalogKind::Language);

    let encoding_combo = adw::ComboRow::new();
    encoding_combo.set_title("Encoding");
    catalog_combo::setup(&encoding_combo, CatalogKind::SubtitleEncoding);

    let overlap_row = adw::ActionRow::new();
    overlap_row.set_title("Overlaps");
    let overlap_label = Label::new(Some("—"));
    overlap_label.add_css_class("dim-label");
    overlap_row.add_suffix(&overlap_label);

    let (title_row, title_reset) = crate::ui::track_panel::title_row("Back to the language name");
    list.append(&language_combo);
    list.append(&title_row);
    list.append(&encoding_combo);
    list.append(&overlap_row);

    let (header, file_label) = panel_header("media-view-subtitles-symbolic");
    let section = panel(&header, &list);

    (section, file_label, encoding_combo, language_combo, overlap_label, (title_row, title_reset))
}

/// Sets custom factories on a ComboRow so both popup and selected value show full text.
fn setup_combo_row_factory(combo_row: &adw::ComboRow) {
    // Factory for the selected value display (no ellipsis)
    let selected_factory = SignalListItemFactory::new();
    selected_factory.connect_setup(|_, list_item_obj| {
        let list_item = list_item_obj.downcast_ref::<ListItem>().unwrap();
        let label = Label::new(None);
        label.set_ellipsize(gtk4::pango::EllipsizeMode::None);
        list_item.set_child(Some(&label));
    });
    selected_factory.connect_bind(|_, list_item_obj| {
        let list_item = list_item_obj.downcast_ref::<ListItem>().unwrap();
        let item = list_item.item().unwrap().downcast::<StringObject>().unwrap();
        let label = list_item.child().unwrap().downcast::<Label>().unwrap();
        label.set_text(&item.string());
    });
    combo_row.set_factory(Some(&selected_factory));

    // Factory for popup list items (no ellipsis, with padding)
    let list_factory = SignalListItemFactory::new();
    list_factory.connect_setup(|_, list_item_obj| {
        let list_item = list_item_obj.downcast_ref::<ListItem>().unwrap();
        let label = Label::new(None);
        label.set_halign(Align::Start);
        label.set_ellipsize(gtk4::pango::EllipsizeMode::None);
        label.set_margin_start(8);
        label.set_margin_end(8);
        label.set_margin_top(6);
        label.set_margin_bottom(6);
        list_item.set_child(Some(&label));
    });
    list_factory.connect_bind(|_, list_item_obj| {
        let list_item = list_item_obj.downcast_ref::<ListItem>().unwrap();
        let item = list_item.item().unwrap().downcast::<StringObject>().unwrap();
        let label = list_item.child().unwrap().downcast::<Label>().unwrap();
        label.set_text(&item.string());
    });
    combo_row.set_list_factory(Some(&list_factory));
}
