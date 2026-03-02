use gtk4::prelude::*;
use gtk4::{
    Box as GtkBox, Orientation, Label, ScrolledWindow, PolicyType,
    Separator, Image
};
use std::cell::RefCell;
use std::rc::Rc;

use crate::app::MkvProcessorApp;
use crate::models::stream::{Stream, format_stream_type, format_language};

    // Global reference to the info tab container
    thread_local! {
        static INFO_TAB_CONTAINER: RefCell<Option<gtk4::Box>> = RefCell::new(None);
    }

pub fn create_info_tab(app_instance: Rc<RefCell<MkvProcessorApp>>) -> GtkBox {
    println!("🔍 INFO_TAB CREATE: app_instance address = {:p}", app_instance.as_ptr());

    let main_container = GtkBox::new(Orientation::Vertical, 0);

    // Store reference to container for later refresh
    INFO_TAB_CONTAINER.with(|container| {
        *container.borrow_mut() = Some(main_container.clone());
    });

    // Create initial content
    populate_info_tab_content(&main_container, app_instance.clone());

    // 🎯 SETUP refresh callback - store it in app_instance for later use
    // This will be called from file_operations.rs

    main_container
}

// Separate function to populate content (can be called multiple times)
fn populate_info_tab_content(main_container: &GtkBox, app_instance: Rc<RefCell<MkvProcessorApp>>) {
    // Clear existing content
    while let Some(child) = main_container.first_child() {
        main_container.remove(&child);
    }

    // Check if we have loaded file
    let mut has_file = false;
    if let Ok(app_ref) = app_instance.try_borrow() {
        if let Ok(state) = app_ref.state.try_borrow() {
            has_file = state.input_file.is_some() && !state.streams.is_empty();
        }
    }

    if has_file {
        // File is loaded - show full content
        let current_section = create_current_file_section(app_instance.clone());
        current_section.set_vexpand(true);
        main_container.append(&current_section);
    } else {
        // No file loaded - show placeholder
        let placeholder = create_initial_placeholder();
        main_container.append(&placeholder);
    }
}


// ========== CURRENT FILE SECTION ==========

fn create_current_file_section(app_instance: Rc<RefCell<MkvProcessorApp>>) -> GtkBox {
    let section_box = GtkBox::new(Orientation::Vertical, 0);
    // Header (transparent background)
    let header = create_section_header("Current File", &get_current_filename(&app_instance));
    section_box.append(&header);
    // Content card
    let content_card = GtkBox::new(Orientation::Vertical, 0);
    content_card.add_css_class("card");
    content_card.add_css_class("view");
    content_card.set_margin_start(17);
    content_card.set_margin_end(17);
    content_card.set_margin_bottom(17);
    // Scrollable content
    let scroll = ScrolledWindow::new();
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_vexpand(true);
    let content = create_current_file_content(app_instance);
    scroll.set_child(Some(&content));
    content_card.append(&scroll);
    section_box.append(&content_card);
    section_box
}

fn create_current_file_content(app_instance: Rc<RefCell<MkvProcessorApp>>) -> GtkBox {
    let content_box = GtkBox::new(Orientation::Vertical, 0);

    let app_ref = app_instance.borrow();
    if let Ok(mut state) = app_ref.state.try_borrow_mut() {
        // Check if refresh is needed
        if state.info_tab_needs_refresh {
            println!("🔄 INFO_TAB: Refresh flag is TRUE - should show updated data");
            state.info_tab_needs_refresh = false; // Reset flag
        }
    println!("🔍 DEBUG: input_file = {:?}", state.input_file);
    println!("🔍 DEBUG: streams.len() = {}", state.streams.len());
    println!("🔍 INFO_TAB: app_instance address = {:p}", app_instance.as_ptr());
    println!("🔍 DEBUG: streams = {:?}", state.streams);
    println!("🔍 DEBUG: Checking condition: input_file.is_some() = {}, streams not empty = {}",
         state.input_file.is_some(), !state.streams.is_empty());

        if state.input_file.is_some() && !state.streams.is_empty() {
            // 1. Stream Summary Badges
            let summary_section = create_stream_summary_section(&state.streams);
            content_box.append(&summary_section);

            // 2. File Properties
            let properties_section = create_file_properties_section(&*state);
            content_box.append(&properties_section);

            // 3. Detailed Streams
            let streams_section = create_detailed_streams_section(&state.streams);
            content_box.append(&streams_section);

        } else {
            // No file loaded state
            let no_file_state = create_no_file_state();
            content_box.append(&no_file_state);
        }
    }

    content_box
}

