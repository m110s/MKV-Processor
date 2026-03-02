use serde::{Deserialize, Serialize};
use std::path::PathBuf;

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
    
    pub fn matches_search(&self, query: &str) -> bool {
        let query_lower = query.to_lowercase();
        self.filename.to_lowercase().contains(&query_lower) ||
        self.folder.to_lowercase().contains(&query_lower)
    }
}
