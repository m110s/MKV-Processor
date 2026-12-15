//! mkv-core — sve što MKV Processor radi bez UI-ja: analiza fajla (ffprobe),
//! modeli, podešavanja, katalozi jezika/encoding-a, pravljenje FFmpeg/MKVToolNix
//! komandi i pokretanje poslova. Koriste ga i GTK (Linux) i gpui (Windows) UI.

pub mod apply_folder;
pub mod browse;
pub mod catalog;
pub mod info;
mod catalog_iso639_3;
pub mod models;
pub mod prefs;
pub mod process_check;
pub mod queue;
pub mod processing;
pub mod queue_qc;
pub mod recent;
pub mod rename;
pub mod settings;
pub mod utils;