// ========== HELPER FUNCTIONS ==========

fn create_section_header(title: &str, filename: &str) -> GtkBox {
    let header_box = GtkBox::new(Orientation::Vertical, 4);
    header_box.set_margin_start(12);
    header_box.set_margin_end(12);
    header_box.set_margin_top(12);
    header_box.set_margin_bottom(8);

    let title_label = Label::new(Some(title));
    title_label.set_halign(gtk4::Align::Start);
    title_label.add_css_class("heading");

    let filename_label = Label::new(Some(filename));
    filename_label.set_halign(gtk4::Align::Start);
    filename_label.add_css_class("caption");
    filename_label.add_css_class("dim-label");
    filename_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);

    header_box.append(&title_label);
    header_box.append(&filename_label);

    header_box
}

// ========== STREAM SUMMARY SECTION ==========

fn create_stream_summary_section(streams: &[Stream]) -> GtkBox {
    let section_box = GtkBox::new(Orientation::Vertical, 0);

    // Section title
    let title_label = Label::new(Some("📊 Stream Summary"));
    title_label.set_halign(gtk4::Align::Start);
    //title_label.add_css_class("info-header");
    title_label.add_css_class("heading");
    title_label.set_margin_start(12);
    title_label.set_margin_end(12);
    title_label.set_margin_top(12);
    title_label.set_margin_bottom(8);
    section_box.append(&title_label);

    // Badges container
    let badges_box = GtkBox::new(Orientation::Horizontal, 12);
    badges_box.set_margin_start(12);
    badges_box.set_margin_end(12);
    badges_box.set_margin_bottom(16);
    badges_box.set_homogeneous(true);

    let counts = count_streams_by_type(streams);

    // Video badge
    let video_badge = create_count_badge("🎥 Video", &counts.video.to_string(), "accent");
    badges_box.append(&video_badge);

    // Audio badge
    let audio_badge = create_count_badge("🎵 Audio", &counts.audio.to_string(), "success");
    badges_box.append(&audio_badge);

    // Subtitle badge
    let subtitle_badge = create_count_badge("📺 Subs ", &counts.subtitle.to_string(), "warning");
    badges_box.append(&subtitle_badge);

    // Other badge (chapters, attachments)
    let other_badge = create_count_badge("📖 Other", &counts.other.to_string(), "error");
    badges_box.append(&other_badge);

    section_box.append(&badges_box);

    // Add separator
    let separator = Separator::new(Orientation::Horizontal);
    separator.set_margin_start(12);
    separator.set_margin_end(12);
    separator.set_margin_bottom(8);
    section_box.append(&separator);

    section_box
}

fn create_count_badge(label: &str, count: &str, style_class: &str) -> GtkBox {
    let badge_box = GtkBox::new(Orientation::Vertical, 4);
    badge_box.set_halign(gtk4::Align::Center);
    badge_box.add_css_class("card");
    badge_box.set_margin_top(6);
    badge_box.set_margin_bottom(4);
    //badge_box.set_margin_start(4);
    //badge_box.set_margin_end(4);

    // Count number (large)
    let count_label = Label::new(Some(count));
    count_label.add_css_class("title-1");
    count_label.add_css_class(style_class);
    count_label.set_halign(gtk4::Align::Center);
    count_label.set_margin_top(2);
    //count_label.set_margin_start(4);       //ovo je za brojeve
    //count_label.set_margin_end(4);         //ovo je za brojeve

    // Type label (small)
    let type_label = Label::new(Some(label));
    type_label.add_css_class("caption");
    type_label.add_css_class("dim-label");
    type_label.set_halign(gtk4::Align::Center);
    type_label.set_margin_bottom(6);   // Donji padding za labele
    type_label.set_margin_start(6);   // pocetni padding za labele
    type_label.set_margin_end(6);   // krajnji padding za labele

    badge_box.append(&count_label);
    badge_box.append(&type_label);

    badge_box
}

// ========== FILE PROPERTIES SECTION ==========

