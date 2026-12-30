//! Settings (Ctrl+,; Linux: app/dialogs.rs + app/prefs_lists.rs): a page of the window with
//! navigation and search. Every change is saved to settings.json right away
//! (mkv_core::settings) and applied to the main window where it concerns it (theme, engine,
//! flags of new tracks). The menus of languages / encodings read the lists every time they
//! are drawn. The logic of the lists is in mkv_core::prefs.

use crate::fluent::{Fluent, fluent, glyph, icon, s};
use crate::settings_ui::{
    AddRow, Card, ItemList, ListChange, NavItem, Pager, Picture, Section, Subpage, add_button, add_page, button, choice, pictures,
    switch,
};
use crate::widgets::text_input;
use crate::{AppView, about, shortcuts};
use gpui_kit::component::{
    Disableable as _, WindowExt as _,
    input::{InputEvent, InputState},
    radio::Radio,
};
use gpui_kit::*;
use mkv_core::prefs::{self, CatalogKind};
use mkv_core::settings::{self as store, Settings};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    General,
    Appearance,
    Processing,
    Output,
    Queue,
    AddedTracks,
    Selection,
    Languages,
    Shortcuts,
    About,
}

/// The navigation, in the order of `PAGES`
const PAGES: [Page; 10] = [
    Page::General,
    Page::Appearance,
    Page::Processing,
    Page::Output,
    Page::Queue,
    Page::AddedTracks,
    Page::Selection,
    Page::Languages,
    Page::Shortcuts,
    Page::About,
];
const NAV: &[NavItem] = &[
    NavItem { icon: icon::SETTINGS, label: "General", separated: false },
    NavItem { icon: icon::COLOR, label: "Appearance", separated: false },
    NavItem { icon: icon::VIDEO, label: "Processing", separated: false },
    NavItem { icon: icon::SAVE, label: "Output", separated: false },
    NavItem { icon: icon::QUEUE, label: "Queue", separated: false },
    NavItem { icon: icon::SUBTITLE, label: "Added tracks", separated: false },
    NavItem { icon: icon::MULTI_SELECT, label: "Automatic selection", separated: false },
    NavItem { icon: icon::GLOBE, label: "Languages", separated: false },
    NavItem { icon: icon::KEYBOARD, label: "Keyboard shortcuts", separated: true },
    NavItem { icon: icon::INFO, label: "About", separated: false },
];

const THEMES: [(&str, Picture, &str); 3] =
    [("auto", Picture::System, "System"), ("light", Picture::Light, "Light"), ("dark", Picture::Dark, "Dark")];
const RENAME_MODES: &[(&str, &str)] =
    &[("sidebar", "Folder of the Files tab"), ("video", "Folder of the loaded video"), ("custom", "Chosen folder")];
const SAVE_TO: &[(&str, &str)] = &[("same_as_source", "Same folder as the source"), ("custom", "Chosen folder")];

/// What a change concerns outside this page
#[derive(Clone, Copy, PartialEq, Eq)]
enum Applies {
    Nothing,
    Theme,
    /// Engine, or Default / Forced for new subtitles and audio
    Streams,
    /// Lists of languages / encodings (menus)
    Lists,
}

/// “Add language / Add encoding”: search through the whole catalog
struct Adding {
    kind: CatalogKind,
    search: Entity<InputState>,
    /// In the list when the page was opened
    active: Vec<String>,
    /// The catalog without those, by name
    candidates: Vec<String>,
    /// Where the page with the list was
    offset: Point<Pixels>,
    _subscription: Subscription,
}

pub struct SettingsView {
    app: WeakEntity<AppView>,
    pager: Pager,
    adding: Option<Adding>,
    pattern: Entity<InputState>,
    /// After Add: scroll to the new item at the end of the list
    added: Option<CatalogKind>,
    _subscriptions: Vec<Subscription>,
}

