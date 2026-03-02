pub mod file_browser;
pub mod bookmarks;
pub mod recent_folders;

// Re-export commonly used functions and types
pub use file_browser::create_file_browser;
pub use bookmarks::{BookmarkManager, create_bookmark_row};
pub use recent_folders::{RecentFoldersManager, create_recent_folders_section};
