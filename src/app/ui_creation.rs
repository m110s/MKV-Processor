use gtk4::prelude::*;
use gtk4::{
    Button, DropDown, Frame, Label, ListBox, TextView, Entry,
    Orientation, ProgressBar, ToggleButton,
    Align, Box as GtkBox, PolicyType, SelectionMode,
    StringList, Expression, SignalListItemFactory, ListItem, StringObject,
    ScrolledWindow, CheckButton,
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
    pub encoding_combo: DropDown,
    pub language_combo: DropDown,
    pub srt_default_check: CheckButton,
    pub srt_forced_check: CheckButton,
    
    // NOVO: External Audio komponente
    pub external_audio_file_label: Label,
    pub external_audio_file_button: Button,
    pub external_audio_language_combo: DropDown,
    pub external_audio_volume_combo: DropDown,
    pub external_audio_quality_combo: DropDown,
    pub external_audio_format_combo: DropDown,
    pub external_audio_delay_input: Entry,
    pub external_audio_default_check: CheckButton,
    pub external_audio_forced_check: CheckButton,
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
    pub srt_recent_button: gtk4::MenuButton,  // NOVO: SRT Recent dugme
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
    file_label.set_has_tooltip(true);  // DODAJTE OVO
    
    file_section.append(&file_label);

    // Title section
    let title_input_box = GtkBox::new(Orientation::Horizontal, 0);
    title_input_box.add_css_class("title-input-box");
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
    title_textview.set_wrap_mode(gtk4::WrapMode::None);
    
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
    streams_frame.set_margin_start(4);        // NOVO: Suziti za 2px sa leve
    streams_frame.set_margin_end(4);          // NOVO: Suziti za 2px sa desne
    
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
    let (srt_section, srt_file_label, srt_file_button, encoding_combo, language_combo, srt_default_check, srt_forced_check, srt_file_box, srt_recent_button) = create_srt_section();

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
        srt_default_check,
        srt_forced_check,
        
        // Advanced komponente
        external_audio_file_label: advanced_components.external_audio_file_label,
        external_audio_file_button: advanced_components.external_audio_file_button,
        external_audio_language_combo: advanced_components.external_audio_language_combo,
        external_audio_volume_combo: advanced_components.external_audio_volume_combo,
        external_audio_quality_combo: advanced_components.external_audio_quality_combo,
        external_audio_format_combo: advanced_components.external_audio_format_combo,
        external_audio_delay_input: advanced_components.external_audio_delay_input,
        external_audio_default_check: advanced_components.external_audio_default_check,
        external_audio_forced_check: advanced_components.external_audio_forced_check,
        external_audio_file_box: advanced_components.external_audio_file_box,
        extract_button: advanced_components.extract_button,
        
        progress_bar,
        process_button,
        status_label,
        clear_button_bottom,
        srt_file_button,
        file_section,
        srt_file_box,
        srt_recent_button,  // NOVO: Dodano SRT Recent dugme
    };

    (processing_page, ui_components)
}

// Struktura za advanced komponente
struct AdvancedComponents {
    external_audio_file_label: Label,
    external_audio_file_button: Button,
    external_audio_language_combo: DropDown,
    external_audio_volume_combo: DropDown,
    external_audio_quality_combo: DropDown,
    external_audio_format_combo: DropDown,
    external_audio_delay_input: Entry,
    external_audio_default_check: CheckButton,
    external_audio_forced_check: CheckButton,
    external_audio_file_box: GtkBox,
    extract_button: Button,
}