fn create_file_properties_section(state: &crate::models::app_state::AppState) -> GtkBox {
    let section_box = GtkBox::new(Orientation::Vertical, 0);

    // Section title
    let title_label = Label::new(Some("📝 File Properties"));
    title_label.set_halign(gtk4::Align::Start);
    //title_label.add_css_class("info-header");
    title_label.add_css_class("heading");
    title_label.set_margin_start(12);
    title_label.set_margin_end(12);
    title_label.set_margin_top(8);
    title_label.set_margin_bottom(8);
    section_box.append(&title_label);

    // Properties container
    let props_box = GtkBox::new(Orientation::Vertical, 0);
    props_box.set_margin_start(12);
    props_box.set_margin_end(12);
    props_box.set_margin_bottom(16);

    // File size row
    if let Some(ref input_file) = state.input_file {
        let size = get_file_size(input_file);
        let size_row = create_property_row("Size", &format_file_size(size));
        props_box.append(&size_row);
    }

    // Duration row
    let duration_row = create_property_row("Duration", &format_duration(state.video_duration));
    props_box.append(&duration_row);

    // Container row
    let container_row = create_property_row("Container", &format!("Matroska ({})", state.input_format.to_uppercase()));
    props_box.append(&container_row);

    // Bitrate row (estimated)
    if let Some(duration) = state.video_duration {
        if let Some(ref input_file) = state.input_file {
            let size = get_file_size(input_file);
            let bitrate = calculate_bitrate(size, duration);
            let bitrate_row = create_property_row("Bitrate", &format!("{:.1} Mbps (estimated)", bitrate));
            props_box.append(&bitrate_row);
        }
    }

    section_box.append(&props_box);

    // Add separator
    let separator = Separator::new(Orientation::Horizontal);
    separator.set_margin_start(12);
    separator.set_margin_end(12);
    separator.set_margin_bottom(8);
    section_box.append(&separator);

    section_box
}

fn create_property_row(label: &str, value: &str) -> GtkBox {
    let row_box = GtkBox::new(Orientation::Horizontal, 8);
    row_box.set_margin_start(12);
    row_box.set_margin_end(12);
    row_box.set_margin_top(4);
    row_box.set_margin_bottom(4);

    let label_widget = Label::new(Some(label));
    label_widget.add_css_class("dim-label");
    label_widget.set_halign(gtk4::Align::Start);
    label_widget.set_width_chars(10);

    let value_widget = Label::new(Some(value));
    value_widget.set_halign(gtk4::Align::Start);
    value_widget.set_hexpand(true);
    value_widget.set_ellipsize(gtk4::pango::EllipsizeMode::End);

    row_box.append(&label_widget);
    row_box.append(&value_widget);
    row_box
}

// ========== DETAILED STREAMS SECTION ==========

fn create_detailed_streams_section(streams: &[Stream]) -> GtkBox {
    let section_box = GtkBox::new(Orientation::Vertical, 0);

    let grouped_streams = group_streams_by_type(streams);

    // Video streams
    if !grouped_streams.video.is_empty() {
        let video_section = create_stream_type_section("🎥 Video Streams", &grouped_streams.video, "accent");
        section_box.append(&video_section);
    }

    // Audio streams
    if !grouped_streams.audio.is_empty() {
        let audio_section = create_stream_type_section("🎵 Audio Streams", &grouped_streams.audio, "success");
        section_box.append(&audio_section);
    }

    // Subtitle streams
    if !grouped_streams.subtitle.is_empty() {
        let subtitle_section = create_stream_type_section("📺 Subtitle Streams", &grouped_streams.subtitle, "warning");
        section_box.append(&subtitle_section);
    }

    // Other streams
    if !grouped_streams.other.is_empty() {
        let other_section = create_stream_type_section("📖 Other Streams", &grouped_streams.other, "error");
        section_box.append(&other_section);
    }

    section_box
}