impl SettingsView {
    fn new(app: WeakEntity<AppView>, page: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let pattern = cx.new(|cx| InputState::new(window, cx).default_value(store::get().output_name_pattern));
        let pattern_changes = cx.subscribe_in(&pattern, window, |this, _, e: &InputEvent, window, cx| match e {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } | InputEvent::Blur => this.apply_pattern(window, cx),
            _ => {}
        });
        let (pager, search) = Pager::new(page, window, cx);
        Self { app, pager, adding: None, pattern, added: None, _subscriptions: vec![pattern_changes, search] }
    }

    fn show(&mut self, page: usize, window: &mut Window, cx: &mut Context<Self>) {
        let same = page == self.pager.page;
        self.pager.show(page, window, cx);
        if let Some(adding) = self.adding.take().filter(|_| same) {
            self.pager.scroll.set_offset(adding.offset);
        }
        cx.notify();
    }

    /// Esc: `true` when it was used to leave the search or the Add page
    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        cx.notify();
        if self.pager.clear_search(window, cx) {
            return true;
        }
        let adding = self.adding.is_some();
        if adding {
            self.show(self.pager.page, window, cx);
        }
        adding
    }

    /// The page is closing: a name that was typed but not confirmed
    fn flush(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.apply_pattern(window, cx);
    }

    // ── Saving ───────────────────────────────────────────────────────────────

    fn set(&mut self, change: impl FnOnce(&mut Settings), applies: Applies, window: &mut Window, cx: &mut Context<Self>) {
        store::update(change);
        self.apply(applies, window, cx);
    }

    fn apply(&mut self, applies: Applies, window: &mut Window, cx: &mut Context<Self>) {
        let _ = self.app.update(cx, |app, cx| match applies {
            Applies::Nothing => {}
            Applies::Theme => app.apply_theme(window, cx),
            Applies::Streams => {
                app.processor.update(cx, |p, cx| p.apply_preferences(cx));
                cx.notify();
            }
            Applies::Lists => app.processor.update(cx, |_, cx| cx.notify()),
        });
        cx.notify();
    }

    fn apply_pattern(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pattern = store::sanitize_name_pattern(&self.pattern.read(cx).value());
        self.pattern.update(cx, |input, cx| {
            if input.value() != pattern {
                input.set_value(pattern.clone(), window, cx);
            }
        });
        if store::get().output_name_pattern != pattern {
            store::update(|s| s.output_name_pattern = pattern);
        }
        cx.notify();
    }

    fn reset_pattern(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pattern.update(cx, |input, cx| input.set_value(store::DEFAULT_OUTPUT_NAME_PATTERN, window, cx));
        self.apply_pattern(window, cx);
    }

    fn change_list(&mut self, kind: CatalogKind, change: impl FnOnce(&mut Vec<String>) -> bool, window: &mut Window, cx: &mut Context<Self>) {
        let mut ids = kind.configured_ids();
        if change(&mut ids) {
            kind.save_ids(&ids);
            self.apply(Applies::Lists, window, cx);
        }
    }

    fn pick_folder(
        &mut self,
        start: Option<String>,
        on_pick: fn(&mut Settings, String),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let picked = cx
                .background_spawn(async move {
                    let mut dialog = rfd::FileDialog::new().set_title("Choose Folder");
                    if let Some(dir) = start.map(PathBuf::from).filter(|p| p.is_dir()) {
                        dialog = dialog.set_directory(dir);
                    }
                    dialog.pick_folder()
                })
                .await;
            if let Some(path) = picked {
                let path = path.to_string_lossy().to_string();
                this.update_in(cx, |this, window, cx| this.set(|s| on_pick(s, path), Applies::Nothing, window, cx)).ok();
            }
        })
        .detach();
    }

    // ── Adding to a list ─────────────────────────────────────────────────────

    fn open_add(&mut self, kind: CatalogKind, window: &mut Window, cx: &mut Context<Self>) {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(kind.search_placeholder()));
        let subscription = cx.subscribe_in(&search, window, |this, _, e: &InputEvent, window, cx| match e {
            InputEvent::Change => cx.notify(),
            // Enter = the first result
            InputEvent::PressEnter { .. } => this.add_result(0, window, cx),
            _ => {}
        });
        self.pager.clear_search(window, cx);
        let active = kind.configured_ids();
        let candidates = kind.add_candidates(&active);
        let offset = self.pager.scroll.offset();
        self.pager.scroll.set_offset(point(px(0.), px(0.)));
        let focus = search.clone();
        window.defer(cx, move |window, cx| focus.update(cx, |input, cx| input.focus(window, cx)));
        self.adding = Some(Adding { kind, search, active, candidates, offset, _subscription: subscription });
        cx.notify();
    }

    /// Custom BCP 47 tag (if one was typed), then the catalog
    fn results(adding: &Adding, cx: &App) -> (Option<String>, Vec<String>) {
        let query = adding.search.read(cx).value().to_string();
        (adding.kind.custom_tag(&query, &adding.active), adding.kind.filter(&adding.candidates, &query))
    }

    fn add_result(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(adding) = &self.adding else { return };
        let kind = adding.kind;
        let (custom, found) = Self::results(adding, cx);
        let Some(id) = custom.into_iter().chain(found).nth(ix) else { return };
        self.show(self.pager.page, window, cx);
        self.added = Some(kind);
        self.change_list(kind, |ids| prefs::add_item(ids, &id), window, cx);
    }

    fn add_subpage(&self, f: &Fluent, window: &mut Window, cx: &mut Context<Self>) -> Option<Subpage> {
        let adding = self.adding.as_ref()?;
        let kind = adding.kind;
        let (custom, found) = Self::results(adding, cx);
        let custom = custom.map(|tag| AddRow {
            title: format!("Use custom tag “{tag}”").into(),
            detail: mkv_core::catalog::language_name(&tag).into(),
            custom: true,
        });
        let rows = custom
            .into_iter()
            .chain(found.into_iter().map(|id| AddRow { title: kind.row_title(&id).into(), detail: id.into(), custom: false }))
            .collect();
        let this = cx.entity().downgrade();
        let body = add_page(&adding.search, rows, kind.no_results_text(), f, window, cx, move |ix, window, cx| {
            this.update(cx, |this, cx| this.add_result(ix, window, cx)).ok();
        });
        Some(Subpage { title: if kind.is_language() { "Add language" } else { "Add encoding" }.into(), body })
    }

    // ── Controls ─────────────────────────────────────────────────────────────

    fn switch(
        &self,
        id: &'static str,
        on: bool,
        applies: Applies,
        f: &Fluent,
        cx: &mut Context<Self>,
        apply: fn(&mut Settings, bool),
    ) -> Div {
        switch(id, on, true, f, cx.listener(move |this, on: &bool, window, cx| {
            let on = *on;
            this.set(|s| apply(s, on), applies, window, cx)
        }))
    }

    #[allow(clippy::too_many_arguments)]
    fn choice(
        &self,
        id: &'static str,
        options: &'static [(&'static str, &'static str)],
        current: &str,
        f: &Fluent,
        window: &mut Window,
        cx: &mut Context<Self>,
        apply: fn(&mut Settings, String),
    ) -> AnyElement {
        let this = cx.entity().downgrade();
        let current = options.iter().position(|(v, _)| *v == current).unwrap_or(0);
        choice(id, options.iter().map(|(_, l)| (*l).into()).collect(), Some(current), "", true, f, window, cx, move |ix, window, cx| {
            this.update(cx, |this, cx| this.set(|s| apply(s, options[ix].0.to_string()), Applies::Nothing, window, cx)).ok();
        })
    }

    fn folder_button(
        &self,
        id: &'static str,
        path: Option<String>,
        enabled: bool,
        cx: &mut Context<Self>,
        apply: fn(&mut Settings, String),
    ) -> impl IntoElement + use<> {
        button(id, "Change…")
            .disabled(!enabled)
            .on_click(cx.listener(move |this, _, window, cx| this.pick_folder(path.clone(), apply, window, cx)))
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let f = fluent(cx).clone();
        let cfg = store::get();
        let subpage = self.add_subpage(&f, window, cx);
        let pager = self.pager.clone();
        let page = pager.render(
            NAV,
            subpage,
            None,
            &f,
            window,
            cx,
            |ix, window, cx| match PAGES[ix] {
                Page::General => self.general_page(&cfg, &f, window, cx),
                Page::Appearance => self.appearance_page(&cfg, &f, cx),
                Page::Processing => self.processing_page(&cfg, &f, cx),
                Page::Output => self.output_page(&cfg, &f, window, cx),
                Page::Queue => self.queue_page(&cfg, &f, cx),
                Page::AddedTracks => self.added_tracks_page(&cfg, &f, cx),
                Page::Selection => self.selection_page(&cfg, &f, window, cx),
                Page::Languages => self.languages_page(&f, window, cx),
                Page::Shortcuts => shortcuts::sections(),
                Page::About => about::sections(&f),
            },
            Self::show,
        );
        self.added = None;
        page
    }
}

