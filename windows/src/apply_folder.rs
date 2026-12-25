//! „Batch…“ u header-u (Apply to Folder, Ctrl+Shift+A; Linux: app/apply_folder_dialog.rs):
//! setup učitanog videa na ostale videe iz njegovog foldera → Queue.
//! Logika i tekstovi su u mkv_core::apply_folder (isti kao na Linuxu).

use crate::fluent::{fluent, glyph, icon, s};
use crate::queue::QueueView;
use gpui_kit::component::{
    Disableable as _, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    notification::Notification,
    spinner::Spinner,
    tooltip::Tooltip,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use mkv_core::apply_folder::{self, Prepared, RowText};
use mkv_core::models::AppState;
use std::path::{Path, PathBuf};
use std::rc::Rc;

struct Row {
    text: RowText,
    checked: bool,
    prepared: Prepared,
}

pub struct ApplyFolder {
    root: PathBuf,
    others: usize,
    /// None = videi se još proveravaju (ffprobe u pozadini)
    rows: Option<Vec<Row>>,
    scroll: ScrollHandle,
}

impl ApplyFolder {
    fn checked(&self) -> usize {
        self.rows.iter().flatten().filter(|r| r.checked).count()
    }

    fn checked_states(&self) -> Vec<AppState> {
        self.rows.iter().flatten().filter(|r| r.checked).filter_map(|r| r.prepared.state.clone()).collect()
    }

    fn toggle(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.as_mut().and_then(|rows| rows.get_mut(ix)) {
            if row.text.enabled {
                row.checked = !row.checked;
                cx.notify();
            }
        }
    }
}

impl Render for ApplyFolder {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let f = fluent(cx).clone();
        let Some(rows) = &self.rows else {
            return div()
                .py(s(24.))
                .flex()
                .flex_col()
                .items_center()
                .gap(s(12.))
                .child(Spinner::new().large())
                .child(div().text_color(f.text2).child(apply_folder::checking_text(self.others)))
                .into_any_element();
        };
        let list = div().flex().flex_col().children(rows.iter().enumerate().map(|(ix, row)| {
            let video: SharedString = row.prepared.candidate.video.to_string_lossy().to_string().into();
            let enabled = row.text.enabled;
            div()
                .id(("apply-row", ix))
                .w_full()
                .px(s(12.))
                .py(s(8.))
                .flex()
                .items_center()
                .gap(s(12.))
                .when(ix > 0, |d| d.border_t_1().border_color(f.divider))
                .when(enabled, |d| d.cursor_pointer().hover(|s| s.bg(f.subtle_hover)))
                .when(!enabled, |d| d.opacity(0.55))
                // Klik bilo gde na redu (i na checkbox) menja izbor — jedan handler na redu
                .child(Checkbox::new(("apply-check", ix)).checked(row.checked).disabled(!enabled))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(div().truncate().child(row.text.title.clone()))
                        .children(row.text.lines.iter().map(|(line, is_file)| {
                            div()
                                .text_xs()
                                .text_color(f.text2)
                                .when(*is_file, |d| d.overflow_hidden().whitespace_nowrap().text_ellipsis_middle())
                                .child(line.clone())
                        })),
                )
                .when(row.text.problem, |d| {
                    d.child(
                        div()
                            .id(("apply-warn", ix))
                            .child(glyph(icon::WARNING).text_color(rgb(0xe66100)))
                            .tooltip(|window, cx| Tooltip::new(apply_folder::PROBLEM_TOOLTIP).build(window, cx)),
                    )
                })
                .tooltip(move |window, cx| Tooltip::new(video.clone()).build(window, cx))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle(ix, cx)))
        }));
        div()
            .id("apply-list")
            .max_h(px(420.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .rounded(px(12.))
            .border_1()
            .border_color(f.stroke)
            .bg(f.card)
            .child(list)
            .into_any_element()
    }
}

/// Otvori dijalog za učitani video; `on_added(n)` posle dodavanja u Queue
pub fn open(
    source: AppState,
    queue: Entity<QueueView>,
    on_added: impl Fn(usize, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let mut source = source;
    source.refresh_operation();
    let toast = |msg: &str, window: &mut Window, cx: &mut App| crate::widgets::notify(Notification::info(msg.to_string()), false, window, cx);

    if source.input_file.is_none() {
        toast("Load a video first", window, cx);
        return;
    }
    if queue.read(cx).is_processing() {
        toast("The queue is being processed — try again when it's done", window, cx);
        return;
    }
    let Some(scan) = apply_folder::scan(&source) else {
        toast("The video's folder could not be read", window, cx);
        return;
    };
    let others = scan.candidates.iter().filter(|c| !c.is_source).count();
    if others == 0 {
        toast("No other videos in this folder or its subfolders", window, cx);
        return;
    }

    let source_name = file_name(Path::new(source.input_file.as_deref().unwrap_or("")));
    let root = scan.root.clone();
    let view = cx.new(|_| ApplyFolder { root: root.clone(), others, rows: None, scroll: ScrollHandle::new() });

    // ffprobe + detekcija kodiranja u pozadini
    let queued = queue.read(cx).queued_inputs();
    let candidates = scan.candidates;
    {
        let view = view.downgrade();
        window
            .spawn(cx, async move |cx| {
                let prepared = cx
                    .background_executor()
                    .spawn(async move { apply_folder::prepare_all(&source, candidates) })
                    .await;
                let _ = view.update(cx, |this, cx| {
                    let rows = prepared
                        .into_iter()
                        .map(|p| {
                            let in_queue = queued.iter().any(|q| Path::new(q) == p.candidate.video);
                            let text = apply_folder::row_text(&p, &this.root, in_queue);
                            Row { checked: text.checked, text, prepared: p }
                        })
                        .collect();
                    this.rows = Some(rows);
                    cx.notify();
                });
            })
            .detach();
    }

    let on_added: Rc<dyn Fn(usize, &mut Window, &mut App)> = Rc::new(on_added);
    let body: SharedString = apply_folder::dialog_body(&source_name).into();
    let folder: SharedString = apply_folder::folder_line(&root.to_string_lossy()).into();
    let root_tip: SharedString = root.to_string_lossy().to_string().into();
    window.open_dialog(cx, move |dialog, _, cx| {
        let f = fluent(cx).clone();
        let n = view.read(cx).checked();
        let (view_add, queue_add, on_added) = (view.clone(), queue.clone(), on_added.clone());
        let root_tip = root_tip.clone();
        dialog
            .bg(f.card)
            .title(apply_folder::DIALOG_TITLE)
            .w(px(640.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(s(8.))
                    .child(div().text_color(f.text2).child(body.clone()))
                    .child(
                        div()
                            .id("apply-folder-root")
                            .text_xs()
                            .text_color(f.text2)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis_start()
                            .child(folder.clone())
                            .tooltip(move |window, cx| Tooltip::new(root_tip.clone()).build(window, cx)),
                    )
                    .child(view.clone()),
            )
            .footer(
                div()
                    .w_full()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("apply-cancel")
                            .label("Cancel")
                            .min_w(px(96.))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("apply-add")
                            .primary()
                            .label(apply_folder::add_button_label(n))
                            .min_w(px(96.))
                            .disabled(n == 0)
                            .on_click(move |_, window, cx| {
                                let states = view_add.read(cx).checked_states();
                                window.close_dialog(cx);
                                let added = queue_add.update(cx, |q, cx| q.add_states(states, cx));
                                crate::widgets::notify(Notification::info(apply_folder::added_text(added)), false, window, cx);
                                on_added(added, window, cx);
                            }),
                    ),
            )
    });
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}
