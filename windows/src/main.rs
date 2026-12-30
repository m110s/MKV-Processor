//! MKV Processor za Windows: GPUI Kit UI nad mkv-core (ista logika kao GTK verzija).
//!
//! Raspored i mere prate Linux verziju (libadwaita): sidebar 30 % prozora
//! (365–600 px) sa svojom header trakom i tabovima Files / Info / Queue, desno
//! header „Processing“ i glavni panel. Fluent boje i title bar su iz ssh-manager-gpui.
//! Prva verzija: samo FFmpeg engine.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// fluent.rs i widgets.rs su zajednički sa ssh-manager-gpui; ne koristi se još sve
mod about;
mod apply_folder;
mod confirm;
mod files;
#[allow(dead_code)]
mod fluent;
mod markup;
mod processor;
mod queue;
mod recent;
mod rename;
mod shell;
mod settings;
#[allow(dead_code)]
mod settings_ui;
mod shortcuts;
#[allow(dead_code)]
mod widgets;
mod window_state;

use files::{FilesEvent, FilesView};
use fluent::{Fluent, fluent, glyph, glyph_sized, icon, s};
use gpui_kit::component::{
    TitleBar,
    button::{Button, ButtonVariants as _},
    menu::DropdownMenu as _,
    notification::Notification,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use mkv_core::prefs;
use processor::ProcessorView;
use queue::QueueView;
use recent::{RecentEvent, RecentKind, RecentList, recent_button};
use rename::{RenameEvent, RenamePanel};
use widgets::{Tip as _, card, menu_item, sidebar_tabs, sidebar_title_shade};

actions!(
    mkv_processor,
    [OpenVideo, AddSubtitle, AddAudio, ApplyToFolder, RenameProcessed, Settings, ShowShortcuts, About]
);

const SIDEBAR_TABS: [(char, &str); 3] = [(icon::FOLDER, "Files"), (icon::INFO, "Info"), (icon::QUEUE, "Queue")];
/// Adwaita HeaderBar
const HEADER_HEIGHT: f32 = 47.;

struct AppView {
    sidebar_tab: usize,
    processor: Entity<ProcessorView>,
    files: Entity<FilesView>,
    queue: Entity<QueueView>,
    rename: Entity<RenamePanel>,
    /// Rename Files panel (Linux: OverlaySplitView desno)
    rename_open: bool,
    /// Panel se zatvara: još se crta dok ne izađe iz prozora (animacija)
    rename_closing: bool,
    /// Svako otvaranje / zatvaranje = nov ID animacije (GPUI je tada pokreće ispočetka)
    rename_anim: usize,
    recent_videos: Entity<RecentList>,
    /// Settings preko celog prozora (settings.rs)
    settings: Option<Entity<settings::SettingsView>>,
    focus: FocusHandle,
    dark: bool,
    mica: bool,
    _subscriptions: Vec<Subscription>,
}

impl AppView {
    fn new(dark: bool, mica: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let recent_videos = cx.new(|cx| RecentList::new(RecentKind::Video, window, cx));
        let recent_subtitles = cx.new(|cx| RecentList::new(RecentKind::Subtitle, window, cx));
        let processor = cx.new(|cx| ProcessorView::new(recent_subtitles.clone(), window, cx));
        let files = cx.new(|cx| FilesView::new(window, cx));
        let queue = cx.new(|cx| QueueView::new(processor.clone(), window, cx));
        let rename = cx.new(RenamePanel::new);
        let subscriptions = vec![
            // Prati Windows light/dark podešavanje dok aplikacija radi
            // (Settings › Appearance › System)
            cx.observe_window_appearance(window, |this: &mut Self, window, cx| this.apply_theme(window, cx)),
            // Info tab prikazuje trake učitanog fajla
            cx.observe(&processor, |_, _, cx| cx.notify()),
            // Files tab: dupli klik / Enter na video ili titl
            cx.subscribe_in(&files, window, |this, _, event: &FilesEvent, window, cx| match event {
                FilesEvent::Open(paths) => {
                    this.processor.update(cx, |p, cx| p.open_paths(paths, window, cx));
                }
            }),
            // Recent ▾ (video i titlovi): otvori i prikaži fajl u Files tabu
            cx.subscribe_in(&recent_videos, window, Self::on_recent),
            cx.subscribe_in(&recent_subtitles, window, Self::on_recent),
            cx.subscribe_in(&rename, window, |this, _, event: &RenameEvent, window, cx| match event {
                RenameEvent::Close => this.close_rename(window, cx),
            }),
        ];
        // MKVP_TAB=0|1|2 bira početni tab (za screenshot-ove i testiranje)
        let sidebar_tab = std::env::var("MKVP_TAB")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|&t| t < SIDEBAR_TABS.len())
            .unwrap_or(0);
        // mkv-processor.exe <fajl>… ("Open with" iz Explorera)
        let args: Vec<std::path::PathBuf> = std::env::args_os().skip(1).map(Into::into).collect();
        if !args.is_empty() {
            processor.update(cx, |p, cx| p.open_paths(&args, window, cx));
        }
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        // MKVP_PREFS=0..9|add otvara Settings (za screenshot-ove i testiranje)
        if let Ok(page) = std::env::var("MKVP_PREFS") {
            let this = cx.entity().downgrade();
            window.defer(cx, move |window, cx| {
                let _ = this.update(cx, |this, cx| this.open_settings_page(&page, window, cx));
            });
        }
        Self { sidebar_tab, processor, files, queue, rename, rename_open: false, rename_closing: false, rename_anim: 0, recent_videos, settings: None, focus, dark, mica, _subscriptions: subscriptions }
    }

    /// „Batch…“ / Ctrl+Shift+A: samo dok je video učitan (kao na Linuxu)
    fn apply_to_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let processor = self.processor.read(cx);
        if !processor.is_loaded() || processor.is_busy() {
            return;
        }
        let source = processor.state().clone();
        let this = cx.entity().downgrade();
        apply_folder::open(
            source,
            self.queue.clone(),
            move |added, _, cx| {
                // Kao Linux add_states: prikaži Queue tab
                if added > 0 {
                    let _ = this.update(cx, |this, cx| {
                        this.sidebar_tab = 2;
                        cx.notify();
                    });
                }
            },
            window,
            cx,
        );
    }

    /// Olovka u sidebar header-u, meni, Ctrl+Shift+R: otvara panel, drugi put ga zatvara
    fn toggle_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.rename_open {
            self.close_rename(window, cx);
            return;
        }
        let files_tab = self.files.read(cx).current_dir().to_path_buf();
        let video = self.processor.read(cx).state().input_file.clone();
        let folder = rename::panel_folder(&files_tab, video.as_deref());
        self.rename.update(cx, |panel, cx| match folder {
            Some(path) => panel.set_folder(path, cx),
            None => panel.rescan(cx),
        });
        self.rename_open = true;
        self.rename_closing = false;
        self.rename_anim += 1;
        let focus = self.rename.read(cx).focus.clone();
        focus.focus(window, cx);
        cx.notify();
    }

    fn close_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.rename_open {
            return;
        }
        self.rename_open = false;
        self.rename_closing = true;
        self.rename_anim += 1;
        let anim = self.rename_anim;
        self.focus.focus(window, cx);
        cx.notify();
        // Posle animacije panel više ne treba crtati (osim ako je u međuvremenu ponovo otvoren)
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(RENAME_CLOSE).await;
            this.update(cx, |this, cx| {
                if this.rename_anim == anim {
                    this.rename_closing = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Tema: MKVP_THEME (testiranje) > Settings › Appearance > Windows
    fn apply_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dark = wants_dark(window.appearance());
        if dark != self.dark {
            self.dark = dark;
            fluent::apply(dark, self.mica, 14., cx);
            cx.refresh_windows();
        }
        window_state::set_dark_frame(window, dark, cx);
    }

    /// Klik na oznaku engine-a: FFmpeg ↔ MKVMerge (kao Linux; isto kao Settings › Processing)
    fn toggle_engine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = prefs::other_engine(&prefs::effective_engine());
        if !prefs::engine_available(next) {
            crate::widgets::notify(
                Notification::warning(format!("{} is not installed", prefs::engine_title(next))),
                false,
                window,
                cx,
            );
            return;
        }
        mkv_core::settings::update(|s| s.processing_engine = next.to_string());
        self.processor.update(cx, |p, cx| p.apply_preferences(cx));
        cx.notify();
    }

    fn on_recent(&mut self, _: &Entity<RecentList>, event: &RecentEvent, window: &mut Window, cx: &mut Context<Self>) {
        let RecentEvent::Open(path) = event;
        self.processor.update(cx, |p, cx| p.open_paths(std::slice::from_ref(path), window, cx));
        self.files.update(cx, |f, cx| f.reveal(path, cx));
    }

    /// Kao Linux: NavigationSplitView, 30 % širine, najmanje 365, najviše 600 px
    fn sidebar_width(window: &Window) -> Pixels {
        let w = f32::from(window.viewport_size().width);
        px((w * 0.3).clamp(365., 600.))
    }

    /// Dve header trake u jednom title bar-u: sidebar („MKV Processor“) i
    /// sadržaj („Processing“ u sredini, engine desno, pa dugmad prozora)
    fn render_title_bar(&self, f: &Fluent, sidebar_w: Pixels, cx: &mut Context<Self>) -> impl IntoElement {
        let loaded = self.processor.read(cx).is_loaded();
        TitleBar::new()
            .pl_0()
            .bg(f.layer)
            // Providna ivica bi prekinula zatamnjenje između naslova i tabova
            .border_b_0()
            .h(s(HEADER_HEIGHT))
            .child(
                div()
                    .w(sidebar_w)
                    .flex_none()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(f.chrome)
                    .border_r_1()
                    .border_color(f.stroke)
                    .relative()
                    .child(sidebar_title_shade(f))
                    .child(div().text_base().font_weight(FontWeight::BOLD).child("MKV Processor"))
                    // Linux: olovka (Rename) levo, glavni meni desno
                    .child(
                        div()
                            .absolute()
                            .left(s(6.))
                            .top_0()
                            .bottom_0()
                            .flex()
                            .items_center()
                            .child(title_bar_button(
                                "rename-toggle",
                                icon::EDIT,
                                mkv_core::rename::BUTTON_TOOLTIP,
                                cx.listener(|this, _, window, cx| this.toggle_rename(window, cx)),
                            )),
                    )
                    .child(
                        div()
                            .absolute()
                            .right(s(6.))
                            .top_0()
                            .bottom_0()
                            .flex()
                            .items_center()
                            .child(self.main_menu(loaded)),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .px(s(12.))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(div().text_base().child("Processing")),
                    )
                    // Linux: "Recent ▾" levo u zaglavlju sadržaja
                    .child(recent_button("recent-videos", "Recent videos", Anchor::TopLeft, &self.recent_videos))
                    // Linux: „Batch…“ (Apply to Folder) odmah posle Recent, dok je video učitan
                    // Na mouse down (kao Popover za Recent): u title bar-u Windows otpuštanje
                    // tastera „pojede“ petlja pomeranja prozora, pa on_click ne stigne
                    .when(loaded, |d| {
                        d.child(
                            div()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.apply_to_folder(window, cx);
                                    }),
                                )
                                .child(
                                    Button::new("batch")
                                        .ghost()
                                        .tooltip(mkv_core::apply_folder::BUTTON_TOOLTIP)
                                        .child(div().text_base().font_weight(FontWeight::BOLD).child("Batch…")),
                                ),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        div()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.toggle_engine(window, cx);
                                }),
                            )
                            .child(engine_indicator(f, &self.processor.read(cx).state().processing_engine)),
                    ),
            )
    }

    fn render_sidebar(&self, f: &Fluent, width: Pixels, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let content = match self.sidebar_tab {
            0 => self.files.clone().into_any_element(),
            1 => self.render_info(f, cx),
            _ => self.queue.clone().into_any_element(),
        };
        div()
            .w(width)
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(f.chrome)
            .border_r_1()
            .border_color(f.stroke)
            .child(sidebar_tabs("sidebar-tabs", f, &SIDEBAR_TABS, self.sidebar_tab, move |ix, _, cx| {
                this.update(cx, |this, cx| {
                    this.sidebar_tab = ix;
                    cx.notify();
                })
                .ok();
            }))
            .child(div().flex_1().min_h_0().pt(s(12.)).child(content))
    }

    /// Info tab (Linux: sidebar/info_tab.rs): fajl, brojke traka, Source, Audio, Subtitles
    fn render_info(&self, f: &Fluent, cx: &mut Context<Self>) -> AnyElement {
        let Some(info) = mkv_core::info::summary(self.processor.read(cx).state()) else {
            return div()
                .size_full()
                .px(s(12.))
                .pb(s(12.))
                .child(placeholder(f, icon::INFO, "No File Loaded", "Open a video to see its details here."))
                .into_any_element();
        };

        let file_card = card(f)
            .id("info-file")
            .tip(format!("{}\n{}", info.file_name, info.folder))
            .px(s(12.))
            .py(s(14.))
            .flex()
            .items_center()
            .gap(s(12.))
            .child(glyph_sized(icon::VIDEO, 18.).text_color(f.accent))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().font_weight(FontWeight::BOLD).truncate().child(info.file_name.clone()))
                    .child(div().text_xs().text_color(f.text2).truncate().child(info.folder.clone())),
            );

        let counts = div().flex().gap(s(12.)).children(info.counts.iter().map(|(n, label, tip)| {
            card(f)
                .id(*label)
                .tip(*tip)
                .flex_1()
                .py(s(10.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(s(20.))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .text_color(if *n > 0 { f.accent } else { f.text3 })
                        .child(n.to_string()),
                )
                .child(div().text_xs().text_color(f.text2).child(*label))
        }));

        let source = info_card(f, icon::INFO, "Source", None).child(
            div().px(s(12.)).pt(s(6.)).pb(s(12.)).flex().flex_col().gap(s(4.)).children(info.source.iter().map(|(k, v)| {
                div()
                    .flex()
                    .gap(s(12.))
                    .child(div().w(s(88.)).flex_none().text_color(f.text2).child(*k))
                    .child(div().flex_1().min_w_0().child(v.clone()))
            })),
        );

        let tracks = |ch: char, title: &str, rows: &[(String, String)]| {
            info_card(f, ch, title, Some(rows.len())).children(rows.iter().map(|(t, sub)| {
                div()
                    .mx(s(12.))
                    .py(s(9.))
                    .border_t_1()
                    .border_color(f.divider)
                    .flex()
                    .flex_col()
                    .child(div().child(t.clone()))
                    .child(div().text_xs().text_color(f.text2).child(sub.clone()))
            }))
        };

        div()
            .id("info")
            .size_full()
            .px(s(12.))
            .pb(s(12.))
            .flex()
            .flex_col()
            .gap(s(18.))
            .overflow_y_scroll()
            .child(file_card)
            .child(counts)
            .child(source)
            .when(!info.audio.is_empty(), |d| d.child(tracks(icon::AUDIO, "Audio", &info.audio)))
            .when(!info.subtitles.is_empty(), |d| d.child(tracks(icon::SUBTITLE, "Subtitles", &info.subtitles)))
            .into_any_element()
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let f = fluent(cx).clone();
        let page = match self.settings.clone() {
            Some(settings) => settings_ui::window_page(settings.into(), HEADER_HEIGHT, cx, Self::leave_settings, Self::close_settings),
            None => self.render_main(&f, window, cx),
        };
        div()
            .size_full()
            .track_focus(&self.focus)
            // Ne dok je Settings preko glavnog prozora
            .when(self.settings.is_none(), |d| {
                d.on_action(cx.listener(|this, _: &OpenVideo, window, cx| {
                    this.processor.update(cx, |p, cx| p.pick_video(window, cx));
                }))
                .on_action(cx.listener(|this, _: &AddSubtitle, window, cx| {
                    this.processor.update(cx, |p, cx| p.pick_subtitles(window, cx));
                }))
                .on_action(cx.listener(|this, _: &AddAudio, window, cx| {
                    this.processor.update(cx, |p, cx| p.pick_audio(window, cx));
                }))
                .on_action(cx.listener(|this, _: &ApplyToFolder, window, cx| this.apply_to_folder(window, cx)))
                .on_action(cx.listener(|this, _: &RenameProcessed, window, cx| this.toggle_rename(window, cx)))
            })
            .on_action(cx.listener(|this, _: &Settings, window, cx| this.open_settings(None, window, cx)))
            .on_action(cx.listener(|this, _: &ShowShortcuts, window, cx| this.open_settings(Some(settings::Page::Shortcuts), window, cx)))
            .on_action(cx.listener(|this, _: &About, window, cx| this.open_settings(Some(settings::Page::About), window, cx)))
            .relative()
            // Settings: the navigation is a shade darker than the page next to it
            .bg(if self.settings.is_some() { f.chrome } else { f.layer })
            .font_family(fluent::ui_font())
            .text_color(f.text1)
            .child(page)
            // Rename Files: preko cele aplikacije s desna, i preko title bar-a (kao
            // Linux); panel ima svoj title bar sa dugmadima prozora. Klik na
            // zatamnjeni deo ga zatvara
            .when(self.rename_open || self.rename_closing, |d| {
                // Panel klizi s desne ivice (WinUI: ulaz ease-out, izlaz brži, ubrzava);
                // zatamnjenje prati isti tok
                let open = self.rename_open;
                let width = rename::PANEL_WIDTH;
                let animation = if open {
                    Animation::new(RENAME_OPEN).with_easing(ease_out_quint())
                } else {
                    Animation::new(RENAME_CLOSE).with_easing(|t: f32| t * t * t)
                };
                let progress = move |delta: f32| if open { delta } else { 1. - delta };
                d.child(
                    div()
                        .id("rename-shade")
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        // occlude: ispod je title bar prozora — klik zatvara panel, ne pomera prozor
                        .when(open, |d| d.occlude().on_click(cx.listener(|this, _, window, cx| this.close_rename(window, cx))))
                        .with_animation(
                            ElementId::NamedInteger("rename-shade".into(), self.rename_anim as u64),
                            animation.clone(),
                            move |d, delta| d.bg(black().opacity(0.25 * progress(delta))),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .w(px(width))
                        .border_l_1()
                        .border_color(f.stroke)
                        .shadow_lg()
                        .when(open, |d| d.occlude())
                        .child(self.rename.clone())
                        .with_animation(
                            ElementId::NamedInteger("rename-panel".into(), self.rename_anim as u64),
                            animation,
                            move |d, delta| d.right(px(-width * (1. - progress(delta)))),
                        ),
                )
            })
    }
}

