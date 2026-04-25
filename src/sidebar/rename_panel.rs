// sidebar/rename_panel.rs — Rename processed files panel
use gtk4::prelude::*;
use gtk4::{
    Box as GtkBox, Button, Entry, Label, ListBox, Orientation,
    ScrolledWindow, SelectionMode, PolicyType, Align, glib,
};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Clone)]
pub struct RenamePair {
    /// Full path of the processed file, e.g. /foo/Movie_(1).mkv
    pub processed_path: PathBuf,
    /// Full path of the original file to delete (Some = matched, None = unmatched)
    pub original_path: Option<PathBuf>,
    /// New name for matched pair (e.g. Movie.mkv). None = unmatched.
    pub target_name: Option<String>,
    /// Whether original was found on disk
    pub is_matched: bool,
}

#[allow(dead_code)]
pub struct RenamePanel {
    pub widget: adw::ToolbarView,
    pub folder_label: Label,
    pub pairs_listbox: ListBox,
    pub rescan_button: Button,
    pub rename_button: Button,
    pub summary_label: Label,
    pub pairs: Rc<RefCell<Vec<RenamePair>>>,
    pub current_folder: Rc<RefCell<Option<PathBuf>>>,
}

impl RenamePanel {
    pub fn build() -> Self {
        let pairs: Rc<RefCell<Vec<RenamePair>>> = Rc::new(RefCell::new(Vec::new()));
        let current_folder: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(None));

        // ── Header ────────────────────────────────────────────────────────────
        let header_bar = adw::HeaderBar::builder()
            .show_start_title_buttons(false)
            .show_end_title_buttons(false)
            .build();
        header_bar.set_title_widget(Some(
            &adw::WindowTitle::builder().title("Rename Files").build(),
        ));

        // ── Folder row ────────────────────────────────────────────────────────
        let folder_row = GtkBox::new(Orientation::Horizontal, 8);
        folder_row.set_margin_start(12);
        folder_row.set_margin_end(12);
        folder_row.set_margin_top(10);
        folder_row.set_margin_bottom(4);

        let folder_icon = Label::new(Some(""));
        folder_icon.add_css_class("dim-label");

        let folder_label = Label::new(Some("No folder selected"));
        folder_label.set_hexpand(true);
        folder_label.set_halign(Align::Start);
        folder_label.set_ellipsize(gtk4::pango::EllipsizeMode::Start);
        folder_label.add_css_class("dim-label");
        folder_label.add_css_class("bold");

        let browse_button = Button::builder()
            .icon_name("folder-open-symbolic")
            .tooltip_text("Choose folder")
            .build();
        browse_button.add_css_class("flat");
        browse_button.add_css_class("accent");

        folder_row.append(&folder_icon);
        folder_row.append(&folder_label);
        folder_row.append(&browse_button);

        // ── Pairs list ────────────────────────────────────────────────────────
        let pairs_listbox = ListBox::new();
        pairs_listbox.set_selection_mode(SelectionMode::None);
        pairs_listbox.add_css_class("boxed-list");

        let scrolled = ScrolledWindow::builder()
            .hscrollbar_policy(PolicyType::Never)
            .vscrollbar_policy(PolicyType::Automatic)
            .vexpand(true)
            .child(&pairs_listbox)
            .build();

        let pairs_frame = gtk4::Frame::new(None);
        pairs_frame.set_child(Some(&scrolled));
        pairs_frame.add_css_class("view");
        pairs_frame.add_css_class("card");
        pairs_frame.set_margin_start(12);
        pairs_frame.set_margin_end(12);
        pairs_frame.set_margin_top(4);
        pairs_frame.set_margin_bottom(4);
        pairs_frame.set_vexpand(true);

        // ── Bottom bar ────────────────────────────────────────────────────────
        let bottom_box = GtkBox::new(Orientation::Vertical, 4);
        bottom_box.set_margin_start(12);
        bottom_box.set_margin_end(12);
        bottom_box.set_margin_top(8);
        bottom_box.set_margin_bottom(12);

        let summary_label = Label::new(Some(""));
        summary_label.add_css_class("dim-label");
        summary_label.set_halign(Align::Center);

