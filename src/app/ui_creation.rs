use gtk4::prelude::*;
use gtk4::{
    Button, Frame, Label, ListBox, TextView, Entry,
    Orientation, ProgressBar, ToggleButton,
    Align, Box as GtkBox, PolicyType, SelectionMode,
    StringList, SignalListItemFactory, ListItem, StringObject,
    ScrolledWindow,
};
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::app::config::ConfigManager;

pub struct UIComponents {
    pub file_label: Label,
    pub title_textview: TextView,
    pub title_edit_button: Button,
    pub streams_listbox: ListBox,
    pub streams_frame: Frame,                   // NOVO: Dodaj streams_frame
    pub remux_radio: ToggleButton,
    pub embed_radio: ToggleButton,
    pub advanced_radio: ToggleButton,
    pub srt_section: GtkBox,
    pub advanced_section: GtkBox,
    pub srt_file_label: Label,
    pub encoding_combo: adw::ComboRow,
    pub language_combo: adw::ComboRow,

    // NOVO: External Audio komponente
    pub external_audio_file_label: Label,
    pub external_audio_file_button: Button,
    pub external_audio_language_combo: adw::ComboRow,
    pub external_audio_volume_combo: adw::ComboRow,
    pub external_audio_quality_combo: adw::ComboRow,
    pub external_audio_format_combo: adw::ComboRow,
    pub external_audio_delay_input: Entry,
    pub external_audio_file_box: GtkBox,
    
    // NOVO: Extract komponente
    pub extract_button: Button,
    
    pub progress_bar: ProgressBar,
    pub process_button: Button,
    pub status_label: Label,
    pub clear_button_bottom: Button,
    pub srt_file_button: Button,
    pub file_section: GtkBox,
    pub srt_file_box: GtkBox,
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

    // Title section
    let title_input_box = GtkBox::new(Orientation::Horizontal, 0);
    title_input_box.add_css_class("title-input-box");
    title_input_box.add_css_class("view");
    title_input_box.add_css_class("card");
    title_input_box.set_margin_start(8);
    title_input_box.set_margin_end(8);
    
    let title_prefix_label = Label::new(Some("Title:"));
    title_prefix_label.add_css_class("title-prefix");
    title_prefix_label.add_css_class("heading");
    title_prefix_label.set_margin_start(12);
    title_prefix_label.set_margin_end(8);
    
    let title_textview = TextView::new();
    let title_buffer = title_textview.buffer();
    title_buffer.set_text("Will be auto-generated from filename");
    
    title_textview.set_hexpand(true);
    title_textview.set_editable(false);
    title_textview.set_cursor_visible(false);
    title_textview.set_wrap_mode(gtk4::WrapMode::None);
    title_textview.set_accepts_tab(false);
    title_textview.set_can_focus(false);
    title_textview.add_css_class("title-textview");
    title_textview.set_valign(Align::Center);
    title_textview.set_justification(gtk4::Justification::Left);
    title_textview.set_left_margin(16);
    title_textview.set_right_margin(8);
    title_textview.set_top_margin(12);
    title_textview.set_bottom_margin(12);
    
    let title_edit_button = Button::new();
    title_edit_button.set_icon_name("edit-symbolic");
    title_edit_button.add_css_class("flat");
    title_edit_button.add_css_class("title-edit-button");
    title_edit_button.set_tooltip_text(Some("Edit title"));
    title_edit_button.set_size_request(40, 40);
    title_edit_button.set_margin_end(4);
    
    title_input_box.append(&title_prefix_label);
    title_input_box.append(&title_textview);
    title_input_box.append(&title_edit_button);

    // Streams section - POČETNO STANJE: vexpand(true) za remux mod
    let streams_frame = Frame::new(None);
    streams_frame.add_css_class("view");
    streams_frame.add_css_class("card");
    streams_frame.set_margin_start(8);
    streams_frame.set_margin_end(8);
    streams_frame.set_margin_top(4);
    streams_frame.set_margin_bottom(4);
    
    let streams_scroll = ScrolledWindow::new();
    streams_scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    streams_scroll.set_min_content_height(200);
    streams_scroll.set_max_content_height(400);
    streams_scroll.set_size_request(-1, 300);
    
    let streams_listbox = ListBox::new();
    streams_listbox.set_selection_mode(SelectionMode::None);
    streams_scroll.set_child(Some(&streams_listbox));
    streams_frame.set_child(Some(&streams_scroll));
    
