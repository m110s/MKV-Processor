use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, CheckButton, Grid, Label, ListBox, Orientation,
    Separator, PopoverMenu, gdk, gio, glib,
};
use std::cell::RefCell;
use std::rc::Rc;

use crate::models::{AppState, Stream, format_stream_type, format_language};
use crate::ui::stream_drag_drop::*;

// Global callback for external stream selection (set by MkvProcessorApp, called by click handler)
thread_local! {
    static EXTERNAL_STREAM_SELECT_CALLBACK: RefCell<Option<Rc<dyn Fn(usize)>>> = RefCell::new(None);
}

/// Register callback that gets called when user clicks an external stream
pub fn set_external_stream_select_callback<F: Fn(usize) + 'static>(callback: F) {
    EXTERNAL_STREAM_SELECT_CALLBACK.with(|cb| {
        *cb.borrow_mut() = Some(Rc::new(callback));
    });
}

fn fire_external_stream_select(stream_index: usize) {
    EXTERNAL_STREAM_SELECT_CALLBACK.with(|cb| {
        if let Some(callback) = cb.borrow().as_ref() {
            callback(stream_index);
        }
    });
}

pub fn create_drag_drop_page() -> GtkBox {
    let drag_drop_page = GtkBox::new(Orientation::Vertical, 20);
    drag_drop_page.set_valign(Align::Center);
    drag_drop_page.set_halign(Align::Center);
    drag_drop_page.set_margin_top(50);
    drag_drop_page.set_margin_bottom(50);
    drag_drop_page.set_margin_start(50);
    drag_drop_page.set_margin_end(50);

    let drop_area = GtkBox::new(Orientation::Vertical, 16);
    drop_area.add_css_class("drop-area");
    drop_area.set_size_request(400, 600); // visina 600
    drop_area.set_valign(Align::Center);
    drop_area.set_halign(Align::Center);

    // Spacer iznad sadržaja (prazan, samo se širi po visini)
    let top_spacer = GtkBox::new(Orientation::Vertical, 0);
    top_spacer.set_vexpand(true);

    // Sadržaj
    let content_box = GtkBox::new(Orientation::Vertical, 16);
    content_box.set_halign(Align::Center); // horizontalno centriranje
    // NE stavljati vexpand na content_box, da ostane kompaktan

    let icon_label = Label::new(Some("🎬"));
    icon_label.add_css_class("drop-icon");

    let main_label = Label::new(Some("Drag video file here"));
    main_label.add_css_class("drop-main-text");

    let or_label = Label::new(Some("or"));
    or_label.add_css_class("drop-or-text");

    let browse_button = Button::with_label("Choose file");
    browse_button.add_css_class("browse-button");
    browse_button.add_css_class("suggested-action");
    browse_button.set_size_request(140, 40);

    let desc_label = Label::new(Some("Supported formats: MKV, MP4, AVI"));
    desc_label.add_css_class("drop-desc-text");

    content_box.append(&icon_label);
    content_box.append(&main_label);
    content_box.append(&or_label);
    content_box.append(&browse_button);
    content_box.append(&desc_label);

    // Spacer ispod sadržaja
    let bottom_spacer = GtkBox::new(Orientation::Vertical, 0);
    bottom_spacer.set_vexpand(true);

    // Redosled: spacer gore → sadržaj → spacer dole
    drop_area.append(&top_spacer);
    drop_area.append(&content_box);
    drop_area.append(&bottom_spacer);

    drag_drop_page.append(&drop_area);

    drag_drop_page
}

