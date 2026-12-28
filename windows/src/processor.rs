//! Glavni panel: ulazni fajl, MKV naslov, tabela traka, obrada.
//!
//! Svo znanje o fajlu i komandama je u mkv-core: ovde se samo prikazuje
//! `AppState` i pokreće `processing::job::run_job` u pozadinskom thread-u.
//! Posao šalje `JobEvent`-e kroz kanal; jedan tajmer ih obrađuje redom i staje
//! na `Finished` (isto kao GTK verzija).

mod track_panel;

use crate::confirm;
use crate::files::DraggedFiles;
use crate::recent::{RecentList, recent_button};
use crate::fluent::{Fluent, fluent, glyph, glyph_sized, icon, s};
use crate::widgets::{ActionKind, Tip as _, action_button, card, menu_item};
use gpui_kit::component::{
    Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    input::{Input, InputEvent, InputState},
    menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu},
    notification::Notification,
    progress::Progress,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use mkv_core::models::app_state::ProcessingOptions;
use mkv_core::models::{AppState, Stream};
use mkv_core::prefs;
use mkv_core::process_check;
use mkv_core::processing::runner::{JobEvent, JobOutcome};
use mkv_core::processing::{job, probe};
use mkv_core::utils::srt_check::{self, SrtCheck};
use mkv_core::utils::{self, file_types};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

const UI_TICK: Duration = Duration::from_millis(100);
/// Dugme postaje "Cancel" tek posle ovoga — sprečava slučajan dvoklik
const CANCEL_ARM_DELAY: Duration = Duration::from_millis(1000);

// Tabela traka (Linux: stream_table.rs, akcije stream.*): Space = uključi / isključi,
// Delete = ukloni dodatu traku, Alt+↑/↓ = pomeri, ↑/↓ = izbor reda
actions!(streams, [ToggleStream, RemoveStream, MoveStreamUp, MoveStreamDown, SelectPrevStream, SelectNextStream]);

const STREAMS_CONTEXT: &str = "StreamList";

pub fn bind_keys(cx: &mut App) {
    let ctx = Some(STREAMS_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("space", ToggleStream, ctx),
        KeyBinding::new("delete", RemoveStream, ctx),
        KeyBinding::new("alt-up", MoveStreamUp, ctx),
        KeyBinding::new("alt-down", MoveStreamDown, ctx),
        KeyBinding::new("up", SelectPrevStream, ctx),
        KeyBinding::new("down", SelectNextStream, ctx),
    ]);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum JobKind {
    /// Remux / Embed SRT / Advanced → jedan MKV
    Process,
    /// Čekirane trake → zasebni fajlovi
    Extract,
}

struct Job {
    kind: JobKind,
    cancel: Arc<AtomicBool>,
    started: Instant,
    /// None = trajanje nepoznato
    fraction: Option<f64>,
    text: String,
    /// "ffmpeg" | "mkvmerge" (za tekst napretka)
    engine: String,
}

/// Za Queue tab: posao „Process file“ je završen (i ručni i iz reda)
pub enum ProcessorEvent {
    JobFinished { outcome: JobOutcome, elapsed: Duration },
}

pub struct ProcessorView {
    state: AppState,
    /// Queue obrađuje red: Remove file je neaktivan (Linux: clear_button_bottom)
    queue_locked: bool,
    analyzing: bool,
    /// Titlovi i audio prevučeni zajedno sa videom: dodaju se posle analize
    pending_extras: Vec<PathBuf>,
    title: Entity<InputState>,
    /// Izabrana traka u tabeli (Stream.index) — panel trake ispod tabele
    selected_stream: Option<usize>,
    /// Fokus tabele traka (prečice i kontekst meni rade nad izabranom trakom)
    streams_focus: FocusHandle,
    /// Fajl se prevlači preko zone početne stranice (Linux: .drop-active)
    drop_hover: bool,
    /// Svaki ulazak u zonu = nov ID animacije (zona se ponovo pojavljuje postepeno)
    drop_enter: u64,
    /// Polje „Title“ u panelu izabrane trake
    track_title: Entity<InputState>,
    /// Provera preklapanja dodatih SRT-ova (putanja → rezultat)
    srt_checks: HashMap<String, SrtCheck>,
    /// Objašnjenje detekcije kodne strane dodatih titlova (putanja → tooltip)
    encoding_tips: HashMap<String, String>,
    /// Delay (ms) izabranog eksternog audija
    audio_delay: Entity<InputState>,
    /// Conversion u panelu eksternog audija (sklopljeno kao na Linuxu)
    conversion_open: bool,
    /// Recent ▾ titlova u zaglavlju liste traka
    recent_subtitles: Entity<RecentList>,
    job: Option<Job>,
    status: SharedString,
    /// Tooltip statusa posle posla (izlazni fajlovi, upozorenja ili greška) —
    /// važi dok je status isti kao kad je postavljen (Linux: status_label tooltip)
    status_tip: Option<(SharedString, String)>,
    _subscriptions: Vec<Subscription>,
}

