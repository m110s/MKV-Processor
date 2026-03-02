// sidebar/components/file_browser.rs
use gtk4::prelude::*;
use libadwaita::prelude::*;
use gtk4::{
    ScrolledWindow, PolicyType,
    TreeView, TreeStore, TreeViewColumn,
    CellRendererText, CellRendererPixbuf, glib,
    Label, PopoverMenu, TreeSelection, MenuButton, pango
};
use gtk4::{DragSource, gdk, gio};
use std::cell::RefCell;
use std::rc::Rc;
use std::path::{Path, PathBuf};
use std::fs;
use crate::app::{MkvProcessorApp, config::ConfigManager};
use crate::models::app_state::ClipboardOperation;
use libadwaita as adw;
use adw::{MessageDialog, ResponseAppearance};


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
    tree_view: &TreeView,
    tree_store: &TreeStore,
    current_path: Rc<RefCell<PathBuf>>,
    app_instance: Rc<RefCell<MkvProcessorApp>>,
) {
    // Kreiraj clone-ove na početku
    let tree_view_clone = tree_view.clone();
    let tree_view_clone2 = tree_view.clone();
    let tree_view_clone3 = tree_view.clone();
    let tree_view_clone4 = tree_view.clone();
    let app_clone = app_instance.clone();
    let app_clone_paste = app_instance.clone();
    let app_clone_cut = app_instance.clone();
    let app_clone_for_delete = app_instance.clone();
    let app_clone_for_rename = app_instance.clone();
    let current_path_clone = current_path.clone();
    let tree_store_clone = tree_store.clone();
    let current_path_clone_delete = current_path.clone();
    let current_path_clone_rename = current_path.clone();
    let tree_store_clone_delete = tree_store.clone();
    let tree_store_clone_rename = tree_store.clone();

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
                            tree_store_clone.clone()
                        );
                    }
                }
            }
        }
    });

    // Copy handler - SAMO OVAJ, ukloni duplikat
    copy_action.connect_activate(move |_, _| {
        let selection = tree_view_clone.selection();
        if let Some((model, iter)) = selection.selected() {
            let path_value = model.get_value(&iter, 2);
            let name_value = model.get_value(&iter, 1);
            if let (Ok(file_path), Ok(file_name)) = (path_value.get::<String>(), name_value.get::<String>()) {
                if let Ok(mut app_ref) = app_clone.try_borrow_mut() {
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
        // Enable paste posle uspešnog copy
        paste_action_clone1.set_enabled(true);
        println!("Paste enabled after copy");
    });

        // Cut handler
        cut_action.connect_activate(move |_, _| {
            let selection = tree_view_clone2.selection();
            if let Some((model, iter)) = selection.selected() {
                let path_value = model.get_value(&iter, 2);
                let name_value = model.get_value(&iter, 1);
                if let (Ok(file_path), Ok(file_name)) = (path_value.get::<String>(), name_value.get::<String>()) {

                    // Zapamti cut operaciju - NE BRIŠI ODMAH
                    if let Ok(mut app_ref) = app_clone_cut.try_borrow_mut() {
                        if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                            state_ref.clipboard_file_path = Some(file_path.clone());
                            state_ref.clipboard_operation = ClipboardOperation::Cut;
                        }
                    }

                    println!("Cut file: {} ({})", file_name, file_path);
                    println!("File marked for cutting - will be moved on paste");
                }
            }
            // Enable paste posle uspešnog cut
            paste_action_clone2.set_enabled(true);
            println!("Paste enabled after cut");
        });

        // Rename handler
        rename_action.connect_activate(move |_, _| {
            let selection = tree_view_clone3.selection();
            if let Some((model, iter)) = selection.selected() {
                let path_value = model.get_value(&iter, 2);
                let name_value = model.get_value(&iter, 1);
                if let (Ok(file_path), Ok(file_name)) = (path_value.get::<String>(), name_value.get::<String>()) {
                    let current_dir = current_path_clone_rename.borrow().clone();
                    show_rename_dialog(&file_name, &file_path, tree_store_clone_rename.clone(), &current_dir, app_clone_for_rename.clone());
                }
            }
        });

        delete_action.connect_activate(move |_, _| {
            let selection = tree_view_clone4.selection();
            if let Some((model, iter)) = selection.selected() {
                let path_value = model.get_value(&iter, 2);
                let name_value = model.get_value(&iter, 1);
                if let (Ok(file_path), Ok(file_name)) = (path_value.get::<String>(), name_value.get::<String>()) {
                    let current_dir = current_path_clone_delete.borrow().clone();
                    show_delete_confirmation(&file_name, &file_path, tree_store_clone_delete.clone(), &current_dir, app_clone_for_delete.clone());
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
    ) -> (ScrolledWindow, Rc<RefCell<PathBuf>>, TreeStore, Rc<dyn Fn()>) {
    let scroll = ScrolledWindow::new();
    scroll.set_policy(PolicyType::Automatic, PolicyType::Automatic);
    scroll.set_vexpand(true);

    // Create TreeStore for file system
    let tree_store = TreeStore::new(&[
        glib::Type::STRING,  // Icon name
        glib::Type::STRING,  // Filename
        glib::Type::STRING,  // Full path
        glib::Type::STRING,  // Size/Type info
        glib::Type::BOOL,    // Is directory
    ]);

    // ⭐ NOVO: Učitaj initial path iz config-a
    let initial_path = if let Some(saved_path) = ConfigManager::load_file_browser_initial_path() {
        let saved_pathbuf = PathBuf::from(saved_path);
        if saved_pathbuf.exists() {
            println!("📂 Using saved initial path: {}", saved_pathbuf.display());
            saved_pathbuf
        } else {
            println!("⚠️ Saved path doesn't exist, using fallback");
            get_fallback_initial_path()
        }
    } else {
        println!("📂 No saved initial path, using fallback");
        get_fallback_initial_path()
    };

    // Track current path
    let current_path = Rc::new(RefCell::new(initial_path.clone()));

    // Kreiraj funkciju za ažuriranje breadcrumb-a
    let update_breadcrumb = {
        let current_path_clone = current_path.clone();
        let breadcrumb_label_clone = breadcrumb_label.clone();
        move || {
            let path = current_path_clone.borrow();
            let display = if let Some(home) = dirs::home_dir() {
                if path.starts_with(&home) {
                    if let Ok(relative) = path.strip_prefix(&home) {
                        if relative.as_os_str().is_empty() {
                            "🏠 Home".to_string()
                        } else {
                            format!("🏠 Home › {}", relative.display())
                        }
                    } else {
                        format!("📁 {}", path.display())
                    }
                } else {
                    format!("📁 {}", path.display())
                }
            } else {
                format!("📁 {}", path.display())
            };

            breadcrumb_label_clone.set_text(&display);
            breadcrumb_label_clone.set_tooltip_text(Some(&display));
        }
    };

    // SADA možete kreirati Rc wrapper za update_breadcrumb
    let update_breadcrumb = Rc::new(update_breadcrumb);

    // Create TreeView
    let tree_view = TreeView::with_model(&tree_store);
    tree_view.set_headers_visible(false);
    tree_view.set_enable_search(false);
    tree_view.add_css_class("navigation-sidebar");
    tree_view.set_show_expanders(false);
    tree_view.set_margin_start(8);
    tree_view.set_margin_end(8);

    // Icon column
    let icon_renderer = CellRendererPixbuf::new();
    let icon_column = TreeViewColumn::new();
    icon_column.pack_start(&icon_renderer, false);
    icon_column.add_attribute(&icon_renderer, "icon-name", 0);
    tree_view.append_column(&icon_column);

    // Name column
    let name_renderer = CellRendererText::new();
    name_renderer.set_ellipsize(gtk4::pango::EllipsizeMode::End);

    name_renderer.set_property("ypad", 6u32);  // Vertikalni padding
    name_renderer.set_property("xpad", 4u32);  // Horizontalni padding

    let name_column = TreeViewColumn::new();
    name_column.set_expand(true);
    name_column.pack_start(&name_renderer, true);
    name_column.add_attribute(&name_renderer, "text", 1);
    tree_view.append_column(&name_column);

    // Size/Info column - BEZ add_css_class
    let info_renderer = CellRendererText::new();
    info_renderer.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    let info_column = TreeViewColumn::new();
    info_column.pack_end(&info_renderer, false);
    info_column.add_attribute(&info_renderer, "text", 3);
    info_column.set_fixed_width(47);        // ⭐ Fiksna širina 50px
    info_column.set_sizing(gtk4::TreeViewColumnSizing::Fixed); // ⭐ Fixed sizing
    tree_view.append_column(&info_column);

    // Load initial directory and update current_path
    *current_path.borrow_mut() = initial_path.clone();
    load_directory(&tree_store, &initial_path);
    update_breadcrumb();

    // Handle double-click
    let tree_store_clone = tree_store.clone();
    let app_clone = app_instance.clone();
    let current_path_clone = current_path.clone();
    let update_breadcrumb_clone = update_breadcrumb.clone();

    tree_view.connect_row_activated(move |tree_view_param, path, _| {
        if let Some(iter) = tree_store_clone.iter(path) {
            let is_dir_value = tree_store_clone.get_value(&iter, 4);
            let path_value = tree_store_clone.get_value(&iter, 2);
            let name_value = tree_store_clone.get_value(&iter, 1);

            if let (Ok(is_dir), Ok(path_str), Ok(file_name)) = (
                is_dir_value.get::<bool>(),
                path_value.get::<String>(),
                name_value.get::<String>()
            ) {
                if is_dir {
                    // NOVO: Za parent directory ("..") - zapamti trenutni folder
                    if file_name == ".." {
                        let current_folder_name = current_path_clone.borrow()
                            .file_name()
                            .map(|name| name.to_string_lossy().to_string());

                        load_directory(&tree_store_clone, &PathBuf::from(path_str.clone()));
                        *current_path_clone.borrow_mut() = PathBuf::from(path_str);
                        update_breadcrumb_clone();

                        // Selektuj prethodni folder
                        if let Some(folder_name) = current_folder_name {
                            select_item_by_name(tree_view_param, &tree_store_clone, &folder_name);
                        }
                    } else {
                        // Obična navigacija u subdirektorij
                        load_directory(&tree_store_clone, &PathBuf::from(path_str.clone()));
                        *current_path_clone.borrow_mut() = PathBuf::from(path_str);
                        update_breadcrumb_clone();
                    }
                } else {
                    // NOVO: File loading logika (postojeći kod ostaje isti)
                    let path_lower = path_str.to_lowercase();

                    if is_video_file(&path_lower) {
                        // Učitaj video file u glavnu aplikaciju
                        println!("Double-click: Loading video file: {}", path_str);
                        app_clone.borrow_mut().load_video_file(path_str);

                        // Prebaci na main window (processing page)
                        let main_stack = app_clone.borrow().main_stack.clone();
                        main_stack.set_visible_child_name("processing");

                    } else if is_subtitle_file(&path_lower) {
                        // PRVO: Proveri da li postoji učitan video fajl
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
                            // Video postoji - učitaj subtitle i aktiviraj remux+srt mod
                            println!("Double-click: Loading subtitle file: {}", path_str);
                            app_clone.borrow_mut().set_srt_file(path_str);

                            // Prebaci na processing view
                            let main_stack = app_clone.borrow().main_stack.clone();
                            main_stack.set_visible_child_name("processing");

                            // NOVO: Aktiviraj embed_srt mod programski
                            let embed_radio = app_clone.borrow().embed_radio.clone();
                            embed_radio.set_active(true); // Ovo će pokrenuti connect_toggled handler
                        } else {
                            // Nema video - blokiraj učitavanje SRT-a
                            println!("Cannot load subtitle: No video file loaded. Load video first.");
                        }

                    } else if is_audio_file(&path_lower) {
                        // PRVO: Proveri da li postoji učitan video fajl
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
                            // Video postoji - učitaj audio i aktiviraj advanced mod
                            println!("Double-click: Loading audio file: {}", path_str);
                            app_clone.borrow_mut().set_external_audio_file(path_str);

                            // Prebaci na processing view
                            let main_stack = app_clone.borrow().main_stack.clone();
                            main_stack.set_visible_child_name("processing");

                            // NOVO: Aktiviraj advanced mod programski
                            let advanced_radio = app_clone.borrow().advanced_radio.clone();
                            advanced_radio.set_active(true);
                        } else {
                            // Nema video - blokiraj učitavanje audio-a
                            println!("Cannot load audio: No video file loaded. Load video first.");
                        }
                    }
                }
            }
        }
    });

    // Omogući tooltips
    tree_view.set_has_tooltip(true);

    // Postavi tooltip callback
    tree_view.connect_query_tooltip(move |tree, x, y, keyboard_mode, tooltip| {
        if let Some((Some(path), ..)) = tree.path_at_pos(x, y) {
            if let Some(model) = tree.model() {
                if let Some(iter) = model.iter(&path) {
                    let name_value = model.get_value(&iter, 1);
                    let size_value = model.get_value(&iter, 3);
                    let is_dir_value = model.get_value(&iter, 4);

                    if let (Ok(name), Ok(size), Ok(is_dir)) = (
                        name_value.get::<String>(),
                        size_value.get::<String>(),
                        is_dir_value.get::<bool>()
                    ) {
                        if is_dir {
                            // ⭐ Tooltip za foldere - samo puno ime
                            tooltip.set_text(Some(&name));
                            return true;
                        } else if !size.is_empty() && size != "Parent" {
                            // ⭐ Tooltip za fajlove - ime + size
                            tooltip.set_text(Some(&format!("{}\n\nSize: {}", name, size)));
                            return true;
                        }
                    }
                }
            }
        }
        false
    });

    scroll.set_child(Some(&tree_view));

    // NOVO: Setup context menu na right-click
    let context_menu = create_file_context_menu();

    // ⭐ KLJUČNO: Postavi parent na SCROLL, ne na tree_view!
    context_menu.set_parent(&scroll);

    // Setup context menu actions
    setup_file_context_actions(&context_menu, &tree_view, &tree_store, current_path.clone(), app_instance.clone());

    let gesture_right_click = gtk4::GestureClick::new();
    gesture_right_click.set_button(3);

    let context_menu_clone = context_menu.clone();
    // POSTOJEĆI gesture handler
    gesture_right_click.connect_pressed(move |gesture, n_press, x, y| {
        if n_press == 1 {
            if let Some(widget) = gesture.widget() {
                if let Some(tree_view) = widget.downcast_ref::<TreeView>() {
                    let rect = gdk::Rectangle::new(x as i32, y as i32, 1, 1);
                    context_menu_clone.set_pointing_to(Some(&rect));

                    // Proveri da li je kliknuto na red ili prazno
                    if let Some((Some(path), ..)) = tree_view.path_at_pos(x as i32, y as i32) {
                        // Klik na red - selektuj red
                        tree_view.selection().select_path(&path);
                        println!("Context menu opened on row at ({}, {})", x, y);
                    } else {
                        // Klik na prazno - očisti selekciju
                        tree_view.selection().unselect_all();
                        println!("Context menu opened on empty space at ({}, {})", x, y);
                    }
                    context_menu_clone.popup();
                }
            }
        }
    });

    tree_view.add_controller(gesture_right_click);

    // Setup keyboard shortcuts
    let key_controller = gtk4::EventControllerKey::new();
    let tree_view_clone_key = tree_view.clone();
    let app_clone_key = app_instance.clone();
    let current_path_clone_key = current_path.clone();
    let tree_store_clone_key = tree_store.clone();
    let update_breadcrumb_clone_key = update_breadcrumb.clone();

    key_controller.connect_key_pressed(move |_, key, _code, modifiers| {
        match (key, modifiers) {
            // Ctrl+C - Copy
            (gtk4::gdk::Key::c, gtk4::gdk::ModifierType::CONTROL_MASK) => {
                if let Some((model, iter)) = tree_view_clone_key.selection().selected() {
                    let path_value = model.get_value(&iter, 2);
                    let name_value = model.get_value(&iter, 1);
                    if let (Ok(file_path), Ok(file_name)) = (path_value.get::<String>(), name_value.get::<String>()) {
                        if let Ok(mut app_ref) = app_clone_key.try_borrow_mut() {
                            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                                state_ref.clipboard_file_path = Some(file_path.clone());
                                state_ref.clipboard_operation = ClipboardOperation::Copy;
                            }
                        }
                        println!("Ctrl+C: Copied file: {} ({})", file_name, file_path);
                    }
                }

                // 👇 CSS bez unwrap i bez b""
                let provider = gtk4::CssProvider::new();
                provider.load_from_data(
                    "
                    treeview:focus {
                        outline: none;
                        box-shadow: none;
                    }
                ",
                );

                gtk4::StyleContext::add_provider_for_display(
                    &gdk::Display::default().unwrap(),
                    &provider,
                    gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );

                return glib::Propagation::Stop;
            },



            // Ctrl+X - Cut
            (gtk4::gdk::Key::x, gtk4::gdk::ModifierType::CONTROL_MASK) => {
                if let Some((model, iter)) = tree_view_clone_key.selection().selected() {
                    let path_value = model.get_value(&iter, 2);
                    let name_value = model.get_value(&iter, 1);
                    if let (Ok(file_path), Ok(file_name)) = (path_value.get::<String>(), name_value.get::<String>()) {
                        if let Ok(mut app_ref) = app_clone_key.try_borrow_mut() {
                            if let Ok(mut state_ref) = app_ref.state.try_borrow_mut() {
                                state_ref.clipboard_file_path = Some(file_path.clone());
                                state_ref.clipboard_operation = ClipboardOperation::Cut;
                            }
                        }
                        println!("Ctrl+X: Cut file: {} ({})", file_name, file_path);
                    }
                }

                // 👇 CSS da ukloni border na fokus
                let provider = gtk4::CssProvider::new();
                provider.load_from_data(
                    "
                    treeview:focus {
                        outline: none;
                        box-shadow: none;
                    }
                ",
                );

                gtk4::StyleContext::add_provider_for_display(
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
                                    tree_store_clone_key.clone()
                                );
                            }
                        }
                    }
                }

                // CSS da ukloni plavi border na fokusu
                let provider = gtk4::CssProvider::new();
                provider.load_from_data(
                    "
                    treeview:focus {
                        outline: none;
                        box-shadow: none;
                    }
                ",
                );

                gtk4::StyleContext::add_provider_for_display(
                    &gdk::Display::default().unwrap(),
                    &provider,
                    gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );

                return glib::Propagation::Stop;
            },

            // Delete - Delete file
            (gtk4::gdk::Key::Delete, _) => {
                if let Some((model, iter)) = tree_view_clone_key.selection().selected() {
                    let path_value = model.get_value(&iter, 2);
                    let name_value = model.get_value(&iter, 1);
                    if let (Ok(file_path), Ok(file_name)) = (path_value.get::<String>(), name_value.get::<String>()) {
                        let current_dir = current_path_clone_key.borrow().clone();
                        show_delete_confirmation(&file_name, &file_path, tree_store_clone_key.clone(), &current_dir, app_clone_key.clone());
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
                        // Sada je sigurno da uradiš mut borrow
                        *current_path_clone_key.borrow_mut() = parent_dir.clone();
                        load_directory(&tree_store_clone_key, &parent_dir);
                        update_breadcrumb_clone_key();

                        // Selektuj folder iz kojeg smo izašli
                        if let Some(folder_name) = current_folder_name {
                            let tree_view_clone_esc = tree_view_clone_key.clone();
                            let tree_store_clone_esc = tree_store_clone_key.clone();
                            gtk4::glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
                                select_item_by_name(&tree_view_clone_esc, &tree_store_clone_esc, &folder_name);
                                gtk4::glib::ControlFlow::Break
                            });
                        }

                        println!("Escape: Navigated up to parent directory");
                    }
                    return glib::Propagation::Stop;
                },

            // F2 - Rename
            (gtk4::gdk::Key::F2, _) => {
                if let Some((model, iter)) = tree_view_clone_key.selection().selected() {
                    let path_value = model.get_value(&iter, 2);
                    let name_value = model.get_value(&iter, 1);
                    if let (Ok(file_path), Ok(file_name)) = (path_value.get::<String>(), name_value.get::<String>()) {
                        let current_dir = current_path_clone_key.borrow().clone();
                        show_rename_dialog(&file_name, &file_path, tree_store_clone_key.clone(), &current_dir, app_clone_key.clone());
                    }
                }
                return glib::Propagation::Stop;
            },

            _ => glib::Propagation::Proceed,
        }
    });

    tree_view.add_controller(key_controller);

    // Setup drag source
    let drag_source = DragSource::new();
    drag_source.set_actions(gdk::DragAction::COPY);

    let tree_store_for_drag = tree_store.clone();
    drag_source.connect_prepare(move |source, x, y| {
        if let Some(widget) = source.widget() {
            if let Ok(tree_view) = widget.downcast::<TreeView>() {
                if let Some((Some(path), ..)) = tree_view.path_at_pos(x as i32, y as i32) {
                    if let Some(iter) = tree_store_for_drag.iter(&path) {
                        let path_value = tree_store_for_drag.get_value(&iter, 2);
                        let is_dir_value = tree_store_for_drag.get_value(&iter, 4);

                        if let (Ok(file_path), Ok(is_dir)) = (path_value.get::<String>(), is_dir_value.get::<bool>()) {
                            if !is_dir && !file_path.is_empty() {
                                println!("🎯 Dragging file: {}", file_path);
                                // Kreiraj gio::File umesto string
                                let file = gio::File::for_path(&file_path);
                                return Some(gdk::ContentProvider::for_value(&file.to_value()));
                            }
                        }
                    }
                }
            }
        }
        None
    });

    drag_source.connect_drag_begin(|_, _| {
        println!("🎯 Drag started from file browser");
    });

    tree_view.add_controller(drag_source);

    let update_fn = {
        let update_breadcrumb_clone = update_breadcrumb.clone();
        Rc::new(move || {
            update_breadcrumb_clone();
        })
    };

    (scroll, current_path, tree_store, update_fn)
}

