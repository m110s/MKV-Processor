// sidebar/components/bookmarks.rs
//! Bookmarks u Files tabu. Ključ je PUTANJA (ranije ime foldera — dva foldera
//! "Season 1" su se brisala/premeštala zajedno).
use gtk4::prelude::*;
use gtk4::Button;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use crate::app::config::ConfigManager;

pub struct BookmarkManager {
    bookmarks: RefCell<Vec<(String, String)>>, // (name, path)
}

impl BookmarkManager {
    pub fn new() -> Self {
        // Podrazumevani bookmarks samo pri prvom pokretanju — ranije su se
        // dodavali pri svakom pokretanju, pa obrisan "Home" nije mogao da nestane
        let bookmarks = ConfigManager::load_bookmarks().unwrap_or_else(|| {
            let defaults: Vec<(String, String)> = [
                ("Videos", dirs::video_dir()),
                ("Downloads", dirs::download_dir()),
                ("Home", dirs::home_dir()),
            ]
            .into_iter()
            .filter_map(|(name, dir)| dir.map(|d| (name.to_string(), d.to_string_lossy().to_string())))
            .collect();
            ConfigManager::save_bookmarks(&defaults);
            defaults
        });

        Self { bookmarks: RefCell::new(bookmarks) }
    }

    /// Dodaje na početak; `false` ako folder već postoji u listi
    pub fn add_bookmark(&self, name: String, path: String) -> bool {
        if self.has_bookmark(&path) {
            return false;
        }
        self.bookmarks.borrow_mut().insert(0, (name, path));
        self.save();
        true
    }

    pub fn remove_bookmark(&self, path: &str) {
        self.bookmarks.borrow_mut().retain(|(_, p)| p != path);
        self.save();
    }

    pub fn get_bookmarks(&self) -> Vec<(String, String)> {
        self.bookmarks.borrow().clone()
    }

    pub fn has_bookmark(&self, path: &str) -> bool {
        self.bookmarks.borrow().iter().any(|(_, p)| p == path)
    }

    /// Premesti `dragged` ispred (`after == false`) ili iza `target`
    pub fn move_bookmark(&self, dragged: &str, target: &str, after: bool) {
        let mut list = self.bookmarks.borrow_mut();
        let Some(from) = list.iter().position(|(_, p)| p == dragged) else { return };
        let item = list.remove(from);
        let Some(target_idx) = list.iter().position(|(_, p)| p == target) else {
            list.insert(from, item);
            return;
        };
        list.insert(if after { target_idx + 1 } else { target_idx }, item);
        drop(list);
        self.save();
    }

    fn save(&self) {
        ConfigManager::save_bookmarks(&self.bookmarks.borrow());
    }
}

impl Default for BookmarkManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Red bookmark-a. `on_click(path)` = navigacija, `on_changed()` = lista je
/// izmenjena (uklanjanje / premeštanje) i treba je ponovo iscrtati.
pub fn create_bookmark_row(
    name: &str,
    path: &str,
    bookmark_manager: Rc<BookmarkManager>,
    on_click: Rc<dyn Fn(&str)>,
    on_changed: Rc<dyn Fn()>,
) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    let exists = Path::new(path).is_dir();

    let main_container = gtk4::Box::new(gtk4::Orientation::Horizontal, 16);
    main_container.set_margin_start(8);
    main_container.set_margin_end(8);
    main_container.set_margin_top(8);
    main_container.set_margin_bottom(8);

    let content_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    content_box.set_hexpand(true);

    let title_label = gtk4::Label::new(Some(name));
    title_label.set_halign(gtk4::Align::Start);
    title_label.add_css_class("body");
    title_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);

    let icon = gtk4::Image::from_icon_name(if exists { bookmark_icon(path) } else { "dialog-warning-symbolic" });
    icon.add_css_class("accent");
    icon.set_valign(gtk4::Align::Center);
    icon.set_margin_end(4);

    let title_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    title_row.append(&icon);
    title_row.append(&title_label);

    let subtitle_label = gtk4::Label::new(Some(if exists { path } else { "Folder not found" }));
    subtitle_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    subtitle_label.set_halign(gtk4::Align::Start);
    subtitle_label.add_css_class("caption");
    subtitle_label.set_max_width_chars(50);
    subtitle_label.set_margin_top(4);
    subtitle_label.set_margin_start(16);

    content_box.append(&title_row);
    content_box.append(&subtitle_label);
    if !exists {
        content_box.add_css_class("dim-label");
    }

    let remove_btn = Button::from_icon_name("edit-delete-symbolic");
    remove_btn.add_css_class("flat");
    remove_btn.add_css_class("circular");
    remove_btn.set_valign(gtk4::Align::Center);
    remove_btn.set_tooltip_text(Some("Remove bookmark"));

    {
        let manager = bookmark_manager.clone();
        let path = path.to_string();
        let on_changed = on_changed.clone();
        remove_btn.connect_clicked(move |_| {
            manager.remove_bookmark(&path);
            // Posle idle-a: handler pripada redu koji rebuild uništava
            let on_changed = on_changed.clone();
            gtk4::glib::idle_add_local_once(move || on_changed());
        });
    }

    main_container.append(&content_box);
    main_container.append(&remove_btn);

    // DnD za promenu redosleda — sadržaj = putanja
    let drag_source = gtk4::DragSource::new();
    drag_source.set_actions(gtk4::gdk::DragAction::MOVE);
    {
        let path = path.to_string();
        drag_source.connect_prepare(move |_, _, _| Some(gtk4::gdk::ContentProvider::for_value(&path.to_value())));
    }
    {
        let row = row.clone();
        drag_source.connect_drag_begin(move |source, _| {
            source.set_icon(Some(&gtk4::WidgetPaintable::new(Some(&row))), 0, 0);
        });
    }
    row.add_controller(drag_source);

    let drop_target = gtk4::DropTarget::new(gtk4::glib::Type::STRING, gtk4::gdk::DragAction::MOVE);
    {
        let target_path = path.to_string();
        let manager = bookmark_manager.clone();
        let on_changed = on_changed.clone();
        drop_target.connect_drop(move |target, value, _x, y| {
            let Ok(dragged) = value.get::<String>() else { return false };
            if dragged == target_path || !manager.has_bookmark(&dragged) {
                return false;
            }
            let after = target.widget().is_some_and(|w| y > w.height() as f64 / 2.0);
            manager.move_bookmark(&dragged, &target_path, after);
            let on_changed = on_changed.clone();
            gtk4::glib::idle_add_local_once(move || on_changed());
            true
        });
    }
    row.add_controller(drop_target);

    row.set_child(Some(&main_container));
    row.set_tooltip_text(Some(&if exists {
        format!("{}\n\n{}", name, path)
    } else {
        format!("{}\n\nFolder not found:\n{}", name, path)
    }));

    row.set_activatable(true);
    {
        let path = path.to_string();
        row.connect_activated(move |_| on_click(&path));
    }

    row
}

fn bookmark_icon(path: &str) -> &'static str {
    let p = Some(Path::new(path).to_path_buf());
    if p == dirs::home_dir() {
        "user-home-symbolic"
    } else if p == dirs::video_dir() {
        "folder-videos-symbolic"
    } else if p == dirs::download_dir() {
        "folder-download-symbolic"
    } else if p == dirs::audio_dir() {
        "folder-music-symbolic"
    } else if p == dirs::picture_dir() {
        "folder-pictures-symbolic"
    } else if p == dirs::document_dir() {
        "folder-documents-symbolic"
    } else {
        "folder-symbolic"
    }
}
