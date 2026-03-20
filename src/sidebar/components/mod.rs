pub mod file_entry;
pub mod file_browser;
pub mod bookmarks;
#[allow(dead_code)]
pub mod recent_folders;

// Re-export commonly used functions and types
pub use file_entry::FileEntry;
pub use file_browser::create_file_browser;
pub use bookmarks::{BookmarkManager, create_bookmark_row};
// recent_folders module kept for potential future use