// Advanced sekcija sa kontrolisanim scroll-om
fn create_advanced_section() -> (GtkBox, AdvancedComponents) {
    let advanced_preference_group = adw::PreferencesGroup::new();
    advanced_preference_group.set_margin_start(7);
    advanced_preference_group.set_margin_end(7);
    
    // External Audio header
    let audio_header_box = GtkBox::new(Orientation::Horizontal, 8);
    audio_header_box.set_margin_top(0);
    audio_header_box.set_margin_bottom(8);
    audio_header_box.set_margin_start(12);
    audio_header_box.set_margin_end(12);
    audio_header_box.set_halign(Align::Start);
    
    let audio_title_label = Label::new(Some("🎵 External Audio"));
    audio_title_label.set_halign(Align::Start);
    audio_title_label.add_css_class("heading");
    
    let audio_desc_label = Label::new(Some("Add external audio file"));
    audio_desc_label.set_halign(Align::Start);
    audio_desc_label.add_css_class("dim-label");
    audio_desc_label.set_margin_start(8);
    
    audio_header_box.append(&audio_title_label);
    audio_header_box.append(&audio_desc_label);
    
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
    let language_box = GtkBox::new(Orientation::Horizontal, 8);
    language_box.set_margin_top(8);
    language_box.set_margin_bottom(8);
    language_box.set_margin_start(8);
    language_box.set_margin_end(8);
    
    let language_strings = ConfigManager::load_language_order();
    let language_list = StringList::new(&language_strings.iter().map(|s| s.as_str()).collect::<Vec<&str>>());
    let language_combo = DropDown::new(Some(language_list), None::<&Expression>);
    language_combo.set_selected(0);
    language_combo.set_size_request(200, 35);
    setup_dropdown_factory(&language_combo);
    
    let language_desc_label = Label::new(Some("Choose audio language"));
    language_desc_label.set_halign(Align::Start);
    language_desc_label.set_hexpand(true);
    language_desc_label.add_css_class("dim-label");
    
    language_box.append(&language_combo);
    language_box.append(&language_desc_label);
    
    let language_row = adw::ActionRow::new();
    language_row.set_child(Some(&language_box));

    // Volume selection
    let volume_box = GtkBox::new(Orientation::Horizontal, 8);
    volume_box.set_margin_top(8);
    volume_box.set_margin_bottom(8);
    volume_box.set_margin_start(8);
    volume_box.set_margin_end(8);
    
    let volume_strings = vec![
        "No change (100%)",
        "Quiet (50%)",
        "Lower (75%)",
        "Louder (125%)",
        "Much louder (150%)"
    ];
    let volume_list = StringList::new(&volume_strings);
    let volume_combo = DropDown::new(Some(volume_list), None::<&Expression>);
    volume_combo.set_selected(0);
    volume_combo.set_size_request(200, 35);
    setup_dropdown_factory(&volume_combo);
    
    let volume_desc_label = Label::new(Some("Volume adjustment"));
    volume_desc_label.set_halign(Align::Start);
    volume_desc_label.set_hexpand(true);
    volume_desc_label.add_css_class("dim-label");
    
    volume_box.append(&volume_combo);
    volume_box.append(&volume_desc_label);
    
    let volume_row = adw::ActionRow::new();
    volume_row.set_child(Some(&volume_box));

    // Quality selection
    let quality_box = GtkBox::new(Orientation::Horizontal, 8);
    quality_box.set_margin_top(8);
    quality_box.set_margin_bottom(8);
    quality_box.set_margin_start(8);
    quality_box.set_margin_end(8);
    
    let quality_strings = vec![
        "Copy original (recomm.)",
        "High quality (320k)",
        "Good quality (256k)",
        "Standard quality (192k)"
    ];
    let quality_list = StringList::new(&quality_strings);
    let quality_combo = DropDown::new(Some(quality_list), None::<&Expression>);
    quality_combo.set_selected(0);
    quality_combo.set_size_request(200, 35);
    setup_dropdown_factory(&quality_combo);
    
    let quality_desc_label = Label::new(Some("Audio quality"));
    quality_desc_label.set_halign(Align::Start);
    quality_desc_label.set_hexpand(true);
    quality_desc_label.add_css_class("dim-label");
    
    quality_box.append(&quality_combo);
    quality_box.append(&quality_desc_label);
    
    let quality_row = adw::ActionRow::new();
    quality_row.set_child(Some(&quality_box));

    // Format selection
    let format_box = GtkBox::new(Orientation::Horizontal, 8);
    format_box.set_margin_top(8);
    format_box.set_margin_bottom(8);
    format_box.set_margin_start(8);
    format_box.set_margin_end(8);
    
    let format_strings = vec![
        "Keep original format",
        "Convert to AAC",
        "Convert to AC3",
        "Convert to MP3"
    ];
    let format_list = StringList::new(&format_strings);
    let format_combo = DropDown::new(Some(format_list), None::<&Expression>);
    format_combo.set_selected(0);
    format_combo.set_size_request(200, 35);
    setup_dropdown_factory(&format_combo);
    
    let format_desc_label = Label::new(Some("Audio format"));
    format_desc_label.set_halign(Align::Start);
    format_desc_label.set_hexpand(true);
    format_desc_label.add_css_class("dim-label");
    
    format_box.append(&format_combo);
    format_box.append(&format_desc_label);
    
    let format_row = adw::ActionRow::new();
    format_row.set_child(Some(&format_box));

    // Delay input
    let delay_box = GtkBox::new(Orientation::Horizontal, 8);
    delay_box.set_margin_top(8);
    delay_box.set_margin_bottom(8);
    delay_box.set_margin_start(8);
    delay_box.set_margin_end(8);
    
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
    let disposition_box = GtkBox::new(Orientation::Horizontal, 16);
    disposition_box.set_margin_top(8);
    disposition_box.set_margin_bottom(8);
    disposition_box.set_margin_start(8);
    disposition_box.set_margin_end(8);
    disposition_box.set_halign(Align::Center);
    
    let audio_default_check = CheckButton::with_label("Default audio");
    audio_default_check.set_active(true);
    audio_default_check.set_margin_end(8);
    
    let audio_forced_check = CheckButton::with_label("Forced audio");
    audio_forced_check.set_active(false);
    audio_forced_check.set_margin_start(8);
    
    disposition_box.append(&audio_default_check);
    disposition_box.append(&audio_forced_check);
    
    let disposition_row = adw::ActionRow::new();
    disposition_row.set_child(Some(&disposition_box));
    
    // Add audio rows to group
    advanced_preference_group.add(&audio_file_row);
    advanced_preference_group.add(&language_row);
    advanced_preference_group.add(&volume_row);
    advanced_preference_group.add(&quality_row);
    advanced_preference_group.add(&format_row);
    advanced_preference_group.add(&delay_row);
    advanced_preference_group.add(&disposition_row);

    // Extract section - separate group
    let extract_preference_group = adw::PreferencesGroup::new();
    extract_preference_group.set_margin_start(7);
    extract_preference_group.set_margin_end(7);
    extract_preference_group.set_margin_top(16);
    
    // Extract header and button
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
    
    extract_preference_group.add(&extract_header_row);
    extract_preference_group.add(&extract_content_row);
    
    // Container sa scroll kontrolom
    let preferences_container = GtkBox::new(Orientation::Vertical, 12);
    preferences_container.set_margin_start(6);
    preferences_container.set_margin_end(6);
    preferences_container.set_margin_top(8);
    preferences_container.set_margin_bottom(8);
    preferences_container.append(&advanced_preference_group);
    preferences_container.append(&extract_preference_group);
    
    // ScrolledWindow za Advanced sekciju
    let scroll_window = ScrolledWindow::new();
    scroll_window.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll_window.set_child(Some(&preferences_container));
    scroll_window.set_vexpand(true); // SRT/Advanced sekcije se šire, stream lista ne
    scroll_window.set_min_content_height(200);
    println!("🔧 ADVANCED: Using controlled ScrolledWindow");
    
    let advanced_section = GtkBox::new(Orientation::Vertical, 0);
    advanced_section.append(&scroll_window);
    advanced_section.set_visible(false);

    let advanced_components = AdvancedComponents {
        external_audio_file_label: audio_file_label,
        external_audio_file_button: audio_file_button,
        external_audio_language_combo: language_combo,
        external_audio_volume_combo: volume_combo,
        external_audio_quality_combo: quality_combo,
        external_audio_format_combo: format_combo,
        external_audio_delay_input: delay_input,
        external_audio_default_check: audio_default_check,
        external_audio_forced_check: audio_forced_check,
        external_audio_file_box: audio_file_box,
        extract_button,
    };

    (advanced_section, advanced_components)
}