impl ProcessorView {
    pub fn new(recent_subtitles: Entity<RecentList>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("MKV title"));
        let track_title = cx.new(|cx| InputState::new(window, cx));
        // Kao SpinRow na Linuxu: -60 000 … 60 000 ms, korak 10; samo celi brojevi
        let audio_delay = cx.new(|cx| {
            InputState::new(window, cx)
                .step(10.)
                .min(-60_000.)
                .max(60_000.)
                .validate(|s, _| s.is_empty() || s == "-" || s.parse::<i32>().is_ok())
        });
        let subscriptions = vec![
            cx.subscribe_in(&title, window, |this, input, e: &InputEvent, _, cx| {
                if matches!(e, InputEvent::Change) {
                    this.state.mkv_title = input.read(cx).value().to_string();
                    this.state.mkv_title_custom = true;
                }
            }),
            cx.subscribe_in(&track_title, window, |this, input, e: &InputEvent, _, cx| {
                if matches!(e, InputEvent::Change) {
                    let text = input.read(cx).value().to_string();
                    this.on_track_title_changed(text, cx);
                }
            }),
            cx.subscribe_in(&audio_delay, window, |this, input, e: &InputEvent, _, cx| {
                if matches!(e, InputEvent::Change) {
                    let text = input.read(cx).value().to_string();
                    this.on_audio_delay_changed(&text, cx);
                }
            }),
        ];
        let mut state = AppState::default();
        state.processing_engine = prefs::effective_engine();
        Self {
            state,
            queue_locked: false,
            analyzing: false,
            pending_extras: Vec::new(),
            title,
            selected_stream: None,
            streams_focus: cx.focus_handle(),
            drop_hover: false,
            drop_enter: 0,
            track_title,
            srt_checks: HashMap::new(),
            encoding_tips: HashMap::new(),
            audio_delay,
            conversion_open: false,
            recent_subtitles,
            job: None,
            status: "Open a video to start".into(),
            status_tip: None,
            _subscriptions: subscriptions,
        }
    }

    /// Preferences su promenjene: engine i flagovi za NOVE titlove / audio važe
    /// odmah i za učitan fajl (kao na Linuxu). MKVMerge ne konvertuje audio —
    /// Volume / Quality / Format se vraćaju na "bez promene".
    pub fn apply_preferences(&mut self, cx: &mut Context<Self>) {
        let cfg = mkv_core::settings::get();
        let st = &mut self.state;
        st.processing_engine = prefs::effective_engine();
        st.srt_default = cfg.srt_default;
        st.srt_forced = cfg.srt_forced;
        st.external_audio_default = cfg.external_audio_default;
        if st.processing_engine == "mkvmerge" {
            for s in st.streams.iter_mut().filter(|s| s.stream_type == "audio_external") {
                s.external_volume = Some(1.0);
                s.external_quality = Some("copy".into());
                s.external_format = Some("copy".into());
            }
        }
        cx.notify();
    }

    pub fn state(&self) -> &AppState {
        &self.state
    }

    pub fn is_busy(&self) -> bool {
        self.busy()
    }

    pub fn set_queue_locked(&mut self, locked: bool, cx: &mut Context<Self>) {
        self.queue_locked = locked;
        cx.notify();
    }

    /// Prikaži snapshot iz reda (Linux: restore_ui_from_state)
    pub fn show_state(&mut self, state: AppState, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.state = state;
        self.selected_stream = None;
        for file in self.state.streams.iter().filter(|s| s.stream_type == "srt_external").filter_map(|s| s.external_file.clone()) {
            if !self.srt_checks.contains_key(&file) {
                if let Ok(check) = srt_check::check_file(&file) {
                    self.srt_checks.insert(file, check);
                }
            }
        }
        let title = self.state.mkv_title.clone();
        self.title.update(cx, |input, cx| input.set_value(title, window, cx));
        self.status = "Ready for processing".into();
        cx.notify();
    }

    /// Obrada jednog posla iz reda — bez provere pre obrade (Queue ima svoju);
    /// ako ne može da počne, odmah javlja neuspeh
    pub fn run_queued(&mut self, state: AppState, window: &mut Window, cx: &mut Context<Self>) {
        self.show_state(state, window, cx);
        if !self.launch_job(JobKind::Process, window, cx) {
            cx.emit(ProcessorEvent::JobFinished {
                outcome: JobOutcome::Failed {
                    message: "Processing could not start".into(),
                    details: String::new(),
                },
                elapsed: Duration::ZERO,
            });
        }
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded()
    }

    fn loaded(&self) -> bool {
        self.state.input_file.is_some() && !self.state.streams.is_empty()
    }

    fn busy(&self) -> bool {
        self.job.is_some() || self.analyzing
    }

    // ── Fajlovi ──────────────────────────────────────────────────────────────

    /// Fajlovi iz Explorera, Files taba ili dijaloga: video se učitava,
    /// titlovi i audio se dodaju kao trake
    pub fn open_paths(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        // Spušteno: sledeće prevlačenje počinje bez "drop-active" izgleda
        self.drop_hover = false;
        if self.busy() {
            return;
        }
        let extras: Vec<PathBuf> =
            paths.iter().filter(|p| file_types::is_subtitle(p) || file_types::is_audio(p)).cloned().collect();
        if let Some(video) = paths.iter().find(|p| file_types::is_video(p)) {
            self.pending_extras = extras;
            self.load_video(video.clone(), window, cx);
            return;
        }
        // Poruke kao u Linux Files tabu
        if extras.is_empty() {
            let text = match paths {
                [one] => format!("\u{201c}{}\u{201d} can't be opened here", utils::get_filename_from_path(&one.to_string_lossy())),
                _ => "Drop a video (MKV, MP4…), a subtitle or an audio track.".to_string(),
            };
            crate::widgets::notify(Notification::warning(text), false, window, cx);
            return;
        }
        if !self.loaded() {
            let text = if extras.iter().all(|p| file_types::is_audio(p)) {
                "Load a video first, then add the audio track"
            } else if extras.iter().all(|p| file_types::is_subtitle(p)) {
                "Load a video first, then add the subtitle"
            } else {
                "Load a video first, then add subtitles or audio"
            };
            crate::widgets::notify(Notification::warning(text), false, window, cx);
            return;
        }
        self.add_extras(&extras, window, cx);
        cx.notify();
    }

    /// Video spušten na gornju oblast (filtrirano u `can_drop`)
    fn drop_video(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        self.drop_hover = false;
        if let [video] = paths {
            if !self.busy() && file_types::is_video(video) {
                self.load_video(video.clone(), window, cx);
            }
        }
    }

    /// Dodaj titlove / audio; poslednji dodat je izabran (panel ispod tabele)
    fn add_extras(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        let mut last = None;
        for p in paths {
            if file_types::is_subtitle(p) {
                last = Some(self.add_subtitle(p));
            } else if file_types::is_audio(p) {
                last = Some(self.add_audio(p));
            }
        }
        if let Some(ix) = last {
            self.select_stream(ix, window, cx);
        }
    }

    pub fn pick_video(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub fn pick_subtitles(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.loaded() || self.busy() {
            return;
        }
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

    pub fn pick_audio(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.loaded() || self.busy() {
            return;
        }
        let start = self.state.input_file.as_deref().and_then(|f| Path::new(f).parent().map(Path::to_path_buf));
        cx.spawn_in(window, async move |this, cx| {
            let picked = cx
                .background_spawn(async move {
                    let exts = file_types::audio_extensions();
                    let mut d = rfd::FileDialog::new().set_title("Add audio track").add_filter("Audio", &exts);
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
                        crate::widgets::notify(Notification::error(e).title("Analysis failed"), true, window, cx);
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
        st.processing_engine = prefs::effective_engine();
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
        self.selected_stream = None;
        self.srt_checks.clear();
        self.encoding_tips.clear();

        let title = self.state.mkv_title.clone();
        self.title.update(cx, |input, cx| input.set_value(title, window, cx));
        self.status = "Ready for processing".into();
        if let Some(file) = self.state.input_file.clone() {
            mkv_core::recent::add(file);
        }
        let extras = std::mem::take(&mut self.pending_extras);
        self.add_extras(&extras, window, cx);
    }

    /// Dodaj SRT kao traku; vraća njen indeks
    fn add_subtitle(&mut self, path: &Path) -> usize {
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
        self.status = format!("Added {} — {}", filename, detected.summary()).into();
        self.encoding_tips.insert(file.clone(), detected.tooltip());
        if let Ok(check) = srt_check::check_file(&file) {
            self.srt_checks.insert(file.clone(), check);
        }
        mkv_core::recent::add(file);
        idx
    }

    /// Dodaj eksterni audio (kodek iz ffprobe-a); vraća indeks trake
    fn add_audio(&mut self, path: &Path) -> usize {
        let file = path.to_string_lossy().to_string();
        let filename = utils::get_filename_from_path(&file);
        let codec = probe::detect_audio_codec(&file);
        let idx = self.state.add_external_audio_stream(&filename, &file, &codec);
        self.status = format!("Added {} ({})", filename, codec).into();
        idx
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut st = AppState::default();
        st.processing_engine = prefs::effective_engine();
        self.state = st;
        self.selected_stream = None;
        self.srt_checks.clear();
        self.encoding_tips.clear();
        self.title.update(cx, |input, cx| input.set_value("", window, cx));
        self.status = "Open a video to start".into();
        cx.notify();
    }

    // ── Obrada ───────────────────────────────────────────────────────────────

    fn start_job(&mut self, kind: JobKind, window: &mut Window, cx: &mut Context<Self>) {
        let ready = match kind {
            JobKind::Process => self.state.is_ready_for_processing(),
            JobKind::Extract => self.loaded() && self.state.streams.iter().any(|s| s.selected && !s.is_external()),
        };
        if self.busy() || !ready {
            return;
        }
        // Izbor traka koji je skoro sigurno greška (npr. posle Extract-a ostao
        // isključen video) — pitaj pre obrade; Extract se ne proverava
        if kind == JobKind::Process {
            let issues = process_check::check(&self.state);
            if !issues.is_empty() {
                let this = cx.entity().downgrade();
                confirm::open_check(
                    window,
                    cx,
                    confirm::Check {
                        title: process_check::DIALOG_TITLE.into(),
                        content: confirm::CheckContent::Warnings(
                            issues.iter().map(|i| (i.title().into(), i.detail().into())).collect(),
                        ),
                        ok_text: process_check::PROCEED_LABEL.into(),
                        danger: true,
                    },
                    move |window, cx| {
                        let _ = this.update(cx, |this, cx| this.launch_job(kind, window, cx));
                    },
                );
                return;
            }
        }
        self.launch_job(kind, window, cx);
    }

    /// false = posao nije pokrenut (zauzeto ili nema FFmpeg-a)
    fn launch_job(&mut self, kind: JobKind, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.busy() {
            return false;
        }
        if !mkv_core::processing::tools::is_available("ffmpeg") {
            crate::widgets::notify(
                Notification::error("FFmpeg was not found. Install it (winget install Gyan.FFmpeg) or put ffmpeg.exe and ffprobe.exe next to this app.")
                    .title("FFmpeg missing"),
                true,
                window,
                cx,
            );
            return false;
        }

        let mut st = self.state.clone();
        st.refresh_operation();
        // Uvek trenutna podešavanja
        st.options = ProcessingOptions::from_settings();
        st.processing_engine = prefs::effective_engine();
        // Preferences › Processing › Save To (važi i za poslove iz queue-a)
        let cfg = mkv_core::settings::get();
        st.output_location_mode = cfg.output_location_mode;
        st.custom_output_path = cfg.custom_output_path;
        let engine = st.processing_engine.clone();

        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<JobEvent>();
        {
            let cancel = cancel.clone();
            std::thread::spawn(move || match kind {
                JobKind::Process => job::run_job(st, cancel, tx),
                JobKind::Extract => job::run_extract_job(st, cancel, tx),
            });
        }
        let text = job_label(kind, &engine) + "…";
        self.job = Some(Job { kind, cancel, started: Instant::now(), fraction: Some(0.), text: text.clone(), engine });
        self.status = text.into();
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
        true
    }

    fn on_job_event(&mut self, ev: JobEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.job.as_mut() else { return };
        match ev {
            JobEvent::Progress { fraction, speed, eta_secs } => {
                job.fraction = fraction;
                job.text = progress_text(&job_label(job.kind, &job.engine), fraction, speed, eta_secs);
            }
            JobEvent::Phase(text) => {
                job.fraction = Some(1.);
                job.text = text;
            }
            JobEvent::Finished(outcome) => {
                let duration = job.started.elapsed();
                let elapsed = format_duration(duration);
                if job.kind == JobKind::Process {
                    cx.emit(ProcessorEvent::JobFinished { outcome: outcome.clone(), elapsed: duration });
                }
                self.job = None;
                match outcome {
                    JobOutcome::Success { output_files, warnings } => {
                        let name = match output_files.as_slice() {
                            [one] => utils::get_filename_from_path(one),
                            many => format!("{} files", many.len()),
                        };
                        self.status = format!("✅ Created: {} ({})", name, elapsed).into();
                        let tip = if warnings.is_empty() { output_files.join("\n") } else { warnings.join("\n") };
                        self.status_tip = Some((self.status.clone(), tip));
                        let mut note = Notification::success(format!("File created in {}: {}", elapsed, name));
                        if !warnings.is_empty() {
                            note = Notification::warning(format!(
                                "File created in {}: {}\n{}",
                                elapsed,
                                name,
                                warnings.iter().take(3).cloned().collect::<Vec<_>>().join("\n")
                            ));
                        }
                        crate::widgets::notify(note, false, window, cx);
                    }
                    JobOutcome::Failed { message, details } => {
                        self.status = format!("Failed: {}", message).into();
                        self.status_tip = Some((self.status.clone(), message.clone()));
                        let tail: Vec<&str> = details.lines().rev().take(4).collect();
                        let text = if tail.is_empty() {
                            message
                        } else {
                            format!("{}\n{}", message, tail.into_iter().rev().collect::<Vec<_>>().join("\n"))
                        };
                        crate::widgets::notify(Notification::error(text).title("Processing failed"), true, window, cx);
                    }
                    JobOutcome::Cancelled => {
                        self.status = "Cancelled".into();
                        crate::widgets::notify(Notification::info("Processing cancelled"), false, window, cx);
                    }
                }
            }
        }
    }

    /// Cancel Queue: prekid odmah (bez zadrške protiv dvoklika)
    pub fn cancel_running(&mut self) {
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed);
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
        if let Some(s) = self.state.streams.iter_mut().find(|s| s.index == stream_index && !s.is_external()) {
            s.selected = on;
            // Isključena traka ne može biti default / forced (kao Linux)
            if !on {
                s.user_default = false;
                s.user_forced = false;
            }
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
        if self.selected_stream == Some(stream_index) {
            self.selected_stream = None;
        }
        cx.notify();
    }

    /// Pozicija trake u redosledu prikaza i broj traka
    fn display_position(&self, stream_index: usize) -> Option<(usize, usize)> {
        let order = &self.state.streams_display_order;
        let pos = order.iter().position(|&i| self.state.streams.get(i).is_some_and(|s| s.index == stream_index))?;
        Some((pos, order.len()))
    }

    /// Alt+↑/↓ i kontekst meni: pomeri izabranu traku za jedno mesto
    fn move_selected_stream(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        let Some((pos, n)) = self.selected_stream.and_then(|ix| self.display_position(ix)) else { return };
        let to = pos as isize + delta;
        if to < 0 || to as usize >= n {
            return;
        }
        self.state.move_stream_in_display_order(pos, to as usize);
        cx.notify();
    }

    /// ↑/↓: izbor susednog reda (bez izbora: ↓ prvi, ↑ poslednji)
    fn select_adjacent_stream(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let order: Vec<usize> = self.state.get_streams_in_display_order().iter().map(|s| s.index).collect();
        if order.is_empty() {
            return;
        }
        let pos = self.selected_stream.and_then(|ix| order.iter().position(|&i| i == ix));
        let next = match pos {
            None if delta > 0 => 0,
            None => order.len() - 1,
            Some(p) => (p as isize + delta).clamp(0, order.len() as isize - 1) as usize,
        };
        self.select_stream(order[next], window, cx);
    }

    /// Space: uključi / isključi izabranu traku; Delete: ukloni dodatu traku
    fn toggle_selected_stream(&mut self, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        let Some(ix) = self.selected_stream else { return };
        if let Some(on) = self.state.streams.iter().find(|s| s.index == ix && !s.is_external()).map(|s| !s.selected) {
            self.toggle_selected(ix, on, cx);
        }
    }

    fn remove_selected_stream(&mut self, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        let Some(ix) = self.selected_stream else { return };
        if self.state.streams.iter().any(|s| s.index == ix && s.is_external()) {
            self.remove_external(ix, cx);
        }
    }

    /// Kontekst meni tabele (Linux: popup_menu u stream_table.rs)
    fn stream_menu(&self, menu: PopupMenu) -> PopupMenu {
        let locked = self.job.is_some();
        let target = self.selected_stream.and_then(|ix| {
            let st = self.state.streams.iter().find(|s| s.index == ix)?;
            let (pos, n) = self.display_position(ix)?;
            Some((st.is_external(), st.selected, pos, n))
        });
        let Some((external, selected, pos, n)) = target else { return menu };
        let toggle = if external {
            menu_item("Remove").action(Box::new(RemoveStream))
        } else {
            menu_item(if selected { "Exclude" } else { "Include" }).action(Box::new(ToggleStream))
        };
        menu.min_w(px(200.))
            .action_context(self.streams_focus.clone())
            .item(menu_item("Move Up").action(Box::new(MoveStreamUp)).disabled(locked || pos == 0))
            .item(menu_item("Move Down").action(Box::new(MoveStreamDown)).disabled(locked || pos + 1 >= n))
            .separator()
            .item(toggle.disabled(locked))
    }

    fn select_stream(&mut self, stream_index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_stream != Some(stream_index) {
            self.selected_stream = Some(stream_index);
            self.sync_track_title(window, cx);
            self.sync_audio_delay(window, cx);
        }
        cx.notify();
    }

    /// ↺ uz naslov: vrati naslov iz imena fajla
    fn reset_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = self.state.input_file.clone() else { return };
        let title = utils::parse_mkv_title_from_filename(&utils::get_filename_from_path(&file));
        self.state.mkv_title = title.clone();
        self.state.mkv_title_custom = false;
        self.title.update(cx, |input, cx| input.set_value(title, window, cx));
        cx.notify();
    }


    // ── Prikaz (mere kao u Linux/GTK verziji) ────────────────────────────────

    /// Početna stranica (Linux: create_drag_drop_page): velika zona za prevlačenje
    /// Prevlačenje preko zone početne stranice: ulazak / izlazak (pozicija u odnosu na zonu)
    fn set_drop_hover(&mut self, inside: bool, cx: &mut Context<Self>) {
        if inside != self.drop_hover {
            self.drop_hover = inside;
            if inside {
                self.drop_enter += 1;
            }
            cx.notify();
        }
    }

    fn render_start_page(&self, f: &Fluent, cx: &mut Context<Self>) -> impl IntoElement {
        let accent = f.accent;
        // Linux (.dnd-area.drop-active): pozadina accent 0.15 ↔ 0.25, puls 1,5 s,
        // ulazak postepeno (200 ms), naslov „Release to Open the Video“
        let active = self.drop_hover && cx.has_active_drag();
        div().size_full().p(s(12.)).child(
            div()
                .id("start-zone")
                .relative()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .px(s(24.))
                .py(s(36.))
                .rounded(px(12.))
                .border(px(3.))
                .border_dashed()
                .border_color(f.text3.opacity(0.5))
                .hover(move |s| s.border_color(accent).bg(accent.opacity(0.08)))
                .drag_over::<ExternalPaths>(move |style, _, _, _| style.border_color(accent))
                .drag_over::<DraggedFiles>(move |style, _, _, _| style.border_color(accent))
                .on_drag_move::<ExternalPaths>(cx.listener(|this, e: &DragMoveEvent<ExternalPaths>, _, cx| {
                    this.set_drop_hover(e.bounds.contains(&e.event.position), cx)
                }))
                .on_drag_move::<DraggedFiles>(cx.listener(|this, e: &DragMoveEvent<DraggedFiles>, _, cx| {
                    this.set_drop_hover(e.bounds.contains(&e.event.position), cx)
                }))
                .when(active, |d| {
                    d.child(
                        div()
                            .absolute()
                            .inset_0()
                            .child(
                                div().size_full().rounded(px(9.)).with_animation(
                                    "drop-pulse",
                                    Animation::new(Duration::from_millis(1500)).repeat(),
                                    move |d, t| {
                                        let wave = 0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
                                        d.bg(accent.opacity(0.15 + 0.10 * wave))
                                    },
                                ),
                            )
                            .with_animation(
                                ElementId::NamedInteger("drop-fade".into(), self.drop_enter),
                                Animation::new(Duration::from_millis(200)).with_easing(ease_in_out),
                                |d, t| d.opacity(t),
                            ),
                    )
                })
                .child(
                    div()
                        .relative()
                        .max_w(s(560.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(s(12.))
                        .child(glyph_sized(icon::VIDEO, 96.).mb(s(12.)).text_color(f.accent))
                        .child(
                            div()
                                .text_size(s(26.))
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .text_center()
                                .child(if active { "Release to Open the Video" } else { "Drop a Video Here" }),
                        )
                        .child(dim_label(f).text_center().child(if self.analyzing {
                            self.status.clone()
                        } else {
                            "MKV, MP4, MOV, AVI, WebM, TS and more".into()
                        }))
                        .child(
                            div()
                                .mt(s(18.))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(s(6.))
                                .child(
                                    action_button("open-video", f, ActionKind::Suggested, "Open Video…", self.analyzing)
                                        .w(s(170.))
                                        .h(s(34.))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            if !this.busy() {
                                                this.pick_video(window, cx);
                                            }
                                        })),
                                )
                                .child(div().text_xs().text_color(f.text2).child("Ctrl+O opens a video")),
                        ),
                ),
        )
    }

    /// Ime fajla u isprekidanom okviru (Linux: .file-drop-area, margin 8)
    fn render_file_area(&self, f: &Fluent, cx: &mut Context<Self>) -> impl IntoElement {
        let file = self.state.input_file.clone().unwrap_or_default();
        let accent = f.accent;
        div()
            .id("file-area")
            .mx(s(8.))
            .min_h(s(40.))
            .p(s(16.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(12.))
            .border(px(3.))
            .border_dashed()
            .border_color(f.text3.opacity(0.3))
            .cursor_pointer()
            .hover(move |s| s.border_color(accent).bg(accent.opacity(0.05)))
            .drag_over::<ExternalPaths>(move |style, _, _, _| style.border_color(accent).bg(accent.opacity(0.12)))
            .drag_over::<DraggedFiles>(move |style, _, _, _| style.border_color(accent).bg(accent.opacity(0.12)))
            // Linux (setup_file_section_drag_and_drop): samo jedan video, koji
            // zamenjuje trenutni. Sve ostalo se odbija (bez isticanja, bez
            // dodavanja titla); titlovi i audio idu na Streams.
            .can_drop(|value, _, _| dropped_single_video(value).is_some())
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| this.drop_video(paths.paths(), window, cx)))
            .on_drop(cx.listener(|this, dragged: &DraggedFiles, window, cx| this.drop_video(&dragged.paths, window, cx)))
            .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(file.clone()).build(window, cx))
            .child(
                div()
                    .text_size(s(15.5))
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .child(utils::get_filename_from_path(self.state.input_file.as_deref().unwrap_or(""))),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                if !this.busy() {
                    this.pick_video(window, cx);
                }
            }))
    }

    /// MKV naslov (Linux: AdwEntryRow „Title“ u boxed-list, ↺ kad je ručno menjan)
    fn render_title(&self, f: &Fluent, cx: &mut Context<Self>) -> impl IntoElement {
        card(f)
            .mx(s(8.))
            .min_h(s(54.))
            .pl(s(12.))
            .pr(s(8.))
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().text_xs().text_color(f.text2).child("Title"))
                    .child(Input::new(&self.title).appearance(false).px_0().text_base().disabled(self.job.is_some())),
            )
            .when(self.state.mkv_title_custom, |d| {
                d.child(
                    Button::new("title-reset")
                        .ghost()
                        .small()
                        .tooltip("Reset to title from file name")
                        .child(glyph(icon::UNDO))
                        .on_click(cx.listener(|this, _, window, cx| this.reset_title(window, cx))),
                )
            })
            .when(!self.state.mkv_title_custom, |d| d.child(div().px_2().child(glyph(icon::EDIT).text_color(f.text2))))
    }

    /// Kartica „Streams“: zaglavlje (Extract…, Add ▾) + tabela; zauzima slobodan prostor
    fn render_streams(&self, f: &Fluent, cx: &mut Context<Self>) -> impl IntoElement {
        let locked = self.job.is_some();
        let can_extract = self.state.streams.iter().any(|s| s.selected && !s.is_external());
        let view = cx.weak_entity();
        let header = div()
            .flex()
            .items_center()
            .gap(s(6.))
            .mt(s(8.))
            .mb(s(4.))
            .ml(s(12.))
            .mr(s(8.))
            .child(div().flex_1().text_size(s(15.)).font_weight(FontWeight::BOLD).child("Streams"))
            .child(recent_button("recent-subtitles", "Recent subtitles", Anchor::TopRight, &self.recent_subtitles))
            .child(
                Button::new("extract")
                    .disabled(locked || !can_extract)
                    .tooltip("Extract checked streams to separate files")
                    .child(div().text_base().font_weight(FontWeight::BOLD).child("Extract…"))
                    .on_click(cx.listener(|this, _, window, cx| this.start_job(JobKind::Extract, window, cx))),
            )
            .child(
                Button::new("add")
                    .disabled(locked)
                    .tooltip("Add subtitle or audio track (or drop files on the list)")
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_base()
                            .font_weight(FontWeight::BOLD)
                            .child("Add")
                            .child(glyph_sized(icon::CHEVRON_DOWN, 10.)),
                    )
                    .dropdown_menu(move |menu, _, _| {
                        let v = view.clone();
                        menu.min_w(px(160.))
                            .item(menu_item("Subtitle…").on_click(move |_, window, cx| {
                                v.update(cx, |this, cx| this.pick_subtitles(window, cx)).ok();
                            }))
                            .item({
                                let v = view.clone();
                                menu_item("Audio Track…").on_click(move |_, window, cx| {
                                    v.update(cx, |this, cx| this.pick_audio(window, cx)).ok();
                                })
                            })
                    }),
            );

        // Linija ispod naslova kolona ne ide do samih ivica (kao u GTK tabeli)
        let columns = div()
            .flex()
            .items_center()
            .h(s(36.))
            .mx(s(9.))
            .border_b_1()
            .border_color(f.text1.opacity(0.85))
            .font_weight(FontWeight::BOLD)
            .children(COLUMNS.iter().map(|(name, w, grow)| col(*w, *grow).child(*name)));

        let rows: Vec<AnyElement> = self
            .state
            .get_streams_in_display_order()
            .into_iter()
            .map(|st| self.render_stream_row(st, f, locked, cx))
            .collect();

        card(f)
            .id("streams-card")
            .mx(s(8.))
            .my(s(4.))
            .flex_1()
            .min_h(s(160.))
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(header)
            .child(div().px(s(9.)).child(columns))
            .child(
                div()
                    .id("stream-rows")
                    .flex_1()
                    .min_h_0()
                    .px(s(9.))
                    .pb(s(9.))
                    .overflow_y_scroll()
                    .key_context(STREAMS_CONTEXT)
                    .track_focus(&self.streams_focus)
                    .on_action(cx.listener(|this, _: &ToggleStream, _, cx| this.toggle_selected_stream(cx)))
                    .on_action(cx.listener(|this, _: &RemoveStream, _, cx| this.remove_selected_stream(cx)))
                    .on_action(cx.listener(|this, _: &MoveStreamUp, _, cx| this.move_selected_stream(-1, cx)))
                    .on_action(cx.listener(|this, _: &MoveStreamDown, _, cx| this.move_selected_stream(1, cx)))
                    .on_action(cx.listener(|this, _: &SelectPrevStream, w, cx| this.select_adjacent_stream(-1, w, cx)))
                    .on_action(cx.listener(|this, _: &SelectNextStream, w, cx| this.select_adjacent_stream(1, w, cx)))
                    .children(rows)
                    .context_menu({
                        let view = cx.weak_entity();
                        move |menu, _, cx| match view.upgrade() {
                            Some(this) => this.read(cx).stream_menu(menu),
                            None => menu,
                        }
                    }),
            )
    }

    fn render_stream_row(&self, st: &Stream, f: &Fluent, locked: bool, cx: &mut Context<Self>) -> AnyElement {
        let ix = st.index;
        let can_flag = matches!(st.stream_type.as_str(), "audio" | "audio_external" | "subtitle" | "srt_external");
        let can_force = matches!(st.stream_type.as_str(), "subtitle" | "srt_external");
        let selected_row = self.selected_stream == Some(ix);
        let title = st.output_title();
        let language = mkv_core::models::format_language(&st.output_language());
        // Ćelija sa skraćenim tekstom; tooltip kao u GTK tabeli (stream_table.rs)
        let text = |name: &'static str, t: String, tip: Option<String>| {
            div().id((name, ix)).min_w_0().truncate().child(t).tip_opt(tip)
        };

        let select_cell = if st.is_external() {
            // Dodata (eksterna) traka: plavi krug sa ✕ umesto checkbox-a
            col(56., false).child(remove_dot(("rm", ix), f).tip(mkv_core::models::REMOVE_TOOLTIP).when(!locked, |d| {
                d.on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.remove_external(ix, cx);
                }))
            }))
        } else {
            col(56., false).child(
                div().id(("sel-tip", ix)).tip(mkv_core::models::INCLUDE_TOOLTIP).child(
                    Checkbox::new(("sel", ix))
                        .checked(st.selected)
                        .disabled(locked)
                        .on_click(cx.listener(move |this, on: &bool, _, cx| this.toggle_selected(ix, *on, cx))),
                ),
            )
        };

        div()
            .id(("stream", ix))
            .flex()
            .items_center()
            .h(s(36.))
            .rounded(px(6.))
            .when(selected_row, |d| d.bg(f.accent.opacity(if f.dark { 0.22 } else { 0.15 })))
            .when(!selected_row, |d| d.hover(|s| s.bg(f.subtle_hover)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.streams_focus.focus(window, cx);
                this.select_stream(ix, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, window, cx| {
                    this.streams_focus.focus(window, cx);
                    this.select_stream(ix, window, cx);
                }),
            )
            .child(select_cell)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .items_center()
                    .when(!st.selected && !st.is_external(), |d| d.opacity(0.55))
                    .child(col(50., true).child(text("c-ix", ix.to_string(), None)))
                    .child(col(70., true).child(text(
                        "c-type",
                        mkv_core::models::format_stream_type(&st.stream_type).to_string(),
                        None,
                    )))
                    .child(col(80., true).child(text("c-codec", st.codec.clone(), Some(st.codec.clone()))))
                    .child(col(80., true).child(text("c-lang", language, st.language_tooltip())))
                    .child(col(120., true).child(text(
                        "c-title",
                        if title.is_empty() { "—".to_string() } else { title },
                        st.title_tooltip(),
                    )))
                    .child(col(50., false).when(can_flag, |d| {
                        d.child(flag_dot(("def", ix), st.user_default, f).tip(mkv_core::models::DEFAULT_TOOLTIP).when(!locked, |d| {
                            d.on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_default(ix, cx);
                            }))
                        }))
                    }))
                    .child(col(60., false).when(can_force, |d| {
                        d.child(flag_dot(("frc", ix), st.user_forced, f).tip(mkv_core::models::FORCED_TOOLTIP).when(!locked, |d| {
                            d.on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_forced(ix, cx);
                            }))
                        }))
                    })),
            )
            .into_any_element()
    }

    /// Napredak, status i dugmad Remove file / Process file (250×40, razmak 16)
    fn render_footer(&self, f: &Fluent, cx: &mut Context<Self>) -> impl IntoElement {
        let ready = self.state.is_ready_for_processing() && !self.analyzing;
        let process = match &self.job {
            Some(job) => {
                let armed = job.started.elapsed() >= CANCEL_ARM_DELAY;
                action_button("process", f, ActionKind::Destructive, "Cancel", !armed).on_click(cx.listener(|this, _, _, cx| {
                    this.cancel_job();
                    cx.notify();
                }))
            }
            None => action_button("process", f, ActionKind::Suggested, "Process file", !ready)
                .when(ready, |d| d.on_click(cx.listener(|this, _, window, cx| this.start_job(JobKind::Process, window, cx)))),
        };
        let status: SharedString = match &self.job {
            Some(job) => job.text.clone().into(),
            None => self.status.clone(),
        };
        let status_tip = self.status_tip.as_ref().filter(|(shown, _)| *shown == status).map(|(_, tip)| tip.clone());
        let can_remove = !self.busy() && !self.queue_locked;

        div()
            .flex()
            .flex_col()
            .gap(s(16.))
            .child({
                // Mesto za traku je uvek rezervisano (nevidljiva bez posla), da se
                // lista ne pomera kad obrada počne / završi.
                // Nepoznato trajanje: traka stoji na sredini (komponenta nema "pulse")
                let value = self.job.as_ref().map_or(0., |job| job.fraction.map_or(50., |f| (f * 100.) as f32));
                div()
                    .mx(s(8.))
                    .when(self.job.is_none(), |d| d.invisible())
                    .child(Progress::new("job-progress").value(value))
            })
            .child(dim_label(f).id("status").text_center().child(status).tip_opt(status_tip))
            .child(
                div()
                    .mt(s(8.))
                    .flex()
                    .justify_center()
                    .gap(s(16.))
                    .child(
                        action_button("clear", f, ActionKind::Destructive, "Remove file", !can_remove)
                            .when(can_remove, |d| d.on_click(cx.listener(|this, _, window, cx| this.clear(window, cx)))),
                    )
                    .child(process),
            )
    }
}

