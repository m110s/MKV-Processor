// sidebar/files_tab.rs
use gtk4::prelude::*;
use gtk4::{
    Box as GtkBox, Orientation, Label, ScrolledWindow, PolicyType,
    ListBox, Frame, Button, gio
};
use std::cell::RefCell;
use std::rc::Rc;

use crate::app::MkvProcessorApp;
use crate::sidebar::components::{create_file_browser, BookmarkManager, create_bookmark_row, file_browser::load_directory};
use crate::app::config::ConfigManager;

pub fn create_files_tab(app_instance: Rc<RefCell<MkvProcessorApp>>) -> GtkBox {
    let main_container = GtkBox::new(Orientation::Vertical, 0);
    main_container.set_spacing(1); // Minimal spacing between sections

    // 1. FILE BROWSER SECTION (60% of space)
    let browser_frame = Frame::new(None);
    browser_frame.set_vexpand(true);
    browser_frame.add_css_class("view");
    browser_frame.add_css_class("card");
    browser_frame.set_margin_start(12);
    browser_frame.set_margin_end(12);
    browser_frame.set_margin_top(0);
    browser_frame.set_margin_bottom(6);

    let (browser_header, breadcrumb_label, refresh_button) = create_browser_header();

    // Proslijedi label u create_file_browser
    let (browser_content, current_path, list_store, update_breadcrumb, restart_monitor) = create_file_browser(app_instance.clone(), breadcrumb_label.clone());

    // Store file browser state in app for refresh from queue
    {
        let mut app_ref = app_instance.borrow_mut();
        app_ref.file_browser_list_store = Some(list_store.clone());
        app_ref.file_browser_current_path = Some(current_path.clone());
    }

    // Connect refresh button logic (dodaj POSLE create_file_browser poziva)
    let current_path_for_refresh = current_path.clone();
    let list_store_for_refresh = list_store.clone();
    let update_breadcrumb_for_refresh = update_breadcrumb.clone();
    refresh_button.connect_clicked(move |_| {
        let path = current_path_for_refresh.borrow().clone();
        println!("Manual refresh of directory: {:?}", path);
        load_directory(&list_store_for_refresh, &path);
        update_breadcrumb_for_refresh();
    });

    let browser_box = GtkBox::new(Orientation::Vertical, 0);
    browser_box.append(&browser_header);
    browser_box.append(&browser_content);
    browser_frame.set_child(Some(&browser_box));

    // 2. BOOKMARKS SECTION (40% of space)
    let bookmarks_frame = Frame::new(None);
    bookmarks_frame.add_css_class("view");
    bookmarks_frame.add_css_class("card");

    let (bookmarks_header, add_bookmark_btn) = create_bookmarks_header_with_button();
    let (bookmarks_content, bookmark_manager, bookmarks_listbox) = create_bookmarks_section(
        app_instance.clone(),
        current_path.clone(),
        list_store.clone(),
        update_breadcrumb.clone(),
        restart_monitor.clone()
    );

    // Povezivanje + dugmeta - dodaćemo logiku nakon što dobijemo current_path
    let current_path_clone = current_path.clone();
    let bookmark_manager_clone = bookmark_manager.clone();
    let listbox_clone = bookmarks_listbox.clone();
    let list_store_for_handler = list_store.clone();
    let update_breadcrumb_for_handler = update_breadcrumb.clone();
    let restart_monitor_for_handler = restart_monitor.clone();
    add_bookmark_btn.connect_clicked(move |_| {
        let current_folder = current_path_clone.borrow();
        let path_str = current_folder.to_string_lossy().to_string();
        let folder_name = current_folder.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Unknown")
            .to_string();

        bookmark_manager_clone.add_bookmark(folder_name.clone(), path_str.clone());

        let all_bookmarks = bookmark_manager_clone.get_bookmarks();
        ConfigManager::save_bookmarks(&all_bookmarks);

        let current_path_for_new = current_path_clone.clone();
        let list_store_for_new = list_store_for_handler.clone();
        let update_breadcrumb_for_new = update_breadcrumb_for_handler.clone();

        let restart_monitor_for_new = restart_monitor_for_handler.clone();
        let nav_callback_new = Some(Box::new(move |clicked_path: &str| {
            println!("Navigating to new bookmark: {}", clicked_path);
            let new_path = std::path::PathBuf::from(clicked_path);
            *current_path_for_new.borrow_mut() = new_path.clone();

            crate::sidebar::components::file_browser::load_directory(&list_store_for_new, &new_path);
            update_breadcrumb_for_new();
            restart_monitor_for_new();
        }) as Box<dyn Fn(&str)>);

        // Dodaj u UI sa navigation callback
        let new_row = create_bookmark_row(&folder_name, &path_str, bookmark_manager_clone.clone(), nav_callback_new, None);
        listbox_clone.prepend(&new_row);
    });

    let bookmarks_box = GtkBox::new(Orientation::Vertical, 0);
    bookmarks_frame.set_margin_start(12);
    bookmarks_frame.set_margin_end(12);
    bookmarks_frame.set_margin_top(6);
    bookmarks_frame.set_margin_bottom(12);

    bookmarks_box.append(&bookmarks_header);
    bookmarks_box.append(&bookmarks_content);
    bookmarks_frame.set_child(Some(&bookmarks_box));

    // Add all sections to main container
    main_container.append(&browser_frame);
    //main_container.append(&Separator::new(Orientation::Horizontal));
    main_container.append(&bookmarks_frame);

    main_container
}

