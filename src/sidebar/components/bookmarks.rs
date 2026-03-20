// sidebar/components/bookmarks.rs
use gtk4::prelude::*;
use gtk4::{ListBox, Button};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub struct BookmarkManager {
    bookmarks: RefCell<Vec<(String, String)>>, // name -> path
}

impl BookmarkManager {
    pub fn new() -> Self {
        let mut bookmarks = Vec::new();

        // ⭐ PRVO: Učitaj saved bookmarks iz config-a
        let saved_bookmarks = crate::app::config::ConfigManager::load_bookmarks();
        for (name, path) in saved_bookmarks {
            bookmarks.push((name, path)); // push umesto insert
        }

        // ZATIM: Dodaj default bookmarks samo ako već nisu dodani
        if let Some(downloads) = dirs::download_dir() {
            let downloads_path = downloads.to_string_lossy().to_string();
            if !bookmarks.iter().any(|(_, p)| p == &downloads_path) { // iter() umesto values()
                bookmarks.push(("Downloads".to_string(), downloads_path)); // push tuple
            }
        }
        if let Some(videos) = dirs::video_dir() {
            let videos_path = videos.to_string_lossy().to_string();
            if !bookmarks.iter().any(|(_, p)| p == &videos_path) {
                bookmarks.push(("Videos".to_string(), videos_path));
            }
        }
        if let Some(home) = dirs::home_dir() {
            let home_path = home.to_string_lossy().to_string();
            if !bookmarks.iter().any(|(_, p)| p == &home_path) {
                bookmarks.push(("Home".to_string(), home_path));
            }
        }

        Self {
            bookmarks: RefCell::new(bookmarks),
        }
    }

    pub fn add_bookmark(&self, name: String, path: String) {
        self.bookmarks.borrow_mut().insert(0, (name, path)); // Na početak
    }

    pub fn remove_bookmark(&self, name: &str) {
        self.bookmarks.borrow_mut().retain(|(n, _)| n != name);
    }

    pub fn get_bookmarks(&self) -> Vec<(String, String)> {
        self.bookmarks
            .borrow()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    #[allow(dead_code)]
    pub fn has_bookmark(&self, path: &str) -> bool {
        self.bookmarks.borrow().iter().any(|(_, p)| p == path)
    }
    // ⭐ NOVA METODA: Reorder bookmark
    pub fn reorder_bookmark(&self, dragged_name: &str, target_name: &str) {
        let mut bookmarks = self.bookmarks.borrow_mut();

        // Pronađi indekse
        if let (Some(dragged_idx), Some(target_idx)) = (
            bookmarks.iter().position(|(name, _)| name == dragged_name),
            bookmarks.iter().position(|(name, _)| name == target_name)
        ) {
            // Ukloni dragged item
            let dragged_item = bookmarks.remove(dragged_idx);

            // ⭐ NOVA LOGIKA: Ubaci na poziciju target-a
            let insert_idx = if dragged_idx < target_idx {
                target_idx - 1  // Ako dragging na dole, insert pre target-a
            } else {
                target_idx      // Ako dragging na gore, insert na target poziciju
            };

            bookmarks.insert(insert_idx, dragged_item);

        }
    }
    // ⭐ NOVA METODA: Move bookmark to end
    #[allow(dead_code)]
    pub fn move_to_end(&self, bookmark_name: &str) {
        let mut bookmarks = self.bookmarks.borrow_mut();
        if let Some(dragged_idx) = bookmarks.iter().position(|(name, _)| name == bookmark_name) {
            let dragged_item = bookmarks.remove(dragged_idx);
            bookmarks.push(dragged_item); // Dodaj na kraj
            println!("✅ Moved '{}' to END", bookmark_name);
        }
    }
    // ⭐ NOVA METODA: Insert bookmark after target
    pub fn insert_after(&self, dragged_name: &str, target_name: &str) {
        let mut bookmarks = self.bookmarks.borrow_mut();

        if let (Some(dragged_idx), Some(target_idx)) = (
            bookmarks.iter().position(|(name, _)| name == dragged_name),
            bookmarks.iter().position(|(name, _)| name == target_name)
        ) {
            // Ukloni dragged item
            let dragged_item = bookmarks.remove(dragged_idx);

            // ⭐ Insert AFTER target (target_idx + 1)
            let insert_idx = if dragged_idx < target_idx {
                target_idx  // Ako je dragged bio pre target-a, target_idx je sada -1, pa +1 = target_idx
            } else {
                target_idx + 1  // Ako je dragged bio posle target-a, dodaj +1
            };

            bookmarks.insert(insert_idx, dragged_item);
        }
    }
}

impl Default for BookmarkManager {
    fn default() -> Self {
        Self::new()
    }
}

pub fn create_bookmark_row(
    name: &str,
    path: &str,
    bookmark_manager: Rc<BookmarkManager>,
    on_click: Option<Box<dyn Fn(&str)>>,
    on_refresh: Option<Rc<dyn Fn()>>
) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    let _row_for_removal = row.clone();

