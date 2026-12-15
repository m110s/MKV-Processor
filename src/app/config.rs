use std::fs;
use std::path::PathBuf;
use libadwaita as adw;

use crate::models::RecentFile;
use crate::settings;

/// Tanak sloj iznad `crate::settings` (settings.json) — zadržava stari API da
/// ostatak aplikacije ne mora da zna gde se šta čuva.
/// Recent files i bookmarks su podaci (ne podešavanja) i ostaju u svojim fajlovima.
pub struct ConfigManager;

impl ConfigManager {
    pub fn get_config_dir() -> PathBuf {
        settings::config_dir()
    }

    // ── Rename panel folder ────────────────────────────────────────────────
    pub fn save_rename_folder_settings(mode: &str, custom_path: Option<&String>) {
        let mode = mode.to_string();
        let custom_path = custom_path.cloned();
        settings::update(|s| {
            s.rename_folder_mode = mode;
            // "sidebar"/"video" ne brišu zapamćeni custom folder
            if custom_path.is_some() {
                s.rename_custom_folder = custom_path;
            }
        });
    }

    pub fn load_rename_folder_settings() -> (String, Option<String>) {
        let s = settings::get();
        (s.rename_folder_mode, s.rename_custom_folder)
    }

    // ── File browser initial path ──────────────────────────────────────────
    pub fn save_file_browser_initial_path(path: String) {
        settings::update(|s| s.file_browser_initial_path = Some(path));
    }

    pub fn load_file_browser_initial_path() -> Option<String> {
        settings::get().file_browser_initial_path
    }

    // ── Window size ────────────────────────────────────────────────────────
    pub fn save_window_size(width: i32, height: i32) {
        settings::update(|s| {
            s.window_width = width;
            s.window_height = height;
        });
    }

    pub fn load_window_size() -> (i32, i32) {
        let s = settings::get();
        let (w, h) = (s.window_width, s.window_height);
        if (400..=2000).contains(&w) && (850..=1500).contains(&h) {
            (w, h)
        } else {
            (680, 850)
        }
    }

    // ── Theme ──────────────────────────────────────────────────────────────
    pub fn save_theme(color_scheme: adw::ColorScheme) {
        let theme = match color_scheme {
            adw::ColorScheme::ForceLight => "light",
            adw::ColorScheme::ForceDark => "dark",
            _ => "auto",
        };
        settings::update(|s| s.theme = theme.to_string());
    }

    pub fn load_theme() -> adw::ColorScheme {
        match settings::get().theme.as_str() {
            "light" => adw::ColorScheme::ForceLight,
            "dark" => adw::ColorScheme::ForceDark,
            _ => adw::ColorScheme::Default,
        }
    }

    // ── Output location ────────────────────────────────────────────────────
    pub fn save_settings(output_mode: &str, custom_path: Option<&String>) {
        let mode = output_mode.to_string();
        let custom_path = custom_path.cloned();
        settings::update(|s| {
            s.output_location_mode = mode;
            if custom_path.is_some() {
                s.custom_output_path = custom_path;
            }
        });
    }

    pub fn load_settings() -> (String, Option<String>) {
        let s = settings::get();
        (s.output_location_mode, s.custom_output_path)
    }

    // ── Recent files (mkv_core::recent — deli ga i Windows verzija) ─────────
    pub fn add_recent_file(file_path: String) {
        crate::recent::add(file_path);
    }

    pub fn load_recent_files() -> Vec<RecentFile> {
        crate::recent::load()
    }

    pub fn remove_recent_file(file_path: &str) {
        crate::recent::remove(file_path);
    }

    /// Briše samo jednu vrstu (Clear u video listi više ne briše i titlove)
    pub fn clear_recent_files(kind: crate::utils::file_types::FileKind) {
        crate::recent::clear(kind);
    }

    // ── Liste za padajuće menije (ID-jevi; redosled = redosled u meniju) ────
    /// Jedna lista jezika za titlove i audio
    pub fn load_languages() -> Vec<String> {
        settings::get().languages
    }

    pub fn save_languages(tags: &[String]) {
        let tags = tags.to_vec();
        settings::update(|s| s.languages = tags);
    }

    pub fn load_subtitle_encodings() -> Vec<String> {
        settings::get().subtitle_encodings
    }

    pub fn save_subtitle_encodings(ids: &[String]) {
        let ids = ids.to_vec();
        settings::update(|s| s.subtitle_encodings = ids);
    }

    // ── Processing engine ──────────────────────────────────────────────────
    pub fn save_processing_engine(engine: &str) {
        let engine = engine.to_string();
        settings::update(|s| s.processing_engine = engine);
    }

    pub fn load_processing_engine() -> String {
        settings::get().processing_engine
    }

    /// Da li je alat dostupan — proverava se jednom po pokretanju (keširano).
    pub fn is_engine_available(engine: &str) -> bool {
        match engine {
            "ffmpeg" | "mkvmerge" | "mkvpropedit" | "mkvextract" => crate::processing::tools::is_available(engine),
            _ => false,
        }
    }

    pub fn get_available_engines() -> Vec<(String, String)> {
        let mut engines = Vec::new();
        if Self::is_engine_available("ffmpeg") {
            engines.push(("ffmpeg".to_string(), "FFmpeg (recommended)".to_string()));
        }
        if Self::is_engine_available("mkvmerge") {
            engines.push(("mkvmerge".to_string(), "MKVMerge (MKVToolNix)".to_string()));
        }
        if engines.is_empty() {
            engines.push(("ffmpeg".to_string(), "FFmpeg (not detected)".to_string()));
        }
        engines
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

    /// `None` = bookmarks.json ne postoji (prvo pokretanje) ili je neispravan
    pub fn load_bookmarks() -> Option<Vec<(String, String)>> {
        let content = fs::read_to_string(Self::get_bookmarks_config_path()).ok()?;
        serde_json::from_str(&content).ok()
    }
}