fn create_browser_header() -> (GtkBox, Label, Button) {
    let header_box = GtkBox::new(Orientation::Horizontal, 8);
    header_box.set_margin_top(8);
    header_box.set_margin_bottom(8);
    header_box.set_margin_start(8);
    header_box.set_margin_end(8);

    // Folder ikonica
    let folder_icon = gtk4::Image::from_icon_name("folder-symbolic");
    folder_icon.set_icon_size(gtk4::IconSize::Normal);
    folder_icon.add_css_class("accent");
    folder_icon.set_margin_end(4);

    // Breadcrumb label
    let breadcrumb_label = Label::new(Some("Home"));
    breadcrumb_label.set_halign(gtk4::Align::Start);
    breadcrumb_label.set_hexpand(true);
    breadcrumb_label.add_css_class("heading");
    breadcrumb_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    breadcrumb_label.set_has_tooltip(true);
    breadcrumb_label.set_margin_start(4);

    // Refresh dugme
    let refresh_button = Button::new();
    refresh_button.set_icon_name("view-refresh-symbolic");
    refresh_button.set_tooltip_text(Some("Refresh directory"));
    refresh_button.add_css_class("flat");

    header_box.append(&folder_icon);
    header_box.append(&breadcrumb_label);
    header_box.append(&refresh_button);

    (header_box, breadcrumb_label, refresh_button)
}

fn create_bookmarks_section(
    _app_instance: Rc<RefCell<MkvProcessorApp>>,
    current_path: Rc<RefCell<std::path::PathBuf>>,
    list_store: gio::ListStore,
    update_breadcrumb: Rc<dyn Fn()>,
    restart_monitor: Rc<dyn Fn()>
) -> (ScrolledWindow, Rc<BookmarkManager>, ListBox) {
    let scroll = ScrolledWindow::new();
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_min_content_height(240);
    scroll.set_max_content_height(3400);

    let listbox = ListBox::new();
    listbox.set_selection_mode(gtk4::SelectionMode::None);
    listbox.add_css_class("boxed-list");

    // Create bookmark manager
    let bookmark_manager = Rc::new(BookmarkManager::new());

    // Populate with bookmarks
    for (name, path) in bookmark_manager.get_bookmarks() {
        let manager_clone = bookmark_manager.clone();

        // Callback za navigaciju u file browser
        let current_path_for_nav = current_path.clone();
        let list_store_clone = list_store.clone();
        let update_breadcrumb_clone = update_breadcrumb.clone();
        let restart_monitor_nav = restart_monitor.clone();

        let nav_callback = Some(Box::new(move |clicked_path: &str| {
            let new_path = std::path::PathBuf::from(clicked_path);
            *current_path_for_nav.borrow_mut() = new_path.clone();

            load_directory(&list_store_clone, &new_path);
            update_breadcrumb_clone();
            restart_monitor_nav();
        }) as Box<dyn Fn(&str)>);

        // REFRESH callback
        let listbox_for_refresh = listbox.clone();
        let bookmark_manager_for_refresh = bookmark_manager.clone();
        let current_path_for_refresh = current_path.clone();
        let list_store_for_refresh = list_store.clone();
        let update_breadcrumb_for_refresh = update_breadcrumb.clone();

        let restart_monitor_refresh = restart_monitor.clone();
        let refresh_callback = Some(Rc::new(move || {
            refresh_bookmarks_section(&listbox_for_refresh, &bookmark_manager_for_refresh,
                                    current_path_for_refresh.clone(), list_store_for_refresh.clone(),
                                    update_breadcrumb_for_refresh.clone(), restart_monitor_refresh.clone());
        }) as Rc<dyn Fn()>);

        let row = create_bookmark_row(&name, &path, manager_clone, nav_callback, refresh_callback);
        listbox.append(&row);
    }

    scroll.set_child(Some(&listbox));
    (scroll, bookmark_manager, listbox)
}