// ── Pages ────────────────────────────────────────────────────────────────────

impl SettingsView {
    fn general_page(&mut self, cfg: &Settings, f: &Fluent, window: &mut Window, cx: &mut Context<Self>) -> Vec<Section> {
        // As on Linux: the chosen folder, otherwise Videos / Home
        let start = mkv_core::browse::initial_path().to_string_lossy().to_string();
        let custom = cfg.rename_folder_mode == "custom";
        vec![
            Section::new(
                "Files",
                vec![
                    Card::new(glyph(icon::FOLDER), "Start folder")
                        .about(start.clone())
                        .keywords("files tab directory location browse")
                        .control(self.folder_button("start-folder", Some(start), true, cx, |s, p| s.file_browser_initial_path = Some(p))),
                ],
            ),
            Section::new(
                "Rename Files",
                vec![
                    Card::new(glyph(icon::RENAME), "Folder to look in")
                        .about("Where the panel looks for processed files when it opens")
                        .keywords("rename panel directory")
                        .control(self.choice("rename-mode", RENAME_MODES, &cfg.rename_folder_mode, f, window, cx, |s, v| s.rename_folder_mode = v))
                        .sub(
                            Card::plain("Folder")
                                .about(cfg.rename_custom_folder.clone().unwrap_or("Not chosen yet".into()))
                                .enabled(custom)
                                .control(self.folder_button("rename-folder", cfg.rename_custom_folder.clone(), custom, cx, |s, p| {
                                    s.rename_custom_folder = Some(p)
                                })),
                        ),
                    Card::new(glyph(icon::DELETE), "Delete originals permanently")
                        .about(mkv_core::rename::permanent_pref_subtitle())
                        .keywords("trash remove recycle bin")
                        .control(self.switch("rename-permanent", cfg.rename_delete_permanently, Applies::Nothing, f, cx, |s, v| {
                            s.rename_delete_permanently = v
                        })),
                ],
            ),
        ]
    }

