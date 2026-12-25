//! Preferences (Ctrl+,; Linux: app/dialogs.rs + app/prefs_lists.rs).
//!
//! Isti raspored kao AdwPreferencesDialog: tabovi General / Processing /
//! Streams / Languages, grupe sa naslovom i opisom, redovi u kartici. Svaka
//! izmena se odmah snima u settings.json (mkv_core::settings); glavni prozor
//! dobija `PrefsChanged` za ono što mora odmah da se primeni (tema, engine,
//! flagovi novih traka). Padajući meniji jezika / encoding-a čitaju liste iz
//! settings-a pri svakom crtanju, pa promena redosleda važi odmah.
//!
//! Liste jezika i encoding-a: prevlačenje za redosled, ⋯ meni (Make Default /
//! Move Up / Move Down / Remove), „Add“ otvara stranicu sa pretragom kroz ceo
//! katalog (+ proizvoljan BCP 47 tag). Logika je u mkv_core::prefs.

use crate::fluent::{Fluent, fluent, glyph, glyph_sized, icon, s};
use crate::widgets::{Tip as _, card, dialog_tabs, dialog_title, menu_item, toggle_group};
use gpui_kit::component::{
    Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    input::{Input, InputEvent, InputState},
    menu::DropdownMenu as _,
    radio::Radio,
    scroll::ScrollableElement as _,
    switch::Switch,
    tooltip::Tooltip,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use mkv_core::prefs::{self, CatalogKind};
use mkv_core::settings::{self, Settings};
use std::path::PathBuf;
use std::rc::Rc;

/// Šta je promenjeno, a glavni prozor treba odmah da primeni
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PrefsChanged {
    Theme,
    Engine,
    /// Default / Forced za nove titlove i audio
    NewStreams,
    /// Liste jezika / encoding-a (padajući meniji)
    Lists,
}

impl EventEmitter<PrefsChanged> for PreferencesView {}

const PAGES: [(char, &str); 4] = [
    (icon::SETTINGS, "General"),
    (icon::VIDEO, "Processing"),
    (icon::QUEUE, "Streams"),
    (icon::GLOBE, "Languages"),
];
/// Kao na Linuxu (MAX_LIST_HEIGHT): ~5.5 redova, pa skrol
const MAX_LIST_HEIGHT: f32 = 300.;
/// Visina reda u Adwaita boxed-list
const ROW_HEIGHT: f32 = 55.;
const THEMES: [(&str, &str); 3] = [("light", "Light"), ("auto", "Auto"), ("dark", "Dark")];
const RENAME_MODES: [(&str, &str); 3] =
    [("sidebar", "Files tab folder"), ("video", "Loaded video folder"), ("custom", "Custom folder")];
const SAVE_TO: [(&str, &str); 2] = [("same_as_source", "Same folder as source"), ("custom", "Custom folder")];

/// Stavka liste koja se prevlači
#[derive(Clone)]
struct DraggedItem {
    kind: CatalogKind,
    from: usize,
    label: SharedString,
}

struct DragPreview {
    label: SharedString,
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let f = fluent(cx).clone();
        div()
            .px(s(12.))
            .py(s(8.))
            .rounded(px(8.))
            .bg(f.card)
            .border_1()
            .border_color(f.stroke)
            .shadow_md()
            .font_family(crate::fluent::ui_font())
            .text_color(f.text1)
            .flex()
            .items_center()
            .gap(s(8.))
            .child(glyph(icon::GRIPPER).text_color(f.text2))
            .child(self.label.clone())
    }
}

/// „Add Language / Add Encoding“ — stranica sa pretragom (Linux: push_subpage)
struct AddPage {
    kind: CatalogKind,
    search: Entity<InputState>,
    /// Aktivne stavke kad je stranica otvorena
    active: Vec<String>,
    /// Katalog bez aktivnih, po nazivu
    candidates: Vec<String>,
    _subscription: Subscription,
}

pub struct PreferencesView {
    page: usize,
    add: Option<AddPage>,
    pattern: Entity<InputState>,
    /// Skrol stranice ostaje isti posle povratka sa Add stranice
    page_scroll: ScrollHandle,
    /// Skrol svake liste (po `kind_ix`)
    list_scrolls: [ScrollHandle; 4],
    add_scroll: ScrollHandle,
    /// Posle Add: lista skroluje do nove stavke na dnu (kao Linux scroll_to_end)
    scroll_list_end: Option<CatalogKind>,
    _subscriptions: Vec<Subscription>,
}

