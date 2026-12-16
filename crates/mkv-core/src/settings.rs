// settings.rs — sva korisnička podešavanja u jednom fajlu:
//   ~/.config/mkv-processor/settings.json
//
// Učitava se jednom (lenjo) i drži u memoriji; svaka izmena ide kroz `update()`
// koji odmah snima na disk (atomski: tmp fajl + rename).
//
// Pri prvom pokretanju, ako settings.json ne postoji, vrednosti se migriraju iz
// starih pojedinačnih fajlova (theme.txt, settings.txt, language_order.txt, ...).
// Stari fajlovi se NE brišu — master grana i dalje može da ih koristi.
//
// Podaci koji nisu podešavanja (recent_files.json, bookmarks.json,
// recent_folders) ostaju u svojim fajlovima.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use crate::catalog;

const SETTINGS_VERSION: u32 = 1;
pub const DEFAULT_OUTPUT_NAME_PATTERN: &str = "{name}_({n})";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,

    // Appearance / window
    pub theme: String, // "light" | "auto" | "dark"
    pub window_width: i32,
    pub window_height: i32,

    // Processing
    pub processing_engine: String, // "ffmpeg" | "mkvmerge"

    // Output
    pub output_location_mode: String, // "same_as_source" | "custom"
    pub custom_output_path: Option<String>,
    /// Ime izlaznog fajla bez ".mkv": {name} = ime izvora, {n} = redni broj
    pub output_name_pattern: String,

    // Trake u izlazu
    pub clear_video_track_name: bool,
    /// Prva audio traka postaje default kad korisnik nijednu nije označio
    pub fallback_default_audio: bool,

    // Eksterni stream-ovi — flagovi za NOVE stream-ove
    pub srt_default: bool,
    pub srt_forced: bool,
    /// Dodavanje SRT-a skida default/forced sa postojećih titlova
    pub srt_clear_existing_flags: bool,
    pub external_audio_default: bool,

    // Auto-selekcija traka pri učitavanju fajla
    pub auto_select_default_audio: bool,
    pub auto_select_skip_commentary: bool,
    pub auto_select_audio_languages: Vec<String>,    // BCP 47
    pub auto_select_subtitle_languages: Vec<String>, // BCP 47

    // Files tab / Rename panel
    pub file_browser_initial_path: Option<String>,
    pub rename_folder_mode: String, // "sidebar" | "video" | "custom"
    pub rename_custom_folder: Option<String>,
    /// Rename Files: delete originals instead of moving them to the Trash / Recycle Bin
    pub rename_delete_permanently: bool,

    // Liste za padajuće menije — redosled = redosled u meniju, prvi = podrazumevani
    // Jedna lista jezika za titlove i audio (BCP 47 tagovi).
    // alias: verzija sa odvojenim listama — preuzima se lista za titlove
    #[serde(alias = "subtitle_languages")]
    pub languages: Vec<String>,
    pub subtitle_encodings: Vec<String>, // iconv nazivi

    // Queue
    pub queue_qc: crate::queue_qc::QcSettings,
}

impl Default for Settings {
    fn default() -> Self {
        let to_vec = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        Self {
            version: SETTINGS_VERSION,
            theme: "auto".to_string(),
            window_width: 680,
            window_height: 850,
            processing_engine: "ffmpeg".to_string(),
            output_location_mode: "same_as_source".to_string(),
            custom_output_path: None,
            output_name_pattern: DEFAULT_OUTPUT_NAME_PATTERN.to_string(),
            clear_video_track_name: true,
            fallback_default_audio: true,
            srt_default: true,
            srt_forced: true,
            srt_clear_existing_flags: true,
            external_audio_default: true,
            auto_select_default_audio: true,
            auto_select_skip_commentary: true,
            auto_select_audio_languages: to_vec(&["en"]),
            auto_select_subtitle_languages: to_vec(&["sr", "hr", "en"]),
            file_browser_initial_path: None,
            rename_folder_mode: "sidebar".to_string(),
            rename_custom_folder: None,
            rename_delete_permanently: false,
            languages: to_vec(catalog::DEFAULT_LANGUAGES),
            subtitle_encodings: to_vec(catalog::DEFAULT_SUBTITLE_ENCODINGS),
            queue_qc: Default::default(),
        }
    }
}

impl Settings {
    /// Popravi nevalidne/prazne vrednosti (ručno editovan fajl, stara verzija, ...)
    fn sanitize(&mut self) {
        let fix_langs = |list: &mut Vec<String>, defaults: &[&str]| {
            let mut out: Vec<String> = Vec::new();
            for code in list.iter() {
                // Normalizuj poznate kodove ("srp" → "sr"); nepoznate validne tagove zadrži
                let tag = catalog::normalize_language(code).unwrap_or_else(|| code.trim().to_string());
                if !tag.is_empty() && !out.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                    out.push(tag);
                }
            }
            if out.is_empty() {
                out = defaults.iter().map(|s| s.to_string()).collect();
            }
            *list = out;
        };
        fix_langs(&mut self.languages, catalog::DEFAULT_LANGUAGES);

