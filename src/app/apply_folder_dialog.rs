//! "Apply to Folder…" (headerbar, Ctrl+Shift+A): the loaded video's setup on the
//! other videos of its folder → queue. Logic in `crate::apply_folder`.

use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use crate::app::MkvProcessorApp;
use crate::apply_folder::{self, Prepared};

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

fn display_path(p: &Path) -> String {
    let s = p.to_string_lossy().to_string();
    match dirs::home_dir().map(|h| h.to_string_lossy().to_string()) {
        Some(home) if s == home => "~".to_string(),
        Some(home) if s.starts_with(&format!("{home}/")) => format!("~{}", &s[home.len()..]),
        _ => s,
    }
}

pub fn show(app_instance: Rc<RefCell<MkvProcessorApp>>) {
    let (window, toasts, source) = {
        let app = app_instance.borrow();
        let mut st = app.state.borrow().clone();
        st.refresh_operation();
        (app.window.clone(), app.toast_overlay.clone(), st)
    };
    let toast = |msg: &str| toasts.add_toast(adw::Toast::builder().title(msg).timeout(3).build());

    if source.input_file.is_none() {
        toast("Load a video first");
        return;
    }
    if crate::sidebar::queue_tab::is_processing() {
        toast("The queue is being processed — try again when it's done");
        return;
    }
    let Some(scan) = apply_folder::scan(&source) else {
        toast("The video's folder could not be read");
        return;
    };
    let others = scan.candidates.iter().filter(|c| !c.is_source).count();
    if others == 0 {
        toast("No other videos in this folder or its subfolders");
        return;
    }

    let source_name = file_name(Path::new(source.input_file.as_deref().unwrap_or("")));
    let root = scan.root.clone();

    // ── Body: folder, then a spinner while the videos are checked, then the list ──
    // Širina: Clamp ograničava i PRIRODNU širinu (duga imena se skraćuju „…“ na kraju
    // umesto da šire dijalog); u uskom prozoru koliko stane
    let body_width = (window.width() - 120).clamp(300, 580);
    let body = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(8)
        .width_request(body_width)
        .build();
    let folder = gtk4::Label::builder()
        .label(apply_folder::folder_line(&display_path(&root)))
        .xalign(0.0)
        .ellipsize(gtk4::pango::EllipsizeMode::Start)
        .css_classes(["caption", "dimmed"])
        .tooltip_text(root.to_string_lossy().as_ref())
        .build();
    body.append(&folder);

    let stack = gtk4::Stack::new();
    let loading = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .valign(gtk4::Align::Center)
        .margin_top(24)
        .margin_bottom(24)
        .build();
    let spinner = adw::Spinner::builder().width_request(32).height_request(32).build();
    loading.append(&spinner);
    loading.append(
        &gtk4::Label::builder()
            .label(apply_folder::checking_text(others))
            .css_classes(["dimmed"])
            .build(),
    );
    stack.add_named(&loading, Some("loading"));

    let list = gtk4::ListBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    let list_height = (window.height() - 380).clamp(160, 520);
    let scroller = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .propagate_natural_height(true)
        .min_content_height(list_height.min(160))
        .max_content_height(list_height)
        .child(&list)
        .build();
    stack.add_named(&scroller, Some("list"));
    stack.set_visible_child_name("loading");
    body.append(&stack);

    let dialog = adw::AlertDialog::builder()
        .heading(apply_folder::DIALOG_TITLE)
        .body(apply_folder::dialog_body(&source_name))
        .extra_child(
            &adw::Clamp::builder()
                .maximum_size(body_width)
                .tightening_threshold(body_width)
                .child(&body)
                .build(),
        )
        .prefer_wide_layout(true)
        .close_response("cancel")
        .default_response("add")
        .build();
    dialog.add_responses(&[("cancel", "_Cancel"), ("add", "_Add to Queue")]);
    dialog.set_response_appearance("add", adw::ResponseAppearance::Suggested);
    dialog.set_response_enabled("add", false);

    // (checkbox, prepared video) per row
    let rows: Rc<RefCell<Vec<(gtk4::CheckButton, Prepared)>>> = Rc::new(RefCell::new(Vec::new()));

    let update = {
        let (dialog, rows) = (dialog.downgrade(), rows.clone());
        Rc::new(move || {
            let Some(dialog) = dialog.upgrade() else { return };
            let n = rows.borrow().iter().filter(|(c, _)| c.is_active()).count();
            dialog.set_response_label("add", &format!("_{}", apply_folder::add_button_label(n)));
            dialog.set_response_enabled("add", n > 0);
        })
    };

    {
        let rows = rows.clone();
        let toasts = toasts.clone();
        dialog.connect_response(Some("add"), move |_, _| {
            let states: Vec<_> = rows
                .borrow()
                .iter()
                .filter(|(c, _)| c.is_active())
                .filter_map(|(_, p)| p.state.clone())
                .collect();
            let n = crate::sidebar::queue_tab::add_states(states);
            toasts.add_toast(adw::Toast::builder().title(apply_folder::added_text(n)).timeout(3).build());
        });
    }

    dialog.present(Some(&window));

    // ── ffprobe + encoding detection in the background ──
    let queued = crate::sidebar::queue_tab::queued_inputs();
    let candidates = scan.candidates;
    let (stack, list, rows, update) = (stack.downgrade(), list.downgrade(), rows.clone(), update.clone());
    glib::spawn_future_local(async move {
        let prepared = gtk4::gio::spawn_blocking(move || apply_folder::prepare_all(&source, candidates)).await;
        let (Some(stack), Some(list)) = (stack.upgrade(), list.upgrade()) else { return };
        let Ok(prepared) = prepared else {
            stack.set_visible_child_name("list");
            return;
        };
        for p in prepared {
            let in_queue = queued.iter().any(|q| Path::new(q) == p.candidate.video);
            let (row, check) = video_row(&p, &root, in_queue);
            let update = update.clone();
            check.connect_toggled(move |_| update());
            list.append(&row);
            rows.borrow_mut().push((check, p));
        }
        // Click anywhere on the row toggles it (a click on the checkbox itself doesn't reach here)
        let rows_c = rows.clone();
        list.connect_row_activated(move |_, row| {
            if let Some((check, _)) = rows_c.borrow().get(row.index() as usize) {
                check.set_active(!check.is_active());
            }
        });
        stack.set_visible_child_name("list");
        update();
    });
}

