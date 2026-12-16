//! Rename Processed Files: `Movie_(1).mkv` → `Movie.mkv`, original deleted.
//! Logic shared by the GTK and Windows panels.
//!
//! Per base name only the newest processed file (highest N) is matched with the
//! original; older versions are listed unmatched. A name can be edited on any
//! row; every row with a target name is renamed.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct RenamePair {
    /// Full path of the processed file, e.g. /foo/Movie_(1).mkv
    pub processed_path: PathBuf,
    /// Original file to delete (Some = matched)
    pub original_path: Option<PathBuf>,
    /// New name (matched: `Movie.mkv`; unmatched: None until edited)
    pub target_name: Option<String>,
    /// Original was found on disk
    pub is_matched: bool,
}

pub const PANEL_TITLE: &str = "Rename Files";
pub const BUTTON_TOOLTIP: &str = "Rename Processed Files (Ctrl+Shift+R)";
pub const NO_FOLDER: &str = "No folder selected";
pub const CONFIRM_TITLE: &str = "Rename files?";
pub const CONFIRM_BUTTON: &str = "Delete & Rename";

const SOURCE_EXTENSIONS: [&str; 7] = ["mkv", "mp4", "avi", "m4v", "mov", "ts", "wmv"];

/// Find all `_(N).mkv` files in the folder and match them with originals
pub fn find_processed_pairs(folder: &Path) -> Vec<RenamePair> {
    let re = regex::Regex::new(r"^(.+)_\((\d+)\)\.mkv$").unwrap();
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };

    // base → [(N, path)]
    let mut groups: std::collections::HashMap<String, Vec<(u32, PathBuf)>> = std::collections::HashMap::new();
    for entry in entries.flatten() {
        let file_name = entry.file_name().to_string_lossy().to_string();
        if let Some(caps) = re.captures(&file_name) {
            let n: u32 = caps[2].parse().unwrap_or(1);
            groups.entry(caps[1].to_string()).or_default().push((n, entry.path()));
        }
    }

    let mut pairs = Vec::new();
    for (base, mut versions) in groups {
        // Highest N first — the most recent processed file
        versions.sort_by(|a, b| b.0.cmp(&a.0));
        // Clean base: no trailing separators (-, _, .)
        let clean_base = base.trim_end_matches(['-', '_', '.']).to_string();
        let original = SOURCE_EXTENSIONS.iter().map(|ext| folder.join(format!("{base}.{ext}"))).find(|p| p.exists());
        // Processed output is always mkv
        let clean_target = format!("{clean_base}.mkv");

        for (i, (_, path)) in versions.into_iter().enumerate() {
            let is_matched = i == 0 && original.is_some();
            pairs.push(RenamePair {
                processed_path: path,
                original_path: if is_matched { original.clone() } else { None },
                target_name: is_matched.then(|| clean_target.clone()),
                is_matched,
            });
        }
    }

    // Matched first, then by file name
    pairs.sort_by(|a, b| {
        b.original_path
            .is_some()
            .cmp(&a.original_path.is_some())
            .then_with(|| a.processed_path.file_name().cmp(&b.processed_path.file_name()))
    });
    pairs
}

/// Text under the list
pub fn summary_text(pairs: &[RenamePair]) -> String {
    if pairs.is_empty() {
        return "No processed files found".to_string();
    }
    let matched = pairs.iter().filter(|p| p.is_matched).count();
    format!("{} matched, {} unmatched", matched, pairs.len() - matched)
}

/// Rows that will be renamed (matched, or unmatched with an edited name)
pub fn actionable(pairs: &[RenamePair]) -> usize {
    pairs.iter().filter(|p| p.target_name.is_some()).count()
}

/// Shown name in the second line: target, or the file's own `_(N)` name
pub fn shown_target(pair: &RenamePair) -> String {
    pair.target_name.clone().unwrap_or_else(|| file_name(&pair.processed_path))
}

