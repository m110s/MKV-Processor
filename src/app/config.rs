use std::fs;
use std::path::PathBuf;
use std::process::Command;
use libadwaita as adw;

use crate::models::RecentFile;

pub struct ConfigManager;

impl ConfigManager {
    const MAX_RECENT_FILES: usize = 10;

    pub fn get_config_dir() -> PathBuf {
        let mut config_dir = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        config_dir.push("mkv-processor");
        if !config_dir.exists() {
            let _ = fs::create_dir_all(&config_dir);
        }
        config_dir
    }

    fn get_config_path() -> PathBuf {
        let mut path = Self::get_config_dir();
        path.push("window_config.txt");
        path
    }

    fn get_theme_config_path() -> PathBuf {
        let mut path = Self::get_config_dir();
        path.push("theme.txt");
        path
    }

    fn get_settings_config_path() -> PathBuf {
        let mut path = Self::get_config_dir();
        path.push("settings.txt");
        path
    }

    fn get_recent_files_config_path() -> PathBuf {
        let mut path = Self::get_config_dir();
        path.push("recent_files.json");
        path
    }

    // NOVO: Putanje za language i encoding order
    fn get_language_order_config_path() -> PathBuf {
        let mut path = Self::get_config_dir();
        path.push("language_order.txt");
        path
    }

    fn get_encoding_order_config_path() -> PathBuf {
        let mut path = Self::get_config_dir();
        path.push("encoding_order.txt");
        path
    }
    
    fn get_rename_folder_config_path() -> PathBuf {
        let mut path = Self::get_config_dir();
        path.push("rename_folder.txt");
        path
    }

    pub fn save_rename_folder_settings(mode: &str, custom_path: Option<&String>) {
        let path = Self::get_rename_folder_config_path();
        let content = if let Some(p) = custom_path {
            format!("{}|{}", mode, p)
        } else {
            mode.to_string()
        };
        let _ = fs::write(path, content);
    }

    pub fn load_rename_folder_settings() -> (String, Option<String>) {
        let path = Self::get_rename_folder_config_path();
        if let Ok(content) = fs::read_to_string(path) {
            if let Some((mode, p)) = content.trim().split_once('|') {
                return (mode.to_string(), Some(p.to_string()));
            } else {
                let mode = content.trim().to_string();
                if !mode.is_empty() {
                    return (mode, None);
                }
            }
        }
        ("sidebar".to_string(), None)
    }

    // ⭐ NOVO: File browser initial path config
    fn get_file_browser_initial_path_config() -> PathBuf {
        let mut path = Self::get_config_dir();
        path.push("file_browser_initial_path.txt");
        path
    }

    // ⭐ NOVO: Save/Load file browser initial path
    pub fn save_file_browser_initial_path(path: String) {
        let config_path = Self::get_file_browser_initial_path_config();
        if let Err(e) = fs::write(config_path, path.clone()) {
            println!("⚠️ Error saving file browser initial path: {}", e);
        } else {
            println!("💾 Saved file browser initial path: {}", path);
        }
    }

    pub fn load_file_browser_initial_path() -> Option<String> {
        let config_path = Self::get_file_browser_initial_path_config();
        if let Ok(content) = fs::read_to_string(config_path) {
            let path = content.trim().to_string();
            if !path.is_empty() {
                println!("📂 Loaded file browser initial path: {}", path);
                return Some(path);
            }
        }
        None
    }

    // Window size management (postojeći kod)
    pub fn save_window_size(width: i32, height: i32) {
        let config_path = Self::get_config_path();
        let config_content = format!("{}x{}", width, height);
        if let Err(e) = fs::write(config_path, config_content) {
            println!("⚠️ Error saving window size: {}", e);
        } else {
            println!("💾 Saved window dimensions: {}x{}", width, height);
        }
    }

    pub fn load_window_size() -> (i32, i32) {
        let config_path = Self::get_config_path();
        if let Ok(content) = fs::read_to_string(config_path) {
            if let Some((width_str, height_str)) = content.trim().split_once('x') {
                if let (Ok(width), Ok(height)) = (width_str.parse::<i32>(), height_str.parse::<i32>()) {
                    if width >= 400 && width <= 2000 && height >= 850 && height <= 1500 {
                        println!("📂 Loaded saved dimensions: {}x{}", width, height);
                        return (width, height);
                    }
                }
            }
        }
        println!("📂 Using default dimensions: 680x850");
        (680, 850)
    }

    // Theme management (postojeći kod)
    pub fn save_theme(color_scheme: adw::ColorScheme) {
        let theme_path = Self::get_theme_config_path();
        let theme_name = match color_scheme {
            adw::ColorScheme::ForceLight => "light",
            adw::ColorScheme::ForceDark => "dark",
            _ => "auto",
        };
        
        if let Err(e) = fs::write(theme_path, theme_name) {
            println!("⚠️ Error saving theme: {}", e);
        } else {
            println!("🎨 Theme saved: {}", theme_name);
        }
    }