/// Prevučen tačno jedan video fajl (iz Explorera ili Files taba)
fn dropped_single_video(value: &dyn std::any::Any) -> Option<&Path> {
    let paths: &[PathBuf] = if let Some(p) = value.downcast_ref::<ExternalPaths>() {
        p.paths()
    } else if let Some(d) = value.downcast_ref::<DraggedFiles>() {
        &d.paths
    } else {
        return None;
    };
    match paths {
        [one] if file_types::is_video(one) => Some(one.as_path()),
        _ => None,
    }
}

impl EventEmitter<ProcessorEvent> for ProcessorView {}

impl Render for ProcessorView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let f = fluent(cx).clone();
        let root = div()
            .id("processor")
            .size_full()
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.open_paths(paths.paths(), window, cx);
            }))
            .on_drop(cx.listener(|this, dragged: &DraggedFiles, window, cx| {
                this.open_paths(&dragged.paths, window, cx);
            }));
        if !self.loaded() {
            return root.child(self.render_start_page(&f, cx));
        }
        // Linux: processing_page — margine 16, razmak 16
        // Kad je panel trake otvoren (npr. Conversion), stranica se skroluje
        root.child(
            div()
                .id("processing-page")
                .size_full()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .p(s(16.))
                .gap(s(16.))
                .child(self.render_file_area(&f, cx))
                .child(self.render_title(&f, cx))
                .child(self.render_streams(&f, cx))
                .children(self.render_track_panel(&f, cx))
                .child(self.render_footer(&f, cx)),
        )
    }
}