pub fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// Trash on Linux, Recycle Bin on Windows
pub const BIN: &str = if cfg!(windows) { "Recycle Bin" } else { "Trash" };

/// Preferences › Files switch
pub const PERMANENT_PREF_TITLE: &str = "Delete Originals Permanently";

pub fn permanent_pref_subtitle() -> String {
    format!("Rename Files deletes original files instead of moving them to the {BIN}")
}

/// Body of the confirmation dialog; `permanent` = Preferences › Delete Originals Permanently
pub fn confirm_text(pairs: &[RenamePair], permanent: bool) -> String {
    let deletes = pairs.iter().filter(|p| p.target_name.is_some() && p.original_path.is_some()).count();
    let renames = actionable(pairs);
    let s = |n: usize| if n == 1 { "" } else { "s" };
    let action = if permanent {
        format!("delete {deletes} original file{}", s(deletes))
    } else {
        format!("move {deletes} original file{} to the {BIN}", s(deletes))
    };
    let rename = if deletes == renames {
        format!("rename the processed file{}", s(deletes))
    } else {
        format!("rename {renames} processed file{}", s(renames))
    };
    let tail = if permanent { "\n\nThis cannot be undone." } else { "" };
    format!("This will {action} and {rename}.{tail}")
}

/// Typed target name: Ok, or why it can't be used
pub fn validate_target(pair: &RenamePair, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Enter a name".to_string());
    }
    if name.contains(['/', '\\']) || (cfg!(windows) && name.contains([':', '*', '?', '"', '<', '>', '|'])) {
        return Err("The name contains characters that can't be used".to_string());
    }
    let folder = pair.processed_path.parent().unwrap_or(Path::new("/"));
    let target = folder.join(name);
    // The original is deleted first, so its name is free
    let is_original = pair.original_path.as_deref().is_some_and(|o| same_path(o, &target));
    if target.exists() && !is_original && !same_path(&target, &pair.processed_path) {
        return Err("A file with this name already exists".to_string());
    }
    Ok(())
}