pub fn populate_streams_list<F>(
    listbox: &ListBox,
    _streams: Vec<Stream>, // FIX: prefixed with underscore
    state: Rc<RefCell<AppState>>,
    update_callback: F
)
where
    F: Fn() + 'static + Clone,
{
    // Clear existing children
    while let Some(child) = listbox.first_child() {
        listbox.remove(&child);
    }

    // Create header
    create_streams_header(listbox);

    // 🚀 NOVO: Setup list-level DnD with auto-scroll
    setup_stream_list_drag_and_drop(listbox, state.clone(), update_callback.clone());

    // FIX: Use display order - clone the streams to avoid lifetime issues
    let ordered_streams = {
        let state_ref = state.borrow();
        let display_order = state_ref.streams_display_order.clone();
        let streams = state_ref.streams.clone();
        drop(state_ref);

        // Create ordered streams using cloned data
        display_order.iter()
            .filter_map(|&index| streams.get(index))
            .cloned()
            .collect::<Vec<Stream>>()
    };

    // Debug print for verification
    {
        let state_ref = state.borrow();
        validate_display_order(&state_ref);
    } // state_ref is dropped here

    // Create stream rows in display order
    let total_streams = ordered_streams.len();
    for (display_idx, stream) in ordered_streams.iter().enumerate() {
        let row = create_draggable_stream_row(
            stream,
            display_idx,
            total_streams,
            state.clone(),
            update_callback.clone(),
            listbox
        );
        listbox.append(&row);
    }

    println!("✅ Populated {} streams in display order with auto-scroll support", ordered_streams.len());
}

/// Create the streams table header
fn create_streams_header(listbox: &ListBox) {
    let header_grid = Grid::new();
    header_grid.add_css_class("stream-header");
    header_grid.set_column_homogeneous(false);
    header_grid.set_column_spacing(6);

    let headers = [
        ("Select", 50),
        ("Index", 40),
        ("Type", 45),
        ("Codec", 70),
        ("Language", 65),
        ("Title", -1),
        ("Default", 50),
        ("Forced", 50),
    ];

    for (i, (text, width)) in headers.iter().enumerate() {
        let label = Label::new(Some(text));
        label.add_css_class("stream-cell");

        // Margin adjustments for alignment
        match i {
            1 => label.set_margin_start(4),
            2 => label.set_margin_start(19),
            3 => label.set_margin_start(40),
            4 => label.set_margin_start(37),
            5 => label.set_margin_start(58),
            _ => {}
        }

        label.set_halign(if *width == -1 { Align::Start } else { Align::Center });
        if *width > 0 {
            label.set_size_request(*width, -1);
        } else {
            label.set_hexpand(true);
        }
        header_grid.attach(&label, i as i32, 0, 1, 1);
    }

    listbox.append(&header_grid);
    if let Some(row) = listbox.last_child().and_then(|w| w.downcast::<gtk4::ListBoxRow>().ok()) {
        row.set_selectable(false);
        row.set_activatable(false);
        row.set_focusable(false);
    }

    let separator = Separator::new(Orientation::Horizontal);
    separator.set_margin_top(2);
    separator.set_margin_bottom(2);
    listbox.append(&separator);
    if let Some(row) = listbox.last_child().and_then(|w| w.downcast::<gtk4::ListBoxRow>().ok()) {
        row.set_selectable(false);
        row.set_activatable(false);
        row.set_focusable(false);
    }
}

/// Create draggable stream row with cleaner DnD setup
fn create_draggable_stream_row<F>(
    stream: &Stream,
    display_idx: usize,
    total_streams: usize,
    state: Rc<RefCell<AppState>>,
    update_callback: F,
    listbox: &ListBox,
) -> GtkBox
where
    F: Fn() + 'static + Clone,
{
    let row_container = GtkBox::new(Orientation::Vertical, 0);
    row_container.add_css_class("stream-row-container");

    // Create the main grid with stream data - ENHANCED sa auto-clear logikom
    let row_grid = create_stream_data_grid(stream, display_idx, state.clone(), update_callback.clone(), listbox);

    // Setup drag and drop using the separate module
    let drag_source = create_stream_drag_source(display_idx);
    let drop_target = create_stream_drop_target(
        display_idx,
        state.clone(),
        listbox.clone(),
        update_callback.clone()
    );

    // Setup visual feedback
    setup_drag_visual_feedback(&row_container, &drag_source, &drop_target);

    // Add controllers to container
    row_container.add_controller(drag_source);
    row_container.add_controller(drop_target);

    // Context menu on right-click
    setup_stream_context_menu(
        &row_container, stream, display_idx, total_streams,
        state.clone(), update_callback.clone(), listbox,
    );

    row_container.append(&row_grid);

    // Left-click on external stream row → select for editing and populate UI
    // Added to row_grid (not row_container) with Bubble phase so remove button gets click first
    if stream.is_external() {
        let click_stream_index = stream.index;
        let left_click = gtk4::GestureClick::new();
        left_click.set_button(1);
        left_click.set_propagation_phase(gtk4::PropagationPhase::Bubble);
        left_click.connect_pressed(move |_, _, _, _| {
            fire_external_stream_select(click_stream_index);
        });
        row_grid.add_controller(left_click);
    }
    row_container
}

