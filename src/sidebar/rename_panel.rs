// sidebar/rename_panel.rs — Rename processed files panel
use gtk4::prelude::*;
use gtk4::{
    Box as GtkBox, Button, Entry, Label, ListBox, Orientation,
    ScrolledWindow, SelectionMode, PolicyType, Align,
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
    /// Full path of the original file, e.g. /foo/Movie.mkv (may not exist → unmatched)
    pub original_path: Option<PathBuf>,
    /// What the user wants to rename to (editable). None = unmatched, no proposal yet.
    pub target_name: Option<String>,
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
                    .filter(|p| p.original_path.is_some() || p.target_name.is_some())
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
                        // Determine target path
                        let target_path = match (&pair.original_path, &pair.target_name) {
                            (Some(orig), _) => orig.clone(),
                            (None, Some(name)) => {
                                pair.processed_path.parent()
                                    .unwrap_or(Path::new("/"))
                                    .join(name)
                            }
                            (None, None) => continue,
                        };

                        // Delete original (if it exists)
                        if target_path.exists() {
                            if let Err(e) = std::fs::remove_file(&target_path) {
                                errors.push(format!(
                                    "Delete {}: {}",
                                    target_path.file_name().unwrap_or_default().to_string_lossy(),
                                    e
                                ));
                                continue;
                            }
                        }

                        // Rename processed → target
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

                    // Re-scan folder to refresh list
                    let folder_opt = current_folder_cc.borrow().clone();
                    if let Some(folder) = folder_opt {
                        scan_folder_and_refresh(
                            &folder,
                            &pairs_listbox_cc,
                            &rename_button_cc,
                            &summary_label_cc,
                            &pairs_cc,
                        );
                    }

                    if !errors.is_empty() {
                        eprintln!("Rename errors: {:?}", errors);
                    }
                    println!("✅ Renamed {} file(s)", success);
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

    /// Call this to set the initial folder (from Files tab or loaded file).
    #[allow(dead_code)]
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

    let matched = found.iter().filter(|p| p.original_path.is_some()).count();
    let total = found.len();

    for pair in &found {
        let row = build_pair_row(pair, listbox, rename_button, summary_label, pairs);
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
fn find_processed_pairs(folder: &Path) -> Vec<RenamePair> {
    let re = regex::Regex::new(r"^(.+)_\((\d+)\)\.mkv$").unwrap();
    let mut pairs = Vec::new();

    let entries = match std::fs::read_dir(folder) {
        Ok(e) => e,
        Err(_) => return pairs,
    };

    for entry in entries.flatten() {
        let file_name = entry.file_name().to_string_lossy().to_string();
        if let Some(caps) = re.captures(&file_name) {
            let base = caps[1].to_string();
            let processed_path = entry.path();

            // Look for original: base.mkv in same folder
            let original_candidate = folder.join(format!("{}.mkv", base));
            let original_path = if original_candidate.exists() {
                Some(original_candidate)
            } else {
                None
            };

            let target_name = original_path
                .as_ref()
                .map(|p| p.file_name().unwrap_or_default().to_string_lossy().to_string());

            pairs.push(RenamePair {
                processed_path,
                original_path,
                target_name,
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
    _listbox: &ListBox,
    rename_button: &Button,
    summary_label: &Label,
    pairs: &Rc<RefCell<Vec<RenamePair>>>,
) -> gtk4::ListBoxRow {
    let row = gtk4::ListBoxRow::new();
    row.set_activatable(false);
    row.set_selectable(false);

    let vbox = GtkBox::new(Orientation::Vertical, 2);
    vbox.set_margin_start(12);
    vbox.set_margin_end(8);
    vbox.set_margin_top(8);
    vbox.set_margin_bottom(8);

    // ── Top line: processed filename (dim) ───────────────────────────────────
    let processed_name = pair
        .processed_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    let top_label = Label::new(Some(&processed_name));
    top_label.set_halign(Align::Start);
    top_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    top_label.set_xalign(0.0);
    top_label.add_css_class("dim-label");

    // ── Bottom line: target name (accent) + edit button ──────────────────────
    let bottom_row = GtkBox::new(Orientation::Horizontal, 4);

    let (bottom_text, is_matched) = match &pair.target_name {
        Some(name) => (name.clone(), pair.original_path.is_some()),
        None => ("Not matched".to_string(), false),
    };

    let bottom_label = Label::new(Some(&bottom_text));
    bottom_label.set_halign(Align::Start);
    bottom_label.set_hexpand(true);
    bottom_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    bottom_label.set_xalign(0.0);
    if is_matched {
        bottom_label.add_css_class("accent");
    } else {
        bottom_label.add_css_class("warning");
    }

    // Entry (hidden by default, shown on edit)
    let edit_entry = Entry::new();
    edit_entry.set_hexpand(true);
    edit_entry.set_text(&bottom_text);
    edit_entry.set_visible(false);

    let edit_button = Button::builder()
        .icon_name("edit-symbolic")
        .tooltip_text("Edit target name")
        .build();
    edit_button.add_css_class("flat");
    edit_button.add_css_class("circular");

    bottom_row.append(&bottom_label);
    bottom_row.append(&edit_entry);
    bottom_row.append(&edit_button);

    vbox.append(&top_label);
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

                let matched = pairs_ref.iter().filter(|p| p.original_path.is_some() || p.target_name.is_some()).count();
                rename_button_cc.set_sensitive(matched > 0);
                summary_label_cc.set_text(&format!(
                    "{} matched, {} unmatched",
                    pairs_ref.iter().filter(|p| p.original_path.is_some()).count(),
                    pairs_ref.iter().filter(|p| p.original_path.is_none()).count(),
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

    // Enter key in entry confirms edit
    {
        let edit_button_c = edit_button.clone();
        let key_ctrl = gtk4::EventControllerKey::new();
        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            if key == gtk4::gdk::Key::Return || key == gtk4::gdk::Key::KP_Enter {
                edit_button_c.emit_clicked();
                return gtk4::glib::Propagation::Stop;
            }
            gtk4::glib::Propagation::Proceed
        });
        edit_entry.add_controller(key_ctrl);
    }

    row
}
