// sidebar/components/recent_folders.rs
use gtk4::prelude::*;
use gtk4::{
    ListBox, Box as GtkBox, Orientation, Label,
    ScrolledWindow, PolicyType
};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::path::PathBuf;
use std::fs;
use chrono::{DateTime, Local, Utc};

use crate::app::config::ConfigManager;

#[derive(Clone, Debug)]
pub struct RecentFolder {
    pub path: String,
    pub name: String,
    pub last_accessed: DateTime<Utc>,
}

impl RecentFolder {
    pub fn new(path: String) -> Self {
        let name = PathBuf::from(&path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Unnamed")
            .to_string();
        
        Self {
            path,
            name,
            last_accessed: Utc::now(),
        }
    }

    pub fn format_time(&self) -> String {
        let local_time: DateTime<Local> = DateTime::from(self.last_accessed);
        let now = Local::now();
        let duration = now.signed_duration_since(local_time);

        if duration.num_seconds() < 60 {
            "Just now".to_string()
        } else if duration.num_minutes() < 60 {
            format!("{} min ago", duration.num_minutes())
        } else if duration.num_hours() < 24 {
            format!("{} hours ago", duration.num_hours())
        } else if duration.num_days() < 7 {
            format!("{} days ago", duration.num_days())
        } else {
            local_time.format("%b %d").to_string()
        }
    }
}

pub struct RecentFoldersManager {
    recent_folders: RefCell<Vec<RecentFolder>>,
    listbox: ListBox,
    on_folder_click: RefCell<Option<Box<dyn Fn(&str)>>>,
    max_items: usize,
}

impl RecentFoldersManager {
    pub fn new(listbox: ListBox) -> Rc<Self> {
        let manager = Rc::new(Self {
            recent_folders: RefCell::new(Vec::new()),
            listbox,
            on_folder_click: RefCell::new(None),
            max_items: 8,
        });

        // Load saved recent folders
        manager.load_recent_folders();
        manager
    }

    pub fn set_click_handler<F>(&self, handler: F)
    where
        F: Fn(&str) + 'static
    {
        *self.on_folder_click.borrow_mut() = Some(Box::new(handler));
    }

    pub fn add_recent_folder(&self, path: String) {
        // Remove if already exists (to move to top)
        self.recent_folders.borrow_mut().retain(|f| f.path != path);

        // Add new folder at the beginning
        let folder = RecentFolder::new(path);
        self.recent_folders.borrow_mut().insert(0, folder);

        // Keep only max_items
        self.recent_folders.borrow_mut().truncate(self.max_items);

        // Refresh UI and save
        self.refresh_listbox();
        self.save_recent_folders();
    }

    pub fn clear_recent(&self) {
        self.recent_folders.borrow_mut().clear();
        self.refresh_listbox();
        self.save_recent_folders();
    }

    fn add_folder_row(&self, folder: &RecentFolder) {
        let row = adw::ActionRow::new();
        
        // Folder name with icon
        row.set_title(&folder.name);
        row.set_subtitle(&folder.format_time());
        
        // Add folder icon
        let icon = self.get_folder_icon(&folder.path);
        row.add_prefix(&gtk4::Image::from_icon_name(&icon));

        // Make row clickable
        row.set_activatable(true);
        /*
        let path_clone = folder.path.clone();
        let handler_ref = self.on_folder_click.borrow();
        if let Some(handler) = handler_ref.as_ref() {
            let handler_clone = handler.clone();
            row.connect_activated(move |_| {
                handler_clone(&path_clone);
            });
        }    */

        // Add tooltip with full path
        row.set_tooltip_text(Some(&folder.path));

        self.listbox.append(&row);
    }

    fn refresh_listbox(&self) {
        // Clear existing rows
        while let Some(child) = self.listbox.first_child() {
            self.listbox.remove(&child);
        }

        // Add all recent folders
        for folder in self.recent_folders.borrow().iter() {
            self.add_folder_row(folder);
        }

        // Add empty state if no recent folders
        if self.recent_folders.borrow().is_empty() {
            let empty_label = Label::new(Some("No recent folders"));
            empty_label.add_css_class("dim-label");
            empty_label.set_margin_top(12);
            empty_label.set_margin_bottom(12);
            self.listbox.append(&empty_label);
        }
    }

