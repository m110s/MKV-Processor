// sidebar/components/file_browser.rs
use gtk4::prelude::*;
use libadwaita::prelude::*;
use gtk4::{
    ScrolledWindow, PolicyType,
    glib, Label, PopoverMenu
};
use gtk4::{DragSource, gdk, gio};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::path::{Path, PathBuf};
use std::fs;
use crate::app::{MkvProcessorApp, config::ConfigManager};
use crate::models::app_state::ClipboardOperation;
use crate::sidebar::components::FileEntry;
use libadwaita as adw;


    pub fn create_file_context_menu() -> PopoverMenu {
        let popover = PopoverMenu::from_model(None::<&gio::MenuModel>);

        // Glavna sekcija
        let main_menu = gio::Menu::new();

        // Sekcija 1: Clipboard
        let clipboard_section = gio::Menu::new();
        clipboard_section.append(Some("Paste"), Some("file.paste"));
        clipboard_section.append(Some("Copy"), Some("file.copy"));
        clipboard_section.append(Some("Cut"), Some("file.cut"));
        main_menu.append_section(None, &clipboard_section);

        // Sekcija 2: File operations
        let file_section = gio::Menu::new();
        file_section.append(Some("Rename"), Some("file.rename"));
        main_menu.append_section(None, &file_section);

        // Sekcija 3: Delete
        let delete_section = gio::Menu::new();
        delete_section.append(Some("Delete"), Some("file.delete"));
        main_menu.append_section(None, &delete_section);

        popover.set_menu_model(Some(&main_menu));
        popover.set_has_arrow(false);

        popover
    }

    pub fn setup_file_context_actions(
    popover: &PopoverMenu,
    selection_model: &gtk4::SingleSelection,
    list_store: &gio::ListStore,
    current_path: Rc<RefCell<PathBuf>>,
    app_instance: Rc<RefCell<MkvProcessorApp>>,
) {
    let selection_clone = selection_model.clone();
    let selection_clone2 = selection_model.clone();
    let selection_clone3 = selection_model.clone();
    let selection_clone4 = selection_model.clone();
    let app_clone = app_instance.clone();
    let app_clone_paste = app_instance.clone();
    let app_clone_cut = app_instance.clone();
    let app_clone_for_delete = app_instance.clone();
    let app_clone_for_rename = app_instance.clone();
    let current_path_clone = current_path.clone();
    let list_store_clone = list_store.clone();
    let current_path_clone_delete = current_path.clone();
    let current_path_clone_rename = current_path.clone();
    let list_store_clone_delete = list_store.clone();
    let list_store_clone_rename = list_store.clone();

    // Kreiraj actions
    let paste_action = gio::SimpleAction::new("paste", None);
    paste_action.set_enabled(false);
    let copy_action = gio::SimpleAction::new("copy", None);
    let cut_action = gio::SimpleAction::new("cut", None);
    let rename_action = gio::SimpleAction::new("rename", None);
    let delete_action = gio::SimpleAction::new("delete", None);
    let paste_action_clone1 = paste_action.clone();
    let paste_action_clone2 = paste_action.clone();


    // Paste handler
    paste_action.connect_activate(move |_, _| {
        let dest_path = current_path_clone.borrow();
        if let Ok(app_ref) = app_clone_paste.try_borrow() {
            if let Ok(state_ref) = app_ref.state.try_borrow() {
                if let Some(source_file) = &state_ref.clipboard_file_path {
                    if state_ref.clipboard_operation != ClipboardOperation::None {
                        println!("Pasting: {} to: {:?}", source_file, dest_path);
                        perform_file_operation(
                            source_file,
                            &dest_path,
                            &state_ref.clipboard_operation,
                            list_store_clone.clone()
                        );
                    }
                }
            }
        }
    });

    // Copy handler
    copy_action.connect_activate(move |_, _| {
        let pos = selection_clone.selected();
        if let Some(item) = selection_clone.model().and_then(|m| m.item(pos)) {
            if let Some(entry) = item.downcast_ref::<FileEntry>() {
                let file_path = entry.full_path();
                let file_name = entry.filename();
                if let Ok(app_ref) = app_clone.try_borrow_mut() {
                    if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                        state_ref.clipboard_file_path = Some(file_path.clone());
                        state_ref.clipboard_operation = ClipboardOperation::Copy;
                    }
                }
                println!("Copy file: {} ({})", file_name, file_path);
            }
        } else {
            println!("No file selected for copy");
        }
        paste_action_clone1.set_enabled(true);
        println!("Paste enabled after copy");
    });

        // Cut handler
        cut_action.connect_activate(move |_, _| {
            let pos = selection_clone2.selected();
            if let Some(item) = selection_clone2.model().and_then(|m| m.item(pos)) {
                if let Some(entry) = item.downcast_ref::<FileEntry>() {
                    let file_path = entry.full_path();
                    let file_name = entry.filename();
                    if let Ok(app_ref) = app_clone_cut.try_borrow_mut() {
                        if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                            state_ref.clipboard_file_path = Some(file_path.clone());
                            state_ref.clipboard_operation = ClipboardOperation::Cut;
                        }
                    }
                    println!("Cut file: {} ({})", file_name, file_path);
                    println!("File marked for cutting - will be moved on paste");
                }
            }
            paste_action_clone2.set_enabled(true);
            println!("Paste enabled after cut");
        });

        // Rename handler
        rename_action.connect_activate(move |_, _| {
            let pos = selection_clone3.selected();
            if let Some(item) = selection_clone3.model().and_then(|m| m.item(pos)) {
                if let Some(entry) = item.downcast_ref::<FileEntry>() {
                    let file_path = entry.full_path();
                    let file_name = entry.filename();
                    let current_dir = current_path_clone_rename.borrow().clone();
                    show_rename_dialog(&file_name, &file_path, list_store_clone_rename.clone(), &current_dir, app_clone_for_rename.clone());
                }
            }
        });

        delete_action.connect_activate(move |_, _| {
            let pos = selection_clone4.selected();
            if let Some(item) = selection_clone4.model().and_then(|m| m.item(pos)) {
                if let Some(entry) = item.downcast_ref::<FileEntry>() {
                    let file_path = entry.full_path();
                    let file_name = entry.filename();
                    let current_dir = current_path_clone_delete.borrow().clone();
                    show_delete_confirmation(&file_name, &file_path, list_store_clone_delete.clone(), &current_dir, app_clone_for_delete.clone());
                }
            }
        });

        // Dodaj actions u action group
        let action_group = gio::SimpleActionGroup::new();
        action_group.add_action(&paste_action);
        action_group.add_action(&copy_action);
        action_group.add_action(&cut_action);
        action_group.add_action(&rename_action);
        action_group.add_action(&delete_action);

        // Instaliraj action group na PopoverMenu
        popover.insert_action_group("file", Some(&action_group));
    }

    pub fn create_file_browser(
        app_instance: Rc<RefCell<MkvProcessorApp>>,
        breadcrumb_label: Label
    ) -> (ScrolledWindow, Rc<RefCell<PathBuf>>, gio::ListStore, Rc<dyn Fn()>, Rc<dyn Fn()>) {
    let scroll = ScrolledWindow::new();
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_vexpand(true);

    // Create ListStore with FileEntry items
    let list_store = gio::ListStore::new::<FileEntry>();

    // Load initial path from config
    let initial_path = if let Some(saved_path) = ConfigManager::load_file_browser_initial_path() {
        let saved_pathbuf = PathBuf::from(saved_path);
        if saved_pathbuf.exists() {
            println!("Using saved initial path: {}", saved_pathbuf.display());
            saved_pathbuf
        } else {
            println!("Saved path doesn't exist, using fallback");
            get_fallback_initial_path()
        }
    } else {
        println!("No saved initial path, using fallback");
        get_fallback_initial_path()
    };

    // Track current path
    let current_path = Rc::new(RefCell::new(initial_path.clone()));

    // Kreiraj funkciju za azuriranje breadcrumb-a
    let update_breadcrumb = {
        let current_path_clone = current_path.clone();
        let breadcrumb_label_clone = breadcrumb_label.clone();
        move || {
            let path = current_path_clone.borrow();
            let display = if let Some(home) = dirs::home_dir() {
                if path.starts_with(&home) {
                    if let Ok(relative) = path.strip_prefix(&home) {
                        if relative.as_os_str().is_empty() {
                            "Home".to_string()
                        } else {
                            format!("Home > {}", relative.display())
                        }
                    } else {
                        format!("{}", path.display())
                    }
                } else {
                    format!("{}", path.display())
                }
            } else {
                format!("{}", path.display())
            };
            breadcrumb_label_clone.set_text(&display);
            breadcrumb_label_clone.set_tooltip_text(Some(&display));
        }
    };

    let update_breadcrumb = Rc::new(update_breadcrumb);

    // Create SignalListItemFactory
    let factory = gtk4::SignalListItemFactory::new();

    factory.connect_setup(|_, list_item| {
        let list_item = list_item.downcast_ref::<gtk4::ListItem>().unwrap();
        let hbox = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        hbox.set_margin_start(0);
        hbox.set_margin_end(0);
        hbox.set_margin_top(1);
        hbox.set_margin_bottom(1);

        let icon = gtk4::Image::new();
        icon.set_icon_size(gtk4::IconSize::Normal);
        hbox.append(&icon);

        let name_label = Label::new(None);
        name_label.set_hexpand(true);
        name_label.set_halign(gtk4::Align::Start);
        name_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        hbox.append(&name_label);

        let size_label = Label::new(None);
        size_label.add_css_class("dim-label");
        size_label.set_width_chars(7);
        size_label.set_halign(gtk4::Align::End);
        hbox.append(&size_label);

        list_item.set_child(Some(&hbox));
    });

    // Create selection model before connect_bind so it can be used for drag source
    let selection_model = gtk4::SingleSelection::new(Some(list_store.clone()));
    selection_model.set_autoselect(false);
    selection_model.set_can_unselect(true);

    let selection_model_for_bind = selection_model.clone();
    factory.connect_bind(move |_, list_item| {
        let list_item = list_item.downcast_ref::<gtk4::ListItem>().unwrap();
        let entry = list_item.item()
            .and_downcast::<FileEntry>()
            .expect("Item must be FileEntry");

        let hbox = list_item.child()
            .and_downcast::<gtk4::Box>()
            .expect("Child must be Box");

        let icon = hbox.first_child()
            .and_downcast::<gtk4::Image>()
            .expect("First child must be Image");
        icon.set_icon_name(Some(&entry.icon_name()));

        let name_label = icon.next_sibling()
            .and_downcast::<Label>()
            .expect("Second child must be Label");
        name_label.set_text(&entry.filename());

        let size_label = name_label.next_sibling()
            .and_downcast::<Label>()
            .expect("Third child must be Label");
        size_label.set_text(&entry.size_info());

        // da icone budu accen boje
        icon.add_css_class("accent");

        // Set tooltip on the row widget
        let filename = entry.filename();
        let size_info = entry.size_info();
        if entry.is_directory() {
            hbox.set_tooltip_text(Some(&filename));
        } else if !size_info.is_empty() && size_info != "Parent" {
            hbox.set_tooltip_text(Some(&format!("{}\n\nSize: {}", filename, size_info)));
        }

        // Per-cell DragSource (Nautilus "anticipate selection" pattern)
        if !entry.is_directory() && !entry.full_path().is_empty() {
            let drag_source = DragSource::new();
            drag_source.set_actions(gdk::DragAction::COPY);
            drag_source.set_propagation_phase(gtk4::PropagationPhase::Capture);

            let full_path = entry.full_path();
            let list_item_for_drag = list_item.clone();
            let sel_model = selection_model_for_bind.clone();

            drag_source.connect_prepare(move |_source, _x, _y| {
                let position = list_item_for_drag.position();
                // Anticipate selection — select item on press, before GTK's release handler
                if !sel_model.is_selected(position) {
                    sel_model.set_selected(position);
                }
                println!("Dragging file: {}", full_path);
                let file = gio::File::for_path(&full_path);
                Some(gdk::ContentProvider::for_value(&file.to_value()))
            });

            drag_source.connect_drag_begin(|_, _| {
                println!("Drag started from file browser");
            });

            hbox.add_controller(drag_source);
        }
    });

    // Clean up DragSource controllers when items are unbound (recycled)
    factory.connect_unbind(|_, list_item| {
        let list_item = list_item.downcast_ref::<gtk4::ListItem>().unwrap();
        if let Some(hbox) = list_item.child().and_downcast::<gtk4::Box>() {
            let controllers = hbox.observe_controllers();
            let mut to_remove = Vec::new();
            for i in 0..controllers.n_items() {
                if let Some(obj) = controllers.item(i) {
                    if obj.downcast_ref::<DragSource>().is_some() {
                        to_remove.push(obj.downcast::<gtk4::EventController>().unwrap());
                    }
                }
            }
            for c in to_remove {
                hbox.remove_controller(&c);
            }
        }
    });

    let list_view = gtk4::ListView::new(Some(selection_model.clone()), Some(factory));
    list_view.set_show_separators(false);
    //list_view.add_css_class("navigation-sidebar");
    list_view.set_margin_start(0);
    list_view.set_margin_end(0);

    // Kompaktan red — minimalni padding za list view
        let compact_css = gtk4::CssProvider::new();
        compact_css.load_from_data(
            "listview > row {
            padding-top: 5px;
            padding-bottom: 5px;
            padding-left: 10px;
            padding-right: 5px;
            min-height: 0; }"
        );
        gtk4::style_context_add_provider_for_display(
            &gdk::Display::default().unwrap(),
            &compact_css,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );

    // Load initial directory
    *current_path.borrow_mut() = initial_path.clone();
    load_directory(&list_store, &initial_path);
    update_breadcrumb();

    // File monitor for auto-refresh when files change externally (e.g. Nautilus)
    let file_monitor: Rc<RefCell<Option<gio::FileMonitor>>> = Rc::new(RefCell::new(None));
    let debounce_timer: Rc<Cell<u32>> = Rc::new(Cell::new(0));

    let start_monitor = {
        let file_monitor = file_monitor.clone();
        let debounce_timer = debounce_timer.clone();
        let list_store_mon = list_store.clone();
        let current_path_mon = current_path.clone();

        Rc::new(move || {
            // Cancel previous monitor
            if let Some(old_monitor) = file_monitor.borrow_mut().take() {
                old_monitor.cancel();
            }

            let path = current_path_mon.borrow().clone();
            let gio_file = gio::File::for_path(&path);

            match gio_file.monitor_directory(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE) {
                Ok(monitor) => {
                    let list_store_cb = list_store_mon.clone();
                    let current_path_cb = current_path_mon.clone();
                    let debounce = debounce_timer.clone();

                    monitor.connect_changed(move |_, _, _, event| {
                        match event {
                            gio::FileMonitorEvent::Created |
                            gio::FileMonitorEvent::Deleted |
                            gio::FileMonitorEvent::Renamed |
                            gio::FileMonitorEvent::MovedIn |
                            gio::FileMonitorEvent::MovedOut => {
                                // Debounce: bump version, schedule refresh after 500ms
                                let version = debounce.get().wrapping_add(1);
                                debounce.set(version);

                                let list_store_d = list_store_cb.clone();
                                let current_path_d = current_path_cb.clone();
                                let debounce_d = debounce.clone();

                                glib::timeout_add_local(std::time::Duration::from_millis(500), move || {
                                    if debounce_d.get() == version {
                                        let p = current_path_d.borrow().clone();
                                        load_directory(&list_store_d, &p);
                                    }
                                    glib::ControlFlow::Break
                                });
                            }
                            _ => {}
                        }
                    });

                    *file_monitor.borrow_mut() = Some(monitor);
                }
                Err(e) => {
                    println!("File monitor setup failed: {}", e);
                }
            }
        })
    };

    // Start initial monitor
    start_monitor();

    // Handle double-click / activation
    let list_store_clone = list_store.clone();
    let app_clone = app_instance.clone();
    let current_path_clone = current_path.clone();
    let update_breadcrumb_clone = update_breadcrumb.clone();
    let selection_model_for_activate = selection_model.clone();
    let list_store_for_select = list_store.clone();
    let start_monitor_activate = start_monitor.clone();

    list_view.connect_activate(move |_list_view, position| {
        if let Some(item) = list_store_clone.item(position) {
            if let Some(entry) = item.downcast_ref::<FileEntry>() {
                let is_dir = entry.is_directory();
                let path_str = entry.full_path();
                let file_name = entry.filename();

                if is_dir {
                    if file_name == ".." {
                        let current_folder_name = current_path_clone.borrow()
                            .file_name()
                            .map(|name| name.to_string_lossy().to_string());

                        load_directory(&list_store_clone, &PathBuf::from(path_str.clone()));
                        *current_path_clone.borrow_mut() = PathBuf::from(path_str);
                        update_breadcrumb_clone();
                        start_monitor_activate();

                        if let Some(folder_name) = current_folder_name {
                            let sel = selection_model_for_activate.clone();
                            let ls = list_store_for_select.clone();
                            gtk4::glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
                                select_item_by_name(&sel, &ls, &folder_name);
                                gtk4::glib::ControlFlow::Break
                            });
                        }
                    } else {
                        load_directory(&list_store_clone, &PathBuf::from(path_str.clone()));
                        *current_path_clone.borrow_mut() = PathBuf::from(path_str);
                        update_breadcrumb_clone();
                        start_monitor_activate();
                    }
                } else {
                    let path_lower = path_str.to_lowercase();

                    if is_video_file(&path_lower) {
                        println!("Double-click: Loading video file: {}", path_str);
                        app_clone.borrow_mut().load_video_file(path_str);
                        let main_stack = app_clone.borrow().main_stack.clone();
                        main_stack.set_visible_child_name("processing");

                    } else if is_subtitle_file(&path_lower) {
                        let has_video = if let Ok(app_ref) = app_clone.try_borrow() {
                            if let Ok(state_ref) = app_ref.state.try_borrow() {
                                state_ref.input_file.as_ref().map_or(false, |file| !file.is_empty())
                            } else {
                                false
                            }
                        } else {
                            false
                        };

                        if has_video {
                            println!("Double-click: Loading subtitle file: {}", path_str);
                            app_clone.borrow_mut().set_srt_file(path_str);
                            let main_stack = app_clone.borrow().main_stack.clone();
                            main_stack.set_visible_child_name("processing");
                            let embed_radio = app_clone.borrow().embed_radio.clone();
                            embed_radio.set_active(true);
                        } else {
                            println!("Cannot load subtitle: No video file loaded. Load video first.");
                        }

                    } else if is_audio_file(&path_lower) {
                        let has_video = if let Ok(app_ref) = app_clone.try_borrow() {
                            if let Ok(state_ref) = app_ref.state.try_borrow() {
                                state_ref.input_file.as_ref().map_or(false, |file| !file.is_empty())
                            } else {
                                false
                            }
                        } else {
                            false
                        };

                        if has_video {
                            println!("Double-click: Loading audio file: {}", path_str);
                            app_clone.borrow_mut().set_external_audio_file(path_str);
                            let main_stack = app_clone.borrow().main_stack.clone();
                            main_stack.set_visible_child_name("processing");
                            let advanced_radio = app_clone.borrow().advanced_radio.clone();
                            advanced_radio.set_active(true);
                        } else {
                            println!("Cannot load audio: No video file loaded. Load video first.");
                        }
                    }
                }
            }
        }
    });

    scroll.set_child(Some(&list_view));

    // Setup context menu on right-click
    let context_menu = create_file_context_menu();
    context_menu.set_parent(&scroll);

    setup_file_context_actions(&context_menu, &selection_model, &list_store, current_path.clone(), app_instance.clone());

    let gesture_right_click = gtk4::GestureClick::new();
    gesture_right_click.set_button(3);

    let context_menu_clone = context_menu.clone();
    let selection_model_for_right_click = selection_model.clone();
    gesture_right_click.connect_pressed(move |gesture, n_press, x, y| {
        if n_press == 1 {
            let rect = gdk::Rectangle::new(x as i32, y as i32, 1, 1);
            context_menu_clone.set_pointing_to(Some(&rect));

            // Try to find which row was clicked using pick
            if let Some(widget) = gesture.widget() {
                if let Some(picked) = widget.pick(x, y, gtk4::PickFlags::DEFAULT) {
                    // Walk up to find a widget with position data or ListItem
                    let mut current = Some(picked);
                    let mut found_position = false;
                    while let Some(w) = current {
                        // Try to find position by iterating list store items
                        // The ListView assigns positions implicitly
                        if w.type_().name() == "GtkColumnViewRowWidget" || w.type_().name() == "GtkListItemWidget" {
                            // Found a list item widget - try to determine position
                            // Use allocation to calculate approximate position
                            found_position = true;
                            break;
                        }
                        current = w.parent();
                    }

                    if !found_position {
                        // Clicked on empty space - unselect
                        selection_model_for_right_click.set_selected(gtk4::INVALID_LIST_POSITION);
                        println!("Context menu opened on empty space at ({}, {})", x, y);
                    }
                }
            }

            context_menu_clone.popup();
        }
    });

    list_view.add_controller(gesture_right_click);

    // Setup keyboard shortcuts
    let key_controller = gtk4::EventControllerKey::new();
    let selection_model_key = selection_model.clone();
    let list_store_key = list_store.clone();
    let app_clone_key = app_instance.clone();
    let current_path_clone_key = current_path.clone();
    let update_breadcrumb_clone_key = update_breadcrumb.clone();
    let start_monitor_key = start_monitor.clone();

    key_controller.connect_key_pressed(move |_, key, _code, modifiers| {
        match (key, modifiers) {
            // Ctrl+C - Copy
            (gtk4::gdk::Key::c, gtk4::gdk::ModifierType::CONTROL_MASK) => {
                let pos = selection_model_key.selected();
                if let Some(item) = list_store_key.item(pos) {
                    if let Some(entry) = item.downcast_ref::<FileEntry>() {
                        let file_path = entry.full_path();
                        let file_name = entry.filename();
                        if let Ok(app_ref) = app_clone_key.try_borrow_mut() {
                            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                                state_ref.clipboard_file_path = Some(file_path.clone());
                                state_ref.clipboard_operation = ClipboardOperation::Copy;
                            }
                        }
                        println!("Ctrl+C: Copied file: {} ({})", file_name, file_path);
                    }
                }

                let provider = gtk4::CssProvider::new();
                provider.load_from_data(
                    "
                    listview:focus {
                        outline: none;
                        box-shadow: none;
                    }
                ",
                );

                gtk4::style_context_add_provider_for_display(
                    &gdk::Display::default().unwrap(),
                    &provider,
                    gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );

                return glib::Propagation::Stop;
            },

            // Ctrl+X - Cut
            (gtk4::gdk::Key::x, gtk4::gdk::ModifierType::CONTROL_MASK) => {
                let pos = selection_model_key.selected();
                if let Some(item) = list_store_key.item(pos) {
                    if let Some(entry) = item.downcast_ref::<FileEntry>() {
                        let file_path = entry.full_path();
                        let file_name = entry.filename();
                        if let Ok(app_ref) = app_clone_key.try_borrow_mut() {
                            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                                state_ref.clipboard_file_path = Some(file_path.clone());
                                state_ref.clipboard_operation = ClipboardOperation::Cut;
                            }
                        }
                        println!("Ctrl+X: Cut file: {} ({})", file_name, file_path);
                    }
                }

                let provider = gtk4::CssProvider::new();
                provider.load_from_data(
                    "
                    listview:focus {
                        outline: none;
                        box-shadow: none;
                    }
                ",
                );

                gtk4::style_context_add_provider_for_display(
                    &gdk::Display::default().unwrap(),
                    &provider,
                    gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );

                return glib::Propagation::Stop;
            },

            // Ctrl+V - Paste
            (gtk4::gdk::Key::v, gtk4::gdk::ModifierType::CONTROL_MASK) => {
                let dest_path = current_path_clone_key.borrow();
                if let Ok(app_ref) = app_clone_key.try_borrow() {
                    if let Ok(state_ref) = app_ref.state.try_borrow() {
                        if let Some(source_file) = &state_ref.clipboard_file_path {
                            if state_ref.clipboard_operation != ClipboardOperation::None {
                                println!("Pasting: {} to: {:?}", source_file, dest_path);
                                perform_file_operation(
                                    source_file,
                                    &dest_path,
                                    &state_ref.clipboard_operation,
                                    list_store_key.clone()
                                );
                            }
                        }
                    }
                }

                let provider = gtk4::CssProvider::new();
                provider.load_from_data(
                    "
                    listview:focus {
                        outline: none;
                        box-shadow: none;
                    }
                ",
                );

                gtk4::style_context_add_provider_for_display(
                    &gdk::Display::default().unwrap(),
                    &provider,
                    gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );

                return glib::Propagation::Stop;
            },

            // Delete - Delete file
            (gtk4::gdk::Key::Delete, _) => {
                let pos = selection_model_key.selected();
                if let Some(item) = list_store_key.item(pos) {
                    if let Some(entry) = item.downcast_ref::<FileEntry>() {
                        let file_path = entry.full_path();
                        let file_name = entry.filename();
                        let current_dir = current_path_clone_key.borrow().clone();
                        show_delete_confirmation(&file_name, &file_path, list_store_key.clone(), &current_dir, app_clone_key.clone());
                    }
                }
                return glib::Propagation::Stop;
            },

            // Escape - Go up one level
                (gtk4::gdk::Key::Escape, _) => {
                    let (parent_path, current_folder_name) = {
                        let current_dir = current_path_clone_key.borrow();
                        if let Some(parent_dir) = current_dir.parent() {
                            if parent_dir != current_dir.as_path() {
                                let folder_name = current_dir
                                    .file_name()
                                    .map(|name| name.to_string_lossy().to_string());
                                (Some(parent_dir.to_path_buf()), folder_name)
                            } else {
                                (None, None)
                            }
                        } else {
                            (None, None)
                        }
                    };

                    if let Some(parent_dir) = parent_path {
                        *current_path_clone_key.borrow_mut() = parent_dir.clone();
                        load_directory(&list_store_key, &parent_dir);
                        update_breadcrumb_clone_key();
                        start_monitor_key();

                        if let Some(folder_name) = current_folder_name {
                            let sel_clone = selection_model_key.clone();
                            let ls_clone = list_store_key.clone();
                            gtk4::glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
                                select_item_by_name(&sel_clone, &ls_clone, &folder_name);
                                gtk4::glib::ControlFlow::Break
                            });
                        }

                        println!("Escape: Navigated up to parent directory");
                    }
                    return glib::Propagation::Stop;
                },

            // F2 - Rename
            (gtk4::gdk::Key::F2, _) => {
                let pos = selection_model_key.selected();
                if let Some(item) = list_store_key.item(pos) {
                    if let Some(entry) = item.downcast_ref::<FileEntry>() {
                        let file_path = entry.full_path();
                        let file_name = entry.filename();
                        let current_dir = current_path_clone_key.borrow().clone();
                        show_rename_dialog(&file_name, &file_path, list_store_key.clone(), &current_dir, app_clone_key.clone());
                    }
                }
                return glib::Propagation::Stop;
            },

            _ => glib::Propagation::Proceed,
        }
    });

    list_view.add_controller(key_controller);


    let update_fn = {
        let update_breadcrumb_clone = update_breadcrumb.clone();
        Rc::new(move || {
            update_breadcrumb_clone();
        })
    };

    (scroll, current_path, list_store, update_fn, start_monitor)
}