    pub fn load_theme() -> adw::ColorScheme {
        let theme_path = Self::get_theme_config_path();
        if let Ok(content) = fs::read_to_string(theme_path) {
            match content.trim() {
                "light" => {
                    println!("🎨 Loaded theme: light");
                    adw::ColorScheme::ForceLight
                }
                "dark" => {
                    println!("🎨 Loaded theme: dark");
                    adw::ColorScheme::ForceDark
                }
                "auto" => {
                    println!("🎨 Loaded theme: auto");
                    adw::ColorScheme::Default
                }
                _ => {
                    println!("🎨 Unknown theme, using auto");
                    adw::ColorScheme::Default
                }
            }
        } else {
            println!("🎨 No saved theme, using auto");
            adw::ColorScheme::Default
        }
    }

    // Settings management (postojeći kod)
    pub fn save_settings(output_mode: &str, custom_path: Option<&String>) {
        let settings_path = Self::get_settings_config_path();
        let settings_content = if let Some(path) = custom_path {
            format!("{}|{}", output_mode, path)
        } else {
            output_mode.to_string()
        };
        
        if let Err(e) = fs::write(settings_path, settings_content) {
            println!("⚠️ Error saving settings: {}", e);
        } else {
            println!("💾 Settings saved: {} {:?}", output_mode, custom_path);
        }
    }

    pub fn load_settings() -> (String, Option<String>) {
        let settings_path = Self::get_settings_config_path();
        if let Ok(content) = fs::read_to_string(settings_path) {
            if let Some((mode, path)) = content.trim().split_once('|') {
                println!("📂 Loaded settings: {} -> {}", mode, path);
                return (mode.to_string(), Some(path.to_string()));
            } else {
                println!("📂 Loaded settings: {}", content.trim());
                return (content.trim().to_string(), None);
            }
        }
        println!("📂 Using default settings: same_as_source");
        ("same_as_source".to_string(), None)
    }

    // Recent files management (postojeći kod)
    pub fn add_recent_file(file_path: String) {
        let mut recent_files = Self::load_recent_files();
        
        recent_files.retain(|f| f.path != file_path);
        recent_files.insert(0, RecentFile::new(file_path.clone()));
        recent_files.truncate(Self::MAX_RECENT_FILES);
        
        Self::save_recent_files(&recent_files);
        println!("📄 Added recent file: {}", file_path);
    }
    
    pub fn load_recent_files() -> Vec<RecentFile> {
        let recent_path = Self::get_recent_files_config_path();
        
        match fs::read_to_string(recent_path) {
            Ok(content) => {
                match serde_json::from_str::<Vec<RecentFile>>(&content) {
                    Ok(files) => {
                        println!("📄 Loaded {} recent files", files.len());
                        files
                    }
                    Err(e) => {
                        println!("⚠️ Error parsing recent files: {}", e);
                        Vec::new()
                    }
                }
            }
            Err(_) => {
                println!("📄 No recent files found");
                Vec::new()
            }
        }
    }
    
    pub fn save_recent_files(files: &Vec<RecentFile>) {
        let recent_path = Self::get_recent_files_config_path();
        
        match serde_json::to_string_pretty(files) {
            Ok(json) => {
                if let Err(e) = fs::write(recent_path, json) {
                    println!("⚠️ Error saving recent files: {}", e);
                } else {
                    println!("💾 Saved {} recent files", files.len());
                }
            }
            Err(e) => {
                println!("⚠️ Error serializing recent files: {}", e);
            }
        }
    }
    
    pub fn remove_recent_file(file_path: &str) {
        let mut recent_files = Self::load_recent_files();
        recent_files.retain(|f| f.path != file_path);
        Self::save_recent_files(&recent_files);
        println!("🗑️ Removed recent file: {}", file_path);
    }
    
    pub fn clear_recent_files() {
        Self::save_recent_files(&Vec::new());
        println!("🗑️ Cleared all recent files");
    }

    // NOVO: Language order management
    pub fn save_language_order(active_languages: &[String]) {
        let path = Self::get_language_order_config_path();
        let content = active_languages.join("\n");
        
        if let Err(e) = fs::write(path, content) {
            println!("⚠️ Error saving language order: {}", e);
        } else {
            println!("🌍 Saved language order: {:?}", active_languages);
        }
    }

    pub fn load_language_order() -> Vec<String> {
        let path = Self::get_language_order_config_path();
        
        match fs::read_to_string(path) {
            Ok(content) => {
                let languages: Vec<String> = content
                    .lines()
                    .map(|line| line.trim().to_string())
                    .filter(|line| !line.is_empty())
                    .collect();
                
                if languages.is_empty() {
                    // Default order
                    let default = vec![
                        "Serbian (srp)".to_string(),
                        "English (eng)".to_string(),
                        "French (fre)".to_string(),
                        "German (ger)".to_string(),
                    ];
                    println!("🌍 Using default language order: {:?}", default);
                    default
                } else {
                    println!("🌍 Loaded language order: {:?}", languages);
                    languages
                }
            }
            Err(_) => {
                // Default order
                let default = vec![
                    "Serbian (srp)".to_string(),
                    "English (eng)".to_string(),
                    "French (fre)".to_string(),
                    "German (ger)".to_string(),
                ];
                println!("🌍 No saved language order, using default: {:?}", default);
                default
            }
        }
    }
    