    fn appearance_page(&mut self, cfg: &Settings, f: &Fluent, cx: &mut Context<Self>) -> Vec<Section> {
        let theme = THEMES.iter().position(|(id, ..)| *id == cfg.theme).unwrap_or(0);
        let this = cx.entity().downgrade();
        let themes = pictures("theme", &THEMES.map(|(_, picture, label)| (picture, label)), theme, f, move |ix, window, cx| {
            this.update(cx, |this, cx| this.set(|s| s.theme = THEMES[ix].0.to_string(), Applies::Theme, window, cx)).ok();
        });
        vec![Section::new(
            "",
            vec![Card::new(glyph(icon::COLOR), "Theme").about("System follows the mode set in Windows").keywords("dark light mode colors").below(themes)],
        )]
    }

    fn processing_page(&mut self, cfg: &Settings, f: &Fluent, cx: &mut Context<Self>) -> Vec<Section> {
        let current = prefs::effective_engine();
        let engine = prefs::ENGINES.iter().fold(
            Card::new(glyph(icon::VIDEO), "Engine").about("Tool that creates the output file").keywords("ffmpeg mkvmerge mkvtoolnix"),
            |card, e| {
                let available = prefs::engine_available(e.id);
                let id = e.id;
                let radio = Radio::new(SharedString::from(format!("engine-{id}"))).checked(current == id).disabled(!available);
                let mut option =
                    Card::new(radio, e.title).about(if available { e.subtitle } else { prefs::ENGINE_NOT_INSTALLED }).enabled(available);
                if available {
                    option = option.on_click(cx.listener(move |this, _, window, cx| {
                        this.set(|s| s.processing_engine = id.to_string(), Applies::Streams, window, cx)
                    }));
                }
                card.sub(option)
            },
        );
        vec![
            Section::new("", vec![engine]),
            Section::new(
                "Tracks in the output",
                vec![
                    Card::new(glyph(icon::EDIT), "Remove the name of video tracks")
                        .about("They often carry the name of the release")
                        .keywords("title clear")
                        .control(self.switch("clear-video-title", cfg.clear_video_track_name, Applies::Nothing, f, cx, |s, v| {
                            s.clear_video_track_name = v
                        })),
                    Card::new(glyph(icon::AUDIO), "Always have a default audio track")
                        .about("The first one is marked as default when none is")
                        .keywords("fallback flag")
                        .control(self.switch("fallback-audio", cfg.fallback_default_audio, Applies::Nothing, f, cx, |s, v| {
                            s.fallback_default_audio = v
                        })),
                ],
            ),
        ]
    }

