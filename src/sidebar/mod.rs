pub mod sidebar;
pub mod files_tab;
pub mod info_tab;
pub mod queue_tab;
pub mod components;
pub mod rename_panel;

// Re-export main function for easy import
pub use sidebar::create_sidebar;
