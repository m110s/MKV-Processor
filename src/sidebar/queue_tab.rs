use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Button, Label, ListBox, ListBoxRow, Orientation, ScrolledWindow, PolicyType, Separator, Image};
use libadwaita as adw;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::app::MkvProcessorApp;
use crate::models::{QueueEntry, QueueStatus};
use crate::utils::get_filename_from_path;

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
            // Hide separators when queue has items (card provides visual separation)
            separator_top.set_visible(is_empty);
            separator_bottom.set_visible(is_empty);

            clear_button.set_sensitive(!is_empty && !is_processing);
            // Process Queue / Cancel Queue button: enabled when has items OR when processing (to allow cancel)
            process_queue_button.set_sensitive(!is_empty);

            for (i, entry) in entries.iter().enumerate() {
                let row = ListBoxRow::new();
                row.set_focusable(false);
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
        }) as Rc<dyn Fn()>;

        *refresh.borrow_mut() = Some(refresh_fn.clone());
        refresh_fn
    };

    // === Click on queue row → restore snapshot to main UI (preview) ===
    {
        let app_instance = app_instance.clone();
        let queue_entries = queue_entries.clone();
        let queue_processing = queue_processing.clone();

        queue_listbox.connect_row_activated(move |_, row| {
            // Don't allow preview during processing
            if queue_processing.get() {
                return;
            }

            let idx = row.index() as usize;
            let entries = queue_entries.borrow();
            if idx >= entries.len() {
                return;
            }

            // Restore snapshot to app state
            let snapshot = entries[idx].state_snapshot.clone();
            drop(entries);

            let app_ref = app_instance.borrow();
            *app_ref.state.borrow_mut() = snapshot;
            app_ref.restore_ui_from_state();
        });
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

            let operation_name = match state.operation.as_str() {
                "remux" => "Remux",
                "embed_srt" => "Embed SRT",
                "advanced" => "Advanced",
                _ => "Unknown",
            };
            let engine_name = state.get_engine_display_name();
            let operation_label = format!("{} \u{2192} {}", operation_name, engine_name);

            let entry = QueueEntry {
                state_snapshot: state.clone(),
                display_name: filename.clone(),
                operation_label,
                status: QueueStatus::Pending,
                error_message: None,
            };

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

        clear_button.connect_clicked(move |_| {
            queue_entries.borrow_mut().clear();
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

            // Start queue processing
            queue_processing.set(true);
            current_queue_index.set(0);
            btn.set_label("Cancel Queue");
            btn.remove_css_class("suggested-action");
            btn.add_css_class("destructive-action");
            add_button.set_sensitive(false);
            clear_button.set_sensitive(false);

            // Disable remove file button in main UI during queue processing
            {
                let app_ref = app_instance.borrow();
                app_ref.clear_button_bottom.set_sensitive(false);
            }

            // Reset all non-completed to pending (including previously failed/cancelled)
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
            );
        });
    }

    container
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

        // Show summary toast
        let entries = queue_entries.borrow();
        let completed = entries.iter().filter(|e| e.status == QueueStatus::Completed).count();
        let failed = entries.iter().filter(|e| e.status == QueueStatus::Failed).count();
        drop(entries);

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

    // Start processing
    {
        let mut app_ref = app_instance.borrow_mut();
        app_ref.start_processing_with_bash_progress();
    }

    // Poll for completion
    let app_poll = app_instance.clone();
    let entries_poll = queue_entries.clone();
    let processing_poll = queue_processing.clone();
    let index_poll = current_queue_index.clone();
    let refresh_poll = refresh_queue_list.clone();
    let add_poll = add_button.clone();
    let process_poll = process_queue_button.clone();
    let clear_poll = clear_button.clone();

    gtk4::glib::timeout_add_local(std::time::Duration::from_millis(500), move || {
        if !processing_poll.get() {
            return gtk4::glib::ControlFlow::Break;
        }

        let app_ref = app_poll.borrow();
        let button_label = app_ref.process_button.label().map(|s| s.to_string()).unwrap_or_default();
        let status_text = app_ref.status_label.text().to_string();
        drop(app_ref);

        // Done when button returns to "Process file"
        if button_label == "Process file" {
            let idx = index_poll.get();

            {
                let mut entries = entries_poll.borrow_mut();
                if idx < entries.len() {
                    if status_text.contains("\u{2705}") {
                        entries[idx].status = QueueStatus::Completed;
                        entries[idx].error_message = None;
                    } else if status_text.contains("\u{274c}") {
                        entries[idx].status = QueueStatus::Failed;
                        let err = status_text.replace("\u{274c}", "").trim().to_string();
                        entries[idx].error_message = Some(err);
                    } else {
                        entries[idx].status = QueueStatus::Completed;
                    }
                }
            }

            refresh_poll();

            // Advance to next
            index_poll.set(idx + 1);
            process_next_in_queue(
                app_poll.clone(),
                entries_poll.clone(),
                processing_poll.clone(),
                index_poll.clone(),
                refresh_poll.clone(),
                add_poll.clone(),
                process_poll.clone(),
                clear_poll.clone(),
            );

            return gtk4::glib::ControlFlow::Break;
        }

        gtk4::glib::ControlFlow::Continue
    });
}