fn create_stream_type_section(title: &str, streams: &[&Stream], accent_class: &str) -> GtkBox {
    let section_box = GtkBox::new(Orientation::Vertical, 0);

    // Section title
    let title_label = Label::new(Some(title));
    title_label.set_halign(gtk4::Align::Start);
    //title_label.add_css_class("info-header");
    title_label.add_css_class("heading");
    title_label.set_margin_start(12);
    title_label.set_margin_end(12);
    title_label.set_margin_top(8);
    title_label.set_margin_bottom(8);
    section_box.append(&title_label);

    // Streams container
    let streams_box = GtkBox::new(Orientation::Vertical, 0);
    streams_box.set_margin_start(12);
    streams_box.set_margin_end(12);
    streams_box.set_margin_bottom(16);

    for stream in streams {
        let row = create_stream_row(stream);
        if stream.selected {
            row.add_css_class(accent_class); // Highlight selected streams
        }
        streams_box.append(&row);
    }

    section_box.append(&streams_box);

    // Add separator after section
    let separator = Separator::new(Orientation::Horizontal);
    separator.set_margin_start(12);
    separator.set_margin_end(12);
    separator.set_margin_bottom(8);
    section_box.append(&separator);

    section_box
}

fn create_stream_row(stream: &Stream) -> GtkBox {
    let row_box = GtkBox::new(Orientation::Vertical, 2);
    row_box.set_margin_start(12);
    row_box.set_margin_end(12);
    row_box.set_margin_top(6);
    row_box.set_margin_bottom(6);

    // Title row with optional checkmark
    let title_row = GtkBox::new(Orientation::Horizontal, 8);
    let title = format!("Stream {} ({})", stream.index, format_stream_type(&stream.stream_type));
    let title_label = Label::new(Some(&title));
    title_label.set_halign(gtk4::Align::Start);
    title_label.set_hexpand(true);
    title_label.add_css_class("heading");
    title_label.add_css_class("caption");
    title_row.append(&title_label);

    if stream.selected {
        let checkmark = Image::from_icon_name("object-select-symbolic");
        checkmark.add_css_class("accent");
        title_row.append(&checkmark);
    }
    row_box.append(&title_row);

    // Subtitle: codec, language, title, flags
    let mut subtitle_parts = Vec::new();

    if stream.stream_type == "video" {
        let mut video_lines = Vec::new();
        video_lines.push(format!("Codec: {}", stream.codec));
        if let (Some(width), Some(height)) = (stream.width, stream.height) {
            video_lines.push(format!("Resolution: {}x{}", width, height));
        }
        if let Some(ref fps) = stream.frame_rate {
            video_lines.push(format!("Frames: {}", fps));
        }
        if let Some(ref bitrate) = stream.bitrate {
            video_lines.push(format!("Bitrate: {}", bitrate));
        }
        if let Some(duration) = stream.duration {
            let hours = (duration / 3600.0) as u32;
            let minutes = ((duration % 3600.0) / 60.0) as u32;
            let secs = (duration % 60.0) as u32;
            if hours > 0 {
                video_lines.push(format!("Duration: {:02}:{:02}:{:02}", hours, minutes, secs));
            } else {
                video_lines.push(format!("Duration: {:02}:{:02}", minutes, secs));
            }
        }
        subtitle_parts.push(video_lines.join("\n"));
    } else if stream.stream_type == "audio" {
        let mut audio_lines = Vec::new();
        audio_lines.push(format!("Codec: {}", stream.codec));
        if let Some(ref channels) = stream.channels {
            audio_lines.push(format!("Channels: {} ch", channels));
        }
        if let Some(ref sample_rate) = stream.sample_rate {
            audio_lines.push(format!("Sample rate: {}", sample_rate));
        }
        if let Some(ref bitrate) = stream.bitrate {
            audio_lines.push(format!("Bitrate: {}", bitrate));
        }
        subtitle_parts.push(audio_lines.join("\n"));
    } else {
        subtitle_parts.push(format!("Codec: {}", stream.codec));
    }

    let mut additional_info = Vec::new();
    if let Some(ref lang) = stream.language {
        additional_info.push(format_language(lang));
    }
    if let Some(ref title) = stream.title {
        if !title.is_empty() && title != "Untitled" {
            additional_info.push(format!("\"{}\"", title));
        }
    }
    let mut flags = Vec::new();
    if stream.is_default { flags.push("default"); }
    if stream.is_forced { flags.push("forced"); }
    if !flags.is_empty() {
        additional_info.push(format!("({})", flags.join(", ")));
    }
    if !additional_info.is_empty() {
        subtitle_parts.push(additional_info.join(", "));
    }

    let subtitle = subtitle_parts.join("\n");
    let subtitle_label = Label::new(Some(&subtitle));
    subtitle_label.set_halign(gtk4::Align::Start);
    subtitle_label.add_css_class("dim-label");
    subtitle_label.add_css_class("caption");
    row_box.append(&subtitle_label);

    row_box
}