/// Row: checkbox, video name (with its subfolder), what was found, what differs
fn video_row(p: &Prepared, root: &Path, in_queue: bool) -> (gtk4::ListBoxRow, gtk4::CheckButton) {
    let video = &p.candidate.video;
    let apply_folder::RowText { title, lines, problem, checked, enabled } = apply_folder::row_text(p, root, in_queue);

    // Own row instead of AdwActionRow: its subtitle is one label, so a long file
    // name wrapped over several lines; here every line is its own label
    let check = gtk4::CheckButton::builder()
        .valign(gtk4::Align::Center)
        .active(checked)
        .sensitive(enabled)
        .build();
    let text = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(2).hexpand(true).valign(gtk4::Align::Center).build();
    text.append(
        &gtk4::Label::builder()
            .label(title.as_str())
            .xalign(0.0)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build(),
    );
    for (line, is_file) in &lines {
        let label = gtk4::Label::builder().label(line.as_str()).xalign(0.0).css_classes(["caption", "dimmed"]).build();
        if *is_file {
            label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
        } else {
            label.set_wrap(true);
            label.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
        }
        text.append(&label);
    }
    let content = gtk4::Box::builder()
        .spacing(12)
        .margin_start(12)
        .margin_end(12)
        .margin_top(8)
        .margin_bottom(8)
        .build();
    content.append(&check);
    content.append(&text);
    if problem {
        content.append(
            &gtk4::Image::builder()
                .icon_name("dialog-warning-symbolic")
                .css_classes(["warning"])
                .valign(gtk4::Align::Center)
                .tooltip_text(apply_folder::PROBLEM_TOOLTIP)
                .build(),
        );
    }
    let row = gtk4::ListBoxRow::builder()
        .child(&content)
        .activatable(enabled)
        .tooltip_text(video.to_string_lossy().as_ref())
        .build();
    (row, check)
}