    // ⭐ NOVI PRISTUP: Kreiraj glavni container koji drži content + dugme
    let main_container = gtk4::Box::new(gtk4::Orientation::Horizontal, 16);
    main_container.set_margin_start(8);
    main_container.set_margin_end(8);
    main_container.set_margin_top(8);
    main_container.set_margin_bottom(8);

    // Content box sa title i subtitle
    let content_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    content_box.set_hexpand(true);

    // Title label
    let title_label = gtk4::Label::new(Some(name));
    title_label.set_halign(gtk4::Align::Start);
    title_label.add_css_class("body");
    title_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);

    // Folder ikonica + title u jedan red

    let icon_name = if path.contains("/Downloads") {
        "folder-download-symbolic"
    } else if path.contains("/Videos") {
        "folder-videos-symbolic"
    } else if path.contains("/Music") {
        "folder-music-symbolic"
    } else if path.contains("/Pictures") {
        "folder-pictures-symbolic"
    } else if path.contains("/Documents") {
        "folder-documents-symbolic"
    } else if path == dirs::home_dir().map(|h| h.to_string_lossy().to_string()).unwrap_or_default() {
        "user-home-symbolic"
    } else {
        "folder-symbolic"
    };

    let icon = gtk4::Image::from_icon_name(icon_name);

    icon.set_icon_size(gtk4::IconSize::Normal);
    icon.add_css_class("accent");
    icon.set_valign(gtk4::Align::Center);
    icon.set_margin_end(4);

    let title_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    title_row.append(&icon);
    title_row.append(&title_label);

    // Subtitle label
    let subtitle_label = gtk4::Label::new(Some(path));
    subtitle_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    subtitle_label.set_halign(gtk4::Align::Start);
    subtitle_label.add_css_class("caption");
    subtitle_label.set_max_width_chars(50);
    subtitle_label.set_margin_top(4);
    subtitle_label.set_margin_start(16);
    subtitle_label.set_margin_end(0);
    subtitle_label.set_margin_bottom(0);

    content_box.append(&title_row);
    content_box.append(&subtitle_label);

    // Delete dugme
    let remove_btn = Button::from_icon_name("edit-delete-symbolic");
    remove_btn.add_css_class("flat");
    remove_btn.add_css_class("circular");
    remove_btn.set_valign(gtk4::Align::Center);
    remove_btn.set_tooltip_text(Some("Remove bookmark"));

    // Connect remove functionality
    let bookmark_manager_clone = bookmark_manager.clone();
    let name_clone = name.to_string();
    let row_clone = row.clone();
    remove_btn.connect_clicked(move |_| {
        bookmark_manager_clone.remove_bookmark(&name_clone);

        // Save to config after removal
        let remaining_bookmarks = bookmark_manager_clone.get_bookmarks();
        crate::app::config::ConfigManager::save_bookmarks(&remaining_bookmarks);

        // Remove the row direktno (umesto traženja kroz DOM)
        if let Some(listbox) = row_clone.parent() {
            if let Ok(listbox) = listbox.downcast::<gtk4::ListBox>() {
                listbox.remove(&row_clone);
                println!("🗑️ Bookmark removed and saved");
            }
        }
    });

    // Dodaj content i dugme u glavni container
    main_container.append(&content_box);
    main_container.append(&remove_btn);


    // ⭐ NOVO: Dodaj DnD za reordering
    let drag_source = gtk4::DragSource::new();
    drag_source.set_actions(gtk4::gdk::DragAction::MOVE);

    // Prepare drag data (bookmark name)
    let bookmark_name_for_drag = name.to_string();
    drag_source.connect_prepare(move |_, _, _| {
        let content = gtk4::gdk::ContentProvider::for_value(&bookmark_name_for_drag.to_value());
        Some(content)
    });

    drag_source.connect_drag_begin(|_, _| {
    });

    row.add_controller(drag_source);

    // Drop target za receiving drop
    let drop_target = gtk4::DropTarget::new(gtk4::glib::Type::STRING, gtk4::gdk::DragAction::MOVE);
    let bookmark_name_for_drop = name.to_string();
    let bookmark_manager_for_drop = bookmark_manager.clone();

    let on_refresh_for_drop = on_refresh.clone();
    drop_target.connect_drop(move |drop_target, value, _x, y| {
        if let Ok(dragged_name) = value.get::<String>() {
            if dragged_name != bookmark_name_for_drop {
                // ⭐ Check if drop is in bottom half of the row
                if let Some(widget) = drop_target.widget() {
                    let height = widget.height();
                    let is_drop_after = y > (height as f64 / 2.0);

                    if is_drop_after {
                        bookmark_manager_for_drop.insert_after(&dragged_name, &bookmark_name_for_drop);
                    } else {
                        bookmark_manager_for_drop.reorder_bookmark(&dragged_name, &bookmark_name_for_drop);
                    }
                }

                let updated_bookmarks = bookmark_manager_for_drop.get_bookmarks();
                crate::app::config::ConfigManager::save_bookmarks(&updated_bookmarks);

                if let Some(ref refresh_fn) = on_refresh_for_drop {
                    refresh_fn();
                }

                return true;
            }
        }
        false
    });

    row.add_controller(drop_target);

    // Postavi glavni container kao child
    row.set_child(Some(&main_container));

    // Tooltip u 3 linije: ime, prazan red, putanja
    let tooltip = format!("{}\n\n{}", name, path);
    row.set_tooltip_text(Some(&tooltip));

    // Make row clickable
    row.set_activatable(true);
    if let Some(callback) = on_click {
        let path_clone = path.to_string();
        row.connect_activated(move |_| {
            callback(&path_clone);
        });
    }

    row
}