pub fn load_directory(list_store: &gio::ListStore, path: &Path) {
    list_store.remove_all();

    println!("Loading directory: {:?}", path);

    // Add parent directory entry if not at root
    if path.parent().is_some() {
        list_store.append(&FileEntry::new(
            "go-up-symbolic",
            "..",
            &path.parent().unwrap().to_string_lossy(),
            "Parent",
            true,
        ));
    }

    // Read directory
    if let Ok(entries) = fs::read_dir(path) {
        let mut dir_entries = Vec::new();
        let mut file_entries = Vec::new();

        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();

            // Skip hidden files
            if name.starts_with('.') {
                continue;
            }

            let metadata = entry.metadata().ok();
            let is_dir = metadata.as_ref().map(|m| m.is_dir()).unwrap_or(false);

            if is_dir {
                dir_entries.push((name, path));
            } else if is_video_or_subtitle(&name) {
                file_entries.push((name, path, metadata));
            }
        }

        // Sort directories and files
        dir_entries.sort_by(|a, b| a.0.cmp(&b.0));
        file_entries.sort_by(|a, b| a.0.cmp(&b.0));

        println!("Loaded {} directories and {} files", dir_entries.len(), file_entries.len());

        // Add directories first
        for (name, path) in dir_entries {
            list_store.append(&FileEntry::new(
                "folder-symbolic",
                &name,
                &path.to_string_lossy(),
                "Folder",
                true,
            ));
        }

        // Add files
        for (name, path, metadata) in file_entries {
            let icon = get_file_icon(&name);
            let size = metadata
                .map(|m| format_size(m.len()))
                .unwrap_or_else(|| String::new());

            list_store.append(&FileEntry::new(
                icon,
                &name,
                &path.to_string_lossy(),
                &size,
                false,
            ));
        }
    } else {
        println!("Failed to read directory: {:?}", path);
    }
}

