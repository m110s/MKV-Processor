// sidebar/files_tab.rs
use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Button, Frame, Label, Orientation};
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;

use crate::app::MkvProcessorApp;
use crate::sidebar::components::{BookmarkManager, BookmarksView, FileBrowser};

pub fn create_files_tab(app_instance: Rc<RefCell<MkvProcessorApp>>) -> GtkBox {
    let main_container = GtkBox::new(Orientation::Vertical, 1);

    // 1. FILE BROWSER
    let browser_frame = Frame::new(None);
    browser_frame.set_vexpand(true);
    browser_frame.add_css_class("view");
    browser_frame.add_css_class("card");
    browser_frame.set_margin_start(12);
    browser_frame.set_margin_end(12);
    browser_frame.set_margin_bottom(6);

    let header = create_browser_header();
    let browser = FileBrowser::new(app_instance.clone(), &header);

    // Za osvežavanje posle obrade i za rename panel
    {
        let mut app_ref = app_instance.borrow_mut();
        app_ref.file_browser = Some(browser.clone());
        app_ref.file_browser_current_path = Some(browser.current_path.clone());
    }


    let browser_box = GtkBox::new(Orientation::Vertical, 0);
    browser_box.append(&header.stack);
    browser_box.append(&browser.widget);
    browser_frame.set_child(Some(&browser_box));

    // 2. BOOKMARKS
    let bookmarks_frame = Frame::new(None);
    bookmarks_frame.add_css_class("view");
    bookmarks_frame.add_css_class("card");
    bookmarks_frame.set_margin_start(12);
    bookmarks_frame.set_margin_end(12);
    bookmarks_frame.set_margin_top(6);
    bookmarks_frame.set_margin_bottom(12);

    let (bookmarks_header, add_bookmark_btn) = create_bookmarks_header_with_button();

    let manager = Rc::new(BookmarkManager::new());
    let bookmarks = BookmarksView::new(manager.clone(), &browser);
    bookmarks.sidebar.set_height_request(240);
    bookmarks.sidebar.set_vexpand(false);

    {
        let browser = Rc::downgrade(&browser);
        let manager = manager.clone();
        let bookmarks = bookmarks.clone(); // drži BookmarksView živim
        let toast_overlay = app_instance.borrow().toast_overlay.clone();
        add_bookmark_btn.connect_clicked(move |_| {
            let Some(browser) = browser.upgrade() else { return };
            let current = browser.current_path.borrow().clone();
            let path = current.to_string_lossy().to_string();
            let name = current
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path.clone());

            if manager.add_bookmark(name.clone(), path) {
                bookmarks.rebuild();
            } else {
                let toast = adw::Toast::builder()
                    .title(gtk4::glib::markup_escape_text(&format!("“{}” is already bookmarked", name)))
                    .timeout(2)
                    .build();
                toast_overlay.add_toast(toast);
            }
        });
    }

    let bookmarks_box = GtkBox::new(Orientation::Vertical, 0);
    bookmarks_box.append(&bookmarks_header);
    bookmarks_box.append(&bookmarks.sidebar);
    bookmarks_frame.set_child(Some(&bookmarks_box));

    main_container.append(&browser_frame);
    main_container.append(&bookmarks_frame);
    main_container
}

/// Zaglavlje explorera (iz Recast-a / Flacsmith-a): "path" (ikonica + putanja) ↔
/// "search" (polje za pretragu + broj rezultata) — kao Nautilus, kucanje u
/// exploreru zameni putanju poljem.
pub struct BrowserHeader {
    pub stack: gtk4::Stack,
    pub breadcrumb: Label,
    pub search_entry: gtk4::SearchEntry,
    pub search_status: Label,
}

/// Zaglavlje: ikonica + putanja. Osvežavanje je automatsko (file monitor), F5 i dalje radi.
fn create_browser_header() -> BrowserHeader {
    // Ista visina kao zaglavlje Bookmarks kartice (6 + 34 + 6 = 46 px) i kao polje
    // za pretragu — zaglavlje ne skače kad se pretraga otvori.
    let header_box = GtkBox::new(Orientation::Horizontal, 8);
    header_box.set_margin_top(6);
    header_box.set_margin_bottom(6);
    header_box.set_margin_start(10);
    header_box.set_margin_end(8);
    header_box.set_height_request(34);

    let folder_icon = gtk4::Image::from_icon_name("folder-symbolic");
    folder_icon.add_css_class("accent");

    let breadcrumb_label = Label::new(Some("Home"));
    breadcrumb_label.set_halign(gtk4::Align::Start);
    breadcrumb_label.set_hexpand(true);
    breadcrumb_label.add_css_class("heading");
    breadcrumb_label.set_ellipsize(gtk4::pango::EllipsizeMode::Start);

    header_box.append(&folder_icon);
    header_box.append(&breadcrumb_label);

    // Pretraga: isto mesto, ista visina.
    let search_box = GtkBox::new(Orientation::Horizontal, 8);
    search_box.set_margin_top(6);
    search_box.set_margin_bottom(6);
    search_box.set_margin_start(8);
    search_box.set_margin_end(8);
    search_box.set_height_request(34);
    let search_entry = gtk4::SearchEntry::new();
    search_entry.set_hexpand(true);
    search_entry.set_valign(gtk4::Align::Center);
    let search_status = Label::new(None);
    search_status.add_css_class("dim-label");
    search_status.add_css_class("caption");
    search_status.add_css_class("numeric");
    search_box.append(&search_entry);
    search_box.append(&search_status);

    let stack = gtk4::Stack::new();
    stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
    stack.set_transition_duration(120);
    stack.add_named(&header_box, Some("path"));
    stack.add_named(&search_box, Some("search"));
    stack.set_visible_child_name("path");

    BrowserHeader { stack, breadcrumb: breadcrumb_label, search_entry, search_status }
}

fn create_bookmarks_header_with_button() -> (GtkBox, Button) {
    let header_box = GtkBox::new(Orientation::Horizontal, 8);
    header_box.set_margin_top(6);
    header_box.set_margin_bottom(6);
    header_box.set_margin_start(8);
    header_box.set_margin_end(8);

    let star_icon = gtk4::Image::from_icon_name("starred-symbolic");
    star_icon.add_css_class("accent");
    star_icon.set_margin_end(4);

    let title_label = Label::new(Some("Bookmarks"));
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
