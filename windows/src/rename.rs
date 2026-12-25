//! Rename Files panel (Linux: sidebar/rename_panel.rs, OverlaySplitView desno,
//! 550 px): `Movie_(1).mkv` → `Movie.mkv`, original se briše. Logika je u
//! mkv_core::rename (zajednička sa GTK).

use crate::confirm;
use crate::fluent::{fluent, glyph, glyph_sized, icon, s};
use crate::widgets::{ActionKind, Tip as _, action_button, card};
use gpui_kit::component::{
    Sizable as _, TitleBar,
    input::{Input, InputEvent, InputState},
    notification::Notification,
    scroll::ScrollableElement as _,
    tooltip::Tooltip,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use mkv_core::rename::{self, RenamePair};
use std::path::{Path, PathBuf};

actions!(rename_panel, [ClosePanel]);

const CONTEXT: &str = "RenamePanel";
pub const PANEL_WIDTH: f32 = 550.;

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", ClosePanel, Some(CONTEXT))]);
}

pub enum RenameEvent {
    Close,
}

struct Editing {
    processed: PathBuf,
    input: Entity<InputState>,
}

pub struct RenamePanel {
    folder: Option<PathBuf>,
    pairs: Vec<RenamePair>,
    editing: Option<Editing>,
    scroll: ScrollHandle,
    pub focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<RenameEvent> for RenamePanel {}

impl RenamePanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            folder: None,
            pairs: Vec::new(),
            editing: None,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            _subscriptions: Vec::new(),
        }
    }

    pub fn set_folder(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.folder = Some(path);
        self.rescan(cx);
    }

    pub fn rescan(&mut self, cx: &mut Context<Self>) {
        self.editing = None;
        self._subscriptions.clear();
        self.pairs = self.folder.as_deref().map(rename::find_processed_pairs).unwrap_or_default();
        cx.notify();
    }

    fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let start = self.folder.clone();
        cx.spawn_in(window, async move |this, cx| {
            let picked = cx
                .background_spawn(async move {
                    let mut dialog = rfd::FileDialog::new().set_title("Choose folder");
                    if let Some(dir) = start {
                        dialog = dialog.set_directory(dir);
                    }
                    dialog.pick_folder()
                })
                .await;
            if let Some(path) = picked {
                this.update(cx, |this, cx| this.set_folder(path, cx)).ok();
            }
        })
        .detach();
    }

    fn start_edit(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pair) = self.pairs.get(ix) else { return };
        let processed = pair.processed_path.clone();
        let text = rename::shown_target(pair);
        let stem_len = text.rfind('.').unwrap_or(text.len());
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text));
        self._subscriptions = vec![cx.subscribe_in(&input, window, |this, _, e: &InputEvent, window, cx| match e {
            InputEvent::PressEnter { .. } => this.save_edit(window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        })];
        input.update(cx, |state, cx| {
            state.focus(window, cx);
            state.set_selections(vec![(0..stem_len, false)], cx);
        });
        self.editing = Some(Editing { processed, input });
        cx.notify();
    }

    /// Ime iz polja, ako je ispravno
    fn edit_value(&self, cx: &App) -> Option<String> {
        let editing = self.editing.as_ref()?;
        let pair = self.pairs.iter().find(|p| p.processed_path == editing.processed)?;
        let name = editing.input.read(cx).value().to_string();
        rename::validate_target(pair, &name).ok().map(|_| name)
    }

    fn save_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.edit_value(cx) else { return };
        if let Some(editing) = self.editing.take() {
            rename::set_target(&mut self.pairs, &editing.processed, &name);
        }
        self._subscriptions.clear();
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if rename::actionable(&self.pairs) == 0 {
            return;
        }
        let this = cx.entity().downgrade();
        let permanent = rename::deletes_permanently();
        confirm::open(
            window,
            cx,
            confirm::Confirm {
                title: rename::CONFIRM_TITLE.into(),
                description: rename::confirm_text(&self.pairs, permanent).into(),
                ok_text: rename::CONFIRM_BUTTON.into(),
                danger: permanent,
                default: confirm::Default::Cancel,
            },
            move |window, cx| {
                let _ = this.update(cx, |this, cx| {
                    let outcome = if permanent {
                        rename::apply(&this.pairs, rename::delete_permanently)
                    } else {
                        rename::apply(&this.pairs, |p| crate::shell::move_to_recycle_bin(&[p.to_path_buf()]))
                    };
                    let note = if outcome.errors.is_empty() {
                        Notification::success(outcome.text())
                    } else {
                        Notification::error(format!("{}\n{}", outcome.text(), outcome.errors.join("\n")))
                    };
                    crate::widgets::notify(note, !outcome.errors.is_empty(), window, cx);
                    this.rescan(cx);
                });
            },
        );
    }

    fn render_row(&self, ix: usize, pair: &RenamePair, cx: &mut Context<Self>) -> AnyElement {
        let f = fluent(cx).clone();
        let warning: Hsla = if f.dark { rgb(0xcd9309).into() } else { rgb(0x9c6e03).into() };
        let processed = rename::file_name(&pair.processed_path);
        let target = rename::shown_target(pair);
        let renamed = pair.target_name.is_some();
        let editing = self.editing.as_ref().filter(|e| e.processed == pair.processed_path);
        let valid = editing.is_none() || self.edit_value(cx).is_some();
        let line = |ch: char, color: Hsla| div().flex().items_center().gap(s(6.)).child(glyph_sized(ch, 12.).text_color(color));
        // Ime skraćeno u sredini; ceo naziv u tooltipu (kao GTK labele)
        let name = |id: &'static str, text: String| {
            div()
                .id((id, ix))
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_middle()
                .child(text.clone())
                .tip(text)
        };

        div()
            .id(("rename-row", ix))
            .w_full()
            .pl(s(12.))
            .pr(s(8.))
            .pt(s(if ix == 0 { 6. } else { 14. }))
            .pb(s(6.))
            .flex()
            .flex_col()
            .gap(s(4.))
            .when(ix > 0, |d| d.border_t_1().border_color(f.divider))
            // Original koji se briše (precrtan)
            .when_some(pair.original_path.as_ref().filter(|_| pair.is_matched), |d, orig| {
                d.child(
                    line(icon::CANCEL, f.critical)
                        .mb(s(6.))
                        .text_color(f.text2)
                        .child(name("rn-orig", rename::file_name(orig)).line_through()),
                )
            })
            // Obrađen fajl
            .child(
                line(icon::CHEVRON_RIGHT, if pair.is_matched { f.accent } else { f.text3 })
                    .text_color(f.text2)
                    .child(name("rn-processed", processed)),
            )
            // Novo ime + izmena
            .child(
                line(if pair.is_matched { icon::CHECK_MARK } else { icon::CHEVRON_RIGHT }, if pair.is_matched { f.success } else { f.text3 })
                    .when_some(editing, |d, e| {
                        d.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .rounded(px(6.))
                                .when(!valid, |d| d.border_1().border_color(f.critical))
                                .child(Input::new(&e.input).small()),
                        )
                    })
                    .when(editing.is_none(), |d| {
                        d.child(
                            name("rn-target", target)
                                .when(renamed, |d| d.font_weight(FontWeight::BOLD).text_color(f.accent))
                                .when(!renamed, |d| d.text_color(warning)),
                        )
                    })
                    .child({
                        let (ch, tip) = if editing.is_some() { (icon::CHECK_MARK, "Save name") } else { (icon::EDIT, "Edit target name") };
                        div()
                            .id(("rename-edit", ix))
                            .flex_none()
                            .size(s(30.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .when(valid, |d| d.cursor_pointer().hover(|s| s.bg(f.subtle_hover)))
                            .when(!valid, |d| d.opacity(0.4))
                            .child(glyph(ch))
                            .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if this.editing.is_some() {
                                    this.save_edit(window, cx);
                                } else {
                                    this.start_edit(ix, window, cx);
                                }
                            }))
                    }),
            )
            .into_any_element()
    }
}