/// Setup right-click context menu on a stream row
fn setup_stream_context_menu<F>(
    row_container: &GtkBox,
    stream: &Stream,
    display_idx: usize,
    total_streams: usize,
    state: Rc<RefCell<AppState>>,
    update_callback: F,
    listbox: &ListBox,
)
where
    F: Fn() + 'static + Clone,
{
    let is_external = stream.is_external();
    let is_selected = stream.selected;
    let _stream_type = stream.stream_type.clone();
    let stream_index = stream.index;

    // Build menu — Move first, then separator, then Select/Remove
    let menu = gio::Menu::new();

    // Move up/down (skip if at boundary)
    if display_idx > 0 {
        menu.append(Some("Move Up"), Some("stream.move-up"));
    }
    if display_idx + 1 < total_streams {
        menu.append(Some("Move Down"), Some("stream.move-down"));
    }

    // Select/Deselect or Remove in separate section (creates separator)
    let action_section = gio::Menu::new();
    if is_external {
        action_section.append(Some("Remove"), Some("stream.remove"));
    } else if is_selected {
        action_section.append(Some("Deselect"), Some("stream.toggle"));
    } else {
        action_section.append(Some("Select"), Some("stream.toggle"));
    }
    menu.append_section(None, &action_section);

    let popover = PopoverMenu::from_model(Some(&menu));
    popover.set_has_arrow(false);
    popover.set_parent(row_container);

    // Action group
    let action_group = gio::SimpleActionGroup::new();

    // Toggle select/deselect (regular streams only)
    if !is_external {
        let toggle_action = gio::SimpleAction::new("toggle", None);
        let state_toggle = state.clone();
        let listbox_toggle = listbox.clone();
        let update_toggle = update_callback.clone();
        toggle_action.connect_activate(move |_, _| {
            {
                let mut state_ref = state_toggle.borrow_mut();
                if let Some(actual_idx) = find_stream_index_by_display_position(&state_ref, display_idx) {
                    if let Some(stream) = state_ref.streams.get_mut(actual_idx) {
                        stream.selected = !stream.selected;
                        if !stream.selected {
                            stream.user_default = false;
                            stream.user_forced = false;
                        }
                    }
                }
            }
            let state_ref = state_toggle.borrow();
            let streams = state_ref.streams.clone();
            let state_for_populate = state_toggle.clone();
            drop(state_ref);
            populate_streams_list(&listbox_toggle, streams, state_for_populate, update_toggle.clone());
            update_toggle();
        });
        action_group.add_action(&toggle_action);
    }

    // Remove (external streams only)
    if is_external {
        let remove_action = gio::SimpleAction::new("remove", None);
        let state_remove = state.clone();
        let listbox_remove = listbox.clone();
        let update_remove = update_callback.clone();
        remove_action.connect_activate(move |_, _| {
            {
                let mut state_ref = state_remove.borrow_mut();
                state_ref.remove_external_stream_by_index(stream_index);
            }
            let state_ref = state_remove.borrow();
            let streams = state_ref.streams.clone();
            let state_for_populate = state_remove.clone();
            drop(state_ref);
            populate_streams_list(&listbox_remove, streams, state_for_populate, update_remove.clone());
            update_remove();
        });
        action_group.add_action(&remove_action);
    }

    // Move Up
    if display_idx > 0 {
        let up_action = gio::SimpleAction::new("move-up", None);
        let state_up = state.clone();
        let listbox_up = listbox.clone();
        let update_up = update_callback.clone();
        up_action.connect_activate(move |_, _| {
            {
                let mut state_ref = state_up.borrow_mut();
                state_ref.move_stream_in_display_order(display_idx, display_idx - 1);
            }
            let state_ref = state_up.borrow();
            let streams = state_ref.streams.clone();
            let state_for_populate = state_up.clone();
            drop(state_ref);
            populate_streams_list(&listbox_up, streams, state_for_populate, update_up.clone());
            update_up();
        });
        action_group.add_action(&up_action);
    }

    // Move Down
    if display_idx + 1 < total_streams {
        let down_action = gio::SimpleAction::new("move-down", None);
        let state_down = state.clone();
        let listbox_down = listbox.clone();
        let update_down = update_callback.clone();
        down_action.connect_activate(move |_, _| {
            {
                let mut state_ref = state_down.borrow_mut();
                state_ref.move_stream_in_display_order(display_idx, display_idx + 1);
            }
            let state_ref = state_down.borrow();
            let streams = state_ref.streams.clone();
            let state_for_populate = state_down.clone();
            drop(state_ref);
            populate_streams_list(&listbox_down, streams, state_for_populate, update_down.clone());
            update_down();
        });
        action_group.add_action(&down_action);
    }

    row_container.insert_action_group("stream", Some(&action_group));

    // Right-click gesture
    let gesture = gtk4::GestureClick::new();
    gesture.set_button(3);
    let popover_clone = popover.clone();
    gesture.connect_pressed(move |_, _, x, y| {
        popover_clone.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        popover_clone.popup();
    });
    row_container.add_controller(gesture);
}