fn is_video_or_subtitle(filename: &str) -> bool {
    let lower = filename.to_lowercase();

    // Video formats (containers)
    let is_video = lower.ends_with(".mkv") || lower.ends_with(".mp4") ||
        lower.ends_with(".avi") || lower.ends_with(".mov") ||
        lower.ends_with(".webm") || lower.ends_with(".m4v") ||
        lower.ends_with(".flv") || lower.ends_with(".wmv") ||
        lower.ends_with(".mpg") || lower.ends_with(".mpeg") ||
        lower.ends_with(".m2ts") || lower.ends_with(".ts") ||
        lower.ends_with(".vob") || lower.ends_with(".ogv");

    // Raw video streams
    let is_raw_video = lower.ends_with(".h264") || lower.ends_with(".h265") ||
        lower.ends_with(".hevc") || lower.ends_with(".ivf") ||
        lower.ends_with(".m4v") || lower.ends_with(".m2v");

    // Audio formats
    let is_audio = lower.ends_with(".aac") || lower.ends_with(".ac3") ||
        lower.ends_with(".eac3") || lower.ends_with(".dts") ||
        lower.ends_with(".mp3") || lower.ends_with(".opus") ||
        lower.ends_with(".ogg") || lower.ends_with(".flac") ||
        lower.ends_with(".wav") || lower.ends_with(".m4a") ||
        lower.ends_with(".wma") || lower.ends_with(".ape") ||
        lower.ends_with(".truehd");

    // Subtitle formats
    let is_subtitle = lower.ends_with(".srt") || lower.ends_with(".ass") ||
        lower.ends_with(".ssa") || lower.ends_with(".sub") ||
        lower.ends_with(".vtt") || lower.ends_with(".sup") ||
        lower.ends_with(".idx");

    is_video || is_raw_video || is_audio || is_subtitle
}

