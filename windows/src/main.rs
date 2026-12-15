//! MKV Processor za Windows: GPUI Kit UI nad mkv-core (ista logika kao GTK verzija).
//!
//! Prva verzija: samo FFmpeg engine. Izgled (Fluent tema, title bar, kartice)
//! je preuzet iz ssh-manager-gpui.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// fluent.rs i widgets.rs su zajednički sa ssh-manager-gpui; ne koristi se još sve
#[allow(dead_code)]
mod fluent;
mod processor;
#[allow(dead_code)]
mod widgets;
mod window_state;

use fluent::{Fluent, fluent, glyph_sized, icon, s};
use gpui_kit::component::TitleBar;
use gpui_kit::*;
use processor::ProcessorView;
use widgets::{card, segmented};

const SIDEBAR_TABS: [&str; 3] = ["Files", "Info", "Queue"];

struct AppView {
    sidebar_tab: usize,
    processor: Entity<ProcessorView>,
    dark: bool,
    mica: bool,
    _subscriptions: Vec<Subscription>,
}

impl AppView {
    fn new(dark: bool, mica: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let processor = cx.new(|cx| ProcessorView::new(window, cx));
        let subscriptions = vec![
            // Prati Windows light/dark podešavanje dok aplikacija radi
            cx.observe_window_appearance(window, |this: &mut Self, window, cx| {
                let dark = fluent::is_dark(window.appearance());
                if dark != this.dark {
                    this.dark = dark;
                    fluent::apply(dark, this.mica, 14., cx);
                    cx.refresh_windows();
                }
            }),
            // Info tab prikazuje trake učitanog fajla
            cx.observe(&processor, |_, _, cx| cx.notify()),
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
        Self { sidebar_tab, processor, dark, mica, _subscriptions: subscriptions }
    }

    fn render_title_bar(&self, f: &Fluent) -> impl IntoElement {
        TitleBar::new().bg(f.chrome).h(s(44.)).child(
            div()
                .flex()
                .flex_1()
                .items_center()
                .h_full()
                .gap_3()
                .pr_3()
                .child(glyph_sized(icon::VIDEO, 18.).text_color(f.accent))
                .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child("MKV Processor"))
                .child(div().flex_1())
                .child(
                    div()
                        .px_2()
                        .py(px(2.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(f.stroke)
                        .bg(f.card)
                        .text_xs()
                        .text_color(f.text2)
                        .child("FFmpeg"),
                ),
        )
    }

    fn render_sidebar(&self, f: &Fluent, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let content = match self.sidebar_tab {
            0 => placeholder(
                f,
                icon::FOLDER,
                "File browser",
                "Coming next (based on the ssh-manager file pane). Until then, drag files from Explorer or click the drop area.",
            ),
            1 => self.render_info(f, cx),
            _ => placeholder(f, icon::QUEUE, "Queue", "Batch processing comes after the file browser."),
        };
        div()
            .w(s(320.))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .border_r_1()
            .border_color(f.stroke)
            .child(
                div().flex().justify_center().child(segmented("sidebar-tabs", f, &SIDEBAR_TABS, self.sidebar_tab, move |ix, _, cx| {
                    this.update(cx, |this, cx| {
                        this.sidebar_tab = ix;
                        cx.notify();
                    })
                    .ok();
                })),
            )
            .child(div().flex_1().min_h_0().child(content))
    }

    /// Info tab: kontejner i detalji traka učitanog fajla
    fn render_info(&self, f: &Fluent, cx: &mut Context<Self>) -> AnyElement {
        let st = self.processor.read(cx).state();
        let Some(file) = st.input_file.clone() else {
            return placeholder(f, icon::INFO, "No file", "Open a video to see its streams here.");
        };
        let duration = st
            .video_duration
            .map(|d| format!("{}:{:02}:{:02}", (d as u64) / 3600, (d as u64) / 60 % 60, (d as u64) % 60))
            .unwrap_or_else(|| "—".into());
        let size = std::fs::metadata(&file).map(|m| human_size(m.len())).unwrap_or_default();

        let streams: Vec<AnyElement> = st
            .get_streams_in_display_order()
            .into_iter()
            .map(|s| {
                let mut details: Vec<String> = Vec::new();
                if let (Some(w), Some(h)) = (s.width, s.height) {
                    details.push(format!("{}×{}", w, h));
                }
                details.extend(s.frame_rate.clone());
                details.extend(s.channels.clone().map(|c| format!("{} ch", c)));
                details.extend(s.sample_rate.clone());
                details.extend(s.bitrate.clone());
                div()
                    .flex()
                    .flex_col()
                    .py_1p5()
                    .border_b_1()
                    .border_color(f.divider)
                    .child(
                        div()
                            .text_sm()
                            .child(format!("#{} {} · {}", s.index, mkv_core::models::format_stream_type(&s.stream_type), s.codec)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(f.text2)
                            .child(format!(
                                "{}{}{}",
                                mkv_core::models::format_language(&s.output_language()),
                                if details.is_empty() { "" } else { " · " },
                                details.join(" · ")
                            )),
                    )
                    .into_any_element()
            })
            .collect();

        card(f)
            .id("info")
            .size_full()
            .p_3()
            .flex()
            .flex_col()
            .gap_1()
            .overflow_y_scroll()
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(mkv_core::utils::get_filename_from_path(&file)))
            .child(div().text_xs().text_color(f.text2).child(format!("{} · {} · {}", st.input_format.to_uppercase(), duration, size)))
            .child(div().h_2())
            .children(streams)
            .into_any_element()
    }
}

impl Render for AppView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let f = fluent(cx).clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(f.chrome)
            .font_family(fluent::ui_font())
            .text_color(f.text1)
            .child(self.render_title_bar(&f))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .bg(f.layer)
                    .border_t_1()
                    .border_color(f.stroke)
                    .child(self.render_sidebar(&f, cx))
                    .child(div().flex_1().min_w_0().h_full().child(self.processor.clone())),
            )
    }
}

fn placeholder(f: &Fluent, ch: char, title: &str, text: &str) -> AnyElement {
    card(f)
        .size_full()
        .p_6()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .child(glyph_sized(ch, 28.).text_color(f.text3))
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
        .child(div().text_xs().text_color(f.text2).text_center().child(text.to_string()))
        .into_any_element()
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut unit = 0;
    while v >= 1024. && unit < UNITS.len() - 1 {
        v /= 1024.;
        unit += 1;
    }
    if unit == 0 { format!("{} B", bytes) } else { format!("{:.1} {}", v, UNITS[unit]) }
}

fn main() {
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(move |cx| {
        gpui_kit::init(cx);
        // MKVP_THEME=dark|light za testiranje; inače prati Windows
        let dark = match std::env::var("MKVP_THEME").as_deref() {
            Ok("dark") => true,
            Ok("light") => false,
            _ => fluent::is_dark(cx.window_appearance()),
        };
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
            window_min_size: Some(size(px(900.), px(560.))),
            window_background: if mica {
                WindowBackgroundAppearance::MicaBackdrop
            } else {
                WindowBackgroundAppearance::Opaque
            },
            ..TitleBar::window_options()
        };
        gpui_kit::open_window(options, cx, move |window, cx| {
            window.on_window_should_close(cx, |window, _| {
                window_state::save(window.window_bounds());
                true
            });
            cx.new(|cx| AppView::new(dark, mica, window, cx))
        })
        .detach_and_log_err(cx);
    });
}