    fn get_folder_icon(&self, path: &str) -> String {
        let path_lower = path.to_lowercase();
        
        if path_lower.contains("download") {
            "folder-download-symbolic".to_string()
        } else if path_lower.contains("video") || path_lower.contains("movie") {
            "folder-videos-symbolic".to_string()
        } else if path_lower.contains("music") || path_lower.contains("audio") {
            "folder-music-symbolic".to_string()
        } else if path_lower.contains("picture") || path_lower.contains("photo") {
            "folder-pictures-symbolic".to_string()
        } else if path_lower.contains("document") {
            "folder-documents-symbolic".to_string()
        } else {
            "folder-symbolic".to_string()
        }
    }

    fn save_recent_folders(&self) {
        let folders: Vec<(String, i64)> = self.recent_folders
            .borrow()
            .iter()
            .map(|f| (f.path.clone(), f.last_accessed.timestamp()))
            .collect();
        
        ConfigManager::save_recent_folders(&folders);
    }

    fn load_recent_folders(&self) {
        let saved_folders = ConfigManager::load_recent_folders();
        
        for (path, timestamp) in saved_folders {
            if let Some(dt) = DateTime::from_timestamp(timestamp, 0) {
                let folder = RecentFolder {
                    path: path.clone(),
                    name: PathBuf::from(&path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Unnamed")
                        .to_string(),
                    last_accessed: dt,
                };
                self.recent_folders.borrow_mut().push(folder);
            }
        }

        self.refresh_listbox();
    }
}

// Add to ConfigManager
impl ConfigManager {
    fn get_recent_folders_config_path() -> PathBuf {
        let mut path = Self::get_config_dir();
        path.push("recent_folders.json");
        path
    }

    pub fn save_recent_folders(folders: &Vec<(String, i64)>) {
        let path = Self::get_recent_folders_config_path();
        
        if let Ok(json) = serde_json::to_string_pretty(folders) {
            if let Err(e) = fs::write(path, json) {
                println!("⚠️ Error saving recent folders: {}", e);
            } else {
                println!("💾 Saved {} recent folders", folders.len());
            }
        }
    }

    pub fn load_recent_folders() -> Vec<(String, i64)> {
        let path = Self::get_recent_folders_config_path();
        
        if let Ok(content) = fs::read_to_string(path) {
            if let Ok(folders) = serde_json::from_str(&content) {
                println!("📂 Loaded recent folders");
                return folders;
            }
        }
        
        Vec::new()
    }

    fn get_default_browser_path_config() -> PathBuf {
        let mut path = Self::get_config_dir();
        path.push("default_browser_path.txt");
        path
    }

    pub fn save_default_browser_path(path: &str) {
        let config_path = Self::get_default_browser_path_config();
        if let Err(e) = fs::write(config_path, path) {
            println!("⚠️ Error saving default browser path: {}", e);
        } else {
            println!("💾 Saved default browser path: {}", path);
        }
    }

    pub fn load_default_browser_path() -> Option<String> {
        let config_path = Self::get_default_browser_path_config();
        if let Ok(content) = fs::read_to_string(config_path) {
            let path = content.trim().to_string();
            if !path.is_empty() {
                println!("📂 Loaded default browser path: {}", path);
                return Some(path);
            }
        }
        None
    }
}

// Helper function to create recent folders section
pub fn create_recent_folders_section() -> (ScrolledWindow, Rc<RecentFoldersManager>) {
    let scroll = ScrolledWindow::new();
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_min_content_height(80);
    scroll.set_max_content_height(150);

    let listbox = ListBox::new();
    listbox.set_selection_mode(gtk4::SelectionMode::None);
    listbox.add_css_class("boxed-list");

    let manager = RecentFoldersManager::new(listbox.clone());

    scroll.set_child(Some(&listbox));
    
    (scroll, manager)
}