/// Edited name of a row (any row — unmatched ones become actionable)
pub fn set_target(pairs: &mut [RenamePair], processed_path: &Path, name: &str) {
    if let Some(p) = pairs.iter_mut().find(|p| p.processed_path == processed_path) {
        p.target_name = Some(name.trim().to_string());
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct RenameOutcome {
    pub renamed: usize,
    pub errors: Vec<String>,
}

impl RenameOutcome {
    pub fn text(&self) -> String {
        let s = |n: usize| if n == 1 { "" } else { "s" };
        if self.errors.is_empty() {
            format!("Renamed {} file{}", self.renamed, s(self.renamed))
        } else {
            format!("Renamed {} file{}, {} failed", self.renamed, s(self.renamed), self.errors.len())
        }
    }
}

/// Remove originals with `remove` (Trash / Recycle Bin, or `delete_permanently`)
/// and rename. A row whose target name is taken by another file is skipped
/// before anything is removed (fs::rename would overwrite it).
pub fn apply(pairs: &[RenamePair], remove: impl Fn(&Path) -> Result<(), String>) -> RenameOutcome {
    let mut out = RenameOutcome::default();
    for pair in pairs {
        let Some(target_name) = &pair.target_name else { continue };
        let processed = file_name(&pair.processed_path);
        if let Err(e) = validate_target(pair, target_name) {
            out.errors.push(format!("{processed}: {e}"));
            continue;
        }
        let target = pair.processed_path.parent().unwrap_or(Path::new("/")).join(target_name.trim());
        if let Some(orig) = &pair.original_path {
            if orig.exists() {
                if let Err(e) = remove(orig) {
                    out.errors.push(format!("{}: {}", file_name(orig), e));
                    continue;
                }
            }
        }
        match std::fs::rename(&pair.processed_path, &target) {
            Ok(()) => out.renamed += 1,
            Err(e) => out.errors.push(format!("Rename {processed}: {e}")),
        }
    }
    out
}

/// Permanent removal (Preferences › Delete Originals Permanently)
pub fn delete_permanently(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|e| e.to_string())
}

/// Preferences › Delete Originals Permanently
pub fn deletes_permanently() -> bool {
    crate::settings::get().rename_delete_permanently
}

/// Folder scanned when the panel opens (Preferences › Rename Panel Folder):
/// "sidebar" = Files tab, "video" = the loaded video's folder, "custom".
/// Read from settings — the AppState copy was reset with every loaded file.
pub fn panel_folder(files_tab: Option<&Path>, video: Option<&str>) -> Option<PathBuf> {
    let s = crate::settings::get();
    let video_dir = || video.and_then(|v| Path::new(v).parent().map(Path::to_path_buf));
    match s.rename_folder_mode.as_str() {
        "video" => video_dir(),
        "custom" => s.rename_custom_folder.clone().map(PathBuf::from),
        _ => files_tab.map(Path::to_path_buf).or_else(video_dir),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mkvp-rename-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn touch(d: &Path, name: &str, body: &str) {
        std::fs::write(d.join(name), body).unwrap();
    }

    #[test]
    fn matches_newest_and_renames() {
        let d = dir("basic");
        touch(&d, "Movie.mkv", "orig");
        touch(&d, "Movie_(1).mkv", "old");
        touch(&d, "Movie_(2).mkv", "new");
        touch(&d, "Other_(1).mkv", "x");
        let pairs = find_processed_pairs(&d);
        assert_eq!(pairs.len(), 3);
        assert_eq!(file_name(&pairs[0].processed_path), "Movie_(2).mkv");
        assert_eq!(pairs[0].target_name.as_deref(), Some("Movie.mkv"));
        assert_eq!(summary_text(&pairs), "1 matched, 2 unmatched");
        assert_eq!(actionable(&pairs), 1);

        let out = apply(&pairs, delete_permanently);
        assert_eq!(out, RenameOutcome { renamed: 1, errors: vec![] });
        assert_eq!(std::fs::read_to_string(d.join("Movie.mkv")).unwrap(), "new");
        assert!(!d.join("Movie_(2).mkv").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn never_overwrites_another_file() {
        // "Movie-.mp4" → target "Movie.mkv" (separator trimmed), which is another file
        let d = dir("clash");
        touch(&d, "Movie-.mp4", "orig");
        touch(&d, "Movie.mkv", "someone else's");
        touch(&d, "Movie-_(1).mkv", "new");
        let pairs = find_processed_pairs(&d);
        assert_eq!(pairs[0].target_name.as_deref(), Some("Movie.mkv"));
        let out = apply(&pairs, delete_permanently);
        assert_eq!(out.renamed, 0);
        assert_eq!(out.errors.len(), 1);
        // Nothing deleted, nothing overwritten
        assert!(d.join("Movie-.mp4").exists());
        assert_eq!(std::fs::read_to_string(d.join("Movie.mkv")).unwrap(), "someone else's");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn edited_unmatched_row_is_renamed() {
        let d = dir("edit");
        touch(&d, "Clip_(1).mkv", "x");
        let mut pairs = find_processed_pairs(&d);
        assert_eq!(actionable(&pairs), 0);
        assert!(validate_target(&pairs[0], "Clip_(1).mkv").is_ok());
        assert!(validate_target(&pairs[0], "a/b.mkv").is_err());
        let path = pairs[0].processed_path.clone();
        set_target(&mut pairs, &path, "Clip.mkv");
        assert_eq!(actionable(&pairs), 1);
        assert_eq!(confirm_text(&pairs, true), "This will delete 0 original files and rename 1 processed file.\n\nThis cannot be undone.");
        assert_eq!(
            confirm_text(&pairs, false),
            format!("This will move 0 original files to the {BIN} and rename 1 processed file.")
        );
        assert_eq!(apply(&pairs, delete_permanently).text(), "Renamed 1 file");
        assert!(d.join("Clip.mkv").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