// ========== PLACEHOLDER STATES ==========

fn create_no_file_state() -> GtkBox {
    let placeholder_box = GtkBox::new(Orientation::Vertical, 12);
    placeholder_box.set_margin_start(12);
    placeholder_box.set_margin_end(12);
    placeholder_box.set_margin_top(24);
    placeholder_box.set_margin_bottom(24);
    placeholder_box.set_vexpand(true);
    placeholder_box.set_valign(gtk4::Align::Center);

    let icon = Label::new(Some("📄"));
    icon.add_css_class("title-1");
    icon.set_halign(gtk4::Align::Center);

    let message = Label::new(Some("No file loaded\n\nDrop a video file to analyze"));
    message.add_css_class("dim-label");
    message.set_halign(gtk4::Align::Center);
    message.set_justify(gtk4::Justification::Center);

    placeholder_box.append(&icon);
    placeholder_box.append(&message);

    placeholder_box
}

#[allow(dead_code)]
fn create_output_placeholder() -> GtkBox {
    let placeholder_box = GtkBox::new(Orientation::Vertical, 12);
    placeholder_box.set_vexpand(true);
    placeholder_box.set_valign(gtk4::Align::Center);

    let icon = Label::new(Some("⏳"));
    icon.add_css_class("title-1");
    icon.set_halign(gtk4::Align::Center);

    let message = Label::new(Some("No output file yet\n\nProcess a file to see output information"));
    message.add_css_class("dim-label");
    message.set_halign(gtk4::Align::Center);
    message.set_justify(gtk4::Justification::Center);

    placeholder_box.append(&icon);
    placeholder_box.append(&message);

    placeholder_box
}

// ========== UTILITY FUNCTIONS ==========

#[derive(Default)]
struct StreamCounts {
    video: usize,
    audio: usize,
    subtitle: usize,
    other: usize,
}

fn count_streams_by_type(streams: &[Stream]) -> StreamCounts {
    let mut counts = StreamCounts::default();

    for stream in streams {
        match stream.stream_type.as_str() {
            "video" => counts.video += 1,
            "audio" => counts.audio += 1,
            "subtitle" => counts.subtitle += 1,
            _ => counts.other += 1,
        }
    }

    counts
}

struct GroupedStreams<'a> {
    video: Vec<&'a Stream>,
    audio: Vec<&'a Stream>,
    subtitle: Vec<&'a Stream>,
    other: Vec<&'a Stream>,
}

fn group_streams_by_type(streams: &[Stream]) -> GroupedStreams<'_> {
    let mut grouped = GroupedStreams {
        video: Vec::new(),
        audio: Vec::new(),
        subtitle: Vec::new(),
        other: Vec::new(),
    };

    for stream in streams {
        match stream.stream_type.as_str() {
            "video" => grouped.video.push(stream),
            "audio" => grouped.audio.push(stream),
            "subtitle" => grouped.subtitle.push(stream),
            _ => grouped.other.push(stream),
        }
    }

    grouped
}

fn get_current_filename(app_instance: &Rc<RefCell<MkvProcessorApp>>) -> String {
    let app_ref = app_instance.borrow();
    if let Ok(state) = app_ref.state.try_borrow() {
        if let Some(ref input_file) = state.input_file {
            // Extract filename from path
            if let Some(filename) = std::path::Path::new(input_file).file_name() {
                return filename.to_string_lossy().to_string();
            }
        }
    }
    "No file loaded".to_string()
}

#[allow(dead_code)]
fn get_output_filename(_app_instance: &Rc<RefCell<MkvProcessorApp>>) -> String {
    // TODO: Implement based on output file path when available
    "Output file will appear here".to_string()
}

fn get_file_size(file_path: &str) -> u64 {
    std::fs::metadata(file_path)
        .map(|metadata| metadata.len())
        .unwrap_or(0)
}

fn format_file_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit_index = 0;

    while size >= 1024.0 && unit_index < UNITS.len() - 1 {
        size /= 1024.0;
        unit_index += 1;
    }

    if unit_index == 0 {
        format!("{} {}", bytes, UNITS[unit_index])
    } else {
        format!("{:.1} {}", size, UNITS[unit_index])
    }
}

