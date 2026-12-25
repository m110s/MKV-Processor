//! Queue tab (Linux: sidebar/queue_tab.rs): Add to Queue, lista poslova, Summary,
//! Clear All / Process Queue. Logika reda je u mkv_core::queue (zajednička sa GTK);
//! obrada ide kroz ProcessorView kao i ručna, posao po posao.

use crate::confirm::{self, CheckContent};
use crate::fluent::{Fluent, fluent, glyph, icon, s};
use crate::processor::{ProcessorEvent, ProcessorView};
use crate::widgets::{ActionKind, action_button, card};
use gpui_kit::component::{notification::Notification, scroll::ScrollableElement as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use mkv_core::models::{QueueEntry, QueueStatus};
use mkv_core::queue::{self, Summary};
use mkv_core::queue_qc;
use std::ops::Range;

actions!(queue_list, [SelectPrev, SelectNext]);

const CONTEXT: &str = "QueueList";
/// Red liste (Linux: margine 6 + naslov + caption)
const ROW_HEIGHT: f32 = 50.;

pub fn bind_keys(cx: &mut App) {
    let ctx = Some(CONTEXT);
    cx.bind_keys([KeyBinding::new("up", SelectPrev, ctx), KeyBinding::new("down", SelectNext, ctx)]);
}

pub struct QueueView {
    processor: Entity<ProcessorView>,
    entries: Vec<QueueEntry>,
    /// Red se obrađuje (Process Queue je tada „Cancel Queue“)
    processing: bool,
    /// Posao čiji se rezultat čeka od ProcessorView-a
    current: Option<usize>,
    selected: Option<usize>,
    summary: Option<Summary>,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl QueueView {
    pub fn new(processor: Entity<ProcessorView>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let subscriptions = vec![cx.subscribe_in(&processor, window, |this, _, event: &ProcessorEvent, window, cx| {
            let ProcessorEvent::JobFinished { outcome, elapsed } = event;
            this.on_job_finished(outcome, *elapsed, window, cx);
        })];
        Self {
            processor,
            entries: Vec::new(),
            processing: false,
            current: None,
            selected: None,
            summary: None,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    pub fn is_processing(&self) -> bool {
        self.processing
    }

    /// Ulazni fajlovi poslova koji nisu završeni (Apply to Folder: „Already in the queue“)
    pub fn queued_inputs(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|e| e.status != QueueStatus::Completed)
            .filter_map(|e| e.state_snapshot.input_file.clone())
            .collect()
    }

    /// Apply to Folder: novi poslovi; vraća koliko je dodato (0 tokom obrade)
    pub fn add_states(&mut self, states: Vec<mkv_core::models::AppState>, cx: &mut Context<Self>) -> usize {
        if self.processing {
            return 0;
        }
        let n = states.len();
        self.entries.extend(states.iter().map(queue::make_entry));
        cx.notify();
        n
    }

    fn add_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.processing {
            return;
        }
        let state = self.processor.read(cx).state().clone();
        if state.input_file.is_none() {
            crate::widgets::notify(Notification::info(queue::NO_FILE_TEXT), false, window, cx);
            return;
        }
        let entry = queue::make_entry(&state);
        crate::widgets::notify(Notification::info(queue::added_text(&entry)), false, window, cx);
        self.entries.push(entry);
        cx.notify();
    }

    fn remove(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.processing || ix >= self.entries.len() {
            return;
        }
        self.entries.remove(ix);
        self.selected = None;
        if self.entries.is_empty() {
            self.summary = None;
        }
        cx.notify();
    }

    fn clear_all(&mut self, cx: &mut Context<Self>) {
        if self.processing {
            return;
        }
        self.entries.clear();
        self.selected = None;
        self.summary = None;
        cx.notify();
    }

    /// Klik / strelice: snapshot posla u glavni panel (pregled)
    fn select(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.processing || ix >= self.entries.len() {
            return;
        }
        self.selected = Some(ix);
        self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
        let snapshot = self.entries[ix].state_snapshot.clone();
        self.processor.update(cx, |p, cx| p.show_state(snapshot, window, cx));
        cx.notify();
    }

    fn move_selection(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let total = self.entries.len() as isize;
        if total == 0 || self.processing {
            return;
        }
        let next = match self.selected {
            None if delta > 0 => 0,
            None => total - 1,
            Some(cur) => (cur as isize + delta).clamp(0, total - 1),
        };
        self.select(next as usize, window, cx);
    }

    // ── Obrada ───────────────────────────────────────────────────────────────

    fn on_process_clicked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.processing {
            self.cancel(cx);
            return;
        }
        if !queue::has_pending(&self.entries) || self.processor.read(cx).is_busy() {
            return;
        }
        // Pre-process Quality Check (Preferences › General)
        let qc = queue_qc::load_settings();
        if qc.any_enabled() {
            let report = queue_qc::run_checks(&self.entries, &qc);
            let body = queue_qc::format_summary(&report, &qc);
            let this = cx.entity().downgrade();
            confirm::open_check(
                window,
                cx,
                confirm::Check {
                    title: "Queue Quality Check".into(),
                    content: CheckContent::Markup(body.into()),
                    ok_text: "Process Queue".into(),
                    danger: report.has_warnings(),
                },
                move |window, cx| {
                    let _ = this.update(cx, |this, cx| this.start(window, cx));
                },
            );
            return;
        }
        self.start(window, cx);
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.processing {
            return;
        }
        self.processing = true;
        self.summary = None;
        self.selected = None;
        queue::start_run(&mut self.entries);
        self.processor.update(cx, |p, cx| p.set_queue_locked(true, cx));
        self.process_next(0, window, cx);
    }

    fn process_next(&mut self, from: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.processing {
            return;
        }
        // Završeni poslovi se ne obrađuju ponovo
        let Some(ix) = queue::next_pending(&self.entries, from) else {
            self.finish(window, cx);
            return;
        };
        self.current = Some(ix);
        self.entries[ix].status = QueueStatus::Processing;
        // Posao u toku mora biti vidljiv
        self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
        let snapshot = self.entries[ix].state_snapshot.clone();
        self.processor.update(cx, |p, cx| p.run_queued(snapshot, window, cx));
        cx.notify();
    }

    fn on_job_finished(&mut self, outcome: &mkv_core::processing::runner::JobOutcome, elapsed: std::time::Duration, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.current.take() else { return };
        if let Some(entry) = self.entries.get_mut(ix) {
            queue::record_outcome(entry, outcome, elapsed);
        }
        cx.notify();
        // Queue otkazan — ne nastavljaj
        if !self.processing {
            return;
        }
        // Sledeći posao posle ovog događaja (ProcessorView tada nije zauzet)
        let this = cx.entity().downgrade();
        window.defer(cx, move |window, cx| {
            let _ = this.update(cx, |this, cx| this.process_next(ix + 1, window, cx));
        });
    }

    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.processing = false;
        self.current = None;
        self.processor.update(cx, |p, cx| p.set_queue_locked(false, cx));
        let summary = Summary::of(&self.entries);
        crate::widgets::notify(Notification::success(summary.toast.clone()), false, window, cx);
        self.summary = Some(summary);
        cx.notify();
    }

    /// „Cancel Queue“: posao u toku se prekida, ostali ne čekaju više
    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.processing = false;
        queue::cancel_run(&mut self.entries);
        self.processor.update(cx, |p, cx| {
            p.cancel_running();
            p.set_queue_locked(false, cx);
        });
        cx.notify();
    }

    // ── Prikaz ───────────────────────────────────────────────────────────────

    fn render_rows(&self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let f = fluent(cx).clone();
        range
            .filter_map(|ix| self.entries.get(ix).map(|e| (ix, e)))
            .map(|(ix, entry)| {
                let selected = self.selected == Some(ix);
                let (ch, color) = match entry.status {
                    QueueStatus::Pending => (icon::MORE, f.text1),
                    QueueStatus::Processing => (icon::PLAY, f.text1),
                    QueueStatus::Completed => (icon::CHECK_MARK, f.success),
                    QueueStatus::Failed => (icon::CANCEL, f.critical),
                };
                let name: SharedString = entry.display_name.clone().into();
                let tip = name.clone();
                div()
                    .id(("queue-row", ix))
                    .w_full()
                    .h(s(ROW_HEIGHT))
                    .px(s(8.))
                    .flex()
                    .items_center()
                    .gap(s(8.))
                    .when(ix > 0, |d| d.border_t_1().border_color(f.divider))
                    .when(selected, |d| d.bg(f.accent.opacity(if f.dark { 0.22 } else { 0.15 })))
                    .when(!selected && !self.processing, |d| d.hover(|s| s.bg(f.subtle_hover)))
                    .child(glyph(ch).text_color(color))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().font_weight(FontWeight::BOLD).truncate().child(name))
                            .child(div().text_xs().text_color(f.text2).truncate().child(queue::subtitle(entry))),
                    )
                    .when(!self.processing, |d| {
                        d.child(
                            div()
                                .id(("queue-remove", ix))
                                .flex_none()
                                .size(s(34.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(6.))
                                .cursor_pointer()
                                .hover(|s| s.bg(f.subtle_hover))
                                .child(glyph(icon::DELETE).text_color(f.text1))
                                .tooltip(|window, cx| gpui_kit::component::tooltip::Tooltip::new("Remove from queue").build(window, cx))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.remove(ix, cx);
                                })),
                        )
                    })
                    .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus.focus(window, cx);
                        this.select(ix, window, cx);
                    }))
                    .into_any_element()
            })
            .collect()
    }

    fn render_summary(&self, summary: &Summary, f: &Fluent) -> impl IntoElement {
        card(f)
            .mx(s(5.))
            .mt(s(4.))
            .mb(s(8.))
            .px(s(10.))
            .py(s(8.))
            .flex()
            .flex_col()
            .gap(s(4.))
            .child(div().font_weight(FontWeight::BOLD).child("Summary"))
            .child(div().text_color(f.text2).child(summary.jobs.clone()))
            .child(div().text_color(f.text2).child(summary.time.clone()))
    }
}