// Nova funkcija za bookmarks header sa dugmetom
fn create_bookmarks_header_with_button() -> (GtkBox, Button) {
    let header_box = GtkBox::new(Orientation::Horizontal, 8);
    header_box.set_margin_top(6);
    header_box.set_margin_bottom(6);
    header_box.set_margin_start(8);
    header_box.set_margin_end(8);

    let title_label = Label::new(Some("Bookmarks"));

    let star_icon = gtk4::Image::from_icon_name("starred-symbolic");
    star_icon.add_css_class("accent");
    star_icon.set_margin_end(4);

    title_label.set_halign(gtk4::Align::Start);
    title_label.set_hexpand(true);
    title_label.add_css_class("heading");

    let add_btn = Button::from_icon_name("list-add-symbolic");
    add_btn.set_tooltip_text(Some("Add current folder to bookmarks"));
    add_btn.add_css_class("flat");
    add_btn.add_css_class("circular");

    header_box.append(&star_icon);
    header_box.append(&title_label);
    header_box.append(&add_btn);

    (header_box, add_btn)
}
// Helper funkcija za refresh bookmarks sekcije
fn refresh_bookmarks_section(
    listbox: &ListBox,
    bookmark_manager: &Rc<BookmarkManager>,
    current_path: Rc<RefCell<std::path::PathBuf>>,
    list_store: gio::ListStore,
    update_breadcrumb: Rc<dyn Fn()>,
    restart_monitor: Rc<dyn Fn()>
) {

    // Clear all
    while let Some(child) = listbox.first_child() {
        listbox.remove(&child);
    }

    // Re-populate with fresh callbacks
    for (name, path) in bookmark_manager.get_bookmarks() {
        let manager_clone = bookmark_manager.clone();

        // Navigation callback
        let current_path_for_nav = current_path.clone();
        let list_store_clone = list_store.clone();
        let update_breadcrumb_clone = update_breadcrumb.clone();
        let restart_monitor_nav = restart_monitor.clone();

        let nav_callback = Some(Box::new(move |clicked_path: &str| {
            println!("Navigating to bookmark: {}", clicked_path);
            let new_path = std::path::PathBuf::from(clicked_path);
            *current_path_for_nav.borrow_mut() = new_path.clone();

            load_directory(&list_store_clone, &new_path);
            update_breadcrumb_clone();
            restart_monitor_nav();
        }) as Box<dyn Fn(&str)>);

        // RECURSIVE refresh callback
        let listbox_clone = listbox.clone();
        let bookmark_manager_clone = bookmark_manager.clone();
        let current_path_clone = current_path.clone();
        let list_store_clone = list_store.clone();
        let update_breadcrumb_clone = update_breadcrumb.clone();
        let restart_monitor_recursive = restart_monitor.clone();

        let refresh_callback = Some(Rc::new(move || {
            refresh_bookmarks_section(&listbox_clone, &bookmark_manager_clone,
                                    current_path_clone.clone(), list_store_clone.clone(),
                                    update_breadcrumb_clone.clone(), restart_monitor_recursive.clone());
        }) as Rc<dyn Fn()>);

        let row = create_bookmark_row(&name, &path, manager_clone, nav_callback, refresh_callback);
        listbox.append(&row);
    }
}