        // Auto-select liste smeju biti prazne (= ne biraj po jeziku)
        for list in [&mut self.auto_select_audio_languages, &mut self.auto_select_subtitle_languages] {
            let mut out: Vec<String> = Vec::new();
            for code in list.iter() {
                let tag = catalog::normalize_language(code).unwrap_or_else(|| code.trim().to_string());
                if !tag.is_empty() && !out.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                    out.push(tag);
                }
            }
            *list = out;
        }

        self.output_name_pattern = sanitize_name_pattern(&self.output_name_pattern);

        let mut encs: Vec<String> = Vec::new();
        for e in &self.subtitle_encodings {
            let id = catalog::normalize_encoding(e);
            if !id.is_empty() && !encs.contains(&id) {
                encs.push(id);
            }
        }
        if encs.is_empty() {
            encs = catalog::DEFAULT_SUBTITLE_ENCODINGS.iter().map(|s| s.to_string()).collect();
        }
        self.subtitle_encodings = encs;

        if !matches!(self.theme.as_str(), "light" | "auto" | "dark") {
            self.theme = "auto".to_string();
        }
        if !matches!(self.processing_engine.as_str(), "ffmpeg" | "mkvmerge") {
            self.processing_engine = "ffmpeg".to_string();
        }
        if !matches!(self.output_location_mode.as_str(), "same_as_source" | "custom") {
            self.output_location_mode = "same_as_source".to_string();
        }
        if !matches!(self.rename_folder_mode.as_str(), "sidebar" | "video" | "custom") {
            self.rename_folder_mode = "sidebar".to_string();
        }
        self.version = SETTINGS_VERSION;
    }

    /// Prvi u listi = podrazumevani za nove SRT i audio stream-ove
    pub fn default_language(&self) -> String {
        self.languages.first().cloned().unwrap_or_else(|| "und".to_string())
    }

    pub fn default_subtitle_encoding(&self) -> String {
        self.subtitle_encodings.first().cloned().unwrap_or_else(|| "utf-8".to_string())
    }
}

/// Šablon imena: bez separatora putanje i bez ".mkv" na kraju; prazno → default
pub fn sanitize_name_pattern(pattern: &str) -> String {
    let mut p: String = pattern.chars().filter(|c| !matches!(c, '/' | '\\' | '\0')).collect();
    p = p.trim().to_string();
    if p.to_ascii_lowercase().ends_with(".mkv") {
        p.truncate(p.len() - 4);
        p = p.trim_end().to_string();
    }
    if p.is_empty() {
        DEFAULT_OUTPUT_NAME_PATTERN.to_string()
    } else {
        p
    }
}

// ── Global store ────────────────────────────────────────────────────────────

static STORE: OnceLock<Mutex<Settings>> = OnceLock::new();

fn store() -> &'static Mutex<Settings> {
    STORE.get_or_init(|| Mutex::new(load_from_disk()))
}

/// Snapshot trenutnih podešavanja
pub fn get() -> Settings {
    store().lock().map(|s| s.clone()).unwrap_or_default()
}

/// Izmeni podešavanja i odmah snimi na disk
pub fn update<F: FnOnce(&mut Settings)>(f: F) {
    if let Ok(mut s) = store().lock() {
        f(&mut s);
        s.sanitize();
        save_to_disk(&s);
    }
}

pub fn config_dir() -> PathBuf {
    let mut dir = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    dir.push("mkv-processor");
    if !dir.exists() {
        let _ = fs::create_dir_all(&dir);
    }
    dir
}

fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

fn load_from_disk() -> Settings {
    let path = settings_path();
    match fs::read_to_string(&path) {
        Ok(content) => match serde_json::from_str::<Settings>(&content) {
            Ok(mut s) => {
                s.sanitize();
                println!("⚙️ Loaded settings from {}", path.display());
                s
            }
            Err(e) => {
                // Ne gazi pokvaren fajl — sačuvaj kopiju da korisnik ne izgubi podešavanja
                let backup = path.with_extension("json.broken");
                let _ = fs::copy(&path, &backup);
                println!("⚠️ settings.json parse error ({}), backup: {} — using defaults", e, backup.display());
                let s = Settings::default();
                save_to_disk(&s);
                s
            }
        },
        Err(_) => {
            let mut s = migrate_legacy_files();
            s.sanitize();
            save_to_disk(&s);
            println!("⚙️ Created {} (migrated from legacy config files)", path.display());
            s
        }
    }
}

fn save_to_disk(s: &Settings) {
    let path = settings_path();
    let tmp = path.with_extension("json.tmp");
    match serde_json::to_string_pretty(s) {
        Ok(json) => {
            if fs::write(&tmp, json).and_then(|_| fs::rename(&tmp, &path)).is_err() {
                println!("⚠️ Error saving settings to {}", path.display());
            }
        }
        Err(e) => println!("⚠️ Error serializing settings: {}", e),
    }
}