#[allow(dead_code)]
pub fn populate_bookmarks_listbox(
    listbox: &ListBox,
    bookmark_manager: Rc<BookmarkManager>,
    on_bookmark_click: Option<Box<dyn Fn(&str)>>
) {
    // Clear existing rows
    while let Some(child) = listbox.first_child() {
        listbox.remove(&child);
    }

    // Add bookmark rows
    let bookmarks = bookmark_manager.get_bookmarks();
    for (name, path) in bookmarks {
        let callback = on_bookmark_click.as_ref().map(|_| {
            let path_clone = path.clone();
            Box::new(move |_: &str| {
                println!("Bookmark clicked: {}", path_clone);
            }) as Box<dyn Fn(&str)>
        });

        let row = create_bookmark_row(&name, &path, bookmark_manager.clone(), callback, None);
        listbox.append(&row);
    }
}

#[allow(dead_code)]
pub fn add_bookmark_to_listbox(
    listbox: &ListBox,
    bookmark_manager: Rc<BookmarkManager>,
    name: String,
    path: String,
    on_bookmark_click: Option<Box<dyn Fn(&str)>>
) {
    // Add to manager
    bookmark_manager.add_bookmark(name.clone(), path.clone());

    // Create callback
    let callback = on_bookmark_click.map(|_| {
        let path_clone = path.clone();
        Box::new(move |_: &str| {
            println!("New bookmark clicked: {}", path_clone);
        }) as Box<dyn Fn(&str)>
    });

    // Create and add row
    let row = create_bookmark_row(&name, &path, bookmark_manager, callback, None);
    listbox.append(&row);
}