impl AppView {
    /// Title bar, bočna traka i obrada (sve osim Settings)
    fn render_main(&mut self, f: &Fluent, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let sidebar_w = Self::sidebar_width(window);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.render_title_bar(f, sidebar_w, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_sidebar(f, sidebar_w, cx))
                    .child(div().flex_1().min_w_0().h_full().child(self.processor.clone())),
            )
    }

    /// Glavni meni (Linux: open-menu u sidebar header-u)
    fn main_menu(&self, loaded: bool) -> impl IntoElement {
        let focus = self.focus.clone();
        Button::new("main-menu")
            .ghost()
            .tooltip("Main Menu")
            .child(glyph(icon::MENU))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                menu.min_w(px(280.))
                    .action_context(focus.clone())
                    .item(menu_item("Add Video").action(Box::new(OpenVideo)))
                    .item(menu_item("Add Audio").action(Box::new(AddAudio)))
                    .item(menu_item("Add Subtitle").action(Box::new(AddSubtitle)))
                    .separator()
                    .item(menu_item("Apply to Folder…").action(Box::new(ApplyToFolder)).disabled(!loaded))
                    .item(menu_item("Rename Processed Files…").action(Box::new(RenameProcessed)))
                    .separator()
                    .item(menu_item("Settings").action(Box::new(Settings)))
                    .item(menu_item("Keyboard Shortcuts").action(Box::new(ShowShortcuts)))
                    .separator()
                    .item(menu_item("About MKV Processor").action(Box::new(About)))
            })
    }
}