// ── Migracija starih fajlova ────────────────────────────────────────────────

fn read_legacy(name: &str) -> Option<String> {
    fs::read_to_string(config_dir().join(name))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// "mode|path" ili "mode"
fn split_mode_path(content: &str) -> (String, Option<String>) {
    match content.split_once('|') {
        Some((m, p)) => (m.to_string(), Some(p.to_string()).filter(|p| !p.is_empty())),
        None => (content.to_string(), None),
    }
}

/// Stari format: "Serbian (srp)" → "sr"
fn legacy_language_line(line: &str) -> Option<String> {
    let code = line.rsplit_once('(')?.1.trim_end_matches(')').trim();
    catalog::normalize_language(code)
}

/// Stari format: "CP1250 (Windows-1250)", "UTF-8 (recommended)", "ASCII"
fn legacy_encoding_line(line: &str) -> Option<String> {
    let head = line.split('(').next().unwrap_or(line).trim();
    let id = catalog::normalize_encoding(head);
    catalog::find_encoding(&id).map(|e| e.id.to_string())
}

fn migrate_legacy_files() -> Settings {
    let mut s = Settings::default();

    if let Some(t) = read_legacy("theme.txt") {
        s.theme = t;
    }
    if let Some(w) = read_legacy("window_config.txt") {
        if let Some((a, b)) = w.split_once('x') {
            if let (Ok(a), Ok(b)) = (a.parse(), b.parse()) {
                s.window_width = a;
                s.window_height = b;
            }
        }
    }
    if let Some(e) = read_legacy("processing_engine.txt") {
        s.processing_engine = e;
    }
    if let Some(c) = read_legacy("settings.txt") {
        let (mode, path) = split_mode_path(&c);
        s.output_location_mode = mode;
        s.custom_output_path = path;
    }
    if let Some(c) = read_legacy("rename_folder.txt") {
        let (mode, path) = split_mode_path(&c);
        s.rename_folder_mode = mode;
        s.rename_custom_folder = path;
    }
    if let Some(p) = read_legacy("file_browser_initial_path.txt") {
        s.file_browser_initial_path = Some(p);
    }
    if let Some(c) = read_legacy("language_order.txt") {
        let langs: Vec<String> = c.lines().filter_map(legacy_language_line).collect();
        if !langs.is_empty() {
            s.languages = langs;
        }
    }
    if let Some(c) = read_legacy("encoding_order.txt") {
        let encs: Vec<String> = c.lines().filter_map(legacy_encoding_line).collect();
        if !encs.is_empty() {
            s.subtitle_encodings = encs;
        }
    }
    if let Some(c) = read_legacy("queue_qc.txt") {
        for line in c.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let val = v.trim() == "1" || v.trim().eq_ignore_ascii_case("true");
                match k.trim() {
                    "name_match" => s.queue_qc.check_name_match = val,
                    "series_continuity" => s.queue_qc.check_series_continuity = val,
                    "subtitle_present" => s.queue_qc.check_subtitle_present = val,
                    _ => {}
                }
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_lines() {
        assert_eq!(legacy_language_line("Serbian (srp)").as_deref(), Some("sr"));
        assert_eq!(legacy_language_line("Macedonian (mkd)").as_deref(), Some("mk"));
        assert_eq!(legacy_language_line("Montenegrin (cnr)").as_deref(), Some("cnr"));
        assert_eq!(legacy_encoding_line("CP1250 (Windows-1250)").as_deref(), Some("cp1250"));
        assert_eq!(legacy_encoding_line("UTF-8 (recommended)").as_deref(), Some("utf-8"));
        assert_eq!(legacy_encoding_line("ISO-8859-2 (Latin-2)").as_deref(), Some("iso-8859-2"));
        assert_eq!(legacy_encoding_line("ASCII").as_deref(), Some("utf-8"));
        assert_eq!(legacy_encoding_line("UTF-32"), None);
    }

    #[test]
    fn sanitize_dedups_and_normalizes() {
        let mut s = Settings::default();
        s.languages = vec!["srp".into(), "sr".into(), "eng".into()];
        s.subtitle_encodings = vec!["windows-1250".into(), "cp1250".into()];
        s.sanitize();
        assert_eq!(s.languages, vec!["sr", "en"]);
        assert_eq!(s.subtitle_encodings, vec!["cp1250"]);
    }

    #[test]
    fn name_pattern_sanitizing() {
        assert_eq!(sanitize_name_pattern("  {name} [remux].MKV "), "{name} [remux]");
        assert_eq!(sanitize_name_pattern("../{name}"), "..{name}");
        assert_eq!(sanitize_name_pattern("   "), DEFAULT_OUTPUT_NAME_PATTERN);
    }

    #[test]
    fn split_lists_from_previous_version() {
        let json = r#"{"subtitle_languages":["sr-Latn","en"],"audio_languages":["de"]}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert_eq!(s.languages, vec!["sr-Latn", "en"]);
    }
}

