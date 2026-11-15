// processing_control.rs — pokretanje obrade iz UI-ja i prikaz napretka.
//
// Posao radi u pozadinskom thread-u (`processing::job::run_job`) i šalje
// `JobEvent`-e kroz JEDAN kanal. JEDAN timer ih obrađuje redom i staje na
// `Finished` — rezultat se ne može pregaziti zakasnelim progress-om (ranije su
// dva nezavisna timera to dozvoljavala, a progress timer se nikad nije gasio).

use gtk4::prelude::*;
use gtk4::glib;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use crate::app::MkvProcessorApp;
use crate::processing::runner::{JobEvent, JobOutcome};
use crate::utils::get_filename_from_path;

/// Poziva se tačno jednom kad se posao završi (queue ga koristi za sledeći posao)
pub type JobFinishedCallback = Box<dyn FnOnce(&JobOutcome, Duration)>;

const UI_TICK: Duration = Duration::from_millis(100);
/// Dugme postaje "Cancel" tek posle ovoga — sprečava slučajan dvoklik
const CANCEL_ARM_DELAY: Duration = Duration::from_millis(1000);

impl MkvProcessorApp {
    pub fn start_processing_with_bash_progress(&mut self) {
        self.start_processing(None);
    }

    pub fn start_processing(&mut self, on_finished: Option<JobFinishedCallback>) {
        let state = self.state.borrow().clone();
        let engine_name = state.get_engine_display_name().to_string();
        let cancel_flag = self.cancel_processing.clone();
        cancel_flag.store(false, Ordering::Relaxed);

        // UI: obrada u toku
        self.process_button.set_label("Cancel");
        self.process_button.add_css_class("destructive-action");
        self.process_button.remove_css_class("suggested-action");
        self.clear_button_bottom.set_sensitive(false);
        self.progress_bar.set_visible(true);
        self.progress_bar.set_fraction(0.0);
        self.progress_bar.set_pulse_step(0.05);
        self.status_label.set_tooltip_text(None);
        self.status_label.set_text(&format!("Starting {}…", engine_name));

        let cancel_mode = Arc::new(AtomicBool::new(false));
        {
            let cancel_mode = cancel_mode.clone();
            glib::timeout_add_local_once(CANCEL_ARM_DELAY, move || cancel_mode.store(true, Ordering::Relaxed));
        }
        self.cancel_mode = Some(cancel_mode.clone());

        // Posao u pozadini
        let (tx, rx) = mpsc::channel::<JobEvent>();
        {
            let cancel = cancel_flag.clone();
            thread::spawn(move || crate::processing::job::run_job(state, cancel, tx));
        }

        let progress_bar = self.progress_bar.clone();
        let status_label = self.status_label.clone();
        let process_button = self.process_button.clone();
        let clear_button = self.clear_button_bottom.clone();
        let toast_overlay = self.toast_overlay.clone();
        let fb_list_store = self.file_browser_list_store.clone();
        let fb_current_path = self.file_browser_current_path.clone();
        let started = Instant::now();
        let mut on_finished = on_finished;

        println!("🚀 {} job started", engine_name);

        glib::timeout_add_local(UI_TICK, move || {
            // Obradi SVE pristigle događaje redom
            loop {
                let event = match rx.try_recv() {
                    Ok(ev) => ev,
                    Err(mpsc::TryRecvError::Empty) => return glib::ControlFlow::Continue,
                    // Thread je nestao bez Finished (panic) — tretiraj kao grešku
                    Err(mpsc::TryRecvError::Disconnected) => JobEvent::Finished(JobOutcome::Failed {
                        message: "Processing stopped unexpectedly".to_string(),
                        details: "The processing thread ended without reporting a result.".to_string(),
                    }),
                };

                match event {
                    JobEvent::Progress { fraction, speed, eta_secs } => {
                        status_label.set_text(&progress_text(&engine_name, fraction, speed, eta_secs));
                        match fraction {
                            Some(f) => progress_bar.set_fraction(f),
                            None => progress_bar.pulse(),
                        }
                    }
                    JobEvent::Phase(text) => {
                        progress_bar.set_fraction(1.0);
                        status_label.set_text(&text);
                    }
                    JobEvent::Finished(outcome) => {
                        let elapsed = started.elapsed();
                        show_outcome(&outcome, elapsed, &progress_bar, &status_label, &toast_overlay);

                        process_button.set_label("Process file");
                        process_button.remove_css_class("destructive-action");
                        process_button.add_css_class("suggested-action");
                        process_button.set_sensitive(true);
                        clear_button.set_sensitive(true);
                        cancel_mode.store(false, Ordering::Relaxed);

                        if matches!(outcome, JobOutcome::Success { .. }) {
                            if let (Some(store), Some(path)) = (&fb_list_store, &fb_current_path) {
                                let path = path.borrow().clone();
                                crate::sidebar::components::file_browser::load_directory(store, &path);
                            }
                        }

                        if let Some(cb) = on_finished.take() {
                            cb(&outcome, elapsed);
                        }
                        return glib::ControlFlow::Break;
                    }
                }
            }
        });
    }
}