impl Render for QueueView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let f = fluent(cx).clone();
        let empty = self.entries.is_empty();
        let can_add = !self.processing;
        let can_clear = !empty && !self.processing;
        let can_process = self.processing || queue::has_pending(&self.entries);

        let add = action_button("queue-add", &f, ActionKind::Suggested, "Add to Queue", !can_add)
            .w_full()
            .h(s(34.))
            .mb(s(8.))
            .when(can_add, |d| d.on_click(cx.listener(|this, _, window, cx| this.add_current(window, cx))));

        let middle = if empty {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .child(div().h(px(1.)).bg(f.divider))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_center()
                        .text_color(f.text2)
                        .child(queue::EMPTY_TEXT),
                )
                .child(div().mt(s(8.)).h(px(1.)).bg(f.divider))
                .into_any_element()
        } else {
            let list = uniform_list(
                "queue-list",
                self.entries.len(),
                cx.processor(|this, range: Range<usize>, _window, cx| this.render_rows(range, cx)),
            )
            .track_scroll(&self.scroll)
            .size_full();
            card(&f)
                .id("queue-card")
                .flex_1()
                .min_h_0()
                .mx(s(5.))
                .mb(s(8.))
                .overflow_hidden()
                .key_context(CONTEXT)
                .track_focus(&self.focus)
                .on_action(cx.listener(|this, _: &SelectPrev, window, cx| this.move_selection(-1, window, cx)))
                .on_action(cx.listener(|this, _: &SelectNext, window, cx| this.move_selection(1, window, cx)))
                .child(div().relative().size_full().child(list).vertical_scrollbar(&self.scroll))
                .into_any_element()
        };

        let (process_label, process_kind) = if self.processing {
            ("Cancel Queue", ActionKind::Destructive)
        } else {
            ("Process Queue", ActionKind::Suggested)
        };

        div()
            .size_full()
            .px(s(12.))
            .pb(s(12.))
            .flex()
            .flex_col()
            .child(add)
            .child(middle)
            .when_some(self.summary.as_ref(), |d, summary| d.child(self.render_summary(summary, &f)))
            .child(
                div()
                    .mt(s(8.))
                    .flex()
                    .gap(s(8.))
                    .child(
                        action_button("queue-clear", &f, ActionKind::Destructive, "Clear All", !can_clear)
                            .flex_1()
                            .h(s(34.))
                            .when(can_clear, |d| d.on_click(cx.listener(|this, _, _, cx| this.clear_all(cx)))),
                    )
                    .child(
                        action_button("queue-process", &f, process_kind, process_label, !can_process)
                            .flex_1()
                            .h(s(34.))
                            .when(can_process, |d| {
                                d.on_click(cx.listener(|this, _, window, cx| this.on_process_clicked(window, cx)))
                            }),
                    ),
            )
    }
}