    // POČETNO STANJE: vexpand(true) jer je remux default
    streams_frame.set_vexpand(true);
    streams_frame.set_size_request(-1, 300);

    // Operations section
    let operations_box = GtkBox::new(Orientation::Horizontal, 8);
    operations_box.set_margin_top(2);
    operations_box.set_margin_bottom(8);
    operations_box.set_halign(Align::Center);
    operations_box.set_homogeneous(true);
    
    let remux_radio = ToggleButton::with_label("Remux selected streams");
    let embed_radio = ToggleButton::with_label("Remux + external SRT");
    let advanced_radio = ToggleButton::with_label("Advanced");
    
    remux_radio.set_active(true);
    remux_radio.set_hexpand(true);
    remux_radio.set_size_request(200, 40);
    embed_radio.set_hexpand(true);
    embed_radio.set_size_request(200, 40);
    advanced_radio.set_hexpand(true);
    advanced_radio.set_size_request(200, 40);
    
    operations_box.append(&remux_radio);
    operations_box.append(&embed_radio);
    operations_box.append(&advanced_radio);

    // SRT section - sa scroll kontrolom
    let (srt_section, srt_file_label, srt_file_button, encoding_combo, language_combo, srt_file_box, srt_recent_button, srt_overlap_label) = create_srt_section();

    // Advanced section - sa scroll kontrolom
    let (advanced_section, advanced_components) = create_advanced_section();

    // Progress and status
    let progress_bar = ProgressBar::new();
    progress_bar.set_visible(false);
    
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
    processing_page.append(&title_input_box);
    processing_page.append(&streams_frame);
    processing_page.append(&operations_box);
    processing_page.append(&srt_section);
    processing_page.append(&advanced_section);
    processing_page.append(&progress_bar);
    processing_page.append(&status_label);
    processing_page.append(&bottom_buttons_box);

    let ui_components = UIComponents {
        file_label,
        title_textview,
        title_edit_button,
        streams_listbox,
        streams_frame,                          // NOVO: Dodaj streams_frame
        remux_radio,
        embed_radio,
        advanced_radio,
        srt_section,
        advanced_section,
        srt_file_label,
        encoding_combo,
        language_combo,

        // Advanced komponente
        external_audio_file_label: advanced_components.external_audio_file_label,
        external_audio_file_button: advanced_components.external_audio_file_button,
        external_audio_language_combo: advanced_components.external_audio_language_combo,
        external_audio_volume_combo: advanced_components.external_audio_volume_combo,
        external_audio_quality_combo: advanced_components.external_audio_quality_combo,
        external_audio_format_combo: advanced_components.external_audio_format_combo,
        external_audio_delay_input: advanced_components.external_audio_delay_input,
        external_audio_file_box: advanced_components.external_audio_file_box,
        extract_button: advanced_components.extract_button,
        
        progress_bar,
        process_button,
        status_label,
        clear_button_bottom,
        srt_file_button,
        file_section,
        srt_file_box,
        srt_recent_button,
        srt_overlap_label,
    };

    (processing_page, ui_components)
}

// Struktura za advanced komponente
struct AdvancedComponents {
    external_audio_file_label: Label,
    external_audio_file_button: Button,
    external_audio_language_combo: adw::ComboRow,
    external_audio_volume_combo: adw::ComboRow,
    external_audio_quality_combo: adw::ComboRow,
    external_audio_format_combo: adw::ComboRow,
    external_audio_delay_input: Entry,
    external_audio_file_box: GtkBox,
    extract_button: Button,
}