/// Rename panel: trajanje klizanja pri otvaranju / zatvaranju
const RENAME_OPEN: std::time::Duration = std::time::Duration::from_millis(250);
const RENAME_CLOSE: std::time::Duration = std::time::Duration::from_millis(170);

/// Dugme sa ikonicom u title bar-u. Reaguje na mouse down: u Windows title bar-u
/// otpuštanje tastera „pojede“ petlja pomeranja prozora, pa on_click ne stigne.
fn title_bar_button(
    id: &'static str,
    ch: char,
    tooltip: &'static str,
    on_press: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .on_mouse_down(MouseButton::Left, move |e, window, cx| {
            cx.stop_propagation();
            on_press(e, window, cx);
        })
        .child(Button::new(id).ghost().tooltip(tooltip).child(glyph(ch)))
}

/// Oznaka engine-a u header-u (Linux: .engine-indicator); klik prebacuje engine
fn engine_indicator(f: &Fluent, engine: &str) -> impl IntoElement {
    let tooltip = prefs::engine_tooltip(engine);
    div()
        .id("engine-indicator")
        .cursor_pointer()
        .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tooltip).build(window, cx))
        .w(s(94.))
        .h(s(34.))
        .mr(s(8.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(f.accent.opacity(0.3))
        .bg(f.accent.opacity(0.12))
        .text_color(f.accent)
        .text_size(s(12.5))
        .font_weight(FontWeight::MEDIUM)
        .child(prefs::engine_title(engine))
}

/// Kartica sa zaglavljem (ikonica, naslov, broj desno) — Info tab
fn info_card(f: &Fluent, ch: char, title: &str, count: Option<usize>) -> Div {
    card(f).flex().flex_col().child(
        div()
            .flex()
            .items_center()
            .gap(s(8.))
            .px(s(12.))
            .pt(s(12.))
            .pb(s(8.))
            .child(glyph(ch).text_color(f.accent))
            .child(div().flex_1().font_weight(FontWeight::BOLD).child(title.to_string()))
            .when_some(count, |d, n| d.child(div().text_xs().text_color(f.text2).child(n.to_string()))),
    )
}

fn placeholder(f: &Fluent, ch: char, title: &str, text: &str) -> impl IntoElement {
    card(f)
        .size_full()
        .p_6()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .child(glyph_sized(ch, 32.).text_color(f.text3))
        .child(div().text_sm().font_weight(FontWeight::BOLD).child(title.to_string()))
        .child(div().text_xs().text_color(f.text2).text_center().child(text.to_string()))
}

/// MKVP_THEME=dark|light (testiranje) > Settings › Appearance > Windows
fn wants_dark(system: WindowAppearance) -> bool {
    match std::env::var("MKVP_THEME").as_deref() {
        Ok("dark") => return true,
        Ok("light") => return false,
        _ => {}
    }
    match mkv_core::settings::get().theme.as_str() {
        "dark" => true,
        "light" => false,
        _ => fluent::is_dark(system),
    }
}

fn main() {
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(move |cx| {
        gpui_kit::init(cx);
        cx.bind_keys([
            KeyBinding::new("ctrl-o", OpenVideo, None),
            KeyBinding::new("ctrl-t", AddSubtitle, None),
            KeyBinding::new("ctrl-m", AddAudio, None),
            KeyBinding::new("ctrl-shift-a", ApplyToFolder, None),
            KeyBinding::new("ctrl-shift-r", RenameProcessed, None),
            KeyBinding::new("ctrl-,", Settings, None),
            KeyBinding::new("ctrl-?", ShowShortcuts, None),
        ]);
        files::bind_keys(cx);
        processor::bind_keys(cx);
        confirm::bind_keys(cx);
        queue::bind_keys(cx);
        rename::bind_keys(cx);
        settings_ui::bind_keys(cx);
        // Settings › Processing (Engine) i prvi posao pitaju da li su alati
        // instalirani; prva provera pokreće alat i traje 1–3 s — ovde, ne u UI niti
        mkv_core::processing::tools::prefetch(&["ffmpeg", "mkvmerge"]);
        let dark = wants_dark(cx.window_appearance());
        let mica = fluent::mica_supported();
        fluent::apply(dark, mica, 14., cx);

        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let options = WindowOptions {
            window_bounds: Some(window_state::restore(cx)),
            window_min_size: Some(size(px(960.), px(640.))),
            window_background: if mica {
                WindowBackgroundAppearance::MicaBackdrop
            } else {
                WindowBackgroundAppearance::Opaque
            },
            ..TitleBar::window_options()
        };
        gpui_kit::open_window(options, cx, move |window, cx| {
            // Alt+Tab and the taskbar
            window.set_window_title("MKV Processor");
            window_state::set_dark_frame(window, dark, cx);
            window.on_window_should_close(cx, |window, _| {
                window_state::save(window.window_bounds());
                true
            });
            cx.new(|cx| AppView::new(dark, mica, window, cx))
        })
        .detach_and_log_err(cx);
    });
}