impl Render for RenamePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let f = fluent(cx).clone();
        let folder_text: SharedString = self
            .folder
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| rename::NO_FOLDER.to_string())
            .into();
        let tip = folder_text.clone();
        let can_rename = rename::actionable(&self.pairs) > 0;
        let rows: Vec<AnyElement> = self
            .pairs
            .clone()
            .iter()
            .enumerate()
            .map(|(ix, pair)| self.render_row(ix, pair, cx))
            .collect();

        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &ClosePanel, _, cx| cx.emit(RenameEvent::Close)))
            .size_full()
            .flex()
            .flex_col()
            .bg(f.layer_solid)
            // Header „Rename Files“ (Linux: HeaderBar panela preko cele aplikacije,
            // bez dugmadi prozora). Panel pokriva i dugmad prozora: ✕ u panelu bi
            // izgledao kao zatvaranje panela, a zatvorio bi celu aplikaciju.
            // Header je TitleBar samo zbog pomeranja prozora.
            // Naslov je centriran na ceo panel (preklop bez hitbox-a).
            .child(
                div()
                    .relative()
                    .flex_none()
                    .child(
                        TitleBar::new()
                            .window_controls(false)
                            .pl_0()
                            .h(s(47.))
                            .bg(f.chrome_solid)
                            .border_color(f.stroke),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(div().text_base().font_weight(FontWeight::BOLD).child(rename::PANEL_TITLE)),
                    ),
            )
            // Folder
            .child(
                div()
                    .mx(s(12.))
                    .mt(s(10.))
                    .mb(s(4.))
                    .flex()
                    .items_center()
                    .gap(s(8.))
                    .child(
                        div()
                            .id("rename-folder")
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis_start()
                            .font_weight(FontWeight::BOLD)
                            .text_color(f.text2)
                            .child(folder_text)
                            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx)),
                    )
                    .child(
                        div()
                            .id("rename-browse")
                            .flex_none()
                            .size(s(34.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.))
                            .cursor_pointer()
                            .hover(|s| s.bg(f.subtle_hover))
                            .child(glyph(icon::FOLDER_OPEN).text_color(f.accent))
                            .tooltip(|window, cx| Tooltip::new("Choose folder").build(window, cx))
                            .on_click(cx.listener(|this, _, window, cx| this.browse(window, cx))),
                    ),
            )
            // Parovi
            .child(
                card(&f)
                    .flex_1()
                    .min_h_0()
                    .mx(s(12.))
                    .my(s(4.))
                    .overflow_hidden()
                    .child(
                        div()
                            .relative()
                            .size_full()
                            .child(
                                div()
                                    .id("rename-list")
                                    .size_full()
                                    .overflow_y_scroll()
                                    .track_scroll(&self.scroll)
                                    .children(rows),
                            )
                            .vertical_scrollbar(&self.scroll),
                    ),
            )
            // Rezime i dugmad
            .child(
                div()
                    .mx(s(12.))
                    .mt(s(8.))
                    .mb(s(12.))
                    .flex()
                    .flex_col()
                    .gap(s(4.))
                    .child(div().text_center().text_color(f.text2).child(rename::summary_text(&self.pairs)))
                    .child(
                        div()
                            .flex()
                            .gap(s(8.))
                            .child(
                                action_button("rename-rescan", &f, ActionKind::Destructive, "Rescan", self.folder.is_none())
                                    .flex_1()
                                    .when(self.folder.is_some(), |d| d.on_click(cx.listener(|this, _, _, cx| this.rescan(cx)))),
                            )
                            .child(
                                action_button("rename-apply", &f, ActionKind::Suggested, rename::CONFIRM_BUTTON, !can_rename)
                                    .flex_1()
                                    .when(can_rename, |d| d.on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx)))),
                            ),
                    ),
            )
    }
}

/// Folder za panel (Preferences › Rename Panel Folder)
pub fn panel_folder(files_tab: &Path, video: Option<&str>) -> Option<PathBuf> {
    rename::panel_folder(Some(files_tab), video)
}