fn job_label(kind: JobKind, engine: &str) -> String {
    match kind {
        JobKind::Process => format!("{} processing", prefs::engine_title(engine)),
        JobKind::Extract => "Extracting".to_string(),
    }
}

// ── Tabela traka: kolone kao u GTK verziji (stream_table.rs) ────────────────

/// (naslov, širina u px, širi se): Select/Default/Forced fiksne, ostale dele višak
const COLUMNS: [(&str, f32, bool); 8] = [
    ("Select", 56., false),
    ("Index", 50., true),
    ("Type", 70., true),
    ("Codec", 80., true),
    ("Language", 80., true),
    ("Title", 120., true),
    ("Default", 50., false),
    ("Forced", 60., false),
];

fn col(width: f32, grow: bool) -> Div {
    let d = div().h_full().flex().items_center().justify_center().overflow_hidden().px(px(2.));
    if grow {
        d.flex_grow(1.).flex_shrink(1.).flex_basis(s(width)).min_w(s(width))
    } else {
        d.flex_none().w(s(width))
    }
}

fn dim_label(f: &Fluent) -> Div {
    div().text_size(s(12.6)).text_color(f.text2)
}

/// Radio-tačka za Default/Forced (14 px kao u GTK tabeli)
fn flag_dot(id: impl Into<ElementId>, on: bool, f: &Fluent) -> Stateful<Div> {
    div()
        .id(id.into())
        .size(s(16.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .when(on, |d| d.bg(f.accent).child(div().size(s(6.)).rounded_full().bg(f.on_accent)))
        .when(!on, |d| d.border_1().border_color(f.text3).hover(|s| s.border_color(f.accent)))
}

/// ✕ za dodatu traku: accent krug, crven na hover
fn remove_dot(id: impl Into<ElementId>, f: &Fluent) -> Stateful<Div> {
    let critical = f.critical;
    div()
        .id(id.into())
        .size(s(16.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(f.accent)
        .text_color(f.on_accent)
        .cursor_pointer()
        .hover(move |s| s.bg(critical))
        .child(glyph_sized(icon::CANCEL, 8.))
}

fn progress_text(engine: &str, fraction: Option<f64>, speed: Option<f64>, eta_secs: Option<u64>) -> String {
    let mut parts = vec![match fraction {
        Some(f) => format!("{}… {}%", engine, (f * 100.).floor() as u32),
        None => format!("{}…", engine),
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