fn kind_ix(kind: CatalogKind) -> usize {
    match kind {
        CatalogKind::Language => 0,
        CatalogKind::SubtitleEncoding => 1,
        CatalogKind::AutoSelectAudio => 2,
        CatalogKind::AutoSelectSubtitle => 3,
    }
}

impl PreferencesView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let pattern =
            cx.new(|cx| InputState::new(window, cx).default_value(settings::get().output_name_pattern));
        let subscriptions = vec![cx.subscribe_in(&pattern, window, |this, _, e: &InputEvent, window, cx| match e {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } => this.apply_pattern(window, cx),
            // Kao EntryRow sa apply dugmetom: izlazak iz polja ne snima
            _ => {}
        })];
        Self {
            page: 0,
            add: None,
            pattern,
            page_scroll: ScrollHandle::new(),
            list_scrolls: Default::default(),
            scroll_list_end: None,
            add_scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    // ── Snimanje ─────────────────────────────────────────────────────────────

    fn set(&mut self, change: impl FnOnce(&mut Settings), event: Option<PrefsChanged>, cx: &mut Context<Self>) {
        settings::update(change);
        if let Some(e) = event {
            cx.emit(e);
        }
        cx.notify();
    }

    fn apply_pattern(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pattern = settings::sanitize_name_pattern(&self.pattern.read(cx).value());
        self.pattern.update(cx, |input, cx| {
            if input.value() != pattern {
                input.set_value(pattern.clone(), window, cx);
            }
        });
        self.set(|s| s.output_name_pattern = pattern, None, cx);
    }

    fn reset_pattern(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pattern.update(cx, |input, cx| input.set_value(settings::DEFAULT_OUTPUT_NAME_PATTERN, window, cx));
        self.set(|s| s.output_name_pattern = settings::DEFAULT_OUTPUT_NAME_PATTERN.to_string(), None, cx);
    }

    /// Izmena liste: snimi, javi glavnom prozoru
    fn mutate(&mut self, kind: CatalogKind, change: impl FnOnce(&mut Vec<String>) -> bool, cx: &mut Context<Self>) {
        let mut ids = kind.configured_ids();
        if change(&mut ids) {
            kind.save_ids(&ids);
            cx.emit(PrefsChanged::Lists);
        }
        cx.notify();
    }

    fn pick_folder(
        &mut self,
        start: Option<String>,
        on_pick: impl FnOnce(&mut Self, String, &mut Context<Self>) + 'static,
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
                this.update(cx, |this, cx| on_pick(this, path, cx)).ok();
            }
        })
        .detach();
    }

    // ── Add stranica ─────────────────────────────────────────────────────────

    fn open_add(&mut self, kind: CatalogKind, window: &mut Window, cx: &mut Context<Self>) {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(kind.search_placeholder()));
        let subscription = cx.subscribe_in(&search, window, |this, _, e: &InputEvent, window, cx| match e {
            InputEvent::Change => cx.notify(),
            // Enter = prvi rezultat
            InputEvent::PressEnter { .. } => {
                if let Some(id) = this.add_results(cx).into_iter().next() {
                    this.add_item(id, window, cx);
                }
            }
            _ => {}
        });
        let active = kind.configured_ids();
        let candidates = kind.add_candidates(&active);
        let focus = search.clone();
        window.defer(cx, move |window, cx| focus.update(cx, |input, cx| input.focus(window, cx)));
        self.add = Some(AddPage { kind, search, active, candidates, _subscription: subscription });
        cx.notify();
    }

    fn close_add(&mut self, cx: &mut Context<Self>) {
        self.add = None;
        cx.notify();
    }

    /// Rezultati pretrage; proizvoljan BCP 47 tag je prvi
    fn add_results(&self, cx: &App) -> Vec<String> {
        let Some(add) = &self.add else { return Vec::new() };
        let query = add.search.read(cx).value().to_string();
        add.kind
            .custom_tag(&query, &add.active)
            .into_iter()
            .chain(add.kind.filter(&add.candidates, &query))
            .collect()
    }

    fn add_item(&mut self, id: String, _: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = self.add.as_ref().map(|a| a.kind) else { return };
        self.add = None;
        self.scroll_list_end = Some(kind);
        self.mutate(kind, |ids| prefs::add_item(ids, &id), cx);
    }
}

