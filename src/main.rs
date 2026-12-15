use libadwaita as adw;
use libadwaita::prelude::*;

mod app;
mod sidebar;
mod ui;
mod utils;

// Logika bez UI-ja je u crates/mkv-core (deli je i Windows/gpui verzija);
// ovi `use` čuvaju stare putanje `crate::processing::…`, `crate::models::…` itd.
use mkv_core::{apply_folder, catalog, models, process_check, processing, queue, queue_qc, recent, rename, settings};

use app::MkvProcessorApp;

fn main() -> libadwaita::glib::ExitCode {
    adw::init().expect("Adwaita initialization failed");

    let app = adw::Application::builder()
        .application_id("io.github.m110s.MkvProcessor")
        .build();

    app.connect_activate(|app| {
        let _app_instance = MkvProcessorApp::new(app);
    });

    app.run()
}
