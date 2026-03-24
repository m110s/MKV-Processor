use gtk4::prelude::*;
use gtk4::glib;
use libadwaita as adw;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;

use crate::app::MkvProcessorApp;
use crate::processing::generate_output_filename;
use crate::utils::get_filename_from_path;
use crate::processing::progress_parser::ProgressUpdate;

impl MkvProcessorApp {
    pub fn start_processing_with_bash_progress(&mut self) {
        let state = self.state.borrow().clone();
        let cancel_flag = self.cancel_processing.clone();
        let processing_start_time = std::time::Instant::now();

        cancel_flag.store(false, Ordering::Relaxed);

        self.process_button.set_label("Cancel");
        self.process_button.add_css_class("destructive-action");
        self.process_button.remove_css_class("suggested-action");

        self.progress_bar.set_visible(true);
        self.progress_bar.set_fraction(0.01);

        // 🎯 FIXED: Get engine name without borrowing issues
        let engine_name = state.get_engine_display_name();
        self.status_label.set_text(&format!("Starting {} processing...", engine_name));

        let cancel_flag_for_button = cancel_flag.clone();
        let cancel_flag_for_success = cancel_flag.clone();

        let output_file_for_cleanup = generate_output_filename(&state);

        let is_cancel_mode = Arc::new(AtomicBool::new(false));
        let is_cancel_for_setup = is_cancel_mode.clone();
        let is_cancel_for_reset = is_cancel_mode.clone();

        glib::timeout_add_local(std::time::Duration::from_millis(1000), move || {
            is_cancel_for_setup.store(true, Ordering::Relaxed);
            glib::ControlFlow::Break
        });

        // 🎯 SETUP PROGRESS CHANNELS
        let (result_tx, result_rx) = mpsc::channel::<Result<String, String>>(); // Processing completion
        let (progress_tx, progress_rx) = mpsc::channel::<ProgressUpdate>(); // Real-time progress

        // 🎯 NOVO: Start processing with selected engine
        let state_for_processing = state.clone();
        let cancel_flag_for_processing = cancel_flag.clone();
        let engine = state.processing_engine.clone();

        thread::spawn(move || {
            println!("🚀 Starting {} processing", state_for_processing.get_engine_display_name());

            // 🎯 CHOOSE ENGINE
            let result = match engine.as_str() {
                "mkvmerge" => {
                    crate::processing::mkvmerge::run_mkvmerge_processing_with_progress(
                        state_for_processing,
                        cancel_flag_for_processing,
                        Some(progress_tx),
                    )
                }
                "ffmpeg" | _ => {
                    // Default to FFmpeg
                    crate::processing::ffmpeg::run_ffmpeg_processing_with_progress(
                        state_for_processing,
                        cancel_flag_for_processing,
                        Some(progress_tx),
                    )
                }
            };

            let _ = result_tx.send(result);
        });

        // UI components for progress updates (unchanged)
        let progress_bar = self.progress_bar.clone();
        let status_label = self.status_label.clone();
        let process_button = self.process_button.clone();
        let clear_button_bottom = self.clear_button_bottom.clone();
        let toast_overlay = self.toast_overlay.clone();

        // Progress monitoring (unchanged)
        let progress_bar_clone = progress_bar.clone();
        let status_label_clone = status_label.clone();

        let mut current_percentage = 0u8;
        let mut last_update_time = std::time::Instant::now();
        let mut progress_history: Vec<u8> = Vec::new();

        // 🎯 FIXED: Clone engine_name for closure
        let engine_name_for_progress = engine_name.to_string();

        glib::timeout_add_local(std::time::Duration::from_millis(250), move || {
            let mut should_update = false;
            let mut new_percentage = current_percentage;
            let mut new_eta: Option<u32> = None;

            // Collect all pending updates
            while let Ok(progress_update) = progress_rx.try_recv() {
                new_percentage = progress_update.percentage;
                new_eta = progress_update.eta_seconds;
                should_update = true;
            }

            if should_update {
                let smoothed_percentage = smooth_progress(
                    &mut progress_history,
                    new_percentage,
                    current_percentage
                );

                if smoothed_percentage != current_percentage ||
                   last_update_time.elapsed().as_secs() >= 2 {

                    current_percentage = smoothed_percentage;
                    last_update_time = std::time::Instant::now();

                    let fraction = (current_percentage as f64 / 100.0).max(0.01).min(0.99);
                    progress_bar_clone.set_fraction(fraction);

                    // 🎯 NOVO: Status update with engine name
                    let status_text = if let Some(eta_seconds) = new_eta {
                        if eta_seconds > 0 {
                            let eta_minutes = eta_seconds / 60;
                            let eta_secs = eta_seconds % 60;
                            format!("{} processing... {}% (ETA: {}:{:02})", engine_name_for_progress, current_percentage, eta_minutes, eta_secs)
                        } else {
                            format!("{} processing... {}%", engine_name_for_progress, current_percentage)
                        }
                    } else {
                        format!("{} processing... {}%", engine_name_for_progress, current_percentage)
                    };

                    status_label_clone.set_text(&status_text);

                    if current_percentage % 10 == 0 && current_percentage > 0 {
                        println!("🎯 {} Progress: {}%", engine_name_for_progress, current_percentage);
                    }
                }
            }

            glib::ControlFlow::Continue
        });

        // Clone values for the closure
        let cancel_flag_for_success_clone = cancel_flag_for_success.clone();
        let is_cancel_for_reset_clone = is_cancel_for_reset.clone();

        // File browser refresh after processing
        let fb_list_store = self.file_browser_list_store.clone();
        let fb_current_path = self.file_browser_current_path.clone();

        // 🎯 FIXED: Clone processing_start_time for the closure
        let processing_start_time_for_completion = processing_start_time;

        // Main processing completion monitoring (unchanged except for engine name)
        glib::timeout_add_local(std::time::Duration::from_millis(1000), move || {
            match result_rx.try_recv() {
                Ok(result) => {
                    match result {
                        Ok(output_file) => {
                            // 🎯 NOVO: Calculate processing time
                            let processing_duration = processing_start_time_for_completion.elapsed();

                            animate_to_completion_with_time(
                                progress_bar.clone(),
                                status_label.clone(),
                                process_button.clone(),
                                clear_button_bottom.clone(),
                                toast_overlay.clone(),
                                output_file,
                                processing_duration,
                                cancel_flag_for_success_clone.clone(),
                                is_cancel_for_reset_clone.clone(),
                            );

                            // Refresh file browser to show new file
                            if let (Some(list_store), Some(current_path)) = (&fb_list_store, &fb_current_path) {
                                let path = current_path.borrow().clone();
                                crate::sidebar::components::file_browser::load_directory(list_store, &path);
                            }
                        }
                        Err(error) => {
                            handle_processing_error(
                                progress_bar.clone(),
                                status_label.clone(),
                                process_button.clone(),
                                toast_overlay.clone(),
                                error,
                                is_cancel_for_reset_clone.clone(),
                            );
                        }
                    }
                    return glib::ControlFlow::Break;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    return glib::ControlFlow::Continue;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    handle_processing_disconnect(
                        progress_bar.clone(),
                        status_label.clone(),
                        process_button.clone(),
                        is_cancel_for_reset_clone.clone(),
                    );
                    return glib::ControlFlow::Break;
                }
            }
        });

        self.cancel_mode = Some(is_cancel_mode.clone());
        self.cancel_flag_for_button = Some(cancel_flag_for_button);
        self.output_file_for_cleanup = Some(output_file_for_cleanup);

        println!("🚀 {} progress monitoring started!", engine_name);
    }
}