        let buttons_box = GtkBox::new(Orientation::Horizontal, 0);
        buttons_box.set_homogeneous(true);
        buttons_box.set_valign(Align::Center);

        let rescan_button = Button::with_label("Rescan");
        rescan_button.add_css_class("destructive-action");
        rescan_button.set_size_request(250, 40);
        rescan_button.set_hexpand(true);

        let rename_button = Button::with_label("Delete & Rename");
        rename_button.add_css_class("suggested-action");
        rename_button.set_size_request(250, 40);
        rename_button.set_hexpand(true);
        rename_button.set_sensitive(false);

        buttons_box.append(&rescan_button);
        buttons_box.append(&rename_button);

        bottom_box.append(&summary_label);
        bottom_box.append(&buttons_box);

        // ── Toolbar view ──────────────────────────────────────────────────────
        let content_box = GtkBox::new(Orientation::Vertical, 0);
        content_box.append(&folder_row);
        content_box.append(&pairs_frame);
        content_box.append(&bottom_box);

        let toolbar_view = adw::ToolbarView::new();
        toolbar_view.add_top_bar(&header_bar);
        toolbar_view.set_content(Some(&content_box));

        // ── Rescan button handler ─────────────────────────────────────────────
        {
            let pairs_listbox_c = pairs_listbox.clone();
            let rename_button_c = rename_button.clone();
            let summary_label_c = summary_label.clone();
            let pairs_c = pairs.clone();
            let current_folder_c = current_folder.clone();

            rescan_button.connect_clicked(move |_| {
                let folder_opt = current_folder_c.borrow().clone();
                if let Some(folder) = folder_opt {
                    scan_folder_and_refresh(
                        &folder,
                        &pairs_listbox_c,
                        &rename_button_c,
                        &summary_label_c,
                        &pairs_c,
                    );
                }
            });
        }

        // ── Browse button handler ─────────────────────────────────────────────
        {
            let folder_label_c = folder_label.clone();
            let pairs_listbox_c = pairs_listbox.clone();
            let rename_button_c = rename_button.clone();
            let summary_label_c = summary_label.clone();
            let pairs_c = pairs.clone();
            let current_folder_c = current_folder.clone();

            browse_button.connect_clicked(move |btn| {
                let dialog = gtk4::FileDialog::builder()
                    .title("Choose folder")
                    .modal(true)
                    .build();

                let folder_label_cc = folder_label_c.clone();
                let pairs_listbox_cc = pairs_listbox_c.clone();
                let rename_button_cc = rename_button_c.clone();
                let summary_label_cc = summary_label_c.clone();
                let pairs_cc = pairs_c.clone();
                let current_folder_cc = current_folder_c.clone();

                // Set initial folder to current folder if set
                if let Some(ref path) = *current_folder_c.borrow() {
                    let gfile = gtk4::gio::File::for_path(path);
                    dialog.set_initial_folder(Some(&gfile));
                }

                // Get parent window from button
                let window = btn
                    .root()
                    .and_then(|r| r.downcast::<gtk4::Window>().ok());

                dialog.select_folder(
                    window.as_ref(),
                    None::<&gtk4::gio::Cancellable>,
                    move |result| {
                        if let Ok(folder) = result {
                            if let Some(path) = folder.path() {
                                *current_folder_cc.borrow_mut() = Some(path.clone());
                                let display = path.to_string_lossy().to_string();
                                folder_label_cc.set_text(&display);
                                folder_label_cc.set_tooltip_text(Some(&display));
                                scan_folder_and_refresh(
                                    &path,
                                    &pairs_listbox_cc,
                                    &rename_button_cc,
                                    &summary_label_cc,
                                    &pairs_cc,
                                );
                            }
                        }
                    },
                );
            });
        }

