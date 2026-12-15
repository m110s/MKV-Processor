//! Glavni panel: ulazni fajl, MKV naslov, tabela traka, obrada.
//!
//! Svo znanje o fajlu i komandama je u mkv-core: ovde se samo prikazuje
//! `AppState` i pokreće `processing::job::run_job` u pozadinskom thread-u.
//! Posao šalje `JobEvent`-e kroz kanal; jedan tajmer ih obrađuje redom i staje
//! na `Finished` (isto kao GTK verzija).

use crate::fluent::{Fluent, fluent, glyph, glyph_sized, icon, s};
use crate::widgets::{card, icon_label};
use gpui_kit::component::{
    Disableable as _, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    input::{Input, InputEvent, InputState},
    notification::Notification,
    progress::Progress,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use mkv_core::models::app_state::ProcessingOptions;
use mkv_core::models::{AppState, Stream};
use mkv_core::processing::runner::{JobEvent, JobOutcome};
use mkv_core::processing::{job, probe};
use mkv_core::utils::{self, file_types};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// Jedini engine u prvoj Windows verziji
const ENGINE: &str = "ffmpeg";
const UI_TICK: Duration = Duration::from_millis(100);
/// Dugme postaje "Cancel" tek posle ovoga — sprečava slučajan dvoklik
const CANCEL_ARM_DELAY: Duration = Duration::from_millis(1000);

struct Job {
    cancel: Arc<AtomicBool>,
    started: Instant,
    /// None = trajanje nepoznato
    fraction: Option<f64>,
    text: String,
}

pub struct ProcessorView {
    state: AppState,
    analyzing: bool,
    /// Titlovi prevučeni zajedno sa videom: dodaju se posle analize
    pending_subtitles: Vec<PathBuf>,
    title: Entity<InputState>,
    job: Option<Job>,
    status: SharedString,
    _subscriptions: Vec<Subscription>,
}

impl ProcessorView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("MKV title"));
        let subscriptions = vec![cx.subscribe_in(&title, window, |this, input, e: &InputEvent, _, cx| {
            if matches!(e, InputEvent::Change) {
                this.state.mkv_title = input.read(cx).value().to_string();
                this.state.mkv_title_custom = true;
            }
        })];
        let mut state = AppState::default();
        state.processing_engine = ENGINE.to_string();
        Self {
            state,
            analyzing: false,
            pending_subtitles: Vec::new(),
            title,
            job: None,
            status: "Open a video to start".into(),
            _subscriptions: subscriptions,
        }
    }

    pub fn state(&self) -> &AppState {
        &self.state
    }

    fn loaded(&self) -> bool {
        self.state.input_file.is_some() && !self.state.streams.is_empty()
    }

    fn busy(&self) -> bool {
        self.job.is_some() || self.analyzing
    }

    // ── Fajlovi ──────────────────────────────────────────────────────────────

    /// Fajlovi iz Explorera ili iz dijaloga: video se učitava, titlovi se dodaju
    pub fn open_paths(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        if let Some(video) = paths.iter().find(|p| file_types::is_video(p)) {
            self.pending_subtitles = paths.iter().filter(|p| file_types::is_subtitle(p)).cloned().collect();
            self.load_video(video.clone(), window, cx);
            return;
        }
        let subs: Vec<_> = paths.iter().filter(|p| file_types::is_subtitle(p)).collect();
        if subs.is_empty() {
            window.push_notification(Notification::warning("Drop a video (MKV, MP4…) or an SRT subtitle."), cx);
            return;
        }
        if !self.loaded() {
            window.push_notification(Notification::warning("Open a video first, then add subtitles."), cx);
            return;
        }
        for p in subs {
            self.add_subtitle(p);
        }
        cx.notify();
    }

    fn pick_video(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let exts: Vec<String> = file_types::video_patterns()
            .iter()
            .map(|p| p.trim_start_matches("*.").to_string())
            .collect();
        cx.spawn_in(window, async move |this, cx| {
            let picked = cx
                .background_spawn(async move {
                    rfd::FileDialog::new().set_title("Open video").add_filter("Video", &exts).pick_file()
                })
                .await;
            if let Some(path) = picked {
                this.update_in(cx, |this, window, cx| this.load_video(path, window, cx)).ok();
            }
        })
        .detach();
    }

    fn pick_subtitles(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let start = self.state.input_file.as_deref().and_then(|f| Path::new(f).parent().map(Path::to_path_buf));
        cx.spawn_in(window, async move |this, cx| {
            let picked = cx
                .background_spawn(async move {
                    let mut d = rfd::FileDialog::new().set_title("Add subtitles").add_filter("Subtitles", &["srt"]);
                    if let Some(dir) = start {
                        d = d.set_directory(dir);
                    }
                    d.pick_files()
                })
                .await;
            if let Some(paths) = picked {
                this.update_in(cx, |this, window, cx| this.open_paths(&paths, window, cx)).ok();
            }
        })
        .detach();
    }

    /// Analiza (ffprobe) ide u pozadini; prozor ostaje živ i za velike fajlove
    fn load_video(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let file = path.to_string_lossy().to_string();
        self.analyzing = true;
        self.status = format!("Analyzing {}…", utils::get_filename_from_path(&file)).into();
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            let probe_file = file.clone();
            let result = cx.background_spawn(async move { probe::analyze_with_ffmpeg(&probe_file) }).await;
            this.update_in(cx, |this, window, cx| {
                this.analyzing = false;
                match result {
                    Ok((streams, duration)) => this.apply_analysis(file, streams, duration, window, cx),
                    Err(e) => {
                        this.status = "Could not analyze the file".into();
                        window.push_notification(Notification::error(e).title("Analysis failed"), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn apply_analysis(
        &mut self,
        file: String,
        streams: Vec<Stream>,
        duration: Option<f64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let filename = utils::get_filename_from_path(&file);
        let ext = Path::new(&file).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();

        let mut st = AppState::default();
        st.processing_engine = ENGINE.to_string();
        st.input_format = if ext == "mp4" { "mp4" } else { "mkv" }.to_string();
        st.input_file = Some(file);
        st.mkv_title = utils::parse_mkv_title_from_filename(&filename);
        st.streams = streams;
        st.video_duration = duration;
        for stream in st.streams.iter_mut().filter(|s| s.stream_type == "video") {
            stream.duration = duration;
        }
        st.initialize_display_order();
        st.normalize_defaults();
        self.state = st;

        let title = self.state.mkv_title.clone();
        self.title.update(cx, |input, cx| input.set_value(title, window, cx));
        self.status = "Ready for processing".into();
        for sub in std::mem::take(&mut self.pending_subtitles) {
            self.add_subtitle(&sub);
        }
    }

    fn add_subtitle(&mut self, path: &Path) {
        let file = path.to_string_lossy().to_string();
        let filename = utils::get_filename_from_path(&file);
        // Preferences › External subtitles: novi titl skida default/forced sa postojećih
        if mkv_core::settings::get().srt_clear_existing_flags {
            for s in self.state.streams.iter_mut().filter(|s| s.stream_type == "subtitle") {
                s.user_default = false;
                s.user_forced = false;
                s.is_default = false;
                s.is_forced = false;
            }
        }
        let idx = self.state.add_srt_stream(&filename, &file);
        let detected = utils::detect_srt_encoding(&file);
        let encoding = mkv_core::catalog::normalize_encoding(&detected.encoding);
        self.state
            .update_external_stream_settings(idx, None, None, Some(&encoding), None, None, None, None);
        self.status = format!("Added {} ({})", filename, mkv_core::catalog::encoding_label(&encoding)).into();
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut st = AppState::default();
        st.processing_engine = ENGINE.to_string();
        self.state = st;
        self.title.update(cx, |input, cx| input.set_value("", window, cx));
        self.status = "Open a video to start".into();
        cx.notify();
    }

    // ── Obrada ───────────────────────────────────────────────────────────────

    fn start_job(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy() || !self.state.is_ready_for_processing() {
            return;
        }
        if !mkv_core::processing::tools::is_available("ffmpeg") {
            window.push_notification(
                Notification::error("FFmpeg was not found. Install it (winget install Gyan.FFmpeg) or put ffmpeg.exe and ffprobe.exe next to this app.")
                    .title("FFmpeg missing"),
                cx,
            );
            return;
        }

        let mut st = self.state.clone();
        st.refresh_operation();
        // Uvek trenutna podešavanja
        st.options = ProcessingOptions::from_settings();
        st.processing_engine = ENGINE.to_string();

        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<JobEvent>();
        {
            let cancel = cancel.clone();
            std::thread::spawn(move || job::run_job(st, cancel, tx));
        }
        self.job = Some(Job { cancel, started: Instant::now(), fraction: Some(0.), text: "FFmpeg processing…".into() });
        self.status = "FFmpeg processing…".into();
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(UI_TICK).await;
                // Sve pristigle događaje redom; Finished je uvek poslednji
                let mut events = Vec::new();
                loop {
                    match rx.try_recv() {
                        Ok(ev) => events.push(ev),
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            events.push(JobEvent::Finished(JobOutcome::Failed {
                                message: "Processing stopped unexpectedly".into(),
                                details: "The processing thread ended without reporting a result.".into(),
                            }));
                            break;
                        }
                    }
                }
                let done = this
                    .update_in(cx, |this, window, cx| {
                        for ev in events {
                            this.on_job_event(ev, window, cx);
                        }
                        cx.notify();
                        this.job.is_none()
                    })
                    .unwrap_or(true);
                if done {
                    break;
                }
            }
        })
        .detach();
    }

    fn on_job_event(&mut self, ev: JobEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.job.as_mut() else { return };
        match ev {
            JobEvent::Progress { fraction, speed, eta_secs } => {
                job.fraction = fraction;
                job.text = progress_text(fraction, speed, eta_secs);
            }
            JobEvent::Phase(text) => {
                job.fraction = Some(1.);
                job.text = text;
            }
            JobEvent::Finished(outcome) => {
                let elapsed = format_duration(job.started.elapsed());
                self.job = None;
                match outcome {
                    JobOutcome::Success { output_files, warnings } => {
                        let name = output_files.first().map(|f| utils::get_filename_from_path(f)).unwrap_or_default();
                        self.status = format!("Created: {} ({})", name, elapsed).into();
                        let mut note = Notification::success(format!("File created in {}: {}", elapsed, name));
                        if !warnings.is_empty() {
                            note = Notification::warning(format!(
                                "File created in {}: {}\n{}",
                                elapsed,
                                name,
                                warnings.iter().take(3).cloned().collect::<Vec<_>>().join("\n")
                            ));
                        }
                        window.push_notification(note, cx);
                    }
                    JobOutcome::Failed { message, details } => {
                        self.status = format!("Failed: {}", message).into();
                        let tail: Vec<&str> = details.lines().rev().take(4).collect();
                        let text = if tail.is_empty() {
                            message
                        } else {
                            format!("{}\n{}", message, tail.into_iter().rev().collect::<Vec<_>>().join("\n"))
                        };
                        window.push_notification(Notification::error(text).title("Processing failed"), cx);
                    }
                    JobOutcome::Cancelled => {
                        self.status = "Cancelled".into();
                        window.push_notification(Notification::info("Processing cancelled"), cx);
                    }
                }
            }
        }
    }

    fn cancel_job(&mut self) {
        if let Some(job) = &self.job {
            if job.started.elapsed() >= CANCEL_ARM_DELAY {
                job.cancel.store(true, Ordering::Relaxed);
            }
        }
    }

    // ── Izmene traka ─────────────────────────────────────────────────────────

    fn toggle_selected(&mut self, stream_index: usize, on: bool, cx: &mut Context<Self>) {
        if let Some(s) = self.state.streams.iter_mut().find(|s| s.index == stream_index) {
            s.selected = on;
        }
        cx.notify();
    }

    fn toggle_default(&mut self, stream_index: usize, cx: &mut Context<Self>) {
        let on = !self.state.streams.iter().any(|s| s.index == stream_index && s.user_default);
        self.state.set_default(stream_index, on);
        cx.notify();
    }

    fn toggle_forced(&mut self, stream_index: usize, cx: &mut Context<Self>) {
        let on = !self.state.streams.iter().any(|s| s.index == stream_index && s.user_forced);
        self.state.set_forced(stream_index, on);
        cx.notify();
    }

    fn remove_external(&mut self, stream_index: usize, cx: &mut Context<Self>) {
        self.state.remove_external_stream_by_index(stream_index);
        cx.notify();
    }

    // ── Prikaz ───────────────────────────────────────────────────────────────

    fn render_drop_zone(&self, f: &Fluent, cx: &mut Context<Self>) -> impl IntoElement {
        let (main, sub): (SharedString, SharedString) = match &self.state.input_file {
            Some(file) => (utils::get_filename_from_path(file).into(), file.clone().into()),
            None => ("Drop a video here or click to open".into(), "MKV, MP4, AVI, M2TS… · SRT subtitles can be dropped too".into()),
        };
        let accent = f.accent;
        div()
            .id("drop-zone")
            .w_full()
            .min_h(s(88.))
            .px_4()
            .py_3()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_1()
            .rounded(px(8.))
            .border_2()
            .border_dashed()
            .border_color(f.stroke)
            .bg(f.card)
            .cursor_pointer()
            .hover(|s| s.bg(f.subtle_hover))
            .drag_over::<ExternalPaths>(move |style, _, _, _| style.border_color(accent))
            .when(self.state.input_file.is_none(), |d| d.child(glyph_sized(icon::OPEN_FILE, 24.).text_color(f.text2)))
            .child(div().text_base().font_weight(FontWeight::SEMIBOLD).truncate().child(main))
            .child(div().text_xs().text_color(f.text2).truncate().child(sub))
            .on_click(cx.listener(|this, _, window, cx| {
                if !this.busy() {
                    this.pick_video(window, cx);
                }
            }))
    }

    fn render_title(&self, f: &Fluent) -> impl IntoElement {
        card(f)
            .px_4()
            .py_3()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_xs().text_color(f.text2).child("Title"))
            .child(Input::new(&self.title).appearance(false).disabled(self.job.is_some()))
    }

    fn render_streams(&self, f: &Fluent, cx: &mut Context<Self>) -> impl IntoElement {
        let locked = self.job.is_some();
        let header = div()
            .flex()
            .items_center()
            .gap_2()
            .px_4()
            .pt_3()
            .pb_2()
            .child(div().flex_1().text_sm().font_weight(FontWeight::SEMIBOLD).child("Streams"))
            .child(
                Button::new("add-srt")
                    .ghost()
                    .small()
                    .disabled(locked)
                    .child(icon_label(glyph(icon::SUBTITLE), "Add subtitles…"))
                    .on_click(cx.listener(|this, _, window, cx| this.pick_subtitles(window, cx))),
            );

        let columns = div()
            .flex()
            .items_center()
            .gap_2()
            .px_4()
            .h(s(30.))
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(f.text2)
            .border_b_1()
            .border_color(f.divider)
            .child(col_select().child("Select"))
            .child(col_index().child("Index"))
            .child(col_type().child("Type"))
            .child(col_codec().child("Codec"))
            .child(col_language().child("Language"))
            .child(col_title().child("Title"))
            .child(col_flag().child("Default"))
            .child(col_flag().child("Forced"))
            .child(col_remove());

        let rows: Vec<AnyElement> = self
            .state
            .get_streams_in_display_order()
            .into_iter()
            .map(|st| self.render_stream_row(st, f, locked, cx))
            .collect();

        card(f)
            .w_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(header)
            .child(columns)
            .children(rows)
            .child(div().h_2())
    }

    fn render_stream_row(&self, st: &Stream, f: &Fluent, locked: bool, cx: &mut Context<Self>) -> AnyElement {
        let ix = st.index;
        let mappable = st.is_mappable();
        let can_flag = matches!(st.stream_type.as_str(), "audio" | "audio_external" | "subtitle" | "srt_external");
        let can_force = matches!(st.stream_type.as_str(), "subtitle" | "srt_external");
        let type_icon = match st.stream_type.as_str() {
            "video" | "cover_art" => icon::VIDEO,
            "audio" | "audio_external" => icon::AUDIO,
            "subtitle" | "srt_external" => icon::SUBTITLE,
            "attachment" => icon::ATTACHMENT,
            _ => icon::DOCUMENT,
        };
        let title = st.output_title();
        let language = mkv_core::models::format_language(&st.output_language());

        div()
            .id(("stream", ix))
            .flex()
            .items_center()
            .gap_2()
            .px_4()
            .h(s(38.))
            .text_sm()
            .border_b_1()
            .border_color(f.divider)
            .hover(|s| s.bg(f.subtle_hover))
            .when(!st.selected, |d| d.text_color(f.text3))
            .child(
                col_select().child(
                    Checkbox::new(("sel", ix))
                        .checked(st.selected)
                        .disabled(locked || !mappable)
                        .on_click(cx.listener(move |this, on: &bool, _, cx| this.toggle_selected(ix, *on, cx))),
                ),
            )
            .child(col_index().child(ix.to_string()))
            .child(
                col_type()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(glyph_sized(type_icon, 14.).text_color(f.text2))
                    .child(mkv_core::models::format_stream_type(&st.stream_type).to_string()),
            )
            .child(col_codec().truncate().child(st.codec.clone()))
            .child(col_language().truncate().child(language))
            .child(col_title().truncate().child(if title.is_empty() { "—".to_string() } else { title }))
            .child(col_flag().when(can_flag, |d| {
                d.child(flag_dot(("def", ix), st.user_default, f).when(!locked, |d| {
                    d.on_click(cx.listener(move |this, _, _, cx| this.toggle_default(ix, cx)))
                }))
            }))
            .child(col_flag().when(can_force, |d| {
                d.child(flag_dot(("frc", ix), st.user_forced, f).when(!locked, |d| {
                    d.on_click(cx.listener(move |this, _, _, cx| this.toggle_forced(ix, cx)))
                }))
            }))
            .child(col_remove().when(st.is_external() && !locked, |d| {
                d.child(
                    Button::new(("rm", ix))
                        .ghost()
                        .xsmall()
                        .child(glyph_sized(icon::CANCEL, 11.))
                        .tooltip("Remove this external track")
                        .on_click(cx.listener(move |this, _, _, cx| this.remove_external(ix, cx))),
                )
            }))
            .into_any_element()
    }

    fn render_footer(&self, f: &Fluent, cx: &mut Context<Self>) -> impl IntoElement {
        let ready = self.state.is_ready_for_processing() && !self.analyzing;
        let process = match &self.job {
            Some(job) => {
                let armed = job.started.elapsed() >= CANCEL_ARM_DELAY;
                Button::new("process")
                    .danger()
                    .disabled(!armed)
                    .child(icon_label(glyph(icon::CANCEL), "Cancel"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.cancel_job();
                        cx.notify();
                    }))
            }
            None => Button::new("process")
                .primary()
                .disabled(!ready)
                .child(icon_label(glyph(icon::PLAY), "Process file"))
                .on_click(cx.listener(|this, _, window, cx| this.start_job(window, cx))),
        };
        let status = match &self.job {
            Some(job) => job.text.clone().into(),
            None => self.status.clone(),
        };

        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .pt_2()
            .when_some(self.job.as_ref(), |d, job| {
                // Nepoznato trajanje: traka stoji na sredini (nema "pulse" u komponenti)
                let value = job.fraction.map(|f| (f * 100.) as f32).unwrap_or(50.);
                d.child(div().w(s(420.)).child(Progress::new("job-progress").value(value)))
            })
            .child(div().text_xs().text_color(f.text2).child(status))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        Button::new("clear")
                            .outline()
                            .disabled(self.busy() || self.state.input_file.is_none())
                            .child(icon_label(glyph(icon::DELETE), "Remove file"))
                            .on_click(cx.listener(|this, _, window, cx| this.clear(window, cx))),
                    )
                    .child(process),
            )
    }
}