/// Create the main grid containing stream data and controls - ENHANCED verzija
fn create_stream_data_grid<F>(
    stream: &Stream,
    display_idx: usize,
    state: Rc<RefCell<AppState>>,
    update_callback: F,
    listbox: &ListBox,
) -> Grid
where
    F: Fn() + 'static + Clone,
{
    let row_grid = Grid::new();
    row_grid.add_css_class("stream-row");
    row_grid.set_column_homogeneous(false);
    row_grid.set_column_spacing(6);

    let is_external = stream.is_external();

    // For external streams: X button (remove). For regular streams: checkbox (select/deselect)
    let first_column: GtkBox = if is_external {
        create_remove_button(stream.index, state.clone(), update_callback.clone(), listbox)
    } else {
        let (_checkbox, checkbox_container) = create_selection_checkbox_with_auto_clear(
            stream, display_idx, state.clone(), update_callback.clone(), listbox
        );
        checkbox_container
    };

    let index_label = create_index_label(stream);
    let type_label = create_type_label(stream);
    let codec_label = create_codec_label(stream);
    let language_label = create_language_label(stream);
    let title_label = create_title_label(stream);
    let (_default_checkbox, default_container) = create_default_checkbox(stream, display_idx, state.clone(), update_callback.clone());
    let (_forced_checkbox, forced_container) = create_forced_checkbox(stream, display_idx, state.clone(), update_callback.clone());

    // Attach to grid
    row_grid.attach(&first_column, 0, 0, 1, 1);
    row_grid.attach(&index_label, 1, 0, 1, 1);
    row_grid.attach(&type_label, 2, 0, 1, 1);
    row_grid.attach(&codec_label, 3, 0, 1, 1);
    row_grid.attach(&language_label, 4, 0, 1, 1);
    row_grid.attach(&title_label, 5, 0, 1, 1);
    row_grid.attach(&default_container, 6, 0, 1, 1);
    row_grid.attach(&forced_container, 7, 0, 1, 1);

    row_grid
}

/// Remove button for external streams — styled to match checkbox indicator, with X and red hover
fn create_remove_button<F>(
    stream_index: usize,
    state: Rc<RefCell<AppState>>,
    update_callback: F,
    listbox: &ListBox,
) -> GtkBox
where
    F: Fn() + 'static + Clone,
{
    let button = Button::with_label("✕");
    button.add_css_class("flat");
    button.add_css_class("stream-remove-btn");
    button.set_halign(Align::Center);

    let container = GtkBox::new(Orientation::Horizontal, 0);
    container.set_size_request(50, -1);
    container.set_halign(Align::Center);
    container.append(&button);
    button.set_margin_start(16);

    let listbox_clone = listbox.clone();
    let update_callback_clone = update_callback.clone();

    button.connect_clicked(move |_| {
        // Remove external stream from state by index
        {
            let mut state_ref = state.borrow_mut();
            state_ref.remove_external_stream_by_index(stream_index);
        }

        // Reset UI labels for the removed stream
        let state_ref = state.borrow();
        let streams = state_ref.streams.clone();
        let state_for_populate = state.clone();
        drop(state_ref);

        // Refresh stream list
        populate_streams_list(&listbox_clone, streams, state_for_populate, update_callback_clone.clone());
        update_callback_clone();
    });

    container
}

