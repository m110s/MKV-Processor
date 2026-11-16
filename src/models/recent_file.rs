use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::utils::file_types::FileKind;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentFile {
    pub path: String,
    pub filename: String,
    pub folder: String,
    pub last_used: chrono::DateTime<chrono::Utc>,
}

impl RecentFile {
    pub fn new(file_path: String) -> Self {
        let path_buf = PathBuf::from(&file_path);
        
        let filename = path_buf
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
            
        let folder = path_buf
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "Unknown".to_string());
        
        Self {
            path: file_path,
            filename,
            folder,
            last_used: chrono::Utc::now(),
        }
    }
    
    pub fn kind(&self) -> FileKind {
        FileKind::of(&self.path)
    }

    /// Sve reči upita moraju da se nađu u imenu ili folderu
    pub fn matches_search(&self, query: &str) -> bool {
        let haystack = format!("{} {}", self.filename, self.folder).to_lowercase();
        query
            .to_lowercase()
            .split_whitespace()
            .all(|word| haystack.contains(word))
    }

    /// "Just now", "5 min ago", "3 h ago", "Yesterday", "4 days ago", "Mar 12"
    pub fn last_used_text(&self) -> String {
        let local = self.last_used.with_timezone(&chrono::Local);
        let age = chrono::Local::now().signed_duration_since(local);
        if age.num_minutes() < 1 {
            "Just now".to_string()
        } else if age.num_hours() < 1 {
            format!("{} min ago", age.num_minutes())
        } else if age.num_days() < 1 {
            format!("{} h ago", age.num_hours())
        } else if age.num_days() < 2 {
            "Yesterday".to_string()
        } else if age.num_days() < 7 {
            format!("{} days ago", age.num_days())
        } else {
            local.format("%b %-d, %Y").to_string()
        }
    }
}