// SRT sekcija sa kontrolisanim scroll-om
fn create_srt_section() -> (GtkBox, Label, Button, DropDown, DropDown, CheckButton, CheckButton, GtkBox, gtk4::MenuButton) {
    let srt_preference_group = adw::PreferencesGroup::new();
    srt_preference_group.set_margin_start(7);
    srt_preference_group.set_margin_end(7);
    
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
    let encoding_box = GtkBox::new(Orientation::Horizontal, 8);
    encoding_box.set_margin_top(8);
    encoding_box.set_margin_bottom(8);
    encoding_box.set_margin_start(8);
    encoding_box.set_margin_end(8);
    
    let encoding_strings = ConfigManager::load_encoding_order();
    let encoding_list = StringList::new(&encoding_strings.iter().map(|s| s.as_str()).collect::<Vec<&str>>());
    let encoding_combo = DropDown::new(Some(encoding_list), None::<&Expression>);
    encoding_combo.set_selected(0);
    encoding_combo.set_size_request(200, 35);
    
    setup_dropdown_factory(&encoding_combo);
    
    let encoding_desc_label = Label::new(Some("Choose subtitle encoding"));
    encoding_desc_label.set_halign(Align::Start);
    encoding_desc_label.set_hexpand(true);
    encoding_desc_label.add_css_class("dim-label");
    
    encoding_box.append(&encoding_combo);
    encoding_box.append(&encoding_desc_label);
    
    let encoding_row = adw::ActionRow::new();
    encoding_row.set_child(Some(&encoding_box));

    // Language selection
    let language_box = GtkBox::new(Orientation::Horizontal, 8);
    language_box.set_margin_top(8);
    language_box.set_margin_bottom(8);
    language_box.set_margin_start(8);
    language_box.set_margin_end(8);
    
    let language_strings = ConfigManager::load_language_order();
    let language_list = StringList::new(&language_strings.iter().map(|s| s.as_str()).collect::<Vec<&str>>());
    let language_combo = DropDown::new(Some(language_list), None::<&Expression>);
    language_combo.set_selected(0);
    language_combo.set_size_request(200, 35);
    
    setup_dropdown_factory(&language_combo);
    
    let language_desc_label = Label::new(Some("Choose subtitle language"));
    language_desc_label.set_halign(Align::Start);
    language_desc_label.set_hexpand(true);
    language_desc_label.add_css_class("dim-label");
    
    language_box.append(&language_combo);
    language_box.append(&language_desc_label);
    
    let language_row = adw::ActionRow::new();
    language_row.set_child(Some(&language_box));
    
    // Disposition checkboxes
    let disposition_box = GtkBox::new(Orientation::Horizontal, 16);
    disposition_box.set_margin_top(8);
    disposition_box.set_margin_bottom(8);
    disposition_box.set_margin_start(8);
    disposition_box.set_margin_end(8);
    disposition_box.set_halign(Align::Center);
    
    let srt_default_check = CheckButton::with_label("Default subtitle");
    srt_default_check.set_active(true);
    srt_default_check.set_margin_end(8);
    
    let srt_forced_check = CheckButton::with_label("Forced subtitle");
    srt_forced_check.set_active(true);
    srt_forced_check.set_margin_start(8);
    
    disposition_box.append(&srt_default_check);
    disposition_box.append(&srt_forced_check);
    
    let disposition_row = adw::ActionRow::new();
    disposition_row.set_child(Some(&disposition_box));
    
    srt_preference_group.add(&srt_file_row);
    srt_preference_group.add(&encoding_row);
    srt_preference_group.add(&language_row);
    srt_preference_group.add(&disposition_row);
    
    // Container sa scroll kontrolom
    let preferences_container = GtkBox::new(Orientation::Vertical, 12);
    preferences_container.set_margin_start(6);
    preferences_container.set_margin_end(6);
    preferences_container.set_margin_top(8);
    preferences_container.set_margin_bottom(8);
    preferences_container.append(&srt_preference_group);
    
    // ScrolledWindow za SRT sekciju
    let scroll_window = ScrolledWindow::new();
    scroll_window.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll_window.set_child(Some(&preferences_container));
    scroll_window.set_vexpand(true); // SRT/Advanced sekcije se šire, stream lista ne
    scroll_window.set_min_content_height(150);
    println!("🔧 SRT: Using controlled ScrolledWindow");
    
    let srt_section = GtkBox::new(Orientation::Vertical, 0);
    srt_section.append(&scroll_window);
    srt_section.set_visible(false);

    (srt_section, srt_file_label, srt_file_button, encoding_combo, language_combo, srt_default_check, srt_forced_check, srt_file_box, srt_recent_button)
}

fn setup_dropdown_factory(dropdown: &DropDown) {
    let factory = SignalListItemFactory::new();
    factory.connect_setup(move |_, list_item_obj| {
        let list_item = list_item_obj
            .downcast_ref::<ListItem>()
            .expect("Should be ListItem");
        
        let label = Label::new(None);
        label.set_halign(Align::Center);
        label.set_hexpand(true);
        list_item.set_child(Some(&label));
    });
    
    factory.connect_bind(move |_, list_item_obj| {
        let list_item = list_item_obj
            .downcast_ref::<ListItem>()
            .expect("Should be ListItem");
        
        let item = list_item
            .item()
            .expect("Should have item")
            .downcast::<StringObject>()
            .expect("Should be StringObject");
        
        let label = list_item
            .child()
            .expect("Should have child")
            .downcast::<Label>()
            .expect("Should be Label");
        
        label.set_text(&item.string());
    });
    dropdown.set_factory(Some(&factory));
}
