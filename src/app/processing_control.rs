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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobKind {
    /// Remux / Embed SRT / Advanced → jedan MKV
    Process,
    /// Izabrane trake → zasebni fajlovi
    Extract,
}
/// Dugme postaje "Cancel" tek posle ovoga — sprečava slučajan dvoklik
const CANCEL_ARM_DELAY: Duration = Duration::from_millis(1000);

impl MkvProcessorApp {
    pub fn start_processing_with_bash_progress(&mut self) {
        self.start_processing(None);
    }

    pub fn start_processing(&mut self, on_finished: Option<JobFinishedCallback>) {
        self.start_job(JobKind::Process, on_finished);
    }

    /// Izdvajanje traka — isti progress/Cancel/rezultat kao obrada
    pub fn start_extraction_process(&mut self) {
        self.start_job(JobKind::Extract, None);
    }

    pub fn start_job(&mut self, kind: JobKind, on_finished: Option<JobFinishedCallback>) {
        let mut state = self.state.borrow().clone();
        // Uvek trenutna podešavanja (i za queue snapshot-ove napravljene ranije)
        state.options = crate::models::app_state::ProcessingOptions::from_settings();
        let engine_name = match kind {
            JobKind::Process => format!("{} processing", state.get_engine_display_name()),
            JobKind::Extract => "Extracting".to_string(),
        };
        let cancel_flag = self.cancel_processing.clone();
        cancel_flag.store(false, Ordering::Relaxed);

        // Extract može da krene i kad obrada nije spremna (npr. Embed bez SRT-a) —
        // posle posla dugme se vraća u prethodno stanje
        let process_was_sensitive = kind == JobKind::Process || self.process_button.is_sensitive();

        // UI: obrada u toku
        self.process_button.set_label("Cancel");
        self.process_button.add_css_class("destructive-action");
        self.process_button.remove_css_class("suggested-action");
        self.clear_button_bottom.set_sensitive(false);
        self.extract_button.set_sensitive(false);
        self.progress_bar.set_visible(true);
        self.progress_bar.set_fraction(0.0);
        self.progress_bar.set_pulse_step(0.05);
        self.status_label.set_tooltip_text(None);
        self.status_label.set_text(&format!("{}…", engine_name));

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
            thread::spawn(move || match kind {
                JobKind::Process => crate::processing::job::run_job(state, cancel, tx),
                JobKind::Extract => crate::processing::job::run_extract_job(state, cancel, tx),
            });
        }

        let progress_bar = self.progress_bar.clone();
        let status_label = self.status_label.clone();
        let process_button = self.process_button.clone();
        let clear_button = self.clear_button_bottom.clone();
        let extract_button = self.extract_button.clone();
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
                        process_button.set_sensitive(process_was_sensitive);
                        clear_button.set_sensitive(true);
                        extract_button.set_sensitive(true);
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
        Some(f) => format!("{}… {}%", engine, (f * 100.0).floor() as u32),
        None => format!("{}…", engine),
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
        JobOutcome::Success { output_files, warnings } => {
            let (status, summary) = match output_files.as_slice() {
                [one] => {
                    let name = get_filename_from_path(one);
                    (format!("✅ Created: {} ({})", name, duration_text), format!("File created in {}: {}", duration_text, name))
                }
                many => (
                    format!("✅ Extracted {} files ({})", many.len(), duration_text),
                    format!("Extracted {} files in {}", many.len(), duration_text),
                ),
            };
            // ✅ na početku statusa — korisnik ga prepoznaje
            status_label.set_text(&status);
            if warnings.is_empty() {
                status_label.set_tooltip_text(Some(&output_files.join("\n")));
                toast_overlay.add_toast(adw::Toast::builder().title(summary).timeout(4).build());
            } else {
                status_label.set_tooltip_text(Some(&warnings.join("\n")));
                let toast = adw::Toast::builder()
                    .title(format!("{} — {} warning(s)", summary, warnings.len()))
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
            println!("✅ Job completed in {} → {:?}", duration_text, output_files);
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