fn get_file_icon(filename: &str) -> &'static str {
    let lower = filename.to_lowercase();

    // Video icons
    if lower.ends_with(".mkv") || lower.ends_with(".mp4") ||
       lower.ends_with(".avi") || lower.ends_with(".mov") ||
       lower.ends_with(".webm") || lower.ends_with(".m4v") ||
       lower.ends_with(".flv") || lower.ends_with(".wmv") ||
       lower.ends_with(".mpg") || lower.ends_with(".mpeg") ||
       lower.ends_with(".m2ts") || lower.ends_with(".ts") ||
       lower.ends_with(".vob") || lower.ends_with(".ogv") ||
       lower.ends_with(".h264") || lower.ends_with(".h265") ||
       lower.ends_with(".hevc") || lower.ends_with(".ivf") ||
       lower.ends_with(".m2v") {
        "video-x-generic-symbolic"
    }
    // Audio icons
    else if lower.ends_with(".aac") || lower.ends_with(".ac3") ||
            lower.ends_with(".eac3") || lower.ends_with(".dts") ||
            lower.ends_with(".mp3") || lower.ends_with(".opus") ||
            lower.ends_with(".ogg") || lower.ends_with(".flac") ||
            lower.ends_with(".wav") || lower.ends_with(".m4a") ||
            lower.ends_with(".wma") || lower.ends_with(".ape") ||
            lower.ends_with(".truehd") {
        "audio-x-generic-symbolic"
    }
    // Subtitle icons
    else if lower.ends_with(".srt") || lower.ends_with(".ass") ||
            lower.ends_with(".ssa") || lower.ends_with(".sub") ||
            lower.ends_with(".vtt") || lower.ends_with(".sup") ||
            lower.ends_with(".idx") {
        "text-x-generic-symbolic"
    }
    // Default
    else {
        "text-x-generic-symbolic"
    }
}