fn format_duration(seconds: Option<f64>) -> String {
    match seconds {
        Some(s) => {
            let hours = (s / 3600.0) as u32;
            let minutes = ((s % 3600.0) / 60.0) as u32;
            let secs = (s % 60.0) as u32;

            if hours > 0 {
                format!("{:02}:{:02}:{:02}", hours, minutes, secs)
            } else {
                format!("{:02}:{:02}", minutes, secs)
            }
        }
        None => "Unknown".to_string(),
    }
}

fn calculate_bitrate(file_size: u64, duration_seconds: f64) -> f64 {
    // Bitrate in Mbps
    (file_size as f64 * 8.0) / (duration_seconds * 1_000_000.0)
}
// Global refresh function that can be called when state changes
#[allow(dead_code)]
pub fn refresh_info_tab_content(
    main_container: &GtkBox,
    app_instance: Rc<RefCell<MkvProcessorApp>>
) {
    println!("🔄 REFRESHING Info tab content");

    // Clear existing content
    while let Some(child) = main_container.first_child() {
        main_container.remove(&child);
    }

    // Recreate content
    let current_section = create_current_file_section(app_instance.clone());
    current_section.set_vexpand(true);
    main_container.append(&current_section);

}
// Global refresh function that can be called from other modules
#[allow(dead_code)]
pub fn refresh_info_tab_if_needed() {
    println!("🔄 REFRESH: Attempting to refresh info tab");
    println!("🔄 REFRESH: This function is being called successfully!");

    // Next step: We need access to the ViewStack to refresh the Info tab
}
// Function that can refresh info tab with current data
pub fn refresh_info_tab_with_data(state: Rc<RefCell<crate::models::AppState>>) {
    println!("🔄 REFRESH WITH DATA: Starting refresh");

    if let Ok(state_ref) = state.try_borrow() {
        println!("🔄 REFRESH: input_file = {:?}", state_ref.input_file);
        println!("🔄 REFRESH: streams.len() = {}", state_ref.streams.len());

        // Set refresh flag using timeout
        let state_for_timeout = state.clone();
        gtk4::glib::timeout_add_local(std::time::Duration::from_millis(10), move || {
            INFO_TAB_CONTAINER.with(|container_ref| {
                if let Some(container) = container_ref.borrow().as_ref() {
                    // Clear existing content safely
                    let mut children_to_remove = Vec::new();
                    let mut current_child = container.first_child();
                    while let Some(child) = current_child {
                        children_to_remove.push(child.clone());
                        current_child = child.next_sibling();
                    }

                    for child in children_to_remove {
                        container.remove(&child);
                    }

                    // Call existing populate function - we need to create a mock app_instance
                    // Since we have state, create minimal app wrapper
                    println!("🔄 TIMEOUT: Recreating content with existing functions");

                    // Create Current File section
                    let current_section = create_current_file_section_from_state(&state_for_timeout);
                    current_section.set_vexpand(true);
                    container.append(&current_section);

                }
            });
            gtk4::glib::ControlFlow::Break
        });
    }
}
// Simplified versions that work with just state
fn create_current_file_section_from_state(state: &Rc<RefCell<crate::models::AppState>>) -> gtk4::Box {
    let section_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);

    if let Ok(state_ref) = state.try_borrow() {
        if state_ref.input_file.is_some() && !state_ref.streams.is_empty() {
            // Header
            let header = create_file_header_with_ellipsize(&get_filename_from_state(&state_ref));
            section_box.append(&header);


            // Content card sa ScrolledWindow
            let content_card = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            content_card.add_css_class("card");
            content_card.add_css_class("box-radius");
            content_card.set_margin_start(17);
            content_card.set_margin_end(17);
            content_card.set_margin_top(0);
            content_card.set_margin_bottom(17);

            // >>>>>>> DODAJ SCROLLED WINDOW OVDE <<<<<
            let scroll = gtk4::ScrolledWindow::new();
            scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
            scroll.set_vexpand(true);
            scroll.set_max_content_height(400); // Ograniči visinu

            // Container za scroll sadržaj
            let scroll_content = gtk4::Box::new(gtk4::Orientation::Vertical, 0);

            // Use existing functions with state data
            let summary_section = create_stream_summary_section(&state_ref.streams);
            scroll_content.append(&summary_section);

            let properties_section = create_file_properties_section_from_state(&state_ref);
            scroll_content.append(&properties_section);

            let streams_section = create_detailed_streams_section(&state_ref.streams);
            scroll_content.append(&streams_section);

            // Stavi sadržaj u scroll
            scroll.set_child(Some(&scroll_content));

            // Stavi scroll u content_card
            content_card.append(&scroll);
            section_box.append(&content_card);

        } else {
            let no_file_state = create_no_file_state();
            section_box.append(&no_file_state);
        }
    }

    section_box
}

