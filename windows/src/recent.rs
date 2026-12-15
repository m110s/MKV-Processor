//! Recent ▾ popover-i (Linux: ui/recent_files.rs): video u zaglavlju prozora,
//! titlovi u zaglavlju liste traka. Oba čitaju recent_files.json (mkv_core::recent).
//!
//! - ceo red je aktivan; ✕ uklanja iz liste
//! - pretraga: sve reči upita, Enter otvara prvi rezultat
//! - fajl koji više ne postoji ostaje prigušen sa "File not found"
//! - "Clear" briše samo svoju vrstu

use crate::fluent::{fluent, glyph, glyph_sized, icon, s};
use gpui_kit::component::{
    Disableable as _, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    input::{Input, InputEvent, InputState},
    notification::Notification,
    popover::{Popover, PopoverState},
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use mkv_core::models::RecentFile;
use mkv_core::recent;
use mkv_core::utils::file_types::FileKind;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RecentKind {
    Video,
    Subtitle,
}

impl RecentKind {
    fn file_kind(self) -> FileKind {
        match self {
            RecentKind::Video => FileKind::Video,
            RecentKind::Subtitle => FileKind::Subtitle,
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            RecentKind::Video => "Search videos",
            RecentKind::Subtitle => "Search subtitles",
        }
    }

    fn empty_text(self) -> &'static str {
        match self {
            RecentKind::Video => "No recent videos",
            RecentKind::Subtitle => "No recent subtitles",
        }
    }

    fn no_match_text(self) -> &'static str {
        match self {
            RecentKind::Video => "No videos match your search",
            RecentKind::Subtitle => "No subtitles match your search",
        }
    }

    fn clear_label(self) -> &'static str {
        match self {
            RecentKind::Video => "Clear Recent Videos",
            RecentKind::Subtitle => "Clear Recent Subtitles",
        }
    }

    fn glyph(self) -> char {
        match self {
            RecentKind::Video => icon::VIDEO,
            RecentKind::Subtitle => icon::SUBTITLE,
        }
    }

    /// Visina popover-a kao na Linuxu (video 400, titlovi 320)
    fn height(self) -> f32 {
        match self {
            RecentKind::Video => 400.,
            RecentKind::Subtitle => 320.,
        }
    }
}

pub enum RecentEvent {
    Open(PathBuf),
}

impl EventEmitter<RecentEvent> for RecentList {}

pub struct RecentList {
    kind: RecentKind,
    search: Entity<InputState>,
    /// Popover u kome je lista (da se zatvori pre otvaranja fajla)
    popover: Option<WeakEntity<PopoverState>>,
    _subscriptions: Vec<Subscription>,
}

impl RecentList {
    pub fn new(kind: RecentKind, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(kind.placeholder()));
        let subscriptions = vec![cx.subscribe_in(&search, window, |this, _, e: &InputEvent, window, cx| match e {
            InputEvent::Change => cx.notify(),
            // Enter = prvi postojeći rezultat
            InputEvent::PressEnter { .. } => {
                let first = this.files(cx).0.into_iter().find(|f| Path::new(&f.path).exists());
                if let Some(f) = first {
                    this.open(PathBuf::from(f.path), window, cx);
                }
            }
            _ => {}
        })];
        Self { kind, search, popover: None, _subscriptions: subscriptions }
    }

    /// Svako otvaranje: prazna pretraga
    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |input, cx| input.set_value("", window, cx));
        // Fokus u pretragu tek kad je popover na ekranu (Popover::track_focus
        // je ovde zamrzavao prozor)
        let search = self.search.clone();
        window.defer(cx, move |window, cx| search.update(cx, |input, cx| input.focus(window, cx)));
        cx.notify();
    }

    fn files(&self, cx: &App) -> (Vec<RecentFile>, usize) {
        recent::list(self.kind.file_kind(), &self.search.read(cx).value())
    }

    fn open(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        // Zatvori popover pre učitavanja (analiza može da potraje)
        if let Some(p) = self.popover.as_ref().and_then(|p| p.upgrade()) {
            p.update(cx, |p, cx| p.dismiss(window, cx));
        }
        if path.exists() {
            cx.emit(RecentEvent::Open(path));
        } else {
            window.push_notification(Notification::warning("File no longer exists"), cx);
            cx.notify();
        }
    }
}

