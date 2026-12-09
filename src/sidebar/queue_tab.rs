use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Button, Label, ListBox, ListBoxRow, Orientation, ScrolledWindow, PolicyType, Separator, Image};
use libadwaita as adw;
use libadwaita::prelude::AdwDialogExt;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::app::MkvProcessorApp;
use crate::models::{QueueEntry, QueueStatus};
use crate::utils::get_filename_from_path;

/// Queue for other parts of the app (Apply to Folder): entries, refresh, processing flag
struct QueueHandle {
    container: GtkBox,
    entries: Rc<RefCell<Vec<QueueEntry>>>,
    refresh: Rc<dyn Fn()>,
    processing: Rc<Cell<bool>>,
}

thread_local! {
    static QUEUE: RefCell<Option<QueueHandle>> = const { RefCell::new(None) };
}

/// Input files of the entries waiting in the queue (not done ones)
pub fn queued_inputs() -> Vec<String> {
    QUEUE.with(|q| {
        q.borrow()
            .as_ref()
            .map(|h| {
                h.entries
                    .borrow()
                    .iter()
                    .filter(|e| e.status != QueueStatus::Completed)
                    .filter_map(|e| e.state_snapshot.input_file.clone())
                    .collect()
            })
            .unwrap_or_default()
    })
}


pub fn is_processing() -> bool {
    QUEUE.with(|q| q.borrow().as_ref().map(|h| h.processing.get()).unwrap_or(false))
}

/// Adds the states as new entries and shows the Queue tab. Returns how many were added.
pub fn add_states(states: Vec<crate::models::AppState>) -> usize {
    let handle = QUEUE.with(|q| q.borrow().as_ref().map(|h| (h.container.clone(), h.entries.clone(), h.refresh.clone(), h.processing.get())));
    let Some((container, entries, refresh, processing)) = handle else { return 0 };
    if processing {
        return 0;
    }
    let n = states.len();
    entries.borrow_mut().extend(states.iter().map(make_entry));
    refresh();
    if let Some(stack) = container.ancestor(adw::ViewStack::static_type()).and_downcast::<adw::ViewStack>() {
        stack.set_visible_child(&container);
    }
    n
}

/// Queue entry from a state snapshot (label "Embed SRT → FFmpeg")
fn make_entry(state: &crate::models::AppState) -> QueueEntry {
    let mut snapshot = state.clone();
    snapshot.refresh_operation();
    let operation_name = match snapshot.derived_operation() {
        "remux" => "Remux",
        "embed_srt" => "Embed SRT",
        "advanced" => "Advanced",
        _ => "Unknown",
    };
    let operation_label = format!("{} \u{2192} {}", operation_name, snapshot.get_engine_display_name());
    QueueEntry {
        display_name: get_filename_from_path(snapshot.input_file.as_deref().unwrap_or("")),
        state_snapshot: snapshot,
        operation_label,
        status: QueueStatus::Pending,
        error_message: None,
        processing_time: None,
        processing_duration_secs: None,
    }
}