fn get_filename_from_state(state_ref: &crate::models::AppState) -> String {
    if let Some(ref input_file) = state_ref.input_file {
        std::path::Path::new(input_file).file_name()
            .and_then(|f| f.to_str())
            .unwrap_or("Unknown file")
            .to_string()
    } else {
        "No file loaded".to_string()
    }
}

fn create_file_properties_section_from_state(_state: &crate::models::AppState) -> gtk4::Box {
    // Copy logic from existing create_file_properties_section but use state directly
    let section_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    // Add duration, container info etc.
    section_box
}
// Create placeholder for when no file is loaded
fn create_initial_placeholder() -> GtkBox {
    let placeholder_box = GtkBox::new(Orientation::Vertical, 12);
    placeholder_box.set_margin_start(12);
    placeholder_box.set_margin_end(12);
    placeholder_box.set_margin_top(12);
    placeholder_box.set_margin_bottom(12);
    placeholder_box.set_vexpand(true);
    placeholder_box.set_valign(gtk4::Align::Start);

    let label = Label::new(Some("📊 File Information"));
    label.add_css_class("title-2");
    placeholder_box.append(&label);

    let description = Label::new(Some("Details about the loaded file"));
    description.add_css_class("dim-label");
    placeholder_box.append(&description);

    let separator = gtk4::Separator::new(gtk4::Orientation::Horizontal);
    separator.set_margin_top(12);
    separator.set_margin_bottom(12);
    placeholder_box.append(&separator);

    let no_file_label = Label::new(Some("No file loaded"));
    no_file_label.add_css_class("dim-label");
    no_file_label.set_vexpand(true);
    placeholder_box.append(&no_file_label);

    placeholder_box
}
// Function to refresh info tab to placeholder state
pub fn refresh_info_tab_placeholder() {
    println!("🔄 PLACEHOLDER REFRESH: Resetting Info tab to placeholder");

    gtk4::glib::timeout_add_local(std::time::Duration::from_millis(10), move || {
        INFO_TAB_CONTAINER.with(|container_ref| {
            if let Some(container) = container_ref.borrow().as_ref() {
                println!("🔄 PLACEHOLDER: Found container reference, showing placeholder");

                // Clear existing content
                while let Some(child) = container.first_child() {
                    container.remove(&child);
                }

                // Add placeholder
                let placeholder = create_initial_placeholder();
                container.append(&placeholder);
            }
        });
        gtk4::glib::ControlFlow::Break
    });
}
// Funkcija za header (ime filea kada se ucita)
fn create_file_header_with_ellipsize(filename: &str) -> gtk4::Box {
    let header_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    header_box.add_css_class("card");
    header_box.add_css_class("box-radius");
    header_box.set_margin_start(16);
    header_box.set_margin_end(16);
    header_box.set_margin_top(12);
    header_box.set_margin_bottom(16);
    // Standardni padding za jedan red
    header_box.set_size_request(-1, 48); // Standardna visina GTK reda 48

    // Bold filename sa ellipsize
    let title_label = gtk4::Label::new(Some(filename));
    title_label.set_markup(&format!("<b>{}</b>", filename));
    title_label.set_halign(gtk4::Align::Center);
    title_label.set_valign(gtk4::Align::Center);
    title_label.set_ellipsize(gtk4::pango::EllipsizeMode::End); // Ovo sada radi!
    title_label.add_css_class("heading");
    //title_label.add_css_class("info-header");

        // Ukloni interno spacing
    title_label.set_margin_start(12);
    title_label.set_margin_end(12);
    title_label.set_margin_top(16);
    //title_label.set_margin_bottom(12);

    header_box.append(&title_label);
    header_box
}