fn progress_text(engine: &str, fraction: Option<f64>, speed: Option<f64>, eta_secs: Option<u64>) -> String {
    let mut parts = vec![match fraction {
        Some(f) => format!("{} processing… {}%", engine, (f * 100.0).floor() as u32),
        None => format!("{} processing…", engine),
    }];
    if let Some(s) = speed.filter(|s| *s > 0.0) {
        parts.push(if s >= 10.0 { format!("{:.0}×", s) } else { format!("{:.1}×", s) });
    }
    if let Some(eta) = eta_secs.filter(|e| *e > 0) {
        parts.push(format!("ETA {}:{:02}", eta / 60, eta % 60));
    }
    parts.join(" · ")
}

fn show_outcome(
    outcome: &JobOutcome,
    elapsed: Duration,
    progress_bar: &gtk4::ProgressBar,
    status_label: &gtk4::Label,
    toast_overlay: &adw::ToastOverlay,
) {
    progress_bar.set_visible(false);
    let duration_text = format_duration(elapsed);

    match outcome {
        JobOutcome::Success { output_file, warnings } => {
            let filename = get_filename_from_path(output_file);
            // ✅ na početku statusa — queue i korisnik ga prepoznaju
            status_label.set_text(&format!("✅ Created: {} ({})", filename, duration_text));
            if warnings.is_empty() {
                status_label.set_tooltip_text(Some(output_file));
                toast_overlay.add_toast(
                    adw::Toast::builder()
                        .title(format!("File created in {}: {}", duration_text, filename))
                        .timeout(4)
                        .build(),
                );
            } else {
                status_label.set_tooltip_text(Some(&warnings.join("\n")));
                let toast = adw::Toast::builder()
                    .title(format!("File created with {} warning(s): {}", warnings.len(), filename))
                    .button_label("Details")
                    .timeout(8)
                    .build();
                let details = warnings.join("\n");
                let anchor = status_label.clone();
                toast.connect_button_clicked(move |_| {
                    show_details_dialog(&anchor, "Created with Warnings", "The file was created, but the tool reported:", &details)
                });
                toast_overlay.add_toast(toast);
            }
            println!("✅ Processing completed in {} → {}", duration_text, output_file);
        }
        JobOutcome::Failed { message, details } => {
            status_label.set_text(&format!("❌ {}", message));
            status_label.set_tooltip_text(Some(message));
            let toast = adw::Toast::builder()
                .title("Processing failed")
                .button_label("Details")
                .timeout(0) // ostaje dok korisnik ne pogleda/zatvori
                .build();
            println!("❌ Processing failed: {}", message);
            let (message, details) = (message.clone(), details.clone());
            let anchor = status_label.clone();
            toast.connect_button_clicked(move |_| {
                show_details_dialog(&anchor, "Processing Failed", &message, &details)
            });
            toast_overlay.add_toast(toast);
        }
        JobOutcome::Cancelled => {
            status_label.set_text("❌ Processing cancelled");
            status_label.set_tooltip_text(None);
            toast_overlay.add_toast(adw::Toast::builder().title("Processing was cancelled").timeout(3).build());
            println!("🛑 Processing cancelled");
        }
    }
}

/// Dijalog sa porukom i (ako postoji) logom alata — tekst se može selektovati/kopirati
fn show_details_dialog(anchor: &gtk4::Label, heading: &str, message: &str, details: &str) {
    let dialog = adw::AlertDialog::new(Some(heading), Some(message));
    if !details.trim().is_empty() {
        let view = gtk4::TextView::builder()
            .editable(false)
            .cursor_visible(false)
            .monospace(true)
            .wrap_mode(gtk4::WrapMode::WordChar)
            .top_margin(8)
            .bottom_margin(8)
            .left_margin(8)
            .right_margin(8)
            .build();
        view.buffer().set_text(details);
        let scroller = gtk4::ScrolledWindow::builder()
            .min_content_height(160)
            .max_content_height(360)
            .propagate_natural_height(true)
            .child(&view)
            .build();
        scroller.add_css_class("card");
        dialog.set_extra_child(Some(&scroller));
    }
    dialog.add_response("close", "Close");
    dialog.set_default_response(Some("close"));
    dialog.present(Some(anchor));
}