impl Render for PreferencesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let f = fluent(cx).clone();
        // Linux: dijalog visok koliko prozor dozvoljava (najviša stranica je viša od prozora)
        let height = (f32::from(window.viewport_size().height) - 106.).max(364.);
        // Nova stavka je u layout-u tek posle ovog frejma
        if let Some(kind) = self.scroll_list_end.take() {
            let handle = self.list_scrolls[kind_ix(kind)].clone();
            cx.on_next_frame(window, move |_, window, _| {
                handle.scroll_to_bottom();
                window.refresh();
            });
        }
        let content = if self.add.is_some() {
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(dialog_title("Preferences").mx(px(-16.)))
                .child(div().flex_1().min_h_0().child(self.render_add_page(&f, cx)))
                .into_any_element()
        } else {
            let this = cx.entity().downgrade();
            let page = match self.page {
                0 => self.general_page(&f, cx),
                1 => self.processing_page(&f, cx),
                2 => self.streams_page(&f, cx),
                _ => self.languages_page(&f, cx),
            };
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(div().mx(px(-16.)).pb(s(16.)).child(dialog_tabs("prefs-pages", &f, "Preferences", &PAGES, self.page, move |ix, _, cx| {
                    this.update(cx, |this, cx| {
                        if this.page != ix {
                            this.page = ix;
                            this.page_scroll.set_offset(point(px(0.), px(0.)));
                        }
                        cx.notify();
                    })
                    .ok();
                })))
                .child(
                    // Scrollbar u desnoj margini dijaloga (−12 / +12): ne prekriva kartice
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .mr(s(-12.))
                        .child(
                            div()
                                .id(("prefs-page", self.page))
                                .size_full()
                                .overflow_y_scroll()
                                .track_scroll(&self.page_scroll)
                                .child(div().flex().flex_col().gap(s(24.)).pb(s(12.)).pr(s(12.)).children(page)),
                        )
                        .vertical_scrollbar(&self.page_scroll),
                )
                .into_any_element()
        };
        div().h(px(height)).w_full().font_family(crate::fluent::ui_font()).child(content)
    }
}

// ── Stranice ─────────────────────────────────────────────────────────────────

impl PreferencesView {
    fn general_page(&mut self, f: &Fluent, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let cfg = settings::get();
        let this = cx.entity().downgrade();
        let theme_ix = THEMES.iter().position(|(id, _)| *id == cfg.theme).unwrap_or(1);
        let labels: Vec<&str> = THEMES.iter().map(|(_, l)| *l).collect();
        let appearance = group(
            f,
            "Appearance",
            None,
            None,
            vec![toggle_group("theme", f, &labels, theme_ix, move |ix, _, cx| {
                this.update(cx, |this, cx| {
                    this.set(|s| s.theme = THEMES[ix].0.to_string(), Some(PrefsChanged::Theme), cx)
                })
                .ok();
            })
            .into_any_element()],
            false,
        );

        // Files
        // Kao Linux: podešen folder, inače Videos / Home
        let start = Some(mkv_core::browse::initial_path().to_string_lossy().to_string());
        let mut files_rows = vec![self.folder_row(
            "start-folder",
            "Files Tab Start Folder",
            start,
            "Not set",
            f,
            cx,
            |this, p, cx| this.set(|s| s.file_browser_initial_path = Some(p), None, cx),
        )];
        files_rows.push(self.combo_row(
            "rename-mode",
            "Rename Panel Folder",
            "Folder scanned when the Rename Files panel opens",
            &RENAME_MODES,
            &cfg.rename_folder_mode,
            f,
            cx,
            |this, mode, cx| this.set(|s| s.rename_folder_mode = mode, None, cx),
        ));
        if cfg.rename_folder_mode == "custom" {
            files_rows.push(self.folder_row(
                "rename-folder",
                "Custom Rename Folder",
                cfg.rename_custom_folder.clone(),
                "No folder selected",
                f,
                cx,
                |this, p, cx| this.set(|s| s.rename_custom_folder = Some(p), None, cx),
            ));
        }
        files_rows.push(self.switch_row(
            "rename-permanent",
            mkv_core::rename::PERMANENT_PREF_TITLE,
            &mkv_core::rename::permanent_pref_subtitle(),
            cfg.rename_delete_permanently,
            |s, v| s.rename_delete_permanently = v,
            None,
            f,
            cx,
        ));
        let files = group(f, "Files", None, None, files_rows, true);

        let q = &cfg.queue_qc;
        let qc = group(
            f,
            "Queue Quality Check",
            Some("Checks run before the queue starts. If any is enabled, a summary is shown for confirmation."),
            None,
            vec![
                self.switch_row(
                    "qc-name",
                    "Subtitle Name Matches Video",
                    "Flag entries whose subtitle file name differs from the video",
                    q.check_name_match,
                    |s, v| s.queue_qc.check_name_match = v,
                    None,
                    f,
                    cx,
                ),
                self.switch_row(
                    "qc-present",
                    "Subtitle Is Attached",
                    "Flag entries without an external subtitle",
                    q.check_subtitle_present,
                    |s, v| s.queue_qc.check_subtitle_present = v,
                    None,
                    f,
                    cx,
                ),
                self.switch_row(
                    "qc-series",
                    "Series Episode Continuity",
                    "Report missing episodes, gaps and the last episode in the queue",
                    q.check_series_continuity,
                    |s, v| s.queue_qc.check_series_continuity = v,
                    None,
                    f,
                    cx,
                ),
            ],
            true,
        );
        vec![appearance.into_any_element(), files.into_any_element(), qc.into_any_element()]
    }