        // ── Rename All handler ────────────────────────────────────────────────
        {
            let pairs_c = pairs.clone();
            let pairs_listbox_c = pairs_listbox.clone();
            let rename_button_c = rename_button.clone();
            let summary_label_c = summary_label.clone();
            let current_folder_c = current_folder.clone();

            rename_button.connect_clicked(move |_| {
                let pairs_ref = pairs_c.borrow();
                let actionable: Vec<&RenamePair> = pairs_ref
                    .iter()
                    .filter(|p| p.is_matched)
                    .collect();

                let count = actionable.len();
                if count == 0 {
                    return;
                }

                // Confirm dialog
                let dialog = adw::AlertDialog::builder()
                    .heading("Rename files?")
                    .body(format!(
                        "This will delete {} original file{} and rename the processed file{}.\n\nThis cannot be undone.",
                        count,
                        if count == 1 { "" } else { "s" },
                        if count == 1 { "" } else { "s" },
                    ))
                    .build();
                dialog.add_response("cancel", "Cancel");
                dialog.add_response("confirm", "Delete & Rename");
                dialog.set_response_appearance(
                    "confirm",
                    adw::ResponseAppearance::Destructive,
                );
                dialog.set_default_response(Some("cancel"));
                dialog.set_close_response("cancel");
                dialog.set_prefer_wide_layout(true);

                let pairs_cc = pairs_c.clone();
                let pairs_listbox_cc = pairs_listbox_c.clone();
                let rename_button_cc = rename_button_c.clone();
                let summary_label_cc = summary_label_c.clone();
                let current_folder_cc = current_folder_c.clone();

                dialog.connect_response(None, move |_, response| {
                    if response != "confirm" {
                        return;
                    }

                    let pairs_ref = pairs_cc.borrow();
                    let mut success = 0usize;
                    let mut errors: Vec<String> = Vec::new();

                    for pair in pairs_ref.iter() {
                        let target_name = match &pair.target_name {
                            Some(n) => n,
                            None => continue,
                        };

                        let target_path = pair.processed_path.parent()
                            .unwrap_or(Path::new("/"))
                            .join(target_name);

                        // Delete original source file (any extension)
                        if let Some(orig) = &pair.original_path {
                            if orig.exists() {
                                if let Err(e) = std::fs::remove_file(orig) {
                                    errors.push(format!(
                                        "Delete {}: {}",
                                        orig.file_name().unwrap_or_default().to_string_lossy(),
                                        e
                                    ));
                                    continue;
                                }
                            }
                        }

                        // Rename processed → clean .mkv name
                        if let Err(e) = std::fs::rename(&pair.processed_path, &target_path) {
                            errors.push(format!(
                                "Rename {}: {}",
                                pair.processed_path.file_name().unwrap_or_default().to_string_lossy(),
                                e
                            ));
                        } else {
                            success += 1;
                        }
                    }
                    drop(pairs_ref);

                    if !errors.is_empty() {
                        eprintln!("Rename errors: {:?}", errors);
                    }
                    println!("✅ Renamed {} file(s)", success);

                    // Defer rescan until after dialog is fully dismissed
                    let folder_opt = current_folder_cc.borrow().clone();
                    if let Some(folder) = folder_opt {
                        let pairs_listbox_ccc = pairs_listbox_cc.clone();
                        let rename_button_ccc = rename_button_cc.clone();
                        let summary_label_ccc = summary_label_cc.clone();
                        let pairs_ccc = pairs_cc.clone();
                        gtk4::glib::idle_add_local_once(move || {
                            scan_folder_and_refresh(
                                &folder,
                                &pairs_listbox_ccc,
                                &rename_button_ccc,
                                &summary_label_ccc,
                                &pairs_ccc,
                            );
                        });
                    }
                });

                // Present dialog — find parent window
                let window = rename_button_c
                    .root()
                    .and_then(|r| r.downcast::<gtk4::Window>().ok());
                dialog.present(window.as_ref());
            });
        }