fn format_duration(duration: Duration) -> String {
    let total = duration.as_secs();
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 {
        format!("{}h {}m {}s", h, m, s)
    } else if m > 0 {
        format!("{}m {}s", m, s)
    } else if s > 0 {
        format!("{}.{}s", s, duration.subsec_millis() / 100)
    } else {
        format!("{}ms", duration.subsec_millis())
    }
}

// 🎯 EXTRACTION PROCESS
impl MkvProcessorApp {
    pub fn start_extraction_process(&mut self) {
        let state = self.state.borrow().clone();

        // Proveri da li ima input fajla
        let input_file = match &state.input_file {
            Some(file) => file.clone(),
            None => {
                let toast = adw::Toast::builder()
                    .title("No file loaded for extraction")
                    .timeout(3)
                    .build();
                self.toast_overlay.add_toast(toast);
                return;
            }
        };

        // Filtriraj selektovane stream-ove (bez attachment/chapters)
        let selected_streams: Vec<_> = state.streams.iter()
            .filter(|s| s.selected && s.is_mappable() && !s.is_external())
            .collect();

        if selected_streams.is_empty() {
            let toast = adw::Toast::builder()
                .title("No streams selected for extraction")
                .timeout(3)
                .build();
            self.toast_overlay.add_toast(toast);
            return;
        }

        println!("📤 Extracting {} streams from: {}", selected_streams.len(), input_file);

        // Dobij folder iz input fajla
        let input_path = std::path::Path::new(&input_file);
        let parent_dir = input_path.parent()
            .and_then(|p| p.to_str())
            .unwrap_or(".");
        let base_name = input_path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("output");

        let toast_overlay = self.toast_overlay.clone();
        let mut extraction_count = 0;
        let mut failed_count = 0;

        // Ekstraktuj svaki stream
        for stream in selected_streams {
            let extension = get_stream_extension(&stream.codec);
            let output_file = format!("{}/{}_{}.{}",
                parent_dir,
                base_name,
                stream.index,
                extension
            );

            println!("📤 Extracting stream {} ({}) to: {}", stream.index, stream.codec, output_file);

            // FFmpeg komanda za ekstrakciju
            let output = std::process::Command::new("ffmpeg")
                .arg("-i")
                .arg(&input_file)
                .arg("-map")
                .arg(format!("0:{}", stream.index))
                .arg("-c")
                .arg("copy")
                .arg("-y")
                .arg(&output_file)
                .output();

            match output {
                Ok(result) => {
                    if result.status.success() {
                        extraction_count += 1;
                        println!("✅ Stream {} extracted successfully", stream.index);
                    } else {
                        failed_count += 1;
                        let stderr = String::from_utf8_lossy(&result.stderr);
                        println!("❌ Failed to extract stream {}: {}", stream.index, stderr);
                    }
                }
                Err(e) => {
                    failed_count += 1;
                    println!("❌ Error extracting stream {}: {}", stream.index, e);
                }
            }
        }

        // Prikaži rezultat
        let message = if failed_count == 0 {
            format!("✅ Successfully extracted {} stream(s)", extraction_count)
        } else {
            format!("⚠️ Extracted {} stream(s), {} failed", extraction_count, failed_count)
        };

        let toast = adw::Toast::builder()
            .title(&message)
            .timeout(4)
            .build();
        toast_overlay.add_toast(toast);

        println!("📤 Extraction complete: {} successful, {} failed", extraction_count, failed_count);
    }
}

// 🎯 Helper funkcija za određivanje ekstenzije na osnovu kodeka
fn get_stream_extension(codec: &str) -> &str {
    match codec.to_lowercase().as_str() {
        // Video kodeci
        "h264" | "avc" => "h264",
        "h265" | "hevc" => "h265",
        "vp8" => "ivf",
        "vp9" => "ivf",
        "av1" => "ivf",
        "mpeg4" => "m4v",
        "mpeg2video" => "m2v",

        // Audio kodeci
        "aac" => "aac",
        "ac3" => "ac3",
        "eac3" | "e-ac-3" => "eac3",
        "dts" => "dts",
        "mp3" => "mp3",
        "opus" => "opus",
        "vorbis" => "ogg",
        "flac" => "flac",
        "pcm_s16le" | "pcm_s24le" => "wav",
        "truehd" => "truehd",

        // Subtitle kodeci
        "subrip" | "srt" => "srt",
        "ass" => "ass",
        "ssa" => "ssa",
        "mov_text" => "srt",
        "webvtt" => "vtt",
        "hdmv_pgs_subtitle" => "sup",
        "dvd_subtitle" => "sub",

        // Default fallback
        _ => "bin",
    }
}