// 🎯 PROGRESS SMOOTHING ALGORITHM
fn smooth_progress(
    history: &mut Vec<u8>,
    new_value: u8,
    current_value: u8
) -> u8 {
    // Add to history
    history.push(new_value);

    // Keep only last 5 values
    if history.len() > 5 {
        history.remove(0);
    }

    // 🎯 ANTI-JUMP LOGIC
    if history.len() >= 3 {
        let recent_max = *history.iter().max().unwrap_or(&0);
        let recent_min = *history.iter().min().unwrap_or(&0);

        // If values are jumping around too much, use gradual increase
        if recent_max.saturating_sub(recent_min) > 20 {
            // Big jump detected - use gradual increase instead
            let target = *history.iter().max().unwrap_or(&current_value);
            return if target > current_value {
                (current_value + 1).min(target)
            } else {
                current_value
            };
        }
    }

    // 🎯 FORWARD-ONLY PROGRESS (never go backwards)
    if new_value < current_value && current_value < 95 {
        return current_value; // Don't allow backwards progress
    }

    // 🎯 GRADUAL INCREASE FOR BIG JUMPS
    if new_value > current_value + 10 && current_value < 90 {
        return current_value + 5; // Gradual increase instead of big jump
    }

    new_value
}

// 🎯 NOVA FUNKCIJA: animate_to_completion_with_time
fn animate_to_completion_with_time(
    progress_bar: gtk4::ProgressBar,
    status_label: gtk4::Label,
    process_button: gtk4::Button,
    clear_button_bottom: gtk4::Button,
    toast_overlay: adw::ToastOverlay,
    output_file: String,
    processing_duration: std::time::Duration,
    cancel_flag_for_success: Arc<AtomicBool>,
    is_cancel_for_reset: Arc<AtomicBool>,
) {
    println!("🎯 Main loop detected completion - updating UI to 100%");

    // 🎯 DIRECT COMPLETION WITHOUT NESTED CLOSURE
    progress_bar.set_fraction(1.0);
    status_label.set_text("Done!");

    // Immediate completion without animation to avoid closure issues
    complete_processing_success_with_time(
        progress_bar,
        status_label,
        process_button,
        clear_button_bottom,
        toast_overlay,
        output_file,
        processing_duration,
        cancel_flag_for_success,
        is_cancel_for_reset,
    );
}