/// ENHANCED selection checkbox sa SELECTIVE auto-clear logikom
fn create_selection_checkbox_with_auto_clear<F>(
    stream: &Stream,
    display_idx: usize,
    state: Rc<RefCell<AppState>>,
    update_callback: F,
    listbox: &ListBox,
) -> (CheckButton, GtkBox)
where
    F: Fn() + 'static + Clone,
{
    let checkbox = CheckButton::new();
    checkbox.set_active(stream.selected);
    checkbox.set_halign(Align::Center);

    let container = GtkBox::new(Orientation::Horizontal, 0);
    container.set_size_request(50, -1);
    container.set_halign(Align::Center);
    container.append(&checkbox);
    checkbox.set_margin_start(16);

    let listbox_clone = listbox.clone();
    let update_callback_rc = Rc::new(update_callback);
    let update_callback_for_main = update_callback_rc.clone();

    checkbox.connect_toggled(move |cb| {
        let is_active = cb.is_active();

        if let Ok(mut state_ref) = state.try_borrow_mut() {
            if let Some(actual_stream_idx) = find_stream_index_by_display_position(&state_ref, display_idx) {
                if let Some(stream) = state_ref.streams.get_mut(actual_stream_idx) {
                    stream.selected = is_active;

                    // 🎯 UNIVERSAL AUTO-CLEAR: Za AUDIO i SUBTITLE stream-ove!
                    if !is_active && (stream.stream_type == "audio" || stream.stream_type == "subtitle") {
                        let old_default = stream.user_default;
                        let old_forced = stream.user_forced;

                        stream.user_default = false;
                        stream.user_forced = false;

                        if old_default || old_forced {
                            let stream_type_icon = match stream.stream_type.as_str() {
                                "audio" => "🎵",
                                "subtitle" => "📺",
                                _ => "🔹"
                            };
                            println!("{} AUTO-CLEAR: Cleared disposition for deselected {} stream",
                                    stream_type_icon, stream.stream_type);

                            // SCHEDULE UI REFRESH to show cleared checkboxes
                            let state_for_refresh = state.clone();
                            let listbox_for_refresh = listbox_clone.clone();
                            let update_callback_for_async = update_callback_rc.clone();

                            glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
                                let state_ref = state_for_refresh.borrow();
                                let streams = state_ref.streams.clone();
                                let state_for_populate = state_for_refresh.clone();
                                drop(state_ref);

                                populate_streams_list(&listbox_for_refresh, streams, state_for_populate, (*update_callback_for_async).clone());

                                glib::ControlFlow::Break
                            });
                        }
                    }
                    // 🎯 VIDEO streams: NE auto-clear (korisnik kontroliše)

                    drop(state_ref);
                    update_callback_for_main();
                }
            }
        }
    });

    (checkbox, container)
}

/// Create index label
fn create_index_label(stream: &Stream) -> Label {
    let label = Label::new(Some(&stream.index.to_string()));
    label.add_css_class("stream-cell");
    label.add_css_class("stream-index");
    label.set_halign(Align::Center);
    label.set_size_request(40, -1);
    label
}

/// Create type label
fn create_type_label(stream: &Stream) -> Label {
    let label = Label::new(Some(format_stream_type(&stream.stream_type)));
    label.add_css_class("stream-cell");
    label.add_css_class("stream-type");
    label.set_halign(Align::Start);
    label.set_size_request(45, -1);
    label.set_width_request(45);           // 🎯 NOVO: Eksplicitna širina
    label.set_max_width_chars(8);          // 🎯 NOVO: Max karakteri
    label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    label.set_single_line_mode(true);      // 🎯 NOVO: Jedna linija
    label
}