    fn processing_page(&mut self, f: &Fluent, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let cfg = settings::get();

        // Engine: radio redovi; nedostupan alat = isključen red, "Not installed"
        let current = prefs::effective_engine();
        let engine_rows = prefs::ENGINES
            .iter()
            .map(|e| {
                let available = prefs::engine_available(e.id);
                let id = e.id;
                row()
                    .id(SharedString::from(format!("engine-{id}")))
                    .when(!available, |d| d.opacity(0.5))
                    .when(available, |d| {
                        d.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| {
                            this.set(|s| s.processing_engine = id.to_string(), Some(PrefsChanged::Engine), cx)
                        }))
                    })
                    .child(
                        Radio::new(SharedString::from(format!("engine-radio-{id}")))
                            .checked(current == id)
                            .disabled(!available),
                    )
                    .child(row_title(
                        f,
                        e.title,
                        Some(if available { e.subtitle } else { prefs::ENGINE_NOT_INSTALLED }),
                    ))
                    .into_any_element()
            })
            .collect();
        let engine = group(f, "Engine", Some("Tool used to create the output file"), None, engine_rows, true);

        // Output
        let mut output_rows = vec![self.combo_row(
            "save-to",
            "Save To",
            "Where processed files are written",
            &SAVE_TO,
            if cfg.output_location_mode == "custom" { "custom" } else { "same_as_source" },
            f,
            cx,
            |this, mode, cx| this.set(|s| s.output_location_mode = mode, None, cx),
        )];
        if cfg.output_location_mode == "custom" {
            output_rows.push(self.folder_row(
                "output-folder",
                "Output Folder",
                cfg.custom_output_path.clone(),
                "No folder selected",
                f,
                cx,
                |this, p, cx| this.set(|s| s.custom_output_path = Some(p), None, cx),
            ));
        }
        output_rows.push(self.pattern_row(&cfg, f, cx));
        let typed = self.pattern.read(cx).value().to_string();
        output_rows.push(
            row()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().text_xs().text_color(f.text2).child("Example"))
                        .child(div().truncate().child(prefs::name_example(&typed))),
                )
                .into_any_element(),
        );
        let output = group(f, "Output", None, None, output_rows, true);

        let tracks = group(
            f,
            "Tracks",
            None,
            None,
            vec![
                self.switch_row(
                    "clear-video-title",
                    "Remove Video Track Name",
                    "Clear the title of video tracks in the output",
                    cfg.clear_video_track_name,
                    |s, v| s.clear_video_track_name = v,
                    None,
                    f,
                    cx,
                ),
                self.switch_row(
                    "fallback-audio",
                    "Default Audio Fallback",
                    "Mark the first audio track as default when none is marked",
                    cfg.fallback_default_audio,
                    |s, v| s.fallback_default_audio = v,
                    None,
                    f,
                    cx,
                ),
            ],
            true,
        );
        vec![engine.into_any_element(), output.into_any_element(), tracks.into_any_element()]
    }

    fn streams_page(&mut self, f: &Fluent, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let cfg = settings::get();
        let new_streams = Some(PrefsChanged::NewStreams);
        let subs = group(
            f,
            "External Subtitles",
            Some("Flags for newly added subtitle files"),
            None,
            vec![
                self.switch_row(
                    "srt-default",
                    "Default",
                    "Players show this subtitle automatically",
                    cfg.srt_default,
                    |s, v| s.srt_default = v,
                    new_streams,
                    f,
                    cx,
                ),
                self.switch_row(
                    "srt-forced",
                    "Forced",
                    "Players show this subtitle even when subtitles are off",
                    cfg.srt_forced,
                    |s, v| s.srt_forced = v,
                    new_streams,
                    f,
                    cx,
                ),
                self.switch_row(
                    "srt-clear",
                    "Clear Flags on Existing Subtitles",
                    "Remove Default and Forced from the file's subtitles when one is added",
                    cfg.srt_clear_existing_flags,
                    |s, v| s.srt_clear_existing_flags = v,
                    None,
                    f,
                    cx,
                ),
            ],
            true,
        );
        let audio = group(
            f,
            "External Audio",
            Some("Flags for newly added audio files"),
            None,
            vec![self.switch_row(
                "audio-default",
                "Default",
                "Players play this audio track automatically",
                cfg.external_audio_default,
                |s, v| s.external_audio_default = v,
                new_streams,
                f,
                cx,
            )],
            true,
        );
        let auto = group(
            f,
            "Automatic Selection",
            Some("Applied when a file is loaded. Video tracks, fonts and chapters are always selected."),
            None,
            vec![
                self.switch_row(
                    "auto-default-audio",
                    "Default Audio Track",
                    "Select the audio track marked as default in the file",
                    cfg.auto_select_default_audio,
                    |s, v| s.auto_select_default_audio = v,
                    None,
                    f,
                    cx,
                ),
                self.switch_row(
                    "auto-skip-commentary",
                    "Skip Commentary",
                    "Never select tracks whose title mentions commentary",
                    cfg.auto_select_skip_commentary,
                    |s, v| s.auto_select_skip_commentary = v,
                    None,
                    f,
                    cx,
                ),
            ],
            true,
        );
        let mut out = vec![subs.into_any_element(), audio.into_any_element(), auto.into_any_element()];
        for (kind, title, description) in prefs::AUTO_SELECT_GROUPS {
            out.push(self.list_group(kind, title, description, f, cx));
        }
        out
    }

    fn languages_page(&mut self, f: &Fluent, cx: &mut Context<Self>) -> Vec<AnyElement> {
        prefs::LANGUAGE_GROUPS
            .iter()
            .map(|&(kind, title, description)| self.list_group(kind, title, description, f, cx))
            .collect()
    }

    // ── Redovi ───────────────────────────────────────────────────────────────

    #[allow(clippy::too_many_arguments)]
    fn switch_row(
        &self,
        id: &'static str,
        title: &str,
        subtitle: &str,
        on: bool,
        apply: fn(&mut Settings, bool),
        event: Option<PrefsChanged>,
        f: &Fluent,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        row()
            .child(row_title(f, title, Some(subtitle)))
            .child(
                Switch::new(id)
                    .checked(on)
                    .on_click(cx.listener(move |this, on: &bool, _, cx| this.set(|s| apply(s, *on), event, cx))),
            )
            .into_any_element()
    }

    /// Izbor iz fiksne liste (Adwaita ComboRow): vrednost + strelica, meni
    #[allow(clippy::too_many_arguments)]
    fn combo_row(
        &self,
        id: &'static str,
        title: &str,
        subtitle: &str,
        options: &'static [(&'static str, &'static str)],
        current: &str,
        f: &Fluent,
        cx: &mut Context<Self>,
        on_pick: fn(&mut Self, String, &mut Context<Self>),
    ) -> AnyElement {
        let view = cx.weak_entity();
        let current = current.to_string();
        let label = options.iter().find(|(v, _)| *v == current).map(|(_, l)| *l).unwrap_or(options[0].1);
        row()
            .child(row_title(f, title, Some(subtitle)))
            .child(
                Button::new(id)
                    .ghost()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(s(8.))
                            .text_base()
                            .font_weight(FontWeight::NORMAL)
                            .child(label)
                            .child(glyph_sized(icon::CHEVRON_DOWN, 10.)),
                    )
                    .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
                        menu = menu.min_w(px(220.));
                        for (value, label) in options {
                            let view = view.clone();
                            menu = menu.item(menu_item(*label).checked(*value == current).on_click(
                                move |_, _, cx| {
                                    view.update(cx, |this, cx| on_pick(this, value.to_string(), cx)).ok();
                                },
                            ));
                        }
                        menu
                    }),
            )
            .into_any_element()
    }

    /// Red sa putanjom foldera i dugmetom za izbor; klik bilo gde na red bira folder
    #[allow(clippy::too_many_arguments)]
    fn folder_row(
        &self,
        id: &'static str,
        title: &str,
        path: Option<String>,
        empty: &str,
        f: &Fluent,
        cx: &mut Context<Self>,
        on_pick: fn(&mut Self, String, &mut Context<Self>),
    ) -> AnyElement {
        let start = path.clone();
        let tooltip: Option<SharedString> = path.clone().map(Into::into);
        row()
            .id(id)
            .cursor_pointer()
            .hover(|st| st.bg(f.subtle_hover))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .py(s(6.))
                    .flex()
                    .flex_col()
                    .child(div().child(title.to_string()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(f.text2)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis_start()
                            .child(path.unwrap_or_else(|| empty.to_string())),
                    ),
            )
            .child(div().px_2().child(glyph(icon::FOLDER_OPEN).text_color(f.text1)))
            .when_some(tooltip, |d, tip| d.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.pick_folder(start.clone(), move |this, p, cx| on_pick(this, p, cx), window, cx)
            }))
            .into_any_element()
    }

    /// Šablon imena (Linux: EntryRow sa apply dugmetom): Enter ili ✓ snima, ↶ vraća podrazumevani
    fn pattern_row(&self, cfg: &Settings, f: &Fluent, cx: &mut Context<Self>) -> AnyElement {
        let typed = settings::sanitize_name_pattern(&self.pattern.read(cx).value());
        let unsaved = typed != cfg.output_name_pattern;
        let not_default = typed != settings::DEFAULT_OUTPUT_NAME_PATTERN;
        row()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_xs()
                            .text_color(if unsaved { f.accent } else { f.text2 })
                            .child("File Name ({name}, {n})"),
                    )
                    .child(Input::new(&self.pattern).appearance(false).px_0().text_base()),
            )
            .when(not_default, |d| {
                d.child(
                    Button::new("pattern-reset")
                        .ghost()
                        .small()
                        .tooltip("Reset to Default")
                        .child(glyph(icon::UNDO))
                        .on_click(cx.listener(|this, _, window, cx| this.reset_pattern(window, cx))),
                )
            })
            .when(unsaved, |d| {
                d.child(
                    Button::new("pattern-apply")
                        .primary()
                        .small()
                        .tooltip("Apply (Enter)")
                        .child(glyph(icon::CHECK_MARK))
                        .on_click(cx.listener(|this, _, window, cx| this.apply_pattern(window, cx))),
                )
            })
            .into_any_element()
    }

    // ── Liste jezika / encoding-a ────────────────────────────────────────────

    fn list_group(
        &mut self,
        kind: CatalogKind,
        title: &str,
        description: &str,
        f: &Fluent,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let add = Button::new(SharedString::from(format!("add-{kind:?}")))
            .ghost()
            .tooltip(format!("Add {}", kind.noun()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(s(6.))
                    .child(glyph_sized(icon::ADD, 12.))
                    .child(div().font_weight(FontWeight::BOLD).child("Add")),
            )
            .on_click(cx.listener(move |this, _, window, cx| this.open_add(kind, window, cx)));
        let list = self.render_list(kind, f, cx);
        group(f, title, Some(description), Some(add.into_any_element()), vec![list], false).into_any_element()
    }

    fn render_list(&self, kind: CatalogKind, f: &Fluent, cx: &mut Context<Self>) -> AnyElement {
        let ids = kind.configured_ids();
        let n = ids.len();
        if n == 0 {
            return card(f)
                .py(s(14.))
                .flex()
                .justify_center()
                .text_color(f.text2)
                .child(prefs::EMPTY_AUTO_SELECT)
                .into_any_element();
        }
        let ordered = kind.ordered();
        let accent = f.accent;
        let rows = ids.into_iter().enumerate().map(|(i, id)| {
            let title: SharedString = kind.row_title(&id).into();
            let key = SharedString::from(format!("{kind:?}-{i}"));
            row()
                .id(SharedString::from(format!("row-{key}")))
                .when(i > 0, |d| d.border_t_1().border_color(f.divider))
                .when(ordered, |d| {
                    let dragged = DraggedItem { kind, from: i, label: title.clone() };
                    d.cursor_grab()
                        .child(div().id(SharedString::from(format!("grip-{key}"))).child(glyph(icon::GRIPPER).text_color(f.text2)).tip("Drag to reorder"))
                        .on_drag(dragged, |item, _, _, cx| {
                            let label = item.label.clone();
                            cx.new(|_| DragPreview { label })
                        })
                        .drag_over::<DraggedItem>(move |st, _, _, _| st.bg(accent.opacity(0.12)))
                        .on_drop(cx.listener(move |this, item: &DraggedItem, _, cx| {
                            if item.kind == kind {
                                let from = item.from;
                                this.mutate(kind, |ids| prefs::move_item(ids, from, i), cx);
                            }
                        }))
                })
                .child(row_title(f, &title, Some(&id)))
                .when(ordered && i == 0, |d| {
                    d.child(div().id(SharedString::from(format!("badge-{key}"))).child(default_badge(f)).tip("Selected automatically for new streams"))
                })
                .child(if ordered {
                    self.row_menu(kind, i, n, &key, cx).into_any_element()
                } else {
                    Button::new(SharedString::from(format!("remove-{key}")))
                        .ghost()
                        .small()
                        .tooltip(format!("Remove {}", kind.noun()))
                        .child(glyph(icon::DELETE))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.mutate(kind, |ids| prefs::remove_item(kind, ids, i), cx)
                        }))
                        .into_any_element()
                })
        });
        let scroll = &self.list_scrolls[kind_ix(kind)];
        card(f)
            .overflow_hidden()
            .relative()
            .child(
                div()
                    .id(SharedString::from(format!("list-{kind:?}")))
                    .max_h(s(MAX_LIST_HEIGHT))
                    .overflow_y_scroll()
                    .track_scroll(scroll)
                    .children(rows),
            )
            .vertical_scrollbar(scroll)
            .into_any_element()
    }

    /// ⋯ meni reda: Make Default / Move Up / Move Down / Remove
    fn row_menu(&self, kind: CatalogKind, i: usize, n: usize, key: &SharedString, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.weak_entity();
        let item = move |label: &'static str, disabled: bool, change: Rc<dyn Fn(&mut Vec<String>) -> bool>| {
            let view = view.clone();
            menu_item(label).disabled(disabled).on_click(move |_, _, cx| {
                let change = change.clone();
                view.update(cx, |this, cx| this.mutate(kind, |ids| change(ids), cx)).ok();
            })
        };
        Button::new(SharedString::from(format!("menu-{key}")))
            .ghost()
            .small()
            .tooltip("More")
            .child(glyph(icon::MORE))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                menu.min_w(px(180.))
                    .item(item("Make Default", i == 0, Rc::new(move |ids| prefs::move_item(ids, i, 0))))
                    .item(item("Move Up", i == 0, Rc::new(move |ids| prefs::move_item(ids, i, i.saturating_sub(1)))))
                    .item(item("Move Down", i + 1 >= n, Rc::new(move |ids| prefs::move_item(ids, i, i + 1))))
                    .separator()
                    .item(item("Remove", n <= kind.min_len(), Rc::new(move |ids| prefs::remove_item(kind, ids, i))))
            })
    }

    fn render_add_page(&self, f: &Fluent, cx: &mut Context<Self>) -> impl IntoElement {
        let add = self.add.as_ref().expect("add page");
        let kind = add.kind;
        let query = add.search.read(cx).value().to_string();
        let custom = kind.custom_tag(&query, &add.active);
        let results = kind.filter(&add.candidates, &query);

        let result_row = |ix: usize, id: String, title: String, subtitle: String, custom: bool| {
            div()
                .id(("add-result", ix))
                .px(s(12.))
                .min_h(s(ROW_HEIGHT))
                .flex()
                .items_center()
                .gap(s(12.))
                .cursor_pointer()
                .hover(|st| st.bg(f.subtle_hover))
                .when(ix > 0, |d| d.border_t_1().border_color(f.divider))
                .when(custom, |d| d.child(glyph(icon::ADD).text_color(f.accent)))
                .child(row_title(f, &title, Some(&subtitle)))
                .on_click(cx.listener(move |this, _, window, cx| this.add_item(id.clone(), window, cx)))
        };

        let mut rows: Vec<AnyElement> = Vec::new();
        if let Some(tag) = custom {
            let name = mkv_core::catalog::language_name(&tag);
            rows.push(result_row(0, tag.clone(), format!("Use custom tag \u{201c}{tag}\u{201d}"), name, true).into_any_element());
        }
        for id in results {
            let ix = rows.len();
            rows.push(result_row(ix, id.clone(), kind.row_title(&id), id, false).into_any_element());
        }

        let body = if rows.is_empty() {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(s(8.))
                .child(glyph_sized(icon::SEARCH, 40.).text_color(f.text3))
                .child(div().text_size(s(20.)).font_weight(FontWeight::BOLD).child("No Results"))
                .child(div().text_color(f.text2).child(kind.no_results_text()))
                .into_any_element()
        } else {
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .id("add-results")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.add_scroll)
                        .child(card(f).overflow_hidden().children(rows)),
                )
                .vertical_scrollbar(&self.add_scroll)
                .into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(s(12.))
            .child(
                div()
                    .relative()
                    .h(s(40.))
                    .flex()
                    .items_center()
                    .child(
                        Button::new("add-back")
                            .ghost()
                            .tooltip("Back")
                            .child(glyph(icon::BACK))
                            .on_click(cx.listener(|this, _, _, cx| this.close_add(cx))),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .font_weight(FontWeight::BOLD)
                            .child(kind.add_title()),
                    ),
            )
            .child(Input::new(&add.search).cleanable(true).prefix(glyph(icon::SEARCH).text_color(f.text2)))
            .child(body)
    }
}