// Advanced sekcija sa kontrolisanim scroll-om
fn create_advanced_section() -> (GtkBox, AdvancedComponents) {
    // Flat ListBox — all rows directly inside, no PreferencesGroup nesting
    let advanced_listbox = ListBox::new();
    advanced_listbox.set_selection_mode(SelectionMode::None);
    advanced_listbox.add_css_class("boxed-list");

    // Audio file selection
    let audio_file_box = GtkBox::new(Orientation::Horizontal, 8);
    audio_file_box.set_margin_top(8);
    audio_file_box.set_margin_bottom(8);
    audio_file_box.set_margin_start(8);
    audio_file_box.set_margin_end(8);
    audio_file_box.add_css_class("srt-drop-area");
    
    let audio_file_button = Button::with_label("Choose Audio file");
    audio_file_button.set_size_request(200, 35);
    audio_file_button.add_css_class("suggested-action");
    
    let audio_file_label = Label::new(Some("No audio file selected"));
    audio_file_label.set_halign(Align::Start);
    audio_file_label.set_hexpand(true);
    audio_file_label.add_css_class("dim-label");
    audio_file_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    
    audio_file_box.append(&audio_file_button);
    audio_file_box.append(&audio_file_label);
    
    let audio_file_row = adw::ActionRow::new();
    audio_file_row.set_child(Some(&audio_file_box));

    // Language selection
    let language_strings = ConfigManager::load_language_order();
    let language_list = StringList::new(&language_strings.iter().map(|s| s.as_str()).collect::<Vec<&str>>());
    let language_combo = adw::ComboRow::new();
    language_combo.set_title("Audio language");
    language_combo.set_model(Some(&language_list));
    language_combo.set_selected(0);
    language_combo.add_css_class("combo-row-wide");
    setup_combo_row_factory(&language_combo);

    // Volume selection
    let volume_strings = vec![
        "No change (100%)",
        "Quiet (50%)",
        "Lower (75%)",
        "Louder (125%)",
        "Much louder (150%)"
    ];
    let volume_list = StringList::new(&volume_strings);
    let volume_combo = adw::ComboRow::new();
    volume_combo.set_title("Volume adjustment");
    volume_combo.set_model(Some(&volume_list));
    volume_combo.set_selected(0);
    volume_combo.add_css_class("combo-row-wide");
    setup_combo_row_factory(&volume_combo);

    // Quality selection
    let quality_strings = vec![
        "Copy original (recomm.)",
        "High quality (320k)",
        "Good quality (256k)",
        "Standard quality (192k)"
    ];
    let quality_list = StringList::new(&quality_strings);
    let quality_combo = adw::ComboRow::new();
    quality_combo.set_title("Audio quality");
    quality_combo.set_model(Some(&quality_list));
    quality_combo.set_selected(0);
    quality_combo.add_css_class("combo-row-wide");
    setup_combo_row_factory(&quality_combo);

    // Format selection
    let format_strings = vec![
        "Keep original format",
        "Convert to AAC",
        "Convert to AC3",
        "Convert to MP3"
    ];
    let format_list = StringList::new(&format_strings);
    let format_combo = adw::ComboRow::new();
    format_combo.set_title("Audio format");
    format_combo.set_model(Some(&format_list));
    format_combo.set_selected(0);
    format_combo.add_css_class("combo-row-wide");
    setup_combo_row_factory(&format_combo);

    // Delay input
    let delay_box = GtkBox::new(Orientation::Horizontal, 8);
    delay_box.set_margin_top(8);
    delay_box.set_margin_bottom(8);
    delay_box.set_margin_start(20);
    delay_box.set_margin_end(20);
    
    let delay_input = Entry::new();
    delay_input.set_text("0");
    delay_input.set_size_request(200, 35);
    delay_input.set_input_purpose(gtk4::InputPurpose::Number);
    
    let delay_desc_label = Label::new(Some("Audio delay (ms) - Positive = delay, Negative = advance"));
    delay_desc_label.set_halign(Align::Start);
    delay_desc_label.set_hexpand(true);
    delay_desc_label.add_css_class("dim-label");
    
    delay_box.append(&delay_input);
    delay_box.append(&delay_desc_label);
    
    let delay_row = adw::ActionRow::new();
    delay_row.set_child(Some(&delay_box));

    // Disposition checkboxes
    // Extract header
    let extract_box = GtkBox::new(Orientation::Horizontal, 16);
    extract_box.set_margin_top(8);
    extract_box.set_margin_bottom(8);
    extract_box.set_margin_start(12);
    extract_box.set_margin_end(12);

    let extract_title_label = Label::new(Some("📤 Extract Selected Streams"));
    extract_title_label.set_halign(Align::Start);
    extract_title_label.add_css_class("heading");

    extract_box.append(&extract_title_label);

    let extract_content_box = GtkBox::new(Orientation::Horizontal, 16);
    extract_content_box.set_margin_top(8);
    extract_content_box.set_margin_bottom(8);
    extract_content_box.set_margin_start(12);
    extract_content_box.set_margin_end(12);

    let extract_button = Button::with_label("Extract to separate files");
    extract_button.add_css_class("suggested-action");
    extract_button.set_size_request(200, 35);

    let extract_desc_label = Label::new(Some("Extracts selected streams to individual files with original format"));
    extract_desc_label.set_halign(Align::Start);
    extract_desc_label.set_hexpand(true);
    extract_desc_label.add_css_class("dim-label");
    extract_desc_label.set_wrap(true);
    extract_desc_label.set_wrap_mode(gtk4::pango::WrapMode::Word);

    extract_content_box.append(&extract_button);
    extract_content_box.append(&extract_desc_label);

    let extract_header_row = adw::ActionRow::new();
    extract_header_row.set_child(Some(&extract_box));

    let extract_content_row = adw::ActionRow::new();
    extract_content_row.set_child(Some(&extract_content_box));

    // Audio header - same style as extract header
    let audio_header_box = GtkBox::new(Orientation::Horizontal, 16);
    audio_header_box.set_margin_top(8);
    audio_header_box.set_margin_bottom(8);
    audio_header_box.set_margin_start(12);
    audio_header_box.set_margin_end(12);

    let audio_title_label = Label::new(Some("🎵 External Audio"));
    audio_title_label.set_halign(Align::Start);
    audio_title_label.add_css_class("heading");

    audio_header_box.append(&audio_title_label);

    let audio_header_row = adw::ActionRow::new();
    audio_header_row.set_child(Some(&audio_header_box));

    // Add all rows to flat listbox
    advanced_listbox.append(&extract_header_row);
    advanced_listbox.append(&extract_content_row);
    advanced_listbox.append(&audio_header_row);
    advanced_listbox.append(&audio_file_row);
    advanced_listbox.append(&language_combo);
    advanced_listbox.append(&volume_combo);
    advanced_listbox.append(&quality_combo);
    advanced_listbox.append(&format_combo);
    advanced_listbox.append(&delay_row);

    // ScrolledWindow za Advanced sekciju
    let scroll_window = ScrolledWindow::new();
    scroll_window.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll_window.set_child(Some(&advanced_listbox));
    scroll_window.set_vexpand(true);
    scroll_window.set_min_content_height(200);

    // Frame sa zaobljenim ivicama
    let advanced_frame = Frame::new(None);
    advanced_frame.set_child(Some(&scroll_window));
    advanced_frame.add_css_class("view");
    advanced_frame.add_css_class("card");
    advanced_frame.set_margin_start(8);
    advanced_frame.set_margin_end(8);
    advanced_frame.set_margin_top(4);
    advanced_frame.set_margin_bottom(4);

    let advanced_section = GtkBox::new(Orientation::Vertical, 0);
    advanced_section.append(&advanced_frame);
    advanced_section.set_visible(false);

    let advanced_components = AdvancedComponents {
        external_audio_file_label: audio_file_label,
        external_audio_file_button: audio_file_button,
        external_audio_language_combo: language_combo,
        external_audio_volume_combo: volume_combo,
        external_audio_quality_combo: quality_combo,
        external_audio_format_combo: format_combo,
        external_audio_delay_input: delay_input,
        external_audio_file_box: audio_file_box,
        extract_button,
    };

    (advanced_section, advanced_components)
}

