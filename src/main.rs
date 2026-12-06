use libadwaita as adw;
use libadwaita::prelude::*;

mod app;
mod catalog;
mod catalog_iso639_3;
mod models;
mod processing;
mod apply_folder;
mod queue_qc;
mod settings;
mod sidebar;
mod ui;
mod utils;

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