// 🎯 NOVA FUNKCIJA: complete_processing_success_with_time
fn complete_processing_success_with_time(
    progress_bar: gtk4::ProgressBar,
    status_label: gtk4::Label,
    process_button: gtk4::Button,
    clear_button_bottom: gtk4::Button,
    toast_overlay: adw::ToastOverlay,
    output_file: String,
    processing_duration: std::time::Duration,
    cancel_flag_for_success: Arc<AtomicBool>,
    is_cancel_for_reset: Arc<AtomicBool>,
) {
    // 🎯 IMMEDIATE UI UPDATE - NO NESTED TIMEOUT
    progress_bar.set_visible(false);
    let filename = get_filename_from_path(&output_file);
    let duration_text = format_duration(processing_duration);

    // 🎯 NOVO: Status sa vremenom i checkmark
    status_label.set_text(&format!("✅ Created: {} ({})", filename, duration_text));

    // 🎯 NOVO: Toast sa vremenom
    let toast = adw::Toast::builder()
        .title(&format!("File successfully created in {}: {}", duration_text, filename))
        .timeout(4) // Malo duže timeout za više teksta
        .build();
    toast_overlay.add_toast(toast);

    process_button.set_label("Process file");
    process_button.remove_css_class("destructive-action");
    process_button.add_css_class("suggested-action");
    process_button.set_sensitive(true);

    cancel_flag_for_success.store(false, Ordering::Relaxed);
    is_cancel_for_reset.store(false, Ordering::Relaxed);

    clear_button_bottom.set_sensitive(true);

    println!("✅ Processing completed successfully in {}!", duration_text);
}

// 🎯 NOVA HELPER FUNKCIJA: format_duration
fn format_duration(duration: std::time::Duration) -> String {
    let total_seconds = duration.as_secs();
    let minutes = total_seconds / 60;
    let seconds = total_seconds % 60;
    let milliseconds = duration.subsec_millis();

    if minutes > 0 {
        if seconds > 0 {
            format!("{}m {}s", minutes, seconds)
        } else {
            format!("{}m", minutes)
        }
    } else if seconds > 0 {
        if milliseconds > 100 {
            format!("{}.{}s", seconds, milliseconds / 100)
        } else {
            format!("{}s", seconds)
        }
    } else {
        format!("{}ms", milliseconds)
    }
}

// 🎯 ERROR HANDLER
fn handle_processing_error(
    progress_bar: gtk4::ProgressBar,
    status_label: gtk4::Label,
    process_button: gtk4::Button,
    toast_overlay: adw::ToastOverlay,
    error: String,
    is_cancel_for_reset: Arc<AtomicBool>,
) {
    progress_bar.set_visible(false);

    process_button.set_label("Process file");
    process_button.remove_css_class("destructive-action");
    process_button.add_css_class("suggested-action");
    process_button.set_sensitive(true);

    is_cancel_for_reset.store(false, Ordering::Relaxed);

    if error.contains("Cancelled") {
        status_label.set_text("❌ Processing cancelled");

        let toast = adw::Toast::builder()
            .title("Processing was cancelled")
            .timeout(3)
            .build();
        toast_overlay.add_toast(toast);

        println!("🛑 Processing cancelled by user");
    } else {
        status_label.set_text("❌ Processing error");

        let toast = adw::Toast::builder()
            .title(&format!("Error: {}", error))
            .timeout(5)
            .build();
        toast_overlay.add_toast(toast);

        println!("❌ Processing error: {}", error);
    }
}

// 🎯 DISCONNECT HANDLER
fn handle_processing_disconnect(
    progress_bar: gtk4::ProgressBar,
    status_label: gtk4::Label,
    process_button: gtk4::Button,
    is_cancel_for_reset: Arc<AtomicBool>,
) {
    progress_bar.set_visible(false);

    process_button.set_label("Process file");
    process_button.remove_css_class("destructive-action");
    process_button.add_css_class("suggested-action");
    process_button.set_sensitive(true);

    is_cancel_for_reset.store(false, Ordering::Relaxed);

    status_label.set_text("❌ Error - process interrupted");

    println!("💥 Processing thread disconnected unexpectedly");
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
            .filter(|s| s.selected && s.stream_type != "attachment" && s.stream_type != "srt_external")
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