// SRT sekcija sa kontrolisanim scroll-om
fn create_srt_section() -> (GtkBox, Label, Button, adw::ComboRow, adw::ComboRow, GtkBox, gtk4::MenuButton, Label) {
    let srt_listbox = ListBox::new();
    srt_listbox.set_selection_mode(SelectionMode::None);
    srt_listbox.add_css_class("boxed-list");
    
    let srt_header_box = GtkBox::new(Orientation::Horizontal, 8);
    srt_header_box.set_margin_top(0);
    srt_header_box.set_margin_bottom(8);
    srt_header_box.set_margin_start(12);
    srt_header_box.set_margin_end(12);
    srt_header_box.set_halign(Align::Center);
    
    let srt_title_label = Label::new(Some("SRT Subtitles"));
    srt_title_label.set_halign(Align::Center);
    srt_title_label.add_css_class("heading");
    srt_title_label.set_has_tooltip(true);
    
    let srt_desc_label = Label::new(Some("Add SRT file as additional subtitle"));
    srt_desc_label.set_halign(Align::Center);
    srt_desc_label.set_hexpand(true);
    srt_desc_label.add_css_class("dim-label");
    srt_desc_label.set_margin_start(8);
    
    srt_header_box.append(&srt_title_label);
    srt_header_box.append(&srt_desc_label);
    
    // SRT file selection - DODATO RECENT DUGME
    let srt_file_box = GtkBox::new(Orientation::Horizontal, 8);
    srt_file_box.set_margin_top(8);
    srt_file_box.set_margin_bottom(8);
    srt_file_box.set_margin_start(8);
    srt_file_box.set_margin_end(8);
    srt_file_box.add_css_class("srt-drop-area");
    
    let srt_file_button = Button::with_label("Choose SRT file");
    srt_file_button.set_size_request(200, 35);
    srt_file_button.add_css_class("suggested-action");
    
    let srt_file_label = Label::new(Some("No SRT file selected"));
    srt_file_label.set_halign(Align::Start);
    srt_file_label.set_hexpand(true);
    srt_file_label.add_css_class("dim-label");
    srt_file_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    
    // NOVO: SRT Recent Files dugme - MINIMALNO FLAT
    let srt_recent_button = gtk4::MenuButton::new();
    srt_recent_button.set_icon_name("pan-down-symbolic"); // Trougao na dole
    srt_recent_button.add_css_class("flat");
    srt_recent_button.add_css_class("circular");
    srt_recent_button.add_css_class("srt-recent-mini-button");
    srt_recent_button.set_tooltip_text(Some("Recent SRT files"));
    srt_recent_button.set_size_request(18, 18); // SMANJENO sa 24 na 18
    
    srt_file_box.append(&srt_file_button);
    srt_file_box.append(&srt_file_label);
    srt_file_box.append(&srt_recent_button); // NOVO: Dodano na desnu stranu
    
    let srt_file_row = adw::ActionRow::new();
    srt_file_row.set_child(Some(&srt_file_box));

    // Encoding selection
    let encoding_strings = ConfigManager::load_encoding_order();
    let encoding_list = StringList::new(&encoding_strings.iter().map(|s| s.as_str()).collect::<Vec<&str>>());
    let encoding_combo = adw::ComboRow::new();
    encoding_combo.set_title("Subtitle encoding");
    encoding_combo.set_model(Some(&encoding_list));
    encoding_combo.set_selected(0);
    encoding_combo.add_css_class("combo-row-wide");
    setup_combo_row_factory(&encoding_combo);

    // Language selection
    let language_strings = ConfigManager::load_language_order();
    let language_list = StringList::new(&language_strings.iter().map(|s| s.as_str()).collect::<Vec<&str>>());
    let language_combo = adw::ComboRow::new();
    language_combo.set_title("Subtitle language");
    language_combo.set_model(Some(&language_list));
    language_combo.set_selected(0);
    language_combo.add_css_class("combo-row-wide");
    setup_combo_row_factory(&language_combo);
    
    // Overlap detection row — title left, result label right (same layout as ComboRow)
    let overlap_row = adw::ActionRow::new();
    overlap_row.set_title("Subtitle overlaps");
    overlap_row.add_css_class("combo-row-wide");
    let overlap_label = Label::new(Some("Load SRT to check"));
    overlap_label.add_css_class("dim-label");
    overlap_row.add_suffix(&overlap_label);

    srt_listbox.append(&srt_file_row);
    srt_listbox.append(&encoding_combo);
    srt_listbox.append(&language_combo);
    srt_listbox.append(&overlap_row);

    // ScrolledWindow sa fiksnom visinom
    let scroll_window = ScrolledWindow::new();
    scroll_window.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll_window.set_child(Some(&srt_listbox));
    scroll_window.set_size_request(-1, 248);

    // Frame sa .view .card klasama (isto kao Advanced)
    let srt_frame = Frame::new(None);
    srt_frame.set_child(Some(&scroll_window));
    srt_frame.add_css_class("view");
    srt_frame.add_css_class("card");
    srt_frame.set_margin_start(8);
    srt_frame.set_margin_end(8);
    srt_frame.set_margin_top(4);
    srt_frame.set_margin_bottom(4);

    let srt_section = GtkBox::new(Orientation::Vertical, 0);
    srt_section.set_vexpand(true);
    srt_section.append(&srt_frame);
    srt_section.set_visible(false);

    (srt_section, srt_file_label, srt_file_button, encoding_combo, language_combo, srt_file_box, srt_recent_button, overlap_label)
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