// ── Pomoćni elementi ─────────────────────────────────────────────────────────

/// Adwaita PreferencesGroup: naslov (+ dugme desno), opis, redovi u kartici
pub(crate) fn group(
    f: &Fluent,
    title: &str,
    description: Option<&str>,
    suffix: Option<AnyElement>,
    rows: Vec<AnyElement>,
    in_card: bool,
) -> Div {
    let count = rows.len();
    let header = div()
        .flex()
        .items_end()
        .gap(s(12.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(s(2.))
                .child(div().font_weight(FontWeight::BOLD).child(title.to_string()))
                .when_some(description, |d, text| d.child(div().text_sm().text_color(f.text2).child(text.to_string()))),
        )
        .when_some(suffix, |d, s| d.child(s));
    let body = if in_card {
        card(f)
            .overflow_hidden()
            .children(rows.into_iter().enumerate().map(|(i, r)| {
                div().when(i + 1 < count, |d| d.border_b_1().border_color(f.divider)).child(r)
            }))
            .into_any_element()
    } else {
        div().flex().flex_col().children(rows).into_any_element()
    };
    div().flex().flex_col().gap(s(12.)).child(header).child(body)
}

pub(crate) fn row() -> Div {
    div().min_h(s(ROW_HEIGHT)).pl(s(12.)).pr(s(8.)).flex().items_center().gap(s(12.))
}

pub(crate) fn row_title(f: &Fluent, title: &str, subtitle: Option<&str>) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .py(s(6.))
        .flex()
        .flex_col()
        .child(div().child(title.to_string()))
        .when_some(subtitle, |d, sub| d.child(div().text_xs().text_color(f.text2).child(sub.to_string())))
}

