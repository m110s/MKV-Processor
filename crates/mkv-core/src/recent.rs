//! Nedavni fajlovi (recent_files.json): video i titlovi dele fajl, ali svaka
//! vrsta ima svoj limit — učitani titlovi ne izbacuju videe iz liste.
//! Podaci, ne podešavanja, pa nisu u settings.json.

use crate::models::RecentFile;
use crate::utils::file_types::FileKind;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

/// Po vrsti (video / titlovi)
pub const MAX_RECENT_FILES: usize = 15;

fn path() -> PathBuf {
    crate::settings::config_dir().join("recent_files.json")
}

pub fn load() -> Vec<RecentFile> {
    fs::read_to_string(path())
        .ok()
        .and_then(|c| serde_json::from_str::<Vec<RecentFile>>(&c).ok())
        .unwrap_or_default()
}

pub fn save(files: &[RecentFile]) {
    match serde_json::to_string_pretty(files) {
        Ok(json) => {
            if let Err(e) = fs::write(path(), json) {
                eprintln!("⚠️ Error saving recent files: {}", e);
            }
        }
        Err(e) => eprintln!("⚠️ Error serializing recent files: {}", e),
    }
}

/// Na vrh liste (postojeći unos se pomera)
pub fn add(file_path: String) {
    let mut files = load();
    files.retain(|f| f.path != file_path);
    files.insert(0, RecentFile::new(file_path));
    let mut counts = HashMap::new();
    files.retain(|f| {
        let n = counts.entry(f.kind()).or_insert(0usize);
        *n += 1;
        *n <= MAX_RECENT_FILES
    });
    save(&files);
}

pub fn remove(file_path: &str) {
    let mut files = load();
    files.retain(|f| f.path != file_path);
    save(&files);
}

/// Briše samo jednu vrstu (Clear u video listi ne briše titlove)
pub fn clear(kind: FileKind) {
    let mut files = load();
    files.retain(|f| f.kind() != kind);
    save(&files);
}

/// Unosi jedne vrste koji odgovaraju pretrazi (sve reči upita)
pub fn list(kind: FileKind, query: &str) -> (Vec<RecentFile>, usize) {
    let files: Vec<RecentFile> = load().into_iter().filter(|f| f.kind() == kind).collect();
    let total = files.len();
    (files.into_iter().filter(|f| f.matches_search(query)).collect(), total)
}