impl Render for ProcessorView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let f = fluent(cx).clone();
        div()
            .id("processor")
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .overflow_y_scroll()
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.open_paths(paths.paths(), window, cx);
            }))
            .child(self.render_drop_zone(&f, cx))
            .when(self.loaded(), |d| d.child(self.render_title(&f)).child(self.render_streams(&f, cx)))
            .when(self.analyzing, |d| d.child(div().text_sm().text_color(f.text2).child("Analyzing streams…")))
            .child(div().flex_1())
            .child(self.render_footer(&f, cx))
    }
}

// ── Kolone tabele (iste širine u zaglavlju i redovima) ──────────────────────

fn col_select() -> Div {
    div().w(s(52.)).flex_none().flex().justify_center()
}
fn col_index() -> Div {
    div().w(s(48.)).flex_none().text_center()
}
fn col_type() -> Div {
    div().w(s(108.)).flex_none()
}
fn col_codec() -> Div {
    div().w(s(84.)).flex_none()
}
fn col_language() -> Div {
    div().w(s(120.)).flex_none()
}
fn col_title() -> Div {
    div().flex_1().min_w_0()
}
fn col_flag() -> Div {
    div().w(s(58.)).flex_none().flex().justify_center()
}
fn col_remove() -> Div {
    div().w(s(28.)).flex_none().flex().justify_center()
}