pub fn load_directory(tree_store: &TreeStore, path: &Path) {
    tree_store.clear();

    println!("📁 Loading directory: {:?}", path);

    // Add parent directory entry if not at root
    if path.parent().is_some() {
        let iter = tree_store.append(None);
        tree_store.set(&iter, &[
            (0, &"go-up-symbolic"),
            (1, &".."),
            (2, &path.parent().unwrap().to_string_lossy().to_string()),
            (3, &"Parent"),
            (4, &true),
        ]);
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

        println!("📊 Loaded {} directories and {} files", dir_entries.len(), file_entries.len());
        // Add directories first
        for (name, path) in dir_entries {
            let iter = tree_store.append(None);
            tree_store.set(&iter, &[
                (0, &"folder-symbolic"), // Promenjena ikona
                (1, &name),
                (2, &path.to_string_lossy().to_string()),
                (3, &"Folder"),
                (4, &true),
            ]);
            }

        // Add files
        for (name, path, metadata) in file_entries {
            let icon = get_file_icon(&name);
            let size = metadata
                .map(|m| format_size(m.len()))
                .unwrap_or_else(|| String::new());

            let iter = tree_store.append(None);
            tree_store.set(&iter, &[
                (0, &icon),
                (1, &name),
                (2, &path.to_string_lossy().to_string()),
                (3, &size),
                (4, &false),
            ]);
        }
    } else {
        println!("❌ Failed to read directory: {:?}", path);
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
    // Prvo pokušaj hardkodovani path (stari behavior)
        let hardcoded_path = PathBuf::from("/run/media/milos/Red_Book/Radno");
        if hardcoded_path.exists() {
            println!("📂 Using hardcoded fallback: {}", hardcoded_path.display());
            return hardcoded_path;
        }

        // Zatim pokušaj Videos folder
        if let Some(videos_dir) = dirs::video_dir() {
            if videos_dir.exists() {
                println!("📂 Using Videos folder: {}", videos_dir.display());
                return videos_dir;
            }
        }

        // Zatim Home folder
        if let Some(home_dir) = dirs::home_dir() {
            if home_dir.exists() {
                println!("📂 Using Home folder: {}", home_dir.display());
                return home_dir;
            }
        }

        // Konačno, root
        println!("📂 Using root folder as last resort");
        PathBuf::from("/")
    }

    fn perform_file_operation(
        source_file: &str,
        dest_dir: &Path,
        operation: &ClipboardOperation,
        tree_store: TreeStore
    ) {
        use std::fs;

        let source_path = Path::new(source_file);
        if !source_path.exists() {
            println!("❌ Source file doesn't exist: {}", source_file);
            return;
        }

        let file_name = source_path.file_name().unwrap().to_string_lossy();
        let mut dest_path = dest_dir.join(&*file_name);

        // Check if destination exists and create unique name
        if dest_path.exists() {
            dest_path = get_unique_filename(&dest_path);
            println!("🔄 File exists, using: {}", dest_path.display());
        }

        match operation {
            ClipboardOperation::Copy => {
                match fs::copy(source_path, &dest_path) {
                    Ok(_) => {
                        println!("✅ File copied: {} -> {}", source_file, dest_path.display());
                        load_directory(&tree_store, dest_dir);
                    },
                    Err(e) => println!("❌ Copy failed: {}", e)
                }
            },
            ClipboardOperation::Cut => {
                // Cut u isti folder nema smisla
                if source_path.parent() == Some(dest_dir) {
                    println!("⚠️ Cannot cut file to same directory");
                    return;
                }

                match fs::rename(source_path, &dest_path) {
                    Ok(_) => {
                        println!("✅ File moved: {} -> {}", source_file, dest_path.display());
                        load_directory(&tree_store, dest_dir);
                    },
                    Err(e) => println!("❌ Move failed: {}", e)
                }
            },
            _ => {}
        }
    }

    // Helper funkcija za kreiranje unique imena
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

    fn show_delete_confirmation(file_name: &str, file_path: &str, tree_store: TreeStore, dest_dir: &Path, app_instance: Rc<RefCell<MkvProcessorApp>>) {
        let window = if let Ok(app_ref) = app_instance.try_borrow() {
            Some(app_ref.window.clone())
        } else {
            None
        };

        // Kreiramo dijalog bez teksta u konstruktoru
    let dialog = adw::MessageDialog::new(window.as_ref(), Some("Delete File"), None);
    dialog.set_size_request(400, -1);

    // Glavni box koji ide u dialog
    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, 6);

    // Labela za pitanje
    let question_label = gtk4::Label::new(Some("Are you sure you want to delete:"));
    question_label.set_wrap(true);
    question_label.set_xalign(0.5); // levo poravnanje
    vbox.append(&question_label);

    // Labela za ime fajla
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
    dialog.connect_response(None, move |dialog, response| {
        if response == "delete" {
            match std::fs::remove_file(&file_path_clone) {
                Ok(_) => {
                    println!("File deleted: {}", file_path_clone);
                    load_directory(&tree_store, &dest_dir_clone);
                }
                Err(e) => println!("Delete failed: {}", e),
            }
        }
        dialog.close();
    });

    dialog.present();
}
    //Rename funkcija
    fn show_rename_dialog(current_name: &str, file_path: &str, tree_store: TreeStore, dest_dir: &Path, app_instance: Rc<RefCell<MkvProcessorApp>>) {
    let window = if let Ok(app_ref) = app_instance.try_borrow() {
        Some(app_ref.window.clone())
    } else {
        None
    };

    let current_name = current_name.to_string();

    // Kreiramo dijalog bez teksta u konstruktoru
    let dialog = adw::MessageDialog::new(window.as_ref(), Some("Rename File"), None);
    dialog.set_size_request(400, -1);

    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, 6);

    // Labela za pitanje
    let question_label = gtk4::Label::new(Some("Rename file:"));
    question_label.set_wrap(true);
    question_label.set_halign(gtk4::Align::Center);
    question_label.set_hexpand(true);
    vbox.append(&question_label);

    // Labela za trenutno ime fajla
    let file_label = gtk4::Label::new(Some(&current_name));
    file_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    file_label.set_max_width_chars(47);
    file_label.set_halign(gtk4::Align::Center);
    file_label.set_hexpand(true);
    vbox.append(&file_label);

    // Entry za novo ime
    let entry = gtk4::Entry::new();
    entry.set_text(&current_name);
    // NOVO: Selektuj tekst do poslednje tačke (bez ekstenzije) - sa delay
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

    let file_path_clone = file_path.to_string();
    let dest_dir_clone = dest_dir.to_path_buf();
    let entry_clone = entry.clone();
    let dialog_clone = dialog.clone();

    dialog.connect_response(None, move |dialog, response| {
        if response == "rename" {
            let new_name = entry_clone.text();
            if !new_name.is_empty() && new_name != current_name {
                let old_path = std::path::Path::new(&file_path_clone);
                let new_path = old_path.parent().unwrap().join(&*new_name);

                match std::fs::rename(&file_path_clone, &new_path) {
                    Ok(_) => {
                        println!("File renamed: {} -> {}", file_path_clone, new_path.display());
                        load_directory(&tree_store, &dest_dir_clone);
                    }
                    Err(e) => println!("Rename failed: {}", e),
                }
            }
        }
        dialog.close();
    });

    entry.connect_activate(move |_| {
        dialog_clone.response("rename");
    });

    dialog.present();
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
fn select_item_by_name(tree_view: &TreeView, tree_store: &TreeStore, target_name: &str) {
    let model = tree_store.upcast_ref::<gtk4::TreeModel>();

    if let Some(iter) = model.iter_first() {
        loop {
            let name_value = model.get_value(&iter, 1);
            if let Ok(name) = name_value.get::<String>() {
                if name == target_name {
                    let path = model.path(&iter);
                    tree_view.selection().select_path(&path);
                    tree_view.scroll_to_cell(Some(&path), None, false, 0.0, 0.0);
                    break;
                }
            }

            if !model.iter_next(&iter) {
                break;
            }
        }
    }
}