        // 🎯 NOVO: Engine selection management
    fn get_engine_config_path() -> PathBuf {
        let mut path = Self::get_config_dir();
        path.push("processing_engine.txt");
        path
    }

    pub fn save_processing_engine(engine: &str) {
        let engine_path = Self::get_engine_config_path();
        
        if let Err(e) = fs::write(engine_path, engine) {
            println!("⚠️ Error saving processing engine: {}", e);
        } else {
            println!("🔧 Processing engine saved: {}", engine);
        }
    }

    pub fn load_processing_engine() -> String {
        let engine_path = Self::get_engine_config_path();
        
        if let Ok(content) = fs::read_to_string(engine_path) {
            let engine = content.trim();
            match engine {
                "ffmpeg" | "mkvmerge" => {
                    println!("🔧 Loaded processing engine: {}", engine);
                    engine.to_string()
                }
                _ => {
                    println!("🔧 Unknown engine '{}', using default: ffmpeg", engine);
                    "ffmpeg".to_string()
                }
            }
        } else {
            println!("🔧 No saved engine, using default: ffmpeg");
            "ffmpeg".to_string()
        }
    }

    // 🎯 NOVO: Check if engine is available on system
    pub fn is_engine_available(engine: &str) -> bool {
        match engine {
            "ffmpeg" => {
                Command::new("ffmpeg").arg("-version").output().is_ok()
            }
            "mkvmerge" => {
                Command::new("mkvmerge").arg("--version").output().is_ok()
            }
            _ => false,
        }
    }

    // 🎯 NOVO: Get available engines on system
    pub fn get_available_engines() -> Vec<(String, String)> {
        let mut engines = Vec::new();
        
        if Self::is_engine_available("ffmpeg") {
            engines.push(("ffmpeg".to_string(), "FFmpeg (recommended)".to_string()));
        }
        
        if Self::is_engine_available("mkvmerge") {
            engines.push(("mkvmerge".to_string(), "MKVMerge (MKVToolNix)".to_string()));
        }
        
        if engines.is_empty() {
            println!("⚠️ No processing engines found on system!");
            // Add FFmpeg as fallback even if not detected
            engines.push(("ffmpeg".to_string(), "FFmpeg (not detected)".to_string()));
        }
        
        engines
    }
    
    // NOVO: Encoding order management
    pub fn save_encoding_order(active_encodings: &[String]) {
        let path = Self::get_encoding_order_config_path();
        let content = active_encodings.join("\n");
        
        if let Err(e) = fs::write(path, content) {
            println!("⚠️ Error saving encoding order: {}", e);
        } else {
            println!("🔤 Saved encoding order: {:?}", active_encodings);
        }
    }

    pub fn load_encoding_order() -> Vec<String> {
        let path = Self::get_encoding_order_config_path();
        
        match fs::read_to_string(path) {
            Ok(content) => {
                let encodings: Vec<String> = content
                    .lines()
                    .map(|line| line.trim().to_string())
                    .filter(|line| !line.is_empty())
                    .collect();
                
                if encodings.is_empty() {
                    // Default order
                    let default = vec![
                        "CP1250 (Windows-1250)".to_string(),
                        "UTF-8 (recommended)".to_string(),
                        "ISO-8859-2 (Latin-2)".to_string(),
                    ];
                    println!("🔤 Using default encoding order: {:?}", default);
                    default
                } else {
                    println!("🔤 Loaded encoding order: {:?}", encodings);
                    encodings
                }
            }
            Err(_) => {
                // Default order
                let default = vec![
                    "CP1250 (Windows-1250)".to_string(),
                    "UTF-8 (recommended)".to_string(),
                    "ISO-8859-2 (Latin-2)".to_string(),
                ];
                println!("🔤 No saved encoding order, using default: {:?}", default);
                default
            }
        }
    }
}

// ⭐ NOVO: Bookmarks functions (van impl bloka, kao i encoding functions)
impl ConfigManager {
    fn get_bookmarks_config_path() -> PathBuf {
        let mut path = Self::get_config_dir();
        path.push("bookmarks.json");
        path
    }

    pub fn save_bookmarks(bookmarks: &[(String, String)]) {
        let path = Self::get_bookmarks_config_path();
        
        if let Ok(json) = serde_json::to_string_pretty(bookmarks) {
            if let Err(e) = fs::write(path, json) {
                println!("⚠️ Error saving bookmarks: {}", e);
            } else {
                println!("💾 Saved {} bookmarks", bookmarks.len());
            }
        }
    }

    pub fn load_bookmarks() -> Vec<(String, String)> {
        let path = Self::get_bookmarks_config_path();
        
        if let Ok(content) = fs::read_to_string(path) {
            if let Ok(bookmarks) = serde_json::from_str(&content) {
                println!("📂 Loaded bookmarks");
                return bookmarks;
            }
        }
        
        Vec::new()
    }
}