/// Radio-tačka za Default/Forced
fn flag_dot(id: impl Into<ElementId>, on: bool, f: &Fluent) -> Stateful<Div> {
    div()
        .id(id.into())
        .size(s(18.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(if on { f.accent } else { f.text3 })
        .cursor_pointer()
        .hover(|s| s.border_color(f.accent))
        .when(on, |d| d.child(div().size(s(8.)).rounded_full().bg(f.accent)))
}

fn progress_text(fraction: Option<f64>, speed: Option<f64>, eta_secs: Option<u64>) -> String {
    let mut parts = vec![match fraction {
        Some(f) => format!("FFmpeg processing… {}%", (f * 100.).floor() as u32),
        None => "FFmpeg processing…".to_string(),
    }];
    if let Some(s) = speed.filter(|s| *s > 0.) {
        parts.push(if s >= 10. { format!("{:.0}×", s) } else { format!("{:.1}×", s) });
    }
    if let Some(eta) = eta_secs.filter(|e| *e > 0) {
        parts.push(format!("ETA {}:{:02}", eta / 60, eta % 60));
    }
    parts.join(" · ")
}

fn format_duration(d: Duration) -> String {
    let secs = d.as_secs();
    if secs >= 60 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{:.1}s", d.as_secs_f64())
    }
}