        RenamePanel {
            widget: toolbar_view,
            folder_label,
            pairs_listbox,
            rescan_button,
            rename_button,
            summary_label,
            pairs,
            current_folder,
        }
    }

    /// Set folder and scan. Called from toggle handler.
    pub fn set_folder(&self, path: &Path) {
        *self.current_folder.borrow_mut() = Some(path.to_path_buf());
        let display = path.to_string_lossy().to_string();
        self.folder_label.set_text(&display);
        self.folder_label.set_tooltip_text(Some(&display));
        scan_folder_and_refresh(
            path,
            &self.pairs_listbox,
            &self.rename_button,
            &self.summary_label,
            &self.pairs,
        );
    }

    /// Rescan current folder (if set).
    pub fn rescan(&self) {
        let folder_opt = self.current_folder.borrow().clone();
        if let Some(path) = folder_opt {
            scan_folder_and_refresh(
                &path,
                &self.pairs_listbox,
                &self.rename_button,
                &self.summary_label,
                &self.pairs,
            );
        }
    }
}

// ── Scanning & UI building ────────────────────────────────────────────────────

/// Scan folder for `_(N).mkv` files, match with originals, rebuild listbox.
pub fn scan_folder_and_refresh(
    folder: &Path,
    listbox: &ListBox,
    rename_button: &Button,
    summary_label: &Label,
    pairs: &Rc<RefCell<Vec<RenamePair>>>,
) {
    let found = find_processed_pairs(folder);

    // Rebuild listbox
    while let Some(child) = listbox.first_child() {
        listbox.remove(&child);
    }

    let matched = found.iter().filter(|p| p.is_matched).count();
    let total = found.len();

    for (i, pair) in found.iter().enumerate() {
        let row = build_pair_row(pair, i, listbox, rename_button, summary_label, pairs);
        listbox.append(&row);
    }

    *pairs.borrow_mut() = found;

    rename_button.set_sensitive(matched > 0);

    if total == 0 {
        summary_label.set_text("No processed files found");
    } else {
        summary_label.set_text(&format!(
            "{} matched, {} unmatched",
            matched,
            total - matched
        ));
    }
}

/// Find all `_(N).mkv` files in folder and match with originals.
/// Per unique base name, only the highest-N file gets matched to the original.
/// Lower-N files (older versions) are unmatched.
fn find_processed_pairs(folder: &Path) -> Vec<RenamePair> {
    let re = regex::Regex::new(r"^(.+)_\((\d+)\)\.mkv$").unwrap();

    let entries = match std::fs::read_dir(folder) {
        Ok(e) => e,
        Err(_) => return Vec::new(),
    };

    // Group by base name: base -> Vec<(N, path)>
    let mut groups: std::collections::HashMap<String, Vec<(u32, std::path::PathBuf)>> =
        std::collections::HashMap::new();

    for entry in entries.flatten() {
        let file_name = entry.file_name().to_string_lossy().to_string();
        if let Some(caps) = re.captures(&file_name) {
            let base = caps[1].to_string();
            let n: u32 = caps[2].parse().unwrap_or(1);
            groups.entry(base).or_default().push((n, entry.path()));
        }
    }

    let mut pairs = Vec::new();

    for (base, mut versions) in groups {
        // Highest N first — most recent processed file
        versions.sort_by(|a, b| b.0.cmp(&a.0));

        // Clean base: strip trailing separators (-, _, .) so target name is clean
        let clean_base = base.trim_end_matches(|c| c == '-' || c == '_' || c == '.').to_string();

        let source_extensions = ["mkv", "mp4", "avi", "m4v", "mov", "ts", "wmv"];
        let original_candidate = source_extensions.iter()
            .map(|ext| folder.join(format!("{}.{}", base, ext)))
            .find(|p| p.exists());
        let original_exists = original_candidate.is_some();

        // Clean target: always .mkv (processed output is always mkv)
        let clean_target = format!("{}.mkv", clean_base);

        for (i, (_n, path)) in versions.into_iter().enumerate() {
            let is_matched = i == 0 && original_exists;
            let original_path = if is_matched { original_candidate.clone() } else { None };
            let target_name = if is_matched { Some(clean_target.clone()) } else { None };

            pairs.push(RenamePair {
                processed_path: path,
                original_path,
                target_name,
                is_matched,
            });
        }
    }

    // Sort: matched first, then by filename
    pairs.sort_by(|a, b| {
        let a_matched = a.original_path.is_some();
        let b_matched = b.original_path.is_some();
        b_matched.cmp(&a_matched).then_with(|| {
            a.processed_path.file_name().cmp(&b.processed_path.file_name())
        })
    });

    pairs
}