pub fn create_queue_tab(app_instance: Rc<RefCell<MkvProcessorApp>>) -> GtkBox {
    let container = GtkBox::new(Orientation::Vertical, 0);
    container.set_margin_start(12);
    container.set_margin_end(12);
    container.set_margin_top(12);
    container.set_margin_bottom(12);

    // Shared state
    let queue_entries: Rc<RefCell<Vec<QueueEntry>>> = Rc::new(RefCell::new(Vec::new()));
    let queue_processing: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let current_queue_index: Rc<Cell<usize>> = Rc::new(Cell::new(0));
    let job_start_time: Rc<Cell<Option<std::time::Instant>>> = Rc::new(Cell::new(None));

    // === Add to Queue button ===
    let add_button = Button::with_label("Add to Queue");
    add_button.add_css_class("suggested-action");
    add_button.set_margin_bottom(8);
    container.append(&add_button);

    // Separator between add button and list (hidden when queue has items)
    let separator_top = Separator::new(Orientation::Horizontal);
    container.append(&separator_top);

    // === Queue list inside a card container (like Files/Info tabs) ===
    let card_container = GtkBox::new(Orientation::Vertical, 0);
    card_container.add_css_class("card");
    card_container.add_css_class("view");
    card_container.set_margin_start(5);
    card_container.set_margin_end(5);
    card_container.set_margin_bottom(8);

    let queue_listbox = ListBox::new();
    queue_listbox.add_css_class("boxed-list");
    queue_listbox.set_selection_mode(gtk4::SelectionMode::Single);

    let scrolled = ScrolledWindow::new();
    scrolled.set_policy(PolicyType::Never, PolicyType::Automatic);
    scrolled.set_vexpand(true);
    scrolled.set_child(Some(&queue_listbox));
    card_container.append(&scrolled);
    container.append(&card_container);

    // === Empty placeholder ===
    let empty_label = Label::new(Some("Queue is empty\n\nLoad a file, configure settings,\nthen click \"Add to Queue\""));
    empty_label.add_css_class("dim-label");
    empty_label.set_valign(gtk4::Align::Center);
    empty_label.set_vexpand(true);
    empty_label.set_justify(gtk4::Justification::Center);
    container.append(&empty_label);

    // Initially show empty state
    card_container.set_visible(false);
    empty_label.set_visible(true);

    // === Summary box (shown after queue processing completes) ===
    let summary_box = GtkBox::new(Orientation::Vertical, 4);
    summary_box.add_css_class("card");
    summary_box.add_css_class("view");
    summary_box.set_margin_start(5);
    summary_box.set_margin_end(5);
    summary_box.set_margin_bottom(8);
    summary_box.set_margin_top(4);

    let summary_title = Label::new(Some("Summary"));
    summary_title.add_css_class("heading");
    summary_title.set_halign(gtk4::Align::Start);
    summary_title.set_margin_start(10);
    summary_title.set_margin_top(8);
    summary_box.append(&summary_title);

    let summary_jobs_label = Label::new(Some(""));
    summary_jobs_label.set_halign(gtk4::Align::Start);
    summary_jobs_label.set_margin_start(10);
    summary_jobs_label.add_css_class("dim-label");
    summary_box.append(&summary_jobs_label);

    let summary_time_label = Label::new(Some(""));
    summary_time_label.set_halign(gtk4::Align::Start);
    summary_time_label.set_margin_start(10);
    summary_time_label.set_margin_bottom(8);
    summary_time_label.add_css_class("dim-label");
    summary_box.append(&summary_time_label);

    summary_box.set_visible(false);
    container.append(&summary_box);

    // Separator between list and bottom buttons (hidden when queue has items)
    let separator_bottom = Separator::new(Orientation::Horizontal);
    separator_bottom.set_margin_top(8);
    container.append(&separator_bottom);

    // === Bottom buttons ===
    let bottom_box = GtkBox::new(Orientation::Horizontal, 8);
    bottom_box.set_margin_top(8);

    let clear_button = Button::with_label("Clear All");
    clear_button.add_css_class("destructive-action");
    clear_button.set_hexpand(true);
    clear_button.set_sensitive(false);

    let process_queue_button = Button::with_label("Process Queue");
    process_queue_button.add_css_class("suggested-action");
    process_queue_button.set_hexpand(true);
    process_queue_button.set_sensitive(false);

    bottom_box.append(&clear_button);
    bottom_box.append(&process_queue_button);
    container.append(&bottom_box);

    // === Refresh queue list UI ===
    let refresh_queue_list = {
        let queue_entries = queue_entries.clone();
        let queue_listbox = queue_listbox.clone();
        let queue_processing = queue_processing.clone();
        let card_container = card_container.clone();
        let empty_label = empty_label.clone();
        let separator_top = separator_top.clone();
        let separator_bottom = separator_bottom.clone();
        let clear_button = clear_button.clone();
        let process_queue_button = process_queue_button.clone();
        let summary_box = summary_box.clone();
        let scrolled = scrolled.clone();

        let refresh: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
        let refresh_clone = refresh.clone();

        let refresh_fn = Rc::new(move || {
            // Clear listbox — unselect first to avoid focus-grab crash on tab switch
            queue_listbox.unselect_all();
            while let Some(child) = queue_listbox.first_child() {
                queue_listbox.remove(&child);
            }

            let entries = queue_entries.borrow();
            let is_empty = entries.is_empty();
            let is_processing = queue_processing.get();

            // Show card when has items, empty label when empty
            card_container.set_visible(!is_empty);
            empty_label.set_visible(is_empty);
            // Hide summary when queue is empty
            if is_empty {
                summary_box.set_visible(false);
            }
            // Hide separators when queue has items (card provides visual separation)
            separator_top.set_visible(is_empty);
            separator_bottom.set_visible(is_empty);

            clear_button.set_sensitive(!is_empty && !is_processing);
            // Process Queue / Cancel Queue button: enabled when has items OR when processing (to allow cancel)
            process_queue_button.set_sensitive(!is_empty);

            for (i, entry) in entries.iter().enumerate() {
                let row = ListBoxRow::new();
                let row_box = GtkBox::new(Orientation::Horizontal, 8);
                row_box.set_margin_start(8);
                row_box.set_margin_end(8);
                row_box.set_margin_top(6);
                row_box.set_margin_bottom(6);

                // Status icon
                let status_icon_name = match entry.status {
                    QueueStatus::Pending => "content-loading-symbolic",
                    QueueStatus::Processing => "media-playback-start-symbolic",
                    QueueStatus::Completed => "emblem-ok-symbolic",
                    QueueStatus::Failed => "window-close-symbolic",
                };
                let icon = Image::from_icon_name(status_icon_name);
                icon.set_pixel_size(16);
                if entry.status == QueueStatus::Failed {
                    icon.add_css_class("error");
                } else if entry.status == QueueStatus::Completed {
                    icon.add_css_class("success");
                }
                row_box.append(&icon);

                // Text column
                let text_box = GtkBox::new(Orientation::Vertical, 2);
                text_box.set_hexpand(true);

                let title_label = Label::new(Some(&entry.display_name));
                title_label.set_halign(gtk4::Align::Start);
                title_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                title_label.add_css_class("heading");
                text_box.append(&title_label);

                let subtitle = if entry.status == QueueStatus::Failed {
                    if let Some(err) = &entry.error_message {
                        format!("{} \u{2014} {}", entry.operation_label, err)
                    } else {
                        entry.operation_label.clone()
                    }
                } else if entry.status == QueueStatus::Completed {
                    if let Some(time) = &entry.processing_time {
                        format!("{} \u{2192} {}", entry.operation_label, time)
                    } else {
                        entry.operation_label.clone()
                    }
                } else {
                    entry.operation_label.clone()
                };
                let subtitle_label = Label::new(Some(&subtitle));
                subtitle_label.set_halign(gtk4::Align::Start);
                subtitle_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                subtitle_label.add_css_class("dim-label");
                subtitle_label.add_css_class("caption");
                text_box.append(&subtitle_label);

                row_box.append(&text_box);

                // Remove button (only when not processing)
                if !is_processing {
                    let remove_btn = Button::from_icon_name("user-trash-symbolic");
                    remove_btn.set_valign(gtk4::Align::Center);
                    remove_btn.add_css_class("flat");

                    let queue_entries_rm = queue_entries.clone();
                    let refresh_ref = refresh_clone.clone();
                    remove_btn.connect_clicked(move |_| {
                        {
                            let mut entries = queue_entries_rm.borrow_mut();
                            if i < entries.len() {
                                entries.remove(i);
                            }
                        }
                        if let Some(f) = refresh_ref.borrow().as_ref() {
                            f();
                        }
                    });

                    row_box.append(&remove_btn);
                }

                row.set_child(Some(&row_box));
                row.set_tooltip_text(Some(&entry.display_name));
                queue_listbox.append(&row);
            }

            // Tokom obrade posao koji je u toku mora biti vidljiv — skrol se
            // pomeri tek toliko da red uđe u prozor (i na sledećem poslu opet)
            if is_processing {
                if let Some(pos) = entries.iter().position(|e| e.status == QueueStatus::Processing) {
                    if let Some(row) = queue_listbox.row_at_index(pos as i32) {
                        reveal_row_when_allocated(&scrolled, &queue_listbox, &row);
                    }
                }
            }
        }) as Rc<dyn Fn()>;

        *refresh.borrow_mut() = Some(refresh_fn.clone());
        refresh_fn
    };

    QUEUE.with(|q| {
        *q.borrow_mut() = Some(QueueHandle {
            container: container.clone(),
            entries: queue_entries.clone(),
            refresh: refresh_queue_list.clone(),
            processing: queue_processing.clone(),
        })
    });

    // === Click/select on queue row → restore snapshot to main UI (preview) ===
    {
        let app_instance = app_instance.clone();
        let queue_entries = queue_entries.clone();
        let queue_processing = queue_processing.clone();

        queue_listbox.connect_row_selected(move |_, row| {
            let row = match row {
                Some(r) => r,
                None => return,
            };
            if queue_processing.get() {
                return;
            }

            let idx = row.index() as usize;
            let entries = queue_entries.borrow();
            if idx >= entries.len() {
                return;
            }

            let snapshot = entries[idx].state_snapshot.clone();
            drop(entries);

            let app_ref = app_instance.borrow();
            *app_ref.state.borrow_mut() = snapshot;
            app_ref.restore_ui_from_state();
        });
    }

    // === Keyboard navigation (Up/Down) for queue list ===
    {
        let key_ctrl = gtk4::EventControllerKey::new();
        let listbox_nav = queue_listbox.clone();
        let queue_entries_nav = queue_entries.clone();
        let queue_processing_nav = queue_processing.clone();

        key_ctrl.connect_key_pressed(move |_, keyval, _, _| {
            if queue_processing_nav.get() {
                return gtk4::glib::Propagation::Proceed;
            }
            let total = queue_entries_nav.borrow().len() as i32;
            if total == 0 {
                return gtk4::glib::Propagation::Proceed;
            }

            let current = listbox_nav.selected_row()
                .map(|r| r.index())
                .unwrap_or(-1);

            let new_idx = match keyval {
                gtk4::gdk::Key::Down | gtk4::gdk::Key::KP_Down => {
                    if current < 0 { 0 } else { (current + 1).min(total - 1) }
                }
                gtk4::gdk::Key::Up | gtk4::gdk::Key::KP_Up => {
                    if current < 0 { total - 1 } else { (current - 1).max(0) }
                }
                _ => return gtk4::glib::Propagation::Proceed,
            };

            if let Some(row) = listbox_nav.row_at_index(new_idx) {
                listbox_nav.select_row(Some(&row));
                row.grab_focus();
            }

            gtk4::glib::Propagation::Stop
        });

        queue_listbox.add_controller(key_ctrl);
    }

    // === Add to Queue handler ===
    {
        let app_instance = app_instance.clone();
        let queue_entries = queue_entries.clone();
        let refresh_queue_list = refresh_queue_list.clone();
        let queue_processing = queue_processing.clone();

        add_button.connect_clicked(move |_| {
            if queue_processing.get() {
                return;
            }

            let app_ref = app_instance.borrow();
            let state = app_ref.state.borrow();

            if state.input_file.is_none() {
                let toast = adw::Toast::builder()
                    .title("No file loaded \u{2014} load a file first")
                    .timeout(3)
                    .build();
                app_ref.toast_overlay.add_toast(toast);
                return;
            }

            let filename = get_filename_from_path(state.input_file.as_ref().unwrap());
            let entry = make_entry(&state);

            drop(state);

            let toast = adw::Toast::builder()
                .title(&format!("Added to queue: {}", filename))
                .timeout(2)
                .build();
            app_ref.toast_overlay.add_toast(toast);

            drop(app_ref);

            queue_entries.borrow_mut().push(entry);
            refresh_queue_list();
        });
    }

    // === Clear All handler ===
    {
        let queue_entries = queue_entries.clone();
        let refresh_queue_list = refresh_queue_list.clone();
        let summary_box = summary_box.clone();

        clear_button.connect_clicked(move |_| {
            queue_entries.borrow_mut().clear();
            summary_box.set_visible(false);
            refresh_queue_list();
        });
    }

    // === Process Queue handler ===
    {
        let app_instance = app_instance.clone();
        let queue_entries = queue_entries.clone();
        let queue_processing = queue_processing.clone();
        let current_queue_index = current_queue_index.clone();
        let refresh_queue_list = refresh_queue_list.clone();
        let add_button = add_button.clone();
        let process_queue_button_clone = process_queue_button.clone();
        let clear_button = clear_button.clone();
        let summary_box = summary_box.clone();
        let summary_jobs_label = summary_jobs_label.clone();
        let summary_time_label = summary_time_label.clone();
        let job_start_time = job_start_time.clone();

        // ── Start-processing closure (used from both fast-path and post-dialog) ──
        let start_processing: Rc<dyn Fn(&Button)> = {
            let app_instance = app_instance.clone();
            let queue_entries = queue_entries.clone();
            let queue_processing = queue_processing.clone();
            let current_queue_index = current_queue_index.clone();
            let refresh_queue_list = refresh_queue_list.clone();
            let add_button = add_button.clone();
            let process_queue_button_clone = process_queue_button_clone.clone();
            let clear_button = clear_button.clone();
            let summary_box = summary_box.clone();
            let summary_jobs_label = summary_jobs_label.clone();
            let summary_time_label = summary_time_label.clone();
            let job_start_time = job_start_time.clone();

            Rc::new(move |btn: &Button| {
                queue_processing.set(true);
                current_queue_index.set(0);
                summary_box.set_visible(false);
                btn.set_label("Cancel Queue");
                btn.remove_css_class("suggested-action");
                btn.add_css_class("destructive-action");
                add_button.set_sensitive(false);
                clear_button.set_sensitive(false);

                {
                    let app_ref = app_instance.borrow();
                    app_ref.clear_button_bottom.set_sensitive(false);
                }

                {
                    let mut entries = queue_entries.borrow_mut();
                    for entry in entries.iter_mut() {
                        if entry.status != QueueStatus::Completed {
                            entry.status = QueueStatus::Pending;
                            entry.error_message = None;
                        }
                    }
                }

                process_next_in_queue(
                    app_instance.clone(),
                    queue_entries.clone(),
                    queue_processing.clone(),
                    current_queue_index.clone(),
                    refresh_queue_list.clone(),
                    add_button.clone(),
                    process_queue_button_clone.clone(),
                    clear_button.clone(),
                    job_start_time.clone(),
                    summary_box.clone(),
                    summary_jobs_label.clone(),
                    summary_time_label.clone(),
                );
            })
        };

        process_queue_button.connect_clicked(move |btn| {
            if queue_processing.get() {
                // Cancel queue
                queue_processing.set(false);
                {
                    let app_ref = app_instance.borrow();
                    app_ref.cancel_processing.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                {
                    let mut entries = queue_entries.borrow_mut();
                    for entry in entries.iter_mut() {
                        if entry.status == QueueStatus::Processing || entry.status == QueueStatus::Pending {
                            entry.status = QueueStatus::Failed;
                            entry.error_message = Some("Cancelled".to_string());
                        }
                    }
                }
                btn.set_label("Process Queue");
                btn.remove_css_class("destructive-action");
                btn.add_css_class("suggested-action");
                add_button.set_sensitive(true);
                clear_button.set_sensitive(true);
                // Re-enable remove file button in main UI
                {
                    let app_ref = app_instance.borrow();
                    app_ref.clear_button_bottom.set_sensitive(true);
                }
                refresh_queue_list();
                return;
            }

            // ── Pre-process Quality Check ────────────────────────────────
            let qc = crate::queue_qc::load_settings();
            if qc.any_enabled() {
                let entries_snapshot: Vec<_> = queue_entries.borrow().clone();
                let report = crate::queue_qc::run_checks(&entries_snapshot, &qc);
                let body = crate::queue_qc::format_summary(&report, &qc);

                // Build a custom adw::Dialog instead of AdwAlertDialog —
                // AlertDialog has an internal clamp that ignores content_width,
                // forcing narrow text wrap regardless of margins. adw::Dialog
                // gives us a plain container that respects set_content_width.
                let dialog = adw::Dialog::new();
                dialog.set_title("Queue Quality Check");
                dialog.set_can_close(true);
                // Note: don't call set_content_width — when set, adw::Dialog
                // treats it as a hard fixed width and ignores natural content size.
                // Width is driven entirely by body_label's max_width_chars below.

                let content = GtkBox::new(Orientation::Vertical, 12);
                content.set_margin_start(24);
                content.set_margin_end(24);
                content.set_margin_top(24);
                content.set_margin_bottom(12);

                let heading = Label::new(Some("Queue Quality Check"));
                heading.add_css_class("title-2");
                heading.set_halign(gtk4::Align::Center);
                content.append(&heading);

                let body_label = Label::new(None);
                body_label.set_markup(&body);
                body_label.set_use_markup(true);
                body_label.set_wrap(true);
                body_label.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
                // width_chars = minimum natural width the label requests
                // max_width_chars = wrap threshold; dialog grows up to this for longer text
                body_label.set_width_chars(50);
                body_label.set_max_width_chars(80);
                body_label.set_justify(gtk4::Justification::Center);
                body_label.set_xalign(0.5);
                body_label.set_halign(gtk4::Align::Center);
                body_label.set_hexpand(true);
                body_label.set_selectable(false);
                content.append(&body_label);

                let button_box = GtkBox::new(Orientation::Horizontal, 8);
                button_box.set_margin_top(12);
                button_box.set_homogeneous(true);

                let cancel_btn = Button::with_label("Cancel");
                cancel_btn.set_hexpand(true);

                let proceed_btn = Button::with_label("Process Queue");
                proceed_btn.set_hexpand(true);
                if report.has_warnings() {
                    proceed_btn.add_css_class("destructive-action");
                } else {
                    proceed_btn.add_css_class("suggested-action");
                }

                button_box.append(&cancel_btn);
                button_box.append(&proceed_btn);
                content.append(&button_box);

                dialog.set_child(Some(&content));

                let dialog_cancel = dialog.clone();
                cancel_btn.connect_clicked(move |_| {
                    dialog_cancel.close();
                });

                let dialog_proceed = dialog.clone();
                let start_processing_cc = start_processing.clone();
                let btn_clone = btn.clone();
                proceed_btn.connect_clicked(move |_| {
                    dialog_proceed.close();
                    start_processing_cc(&btn_clone);
                });

                let parent = btn.root().and_then(|r| r.downcast::<gtk4::Window>().ok());
                dialog.present(parent.as_ref());
                return;
            }

            // No checks enabled — proceed immediately
            start_processing(btn);
        });
    }

    container
}

/// Skroluje minimalno da `row` bude ceo vidljiv. Red je upravo dodat (lista se
/// pravi iznova), pa se čeka da dobije alokaciju; tab koji nije prikazan
/// alokaciju ne dobija — posle nekoliko pokušaja se odustaje.
fn reveal_row_when_allocated(scrolled: &ScrolledWindow, listbox: &ListBox, row: &ListBoxRow) {
    let (scrolled, listbox, row) = (scrolled.clone(), listbox.clone(), row.clone());
    let attempts = Cell::new(0u32);
    gtk4::glib::timeout_add_local(std::time::Duration::from_millis(30), move || {
        attempts.set(attempts.get() + 1);
        if row.parent().as_ref() != Some(listbox.upcast_ref()) {
            return gtk4::glib::ControlFlow::Break; // lista je u međuvremenu ponovo napravljena
        }
        let bounds = row.compute_bounds(&listbox).filter(|b| b.height() > 0.0);
        let Some(b) = bounds else {
            return if attempts.get() < 20 { gtk4::glib::ControlFlow::Continue } else { gtk4::glib::ControlFlow::Break };
        };
        let adj = scrolled.vadjustment();
        let (top, bottom) = (b.y() as f64, (b.y() + b.height()) as f64);
        let (value, page) = (adj.value(), adj.page_size());
        if top < value {
            adj.set_value(top);
        } else if bottom > value + page {
            adj.set_value(bottom - page);
        }
        gtk4::glib::ControlFlow::Break
    });
}

fn format_total_duration(total_secs: f64) -> String {
    let total = total_secs as u64;
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let seconds = total % 60;

    if hours > 0 {
        format!("{}h {}m {}s", hours, minutes, seconds)
    } else if minutes > 0 {
        format!("{}m {}s", minutes, seconds)
    } else {
        format!("{}s", seconds)
    }
}

fn process_next_in_queue(
    app_instance: Rc<RefCell<MkvProcessorApp>>,
    queue_entries: Rc<RefCell<Vec<QueueEntry>>>,
    queue_processing: Rc<Cell<bool>>,
    current_queue_index: Rc<Cell<usize>>,
    refresh_queue_list: Rc<dyn Fn()>,
    add_button: Button,
    process_queue_button: Button,
    clear_button: Button,
    job_start_time: Rc<Cell<Option<std::time::Instant>>>,
    summary_box: GtkBox,
    summary_jobs_label: Label,
    summary_time_label: Label,
) {
    if !queue_processing.get() {
        return;
    }

    let idx = current_queue_index.get();
    let total = queue_entries.borrow().len();

    if idx >= total {
        // All done
        queue_processing.set(false);
        process_queue_button.set_label("Process Queue");
        process_queue_button.remove_css_class("destructive-action");
        process_queue_button.add_css_class("suggested-action");
        add_button.set_sensitive(true);
        clear_button.set_sensitive(true);
        refresh_queue_list();

        // Re-enable remove file button in main UI
        {
            let app_ref = app_instance.borrow();
            app_ref.clear_button_bottom.set_sensitive(true);
        }

        // Compute summary
        let entries = queue_entries.borrow();
        let completed = entries.iter().filter(|e| e.status == QueueStatus::Completed).count();
        let failed = entries.iter().filter(|e| e.status == QueueStatus::Failed).count();
        let total_secs: f64 = entries.iter()
            .filter_map(|e| e.processing_duration_secs)
            .sum();
        let total_jobs = completed + failed;
        drop(entries);

        // Update summary box
        if failed == 0 {
            summary_jobs_label.set_text(&format!("Jobs: {}", total_jobs));
        } else {
            summary_jobs_label.set_text(&format!("Jobs: {} ({} succeeded, {} failed)", total_jobs, completed, failed));
        }
        summary_time_label.set_text(&format!("Total time: {}", format_total_duration(total_secs)));
        summary_box.set_visible(true);

        // Show summary toast
        let app_ref = app_instance.borrow();
        let msg = if failed == 0 {
            format!("Queue complete: {} files processed", completed)
        } else {
            format!("Queue complete: {} succeeded, {} failed", completed, failed)
        };
        let toast = adw::Toast::builder()
            .title(&msg)
            .timeout(4)
            .build();
        app_ref.toast_overlay.add_toast(toast);
        return;
    }

    // Mark current as Processing
    {
        let mut entries = queue_entries.borrow_mut();
        entries[idx].status = QueueStatus::Processing;
    }
    refresh_queue_list();

    // Restore state snapshot
    {
        let snapshot = queue_entries.borrow()[idx].state_snapshot.clone();
        let app_ref = app_instance.borrow();
        *app_ref.state.borrow_mut() = snapshot;
    }

    // Restore UI and disable remove file button
    {
        let app_ref = app_instance.borrow();
        app_ref.restore_ui_from_state();
        app_ref.clear_button_bottom.set_sensitive(false);
    }

    // Start processing — rezultat stiže kroz callback (ranije: polling teksta
    // dugmeta "Process file" i traženje ✅/❌ u statusu; bez ijednog → "uspeh")
    job_start_time.set(Some(std::time::Instant::now()));

    let app_cb = app_instance.clone();
    let entries_cb = queue_entries.clone();
    let processing_cb = queue_processing.clone();
    let index_cb = current_queue_index.clone();
    let refresh_cb = refresh_queue_list.clone();

    let on_finished: crate::app::processing_control::JobFinishedCallback = Box::new(move |outcome, elapsed| {
        use crate::processing::runner::JobOutcome;

        let idx = index_cb.get();
        {
            let mut entries = entries_cb.borrow_mut();
            if let Some(entry) = entries.get_mut(idx) {
                let secs = elapsed.as_secs();
                let display = if secs >= 60 { format!("{}m {}s", secs / 60, secs % 60) } else { format!("{}s", secs) };
                entry.processing_duration_secs = Some(elapsed.as_secs_f64());
                match outcome {
                    JobOutcome::Success { .. } => {
                        entry.status = QueueStatus::Completed;
                        entry.error_message = None;
                        entry.processing_time = Some(display);
                    }
                    JobOutcome::Failed { message, .. } => {
                        entry.status = QueueStatus::Failed;
                        entry.error_message = Some(message.clone());
                    }
                    JobOutcome::Cancelled => {
                        entry.status = QueueStatus::Failed;
                        entry.error_message = Some("Cancelled".to_string());
                    }
                }
            }
        }
        refresh_cb();

        // Queue otkazan — ne nastavljaj
        if !processing_cb.get() {
            return;
        }

        // Sledeći posao van ovog callback-a (app se tada ne drži pozajmljen)
        index_cb.set(idx + 1);
        let (app, entries, processing, index, refresh) = (
            app_cb.clone(), entries_cb.clone(), processing_cb.clone(), index_cb.clone(), refresh_cb.clone(),
        );
        let (add, process, clear, job_start, summary_box, summary_jobs, summary_time) = (
            add_button.clone(), process_queue_button.clone(), clear_button.clone(), job_start_time.clone(),
            summary_box.clone(), summary_jobs_label.clone(), summary_time_label.clone(),
        );
        gtk4::glib::idle_add_local_once(move || {
            process_next_in_queue(
                app, entries, processing, index, refresh, add, process, clear, job_start,
                summary_box, summary_jobs, summary_time,
            );
        });
    });

    app_instance.borrow_mut().start_processing(Some(on_finished));
}