/// Oznaka „Default“ na prvoj stavci (Linux: .default-badge)
fn default_badge(f: &Fluent) -> Div {
    div()
        .flex_none()
        .px(s(8.))
        .py(px(1.))
        .rounded_full()
        .bg(f.accent.opacity(0.15))
        .text_color(f.accent)
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .child("Default")
}

/// Otvori Preferences; `on_change` dobija ono što glavni prozor treba odmah da primeni
/// `page`: početni tab (MKVP_PREFS za testiranje; "add" = Add Language)
pub fn open(
    page: Option<&str>,
    on_change: impl Fn(PrefsChanged, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let view = cx.new(|cx| {
        let mut view = PreferencesView::new(window, cx);
        match page {
            Some("add") => {
                view.page = 3;
                view.open_add(CatalogKind::Language, window, cx);
            }
            Some(p) => view.page = p.parse::<usize>().ok().filter(|&p| p < PAGES.len()).unwrap_or(0),
            None => {}
        }
        view
    });
    let on_change = Rc::new(on_change);
    window
        .subscribe(&view, cx, move |_, e: &PrefsChanged, window, cx| on_change(*e, window, cx))
        .detach();
    window.open_dialog(cx, move |dialog, _, cx| {
        dialog
            .bg(crate::fluent::fluent(cx).chrome_solid)
            // The title is drawn by `dialog_tabs`, on the same surface as the tabs
            .pt(px(0.))
            .w(px(650.))
            // Enter pripada poljima (šablon imena, pretraga): ne zatvara dijalog
            .on_ok(|_, _, _| false)
            // content() umesto child(): telo dijaloga bi inače bilo još jedan
            // skrol oko stranice, a posle skrolovanja točkićem klikovi na
            // prekidače i dugmad u stranici nisu stizali
            .content({
                let view = view.clone();
                move |content, _, _| content.child(view.clone())
            })
    });
}