    fn output_page(&mut self, cfg: &Settings, f: &Fluent, window: &mut Window, cx: &mut Context<Self>) -> Vec<Section> {
        let custom = cfg.output_location_mode == "custom";
        let typed = self.pattern.read(cx).value().to_string();
        let is_default = store::sanitize_name_pattern(&typed) == store::DEFAULT_OUTPUT_NAME_PATTERN;
        let name = div()
            .flex()
            .flex_col()
            .gap(s(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(s(8.))
                    .child(div().w(s(320.)).child(text_input(&self.pattern, f, window, cx)))
                    .child(
                        button("pattern-reset", "Reset")
                            .disabled(is_default)
                            .on_click(cx.listener(|this, _, window, cx| this.reset_pattern(window, cx))),
                    ),
            )
            .child(div().text_xs().text_color(f.text2).child(format!("Example: {}", prefs::name_example(&typed))));
        vec![Section::new(
            "",
            vec![
                Card::new(glyph(icon::FOLDER), "Save to")
                    .about("Where processed files are written")
                    .keywords("output folder directory location")
                    .control(self.choice("save-to", SAVE_TO, &cfg.output_location_mode, f, window, cx, |s, v| s.output_location_mode = v))
                    .sub(
                        Card::plain("Folder")
                            .about(cfg.custom_output_path.clone().unwrap_or("Not chosen yet".into()))
                            .enabled(custom)
                            .control(self.folder_button("output-folder", cfg.custom_output_path.clone(), custom, cx, |s, p| {
                                s.custom_output_path = Some(p)
                            })),
                    ),
                Card::new(glyph(icon::RENAME), "File name")
                    .about("{name} is the name of the source, {n} the first number that is free")
                    .keywords("pattern template output")
                    .below(name),
            ],
        )]
    }

    fn queue_page(&mut self, cfg: &Settings, f: &Fluent, cx: &mut Context<Self>) -> Vec<Section> {
        let q = &cfg.queue_qc;
        vec![Section::new(
            "Checked before the queue starts",
            vec![
                Card::new(glyph(icon::SUBTITLE), "Subtitle name matches the video")
                    .about("Finds subtitles whose file name differs from the video")
                    .keywords("quality check qc")
                    .control(self.switch("qc-name", q.check_name_match, Applies::Nothing, f, cx, |s, v| s.queue_qc.check_name_match = v)),
                Card::new(glyph(icon::ATTACHMENT), "Subtitle is added")
                    .about("Finds videos without an external subtitle")
                    .keywords("quality check qc attached present")
                    .control(self.switch("qc-present", q.check_subtitle_present, Applies::Nothing, f, cx, |s, v| {
                        s.queue_qc.check_subtitle_present = v
                    })),
                Card::new(glyph(icon::QUEUE), "No episode is missing")
                    .about("Reports gaps in a series and the last episode in the queue")
                    .keywords("quality check qc continuity")
                    .control(self.switch("qc-series", q.check_series_continuity, Applies::Nothing, f, cx, |s, v| {
                        s.queue_qc.check_series_continuity = v
                    })),
            ],
        )]
    }

    fn added_tracks_page(&mut self, cfg: &Settings, f: &Fluent, cx: &mut Context<Self>) -> Vec<Section> {
        vec![
            Section::new(
                "Subtitles you add",
                vec![
                    Card::new(glyph(icon::SUBTITLE), "Default")
                        .about("Players show this subtitle automatically")
                        .keywords("external flag srt")
                        .control(self.switch("srt-default", cfg.srt_default, Applies::Streams, f, cx, |s, v| s.srt_default = v)),
                    Card::new(glyph(icon::FLAG), "Forced")
                        .about("Players show this subtitle even when subtitles are off")
                        .keywords("external flag srt")
                        .control(self.switch("srt-forced", cfg.srt_forced, Applies::Streams, f, cx, |s, v| s.srt_forced = v)),
                    Card::new(glyph(icon::UNDO), "Clear flags of the other subtitles")
                        .about("Those already in the file are no longer Default or Forced when you add one")
                        .keywords("existing remove")
                        .control(self.switch("srt-clear", cfg.srt_clear_existing_flags, Applies::Nothing, f, cx, |s, v| {
                            s.srt_clear_existing_flags = v
                        })),
                ],
            ),
            Section::new(
                "Audio you add",
                vec![
                    Card::new(glyph(icon::AUDIO), "Default")
                        .about("Players play this track automatically")
                        .keywords("external flag")
                        .control(self.switch("audio-default", cfg.external_audio_default, Applies::Streams, f, cx, |s, v| {
                            s.external_audio_default = v
                        })),
                ],
            ),
        ]
    }

    fn selection_page(&mut self, cfg: &Settings, f: &Fluent, window: &mut Window, cx: &mut Context<Self>) -> Vec<Section> {
        let [audio, subtitles] = prefs::AUTO_SELECT_GROUPS;
        vec![
            Section::new(
                "Selected when a file is loaded",
                vec![
                    Card::new(glyph(icon::INFO), "Always selected").about("Video tracks, fonts and chapters"),
                    Card::new(glyph(icon::AUDIO), "Default audio track")
                        .about("The one marked as default in the file")
                        .control(self.switch("auto-default-audio", cfg.auto_select_default_audio, Applies::Nothing, f, cx, |s, v| {
                            s.auto_select_default_audio = v
                        })),
                    self.list_card(audio, icon::AUDIO, "auto-audio", f, window, cx),
                    self.list_card(subtitles, icon::SUBTITLE, "auto-subtitles", f, window, cx),
                ],
            ),
            Section::new(
                "Never selected",
                vec![
                    Card::new(glyph(icon::CANCEL), "Commentary")
                        .about("Tracks whose name mentions commentary")
                        .keywords("skip")
                        .control(self.switch("auto-skip-commentary", cfg.auto_select_skip_commentary, Applies::Nothing, f, cx, |s, v| {
                            s.auto_select_skip_commentary = v
                        })),
                ],
            ),
        ]
    }

    fn languages_page(&mut self, f: &Fluent, window: &mut Window, cx: &mut Context<Self>) -> Vec<Section> {
        let [languages, encodings] = prefs::LANGUAGE_GROUPS;
        vec![Section::new(
            "",
            vec![
                self.list_card(languages, icon::GLOBE, "languages", f, window, cx),
                self.list_card(encodings, icon::CODE, "encodings", f, window, cx),
            ],
        )]
    }

    fn list_card(
        &mut self,
        (kind, _, about): (CatalogKind, &'static str, &'static str),
        ch: char,
        id: &'static str,
        f: &Fluent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Card {
        let (title, add_id) = match kind {
            CatalogKind::Language => ("Languages", "add-language"),
            CatalogKind::SubtitleEncoding => ("Subtitle encodings", "add-encoding"),
            CatalogKind::AutoSelectAudio => ("Audio languages", "add-auto-audio"),
            CatalogKind::AutoSelectSubtitle => ("Subtitle languages", "add-auto-subtitle"),
        };
        let list = ItemList {
            id,
            rows: kind.configured_ids().into_iter().map(|id| (kind.row_title(&id).into(), id.into())).collect(),
            ordered: kind.ordered(),
            min_len: kind.min_len(),
            empty: prefs::EMPTY_AUTO_SELECT,
            reveal: (self.added == Some(kind)).then(|| self.pager.scroll.clone()),
        };
        let this = cx.entity().downgrade();
        let list = list.render(f, window, cx, move |change, window, cx| {
            this.update(cx, |this, cx| {
                this.change_list(
                    kind,
                    |ids| match change {
                        ListChange::Move { from, to } => prefs::move_item(ids, from, to),
                        ListChange::Remove(ix) => prefs::remove_item(kind, ids, ix),
                    },
                    window,
                    cx,
                )
            })
            .ok();
        });
        Card::new(glyph(ch), title)
            .about(about)
            .keywords("list order default")
            .control(add_button(add_id).on_click(cx.listener(move |this, _, window, cx| this.open_add(kind, window, cx))))
            .full(list)
    }
}

// ── In the main window ───────────────────────────────────────────────────────

impl AppView {
    /// `None`: Ctrl+, — opens it, or closes it when it is open
    pub fn open_settings(&mut self, page: Option<Page>, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }
        match (&self.settings, page) {
            (Some(_), None) => return self.close_settings(window, cx),
            (Some(settings), Some(page)) => settings.clone().update(cx, |s, cx| s.show(page as usize, window, cx)),
            (None, page) => {
                self.close_rename(window, cx);
                let app = cx.weak_entity();
                self.settings = Some(cx.new(|cx| SettingsView::new(app, page.unwrap_or(Page::General) as usize, window, cx)));
            }
        }
        cx.notify();
    }

    pub fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(settings) = self.settings.take() else { return };
        settings.update(cx, |s, cx| s.flush(window, cx));
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Esc
    pub fn leave_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(settings) = self.settings.clone() else { return };
        if !settings.update(cx, |s, cx| s.back(window, cx)) {
            self.close_settings(window, cx);
        }
    }

    /// MKVP_PREFS=<page number>|add (screenshots, testing)
    pub fn open_settings_page(&mut self, page: &str, window: &mut Window, cx: &mut Context<Self>) {
        let number = page.parse::<usize>().ok().filter(|&p| p < PAGES.len());
        let page = if page == "add" { Page::Languages } else { PAGES[number.unwrap_or(0)] };
        self.open_settings(Some(page), window, cx);
        if let Some(settings) = self.settings.clone().filter(|_| number.is_none()) {
            settings.update(cx, |s, cx| s.open_add(CatalogKind::Language, window, cx));
        }
    }
}