impl Render for RecentList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let f = fluent(cx).clone();
        let (files, total) = self.files(cx);
        let kind = self.kind;

        let list = if files.is_empty() {
            div()
                .py(s(20.))
                .flex()
                .justify_center()
                .text_color(f.text2)
                .child(if total == 0 { kind.empty_text() } else { kind.no_match_text() })
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .children(files.into_iter().enumerate().map(|(i, file)| {
                    let exists = Path::new(&file.path).exists();
                    let path = file.path.clone();
                    let remove_path = file.path.clone();
                    let tooltip: SharedString = if exists {
                        format!("{}\n{}", file.filename, file.folder)
                    } else {
                        format!("{}\nNot found in: {}", file.filename, file.folder)
                    }
                    .into();
                    div()
                        .id(("recent", i))
                        .px(s(12.))
                        .pr(s(8.))
                        .py(s(8.))
                        .flex()
                        .items_center()
                        .gap(s(12.))
                        .rounded(px(6.))
                        .when(exists, |d| d.cursor_pointer().hover(|s| s.bg(f.subtle_hover)))
                        .child(if exists {
                            glyph(kind.glyph()).text_color(f.accent)
                        } else {
                            glyph(icon::WARNING).text_color(f.text2)
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .when(!exists, |d| d.opacity(0.55))
                                .child(div().truncate().font_weight(FontWeight::BOLD).child(file.filename.clone()))
                                // Folder se skraćuje, vreme ostaje vidljivo
                                .child(
                                    div()
                                        .flex()
                                        .text_xs()
                                        .text_color(f.text2)
                                        .when(exists, |d| {
                                            d.child(div().min_w_0().truncate().child(file.folder.clone()))
                                                .child(div().flex_none().child(format!(" · {}", file.last_used_text())))
                                        })
                                        .when(!exists, |d| d.child("File not found")),
                                ),
                        )
                        .child(
                            Button::new(("recent-remove", i))
                                .ghost()
                                .xsmall()
                                .tooltip("Remove from recent")
                                .child(glyph_sized(icon::CANCEL, 10.))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.stop_propagation();
                                    recent::remove(&remove_path);
                                    cx.notify();
                                })),
                        )
                        .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tooltip.clone()).build(window, cx))
                        .when(exists, |d| {
                            d.on_click(cx.listener(move |this, _, window, cx| this.open(PathBuf::from(&path), window, cx)))
                        })
                }))
                .into_any_element()
        };

        // Linux: 420 široko; pretraga 12 / 8; lista 8 sa strane; Clear dole, prigušeno
        div()
            .w(s(420.))
            .h(s(kind.height()))
            .flex()
            .flex_col()
            .font_family(crate::fluent::ui_font())
            .child(div().mt(s(12.)).mb(s(8.)).mx(s(12.)).child(Input::new(&self.search).cleanable(true)))
            .child(div().id("recent-list").flex_1().min_h_0().mx(s(8.)).overflow_y_scroll().child(list))
            .child(
                div().mt(s(8.)).mb(s(12.)).flex().justify_center().child(
                    Button::new("recent-clear")
                        .ghost()
                        .disabled(total == 0)
                        .child(div().text_color(f.text2).child(kind.clear_label()))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            recent::clear(kind.file_kind());
                            if let Some(p) = this.popover.as_ref().and_then(|p| p.upgrade()) {
                                p.update(cx, |p, cx| p.dismiss(window, cx));
                            }
                            cx.notify();
                        })),
                ),
            )
    }
}

/// Ravno dugme "Recent ▾" sa popover-om liste
pub fn recent_button(
    id: &'static str,
    tooltip: &'static str,
    anchor: Anchor,
    list: &Entity<RecentList>,
) -> Popover {
    let (for_content, for_open) = (list.clone(), list.clone());
    Popover::new(id)
        .anchor(anchor)
        .p_0()
        .trigger(
            Button::new("trigger").ghost().tooltip(tooltip).child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_base()
                    .font_weight(FontWeight::BOLD)
                    .child("Recent")
                    .child(glyph_sized(icon::CHEVRON_DOWN, 10.)),
            ),
        )
        .on_open_change(move |open, window, cx| {
            if *open {
                for_open.update(cx, |list, cx| list.reset(window, cx));
            }
        })
        .content(move |_, _, cx| {
            let popover = cx.entity().downgrade();
            for_content.update(cx, |list, _| list.popover = Some(popover));
            for_content.clone()
        })
}