fn format_size(size: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if size >= GB {
        format!("{:.1} GB", size as f64 / GB as f64)
    } else if size >= MB {
        format!("{:.1} MB", size as f64 / MB as f64)
    } else if size >= KB {
        format!("{:.1} KB", size as f64 / KB as f64)
    } else {
        format!("{} B", size)
    }
}

    fn get_fallback_initial_path() -> PathBuf {
        let hardcoded_path = PathBuf::from("/run/media/milos/Red_Book/Radno");
        if hardcoded_path.exists() {
            println!("Using hardcoded fallback: {}", hardcoded_path.display());
            return hardcoded_path;
        }

        if let Some(videos_dir) = dirs::video_dir() {
            if videos_dir.exists() {
                println!("Using Videos folder: {}", videos_dir.display());
                return videos_dir;
            }
        }

        if let Some(home_dir) = dirs::home_dir() {
            if home_dir.exists() {
                println!("Using Home folder: {}", home_dir.display());
                return home_dir;
            }
        }

        println!("Using root folder as last resort");
        PathBuf::from("/")
    }

    fn perform_file_operation(
        source_file: &str,
        dest_dir: &Path,
        operation: &ClipboardOperation,
        list_store: gio::ListStore
    ) {
        use std::fs;

        let source_path = Path::new(source_file);
        if !source_path.exists() {
            println!("Source file doesn't exist: {}", source_file);
            return;
        }

        let file_name = source_path.file_name().unwrap().to_string_lossy();
        let mut dest_path = dest_dir.join(&*file_name);

        if dest_path.exists() {
            dest_path = get_unique_filename(&dest_path);
            println!("File exists, using: {}", dest_path.display());
        }

        match operation {
            ClipboardOperation::Copy => {
                match fs::copy(source_path, &dest_path) {
                    Ok(_) => {
                        println!("File copied: {} -> {}", source_file, dest_path.display());
                        load_directory(&list_store, dest_dir);
                    },
                    Err(e) => println!("Copy failed: {}", e)
                }
            },
            ClipboardOperation::Cut => {
                if source_path.parent() == Some(dest_dir) {
                    println!("Cannot cut file to same directory");
                    return;
                }

                match fs::rename(source_path, &dest_path) {
                    Ok(_) => {
                        println!("File moved: {} -> {}", source_file, dest_path.display());
                        load_directory(&list_store, dest_dir);
                    },
                    Err(e) => println!("Move failed: {}", e)
                }
            },
            _ => {}
        }
    }

    fn get_unique_filename(original_path: &Path) -> PathBuf {
        let parent = original_path.parent().unwrap();
        let file_name = original_path.file_stem().unwrap().to_string_lossy();
        let extension = original_path.extension()
            .map(|ext| format!(".{}", ext.to_string_lossy()))
            .unwrap_or_default();

        let mut counter = 1;
        loop {
            let new_name = format!("{} ({}){}", file_name, counter, extension);
            let new_path = parent.join(new_name);

            if !new_path.exists() {
                return new_path;
            }
            counter += 1;
        }
    }

    fn show_delete_confirmation(file_name: &str, file_path: &str, list_store: gio::ListStore, dest_dir: &Path, app_instance: Rc<RefCell<MkvProcessorApp>>) {
        let window = if let Ok(app_ref) = app_instance.try_borrow() {
            Some(app_ref.window.clone())
        } else {
            None
        };

    let dialog = adw::AlertDialog::new(Some("Delete File"), None);
    dialog.set_content_width(400);

    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, 6);

    let question_label = gtk4::Label::new(Some("Are you sure you want to delete:"));
    question_label.set_wrap(true);
    question_label.set_xalign(0.5);
    vbox.append(&question_label);

    let file_label = gtk4::Label::new(Some(file_name));
    file_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    file_label.set_max_width_chars(47);
    file_label.set_halign(gtk4::Align::Center);
    file_label.set_hexpand(true);
    vbox.append(&file_label);

    dialog.set_extra_child(Some(&vbox));

    dialog.add_response("cancel", "Cancel");
    dialog.add_response("delete", "Delete");
    dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");

    let file_path_clone = file_path.to_string();
    let dest_dir_clone = dest_dir.to_path_buf();
    dialog.connect_response(None, move |_dialog, response| {
        if response == "delete" {
            match std::fs::remove_file(&file_path_clone) {
                Ok(_) => {
                    println!("File deleted: {}", file_path_clone);
                    load_directory(&list_store, &dest_dir_clone);
                }
                Err(e) => println!("Delete failed: {}", e),
            }
        }
    });

    if let Some(ref win) = window {
        dialog.present(Some(win));
    } else {
        dialog.present(gtk4::Widget::NONE);
    }
}

    fn show_rename_dialog(current_name: &str, file_path: &str, list_store: gio::ListStore, dest_dir: &Path, app_instance: Rc<RefCell<MkvProcessorApp>>) {
    let window = if let Ok(app_ref) = app_instance.try_borrow() {
        Some(app_ref.window.clone())
    } else {
        None
    };

    let current_name = current_name.to_string();

    let dialog = adw::AlertDialog::new(Some("Rename File"), None);
    dialog.set_content_width(400);

    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, 6);

    let question_label = gtk4::Label::new(Some("Rename file:"));
    question_label.set_wrap(true);
    question_label.set_halign(gtk4::Align::Center);
    question_label.set_hexpand(true);
    vbox.append(&question_label);

    let file_label = gtk4::Label::new(Some(&current_name));
    file_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    file_label.set_max_width_chars(47);
    file_label.set_halign(gtk4::Align::Center);
    file_label.set_hexpand(true);
    vbox.append(&file_label);

    let entry = gtk4::Entry::new();
    entry.set_text(&current_name);
    let current_name_clone = current_name.clone();
    let entry_clone = entry.clone();
    gtk4::glib::timeout_add_local(std::time::Duration::from_millis(1), move || {
        if let Some(dot_index) = current_name_clone.rfind('.') {
            if dot_index > 0 {
                entry_clone.select_region(0, dot_index as i32);
            } else {
                entry_clone.select_region(0, -1);
            }
        } else {
            entry_clone.select_region(0, -1);
        }
        gtk4::glib::ControlFlow::Break
    });
    entry.set_margin_start(12);
    entry.set_margin_end(12);
    entry.set_margin_top(8);
    entry.set_margin_bottom(8);

    vbox.append(&entry);

    dialog.set_extra_child(Some(&vbox));

    dialog.add_response("cancel", "Cancel");
    dialog.add_response("rename", "Rename");
    dialog.set_default_response(Some("rename"));

    let file_path_owned = file_path.to_string();
    let dest_dir_owned = dest_dir.to_path_buf();
    let current_name_for_rename = current_name.clone();
    let entry_for_rename = entry.clone();
    let list_store_for_rename = list_store.clone();

    let do_rename = Rc::new(move || {
        let new_name = entry_for_rename.text();
        if !new_name.is_empty() && new_name != current_name_for_rename {
            let old_path = std::path::Path::new(&file_path_owned);
            let new_path = old_path.parent().unwrap().join(&*new_name);

            match std::fs::rename(&file_path_owned, &new_path) {
                Ok(_) => {
                    println!("File renamed: {} -> {}", file_path_owned, new_path.display());
                    load_directory(&list_store_for_rename, &dest_dir_owned);
                }
                Err(e) => println!("Rename failed: {}", e),
            }
        }
    });

    let do_rename_response = do_rename.clone();
    dialog.connect_response(None, move |_dialog, response| {
        if response == "rename" {
            do_rename_response();
        }
    });

    let do_rename_activate = do_rename.clone();
    let dialog_clone = dialog.clone();
    entry.connect_activate(move |_| {
        do_rename_activate();
        dialog_clone.force_close();
    });

    if let Some(ref win) = window {
        dialog.present(Some(win));
    } else {
        dialog.present(gtk4::Widget::NONE);
    }
}

