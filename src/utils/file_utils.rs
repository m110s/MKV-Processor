use gtk4::prelude::*;
use gtk4::gio;

/// Open a file picker dialog using gtk::FileDialog (GTK 4.10+)
/// filters: &[("Description", &["*.ext1", "*.ext2"])]
pub fn open_file_dialog<F: Fn(Option<String>) + 'static>(
    window: &impl IsA<gtk4::Window>,
    title: &str,
    filters: &[(&str, &[&str])],
    initial_folder: Option<&str>,
    callback: F,
) {
    let dialog = gtk4::FileDialog::new();
    dialog.set_title(title);

    let filter_store = gio::ListStore::new::<gtk4::FileFilter>();
    for (name, patterns) in filters {
        let filter = gtk4::FileFilter::new();
        filter.set_name(Some(name));
        for pattern in *patterns {
            filter.add_pattern(pattern);
        }
        filter_store.append(&filter);
    }
    if filter_store.n_items() > 0 {
        dialog.set_filters(Some(&filter_store));
    }

    if let Some(folder) = initial_folder {
        let gfile = gio::File::for_path(folder);
        dialog.set_initial_folder(Some(&gfile));
    }

    dialog.open(Some(window), None::<&gio::Cancellable>, move |result| {
        let path = result.ok()
            .and_then(|f| f.path())
            .map(|p| p.to_string_lossy().to_string());
        callback(path);
    });
}

/// Open a folder picker dialog using gtk::FileDialog (GTK 4.10+)
pub fn open_folder_dialog<F: Fn(Option<String>) + 'static>(
    window: &impl IsA<gtk4::Window>,
    title: &str,
    callback: F,
) {
    let dialog = gtk4::FileDialog::new();
    dialog.set_title(title);

    dialog.select_folder(Some(window), None::<&gio::Cancellable>, move |result| {
        let path = result.ok()
            .and_then(|f| f.path())
            .map(|p| p.to_string_lossy().to_string());
        callback(path);
    });
}