/// Build a single pair row widget.
fn build_pair_row(
    pair: &RenamePair,
    row_index: usize,
    _listbox: &ListBox,
    rename_button: &Button,
    summary_label: &Label,
    pairs: &Rc<RefCell<Vec<RenamePair>>>,
) -> gtk4::ListBoxRow {
    let row = gtk4::ListBoxRow::new();
    row.set_activatable(false);
    row.set_selectable(false);

    let vbox = GtkBox::new(Orientation::Vertical, 4);
    vbox.set_margin_start(12);
    vbox.set_margin_end(8);
    vbox.set_margin_top(if row_index == 0 { 6 } else { 14 });
    vbox.set_margin_bottom(6);

    // ── Row 0 (matched only): original filename with strikethrough ──────────────
    if pair.is_matched {
        if let Some(orig_path) = &pair.original_path {
            let orig_name = orig_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let delete_row = GtkBox::new(Orientation::Horizontal, 6);
            let delete_icon = gtk4::Image::from_icon_name("window-close-symbolic");
            delete_icon.add_css_class("destructive-color-icon");
            delete_icon.set_valign(Align::Center);
            let delete_label = Label::new(None);
            delete_label.set_halign(Align::Start);
            delete_label.set_hexpand(true);
            delete_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
            delete_label.set_xalign(0.0);
            delete_label.add_css_class("dim-label");
            delete_label.set_markup(&format!("<s>{}</s>", glib::markup_escape_text(&orig_name)));
            delete_label.set_tooltip_text(Some(&orig_name));
            delete_row.set_margin_bottom(10);
            delete_row.append(&delete_icon);
            delete_row.append(&delete_label);
            vbox.append(&delete_row);
        }
    }

    // ── Row 1: processed filename (dim) ──────────────────────────────────────
    let processed_name = pair
        .processed_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    let top_row = GtkBox::new(Orientation::Horizontal, 6);
    let top_icon = gtk4::Image::from_icon_name("go-next-symbolic");
    if pair.is_matched {
        top_icon.add_css_class("accent");
    } else {
        top_icon.add_css_class("dim-label");
    }
    top_icon.set_valign(Align::Center);
    let top_label = Label::new(Some(&processed_name));
    top_label.set_halign(Align::Start);
    top_label.set_hexpand(true);
    top_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    top_label.set_xalign(0.0);
    top_label.add_css_class("dim-label");
    top_label.set_tooltip_text(Some(&processed_name));
    top_row.append(&top_icon);
    top_row.append(&top_label);

    // ── Row 2: target name (accent) + edit button ────────────────────────────
    let bottom_row = GtkBox::new(Orientation::Horizontal, 4);

    let is_matched = pair.is_matched;

    // Matched → target name (accent+bold), unmatched → own _(N) filename (warning/brown)
    let bottom_text = if is_matched {
        pair.target_name.clone().unwrap_or_default()
    } else {
        pair.processed_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string()
    };

    // Edit prefill: always start from what's shown in the label
    let edit_prefill = bottom_text.clone();

    // Bottom icon: ✓ green for matched, nothing for unmatched
    let bottom_icon = gtk4::Image::from_icon_name(
        if is_matched { "emblem-ok-symbolic" } else { "go-next-symbolic" }
    );
    if is_matched {
        bottom_icon.add_css_class("success-color-icon");
    } else {
        bottom_icon.add_css_class("dim-label");
    }
    bottom_icon.set_valign(Align::Center);

    let bottom_label = Label::new(Some(&bottom_text));
    bottom_label.set_halign(Align::Start);
    bottom_label.set_hexpand(true);
    bottom_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    bottom_label.set_xalign(0.0);
    bottom_label.set_tooltip_text(Some(&bottom_text));
    if is_matched {
        bottom_label.add_css_class("bold");
        bottom_label.add_css_class("accent");
    } else {
        bottom_label.add_css_class("warning");
    }

    // Entry (hidden by default, shown on edit)
    let edit_entry = Entry::new();
    edit_entry.set_hexpand(true);
    edit_entry.set_text(&edit_prefill);
    edit_entry.set_visible(false);
    edit_entry.add_css_class("rename-entry");

    let edit_button = Button::builder()
        .icon_name("edit-symbolic")
        .tooltip_text("Edit target name")
        .build();
    edit_button.add_css_class("flat");
    edit_button.add_css_class("circular");
    edit_button.set_margin_top(0);
    edit_button.set_margin_bottom(0);

    bottom_row.append(&bottom_icon);
    bottom_row.append(&bottom_label);
    bottom_row.append(&edit_entry);
    bottom_row.append(&edit_button);

    vbox.append(&top_row);
    vbox.append(&bottom_row);
    row.set_child(Some(&vbox));

    // ── Edit button toggle (same pattern as title_edit_button) ───────────────
    let processed_path = pair.processed_path.clone();
    let pairs_c = pairs.clone();
    let rename_button_c = rename_button.clone();
    let summary_label_c = summary_label.clone();
    let editing = Rc::new(Cell::new(false));

    {
        let bottom_label_c = bottom_label.clone();
        let edit_entry_c = edit_entry.clone();
        let processed_path_c = processed_path.clone();
        let pairs_cc = pairs_c.clone();
        let rename_button_cc = rename_button_c.clone();
        let summary_label_cc = summary_label_c.clone();
        let editing_c = editing.clone();

        edit_button.connect_clicked(move |btn| {
            if editing_c.get() {
                // Save mode
                editing_c.set(false);
                let new_name = edit_entry_c.text().to_string();
                bottom_label_c.set_text(&new_name);
                bottom_label_c.remove_css_class("warning");
                bottom_label_c.add_css_class("accent");
                edit_entry_c.set_visible(false);
                bottom_label_c.set_visible(true);
                btn.set_icon_name("edit-symbolic");
                btn.set_tooltip_text(Some("Edit target name"));

                // Update pairs data
                let mut pairs_ref = pairs_cc.borrow_mut();
                if let Some(p) = pairs_ref
                    .iter_mut()
                    .find(|p| p.processed_path == processed_path_c)
                {
                    p.target_name = Some(new_name);
                }

                let matched = pairs_ref.iter().filter(|p| p.is_matched).count();
                rename_button_cc.set_sensitive(matched > 0);
                summary_label_cc.set_text(&format!(
                    "{} matched, {} unmatched",
                    matched,
                    pairs_ref.len() - matched,
                ));
            } else {
                // Edit mode
                editing_c.set(true);
                bottom_label_c.set_visible(false);
                edit_entry_c.set_visible(true);
                edit_entry_c.grab_focus();
                edit_entry_c.select_region(0, -1);
                btn.set_icon_name("checkmark-symbolic");
                btn.set_tooltip_text(Some("Save name"));
            }
        });
    }

    // Live validation: disable confirm if typed name already exists on disk
    {
        let edit_button_c = edit_button.clone();
        let processed_path_c = processed_path.clone();
        edit_entry.connect_changed(move |entry| {
            let name = entry.text();
            if name.is_empty() {
                edit_button_c.set_sensitive(false);
                return;
            }
            let folder = processed_path_c.parent().unwrap_or(Path::new("/"));
            let candidate = folder.join(name.as_str());
            let exists = candidate.exists();
            edit_button_c.set_sensitive(!exists);
            if exists {
                entry.add_css_class("error");
            } else {
                entry.remove_css_class("error");
            }
        });
    }

    // Enter key in entry confirms edit
    {
        let edit_button_c = edit_button.clone();
        let key_ctrl = gtk4::EventControllerKey::new();
        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            if key == gtk4::gdk::Key::Return || key == gtk4::gdk::Key::KP_Enter {
                if edit_button_c.is_sensitive() {
                    edit_button_c.emit_clicked();
                }
                return gtk4::glib::Propagation::Stop;
            }
            gtk4::glib::Propagation::Proceed
        });
        edit_entry.add_controller(key_ctrl);
    }

    row
}