/// Create codec label
fn create_codec_label(stream: &Stream) -> Label {
    let label = Label::new(Some(&stream.codec));
    label.add_css_class("stream-cell");
    label.add_css_class("stream-codec");
    label.set_halign(Align::Start);
    label.set_size_request(70, -1);
    label.set_width_request(70);           // 🎯 NOVO: Eksplicitna širina
    label.set_max_width_chars(12);         // 🎯 NOVO: Max karakteri
    label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    label.set_single_line_mode(true);      // 🎯 NOVO: Jedna linija
    label
}

/// Create language label
fn create_language_label(stream: &Stream) -> Label {
    let language = stream.language.as_deref().unwrap_or("Unknown");
    let label = Label::new(Some(&format_language(language)));
    label.add_css_class("stream-cell");
    label.add_css_class("stream-language");
    label.set_halign(Align::Start);
    label.set_size_request(65, -1);
    label.set_width_request(65);           // 🎯 NOVO: Eksplicitna širina
    label.set_max_width_chars(10);         // 🎯 NOVO: Max karakteri
    label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    label.set_single_line_mode(true);      // 🎯 NOVO: Jedna linija
    label
}

/// Create title label
fn create_title_label(stream: &Stream) -> Label {
    let title = stream.title.as_deref().unwrap_or("No title");
    let label = Label::new(Some(title));
    label.add_css_class("stream-cell");
    label.add_css_class("stream-title");
    label.set_halign(Align::Start);
    label.set_hexpand(true);
    label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    label
}

/// Create default checkbox with INDIVIDUAL handler (no auto-clear)
fn create_default_checkbox<F>(
    stream: &Stream,
    display_idx: usize,
    state: Rc<RefCell<AppState>>,
    update_callback: F,
) -> (CheckButton, GtkBox)
where
    F: Fn() + 'static + Clone,
{
    let checkbox = CheckButton::new();
    checkbox.set_active(stream.user_default);

    let container = GtkBox::new(Orientation::Horizontal, 0);
    container.set_size_request(50, -1);
    container.set_halign(Align::Center);
    container.append(&checkbox);
    checkbox.set_margin_start(8);

    // 🎯 INDIVIDUAL CONTROL: Samo updateuj flag, bez auto-clear
    checkbox.connect_toggled(move |cb| {
        let is_active = cb.is_active();
        if let Ok(mut state_ref) = state.try_borrow_mut() {
            if let Some(actual_stream_idx) = find_stream_index_by_display_position(&state_ref, display_idx) {
                if let Some(stream) = state_ref.streams.get_mut(actual_stream_idx) {
                    stream.user_default = is_active;
                    println!("🏷️ INDIVIDUAL: Set default={} for {} stream",
                            is_active, stream.stream_type);
                    drop(state_ref);
                    update_callback();
                }
            }
        }
    });

    (checkbox, container)
}

/// Create forced checkbox with INDIVIDUAL handler (no auto-clear)
fn create_forced_checkbox<F>(
    stream: &Stream,
    display_idx: usize,
    state: Rc<RefCell<AppState>>,
    update_callback: F,
) -> (CheckButton, GtkBox)
where
    F: Fn() + 'static + Clone,
{
    let checkbox = CheckButton::new();
    checkbox.set_active(stream.user_forced);

    let container = GtkBox::new(Orientation::Horizontal, 0);
    container.set_size_request(50, -1);
    container.set_halign(Align::Center);
    container.append(&checkbox);
    checkbox.set_margin_start(8);

    // 🎯 INDIVIDUAL CONTROL: Samo updateuj flag, bez auto-clear
    checkbox.connect_toggled(move |cb| {
        let is_active = cb.is_active();
        if let Ok(mut state_ref) = state.try_borrow_mut() {
            if let Some(actual_stream_idx) = find_stream_index_by_display_position(&state_ref, display_idx) {
                if let Some(stream) = state_ref.streams.get_mut(actual_stream_idx) {
                    stream.user_forced = is_active;
                    println!("🏷️ INDIVIDUAL: Set forced={} for {} stream",
                            is_active, stream.stream_type);
                    drop(state_ref);
                    update_callback();
                }
            }
        }
    });

    (checkbox, container)
}