fn is_video_file(filename: &str) -> bool {
    filename.ends_with(".mkv") ||
    filename.ends_with(".mp4") ||
    filename.ends_with(".avi") ||
    filename.ends_with(".mov") ||
    filename.ends_with(".webm") ||
    filename.ends_with(".m4v")
}

fn is_subtitle_file(filename: &str) -> bool {
    filename.ends_with(".srt") ||
    filename.ends_with(".ass") ||
    filename.ends_with(".ssa") ||
    filename.ends_with(".sub")
}

fn is_audio_file(filename: &str) -> bool {
    filename.ends_with(".mp3") ||
    filename.ends_with(".aac") ||
    filename.ends_with(".ac3") ||
    filename.ends_with(".flac") ||
    filename.ends_with(".wav") ||
    filename.ends_with(".ogg") ||
    filename.ends_with(".m4a") ||
    filename.ends_with(".dts") ||
    filename.ends_with(".opus") ||
    filename.ends_with(".eac3")
}

fn select_item_by_name(selection_model: &gtk4::SingleSelection, list_store: &gio::ListStore, target_name: &str) {
    let n = list_store.n_items();
    for i in 0..n {
        if let Some(item) = list_store.item(i) {
            if let Some(entry) = item.downcast_ref::<FileEntry>() {
                if entry.filename() == target_name {
                    selection_model.set_selected(i);
                    return;
                }
            }
        }
    }
}
