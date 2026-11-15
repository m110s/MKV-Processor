use gtk4::prelude::*;
use gtk4::glib;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::process::Command;

use crate::app::MkvProcessorApp;
use crate::processing::parse_streams_with_duration;
use crate::ui::populate_streams_list;
use crate::utils::{get_filename_from_path, parse_mkv_title_from_filename, detect_srt_encoding, EncodingDetectionResult};
use crate::app::config::ConfigManager;
use crate::ui::catalog_combo;
use crate::models::Stream;

impl MkvProcessorApp {
    pub fn load_video_file(&mut self, file_path: String) {
        self.cancel_processing.store(false, Ordering::Relaxed);
        println!("🔄 Cancel flag reset when loading new file");

        // Reset SRT when loading new video file
        self.reset_srt_state();

        let filename = get_filename_from_path(&file_path);

        // Detect file format
        let file_extension = std::path::Path::new(&file_path)
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_lowercase();

        let input_format = match file_extension.as_str() {
            "mp4" => "mp4",
            "mkv" => "mkv",
            _ => "mkv", // default
        };

        println!("📹 Detected format: {}", input_format);

        self.file_label.set_text(&filename);
        self.file_label.set_tooltip_text(Some(&filename));
        self.file_label.add_css_class("file-loaded");
        self.clear_button_bottom.set_visible(true);
        self.clear_button_bottom.set_sensitive(true);

        self.main_stack.set_visible_child_name("processing");

        self.status_label.set_text("Analyzing streams...");

        {
            let mut state = self.state.borrow_mut();
            state.input_file = Some(file_path.clone());
            state.input_format = input_format.to_string();

            // Reset custom flag kada se učitava novi fajl
            state.mkv_title_custom = false;

            // Auto-generiši MKV title
            state.mkv_title = parse_mkv_title_from_filename(&filename);
            self.set_title_in_textview(&state.mkv_title);
            println!("🎬 Auto-generated title: {}", state.mkv_title);
        }

        // Analiza je uvek preko ffprobe-a (bogatiji podaci, cover art detekcija);
        // mkvmerge ID-jevi traka se mapiraju tek pri gradnji komande
        let (streams, duration) = match analyze_with_ffmpeg(&file_path) {
            Ok(result) => result,
            Err(e) => {
                println!("❌ File analysis failed: {}", e);
                self.status_label.set_text("Error analyzing file");
                return;
            }
        };

        {
            let mut state = self.state.borrow_mut();
            state.streams = streams.clone();
            state.video_duration = duration;
            // Postavi duration na video streamove
            for stream in &mut state.streams {
                if stream.stream_type == "video" {
                    stream.duration = duration;
                }
            }
            // Initialize display order after loading streams
            state.initialize_display_order();
        }

        let update_callback = self.create_streams_update_callback();
        populate_streams_list(&self.streams_listbox, streams, self.state.clone(), update_callback);
        self.update_process_button();
        self.status_label.set_text("Ready for processing");

        // Add to recent files
        ConfigManager::add_recent_file(file_path.clone());

        // 🎯 NOVO: Update engine indicator after loading file
        update_engine_indicator_for_app(self);
        // 🔄 File loaded - refresh Info tab now
        println!("🔄 File loaded - refreshing Info tab");
        crate::sidebar::info_tab::refresh_info_tab_with_data(self.state.clone());

        // Debug - proveri da li je state stvarno popunjen
        if let Ok(state_debug) = self.state.try_borrow() {
            println!("🔍 FILE_OPS DEBUG: input_file = {:?}", state_debug.input_file);
            println!("🔍 FILE_OPS DEBUG: streams.len() = {}", state_debug.streams.len());
            println!("🔍 FILE_OPS: app_instance address = {:p}", self as *const _);
        }
    }

    /// Restore central UI from current AppState (used by Queue tab)
    pub fn restore_ui_from_state(&self) {
        let state = self.state.borrow();

        // File label
        if let Some(ref input_file) = state.input_file {
            let filename = get_filename_from_path(input_file);
            self.file_label.set_text(&filename);
            self.file_label.set_tooltip_text(Some(&filename));
            self.file_label.add_css_class("file-loaded");
        }

        // Switch to processing page
        self.main_stack.set_visible_child_name("processing");

        // Clear/process buttons
        self.clear_button_bottom.set_visible(true);
        self.clear_button_bottom.set_sensitive(true);

        // Operation radios + section visibility
        match state.operation.as_str() {
            "embed_srt" => {
                self.embed_radio.set_active(true);
                self.srt_section.set_visible(true);
                self.advanced_section.set_visible(false);
            }
            "advanced" => {
                self.advanced_radio.set_active(true);
                self.srt_section.set_visible(false);
                self.advanced_section.set_visible(true);
            }
            _ => {
                self.remux_radio.set_active(true);
                self.srt_section.set_visible(false);
                self.advanced_section.set_visible(false);
            }
        }

        // SRT label — show first SRT file if any
        if let Some(srt_file) = state.get_first_srt_file() {
            let srt_name = get_filename_from_path(srt_file);
            self.srt_file_label.set_text(&srt_name);
            self.srt_file_label.set_tooltip_text(Some(&srt_name));
            self.srt_file_label.remove_css_class("dim-label");
            self.srt_file_label.add_css_class("file-loaded");
        } else {
            self.srt_file_label.set_text("No SRT file selected");
            self.srt_file_label.set_tooltip_text(None);
            self.srt_file_label.remove_css_class("file-loaded");
            self.srt_file_label.add_css_class("dim-label");
        }

        // External audio label — show first audio file if any
        if let Some(audio_file) = state.get_first_external_audio_file() {
            let audio_name = get_filename_from_path(audio_file);
            self.external_audio_file_label.set_text(&audio_name);
            self.external_audio_file_label.remove_css_class("dim-label");
            self.external_audio_file_label.add_css_class("file-loaded");
        } else {
            self.external_audio_file_label.set_text("No audio file selected");
            self.external_audio_file_label.remove_css_class("file-loaded");
            self.external_audio_file_label.add_css_class("dim-label");
        }

        // Title
        self.set_title_in_textview(&state.mkv_title);

        // Streams list
        let streams = state.streams.clone();
        drop(state);

        let update_callback = self.create_streams_update_callback();
        populate_streams_list(&self.streams_listbox, streams, self.state.clone(), update_callback);
        self.update_process_button();

        // Engine indicator
        update_engine_indicator_for_app(self);

        // Status
        self.status_label.set_text("Ready for processing");
    }

    /// Reset SRT state and UI when loading new video
    fn reset_srt_state(&mut self) {
        // Reset selected external stream
        {
            let mut state = self.state.borrow_mut();
            state.selected_external_index = None;
        }

        // Reset SRT UI
        self.srt_file_label.set_text("No SRT file selected");
        self.srt_file_label.remove_css_class("file-loaded");
        self.srt_file_label.add_css_class("dim-label");

        // Reset SRT encoding combo to default
        self.encoding_combo.set_selected(0);
        self.encoding_combo.set_tooltip_text(Some("Choose subtitle encoding"));

        // Reset overlap row
        self.srt_overlap_label.set_text("Load SRT to check");

        // Reset other SRT controls to defaults
        self.language_combo.set_selected(0);

        println!("🧹 SRT state cleared when loading new video file");
    }

    pub fn set_srt_file(&mut self, file_path: String) {
        let filename = get_filename_from_path(&file_path);

        // Update UI immediately
        self.srt_file_label.set_text(&format!("SRT: {}", filename));
        self.srt_file_label.remove_css_class("dim-label");
        self.srt_file_label.add_css_class("file-loaded");
        self.srt_file_label.set_tooltip_text(Some(&filename));

        // EXTERNAL SRT AUTO-CLEAR: Skini default+forced sa SVIH subtitle-ova
        // (Preferences › Streams › External Subtitles)
        if crate::settings::get().srt_clear_existing_flags {
            let mut state_ref = self.state.borrow_mut();
            let mut cleared_count = 0;

            for stream in &mut state_ref.streams {
                if stream.stream_type == "subtitle" {
                    let had_flags = stream.user_default || stream.user_forced;
                    stream.user_default = false;
                    stream.user_forced = false;
                    stream.is_default = false;
                    stream.is_forced = false;

                    if had_flags {
                        cleared_count += 1;
                        println!("📺 CLEARED disposition from existing subtitle: {}",
                                 stream.title.as_deref().unwrap_or("No title"));
                    }
                }
            }

            if cleared_count > 0 {
                println!("🧹 EXTERNAL SRT: Cleared disposition from {} existing subtitle(s)", cleared_count);
            }
        }

        // Add SRT to stream list (additive — multiple SRT supported)
        self.add_srt_to_stream_list(&filename, &file_path);

        self.update_process_button();

        // Add SRT file to recent files
        ConfigManager::add_recent_file(file_path.clone());
        println!("📄 Added SRT file to recent: {}", file_path);

        // Start encoding detection and update the new stream
        println!("🔍 Starting encoding detection for SRT file...");
        let detection_result = detect_srt_encoding(&file_path);

        // Update UI with detection result
        self.update_encoding_ui_with_detection(detection_result.clone());

        // Update the newly added stream's encoding
        {
            let state_ref = self.state.borrow();
            if let Some(idx) = state_ref.selected_external_index {
                drop(state_ref);
                let enc_value = crate::catalog::normalize_encoding(&detection_result.encoding);
                self.state.borrow_mut().update_external_stream_settings(
                    idx, None, None, Some(&enc_value), None, None, None, None,
                );
            }
        }

        // REFRESH UI to show cleared flags
        self.refresh_streams_list_ui();

        // Check for subtitle overlaps
        self.check_srt_overlaps(&file_path);

        println!("✅ SRT file added (additive) with auto-clear of subtitle dispositions");
    }

    /// Check SRT file for overlapping subtitles and update the overlap row
    fn check_srt_overlaps(&self, file_path: &str) {
        use std::fs;

        let content = match fs::read(file_path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).to_string(),
            Err(_) => {
                self.srt_overlap_label.set_text("Could not read file");
                return;
            }
        };

        // Parse SRT timestamps
        let mut times: Vec<(i64, i64)> = Vec::new();
        let time_re = regex::Regex::new(r"(\d{2}):(\d{2}):(\d{2})[,.](\d{3})\s*-->\s*(\d{2}):(\d{2}):(\d{2})[,.](\d{3})").unwrap();

        for cap in time_re.captures_iter(&content) {
            let start_ms = cap[1].parse::<i64>().unwrap_or(0) * 3_600_000
                + cap[2].parse::<i64>().unwrap_or(0) * 60_000
                + cap[3].parse::<i64>().unwrap_or(0) * 1_000
                + cap[4].parse::<i64>().unwrap_or(0);
            let end_ms = cap[5].parse::<i64>().unwrap_or(0) * 3_600_000
                + cap[6].parse::<i64>().unwrap_or(0) * 60_000
                + cap[7].parse::<i64>().unwrap_or(0) * 1_000
                + cap[8].parse::<i64>().unwrap_or(0);
            times.push((start_ms, end_ms));
        }

        if times.is_empty() {
            self.srt_overlap_label.set_text("⚠️ No subtitles found");
            return;
        }

        // Count overlaps (where previous end_ms > next start_ms)
        let mut overlap_count = 0;
        for i in 1..times.len() {
            if times[i - 1].1 > times[i].0 {
                overlap_count += 1;
            }
        }

        if overlap_count == 0 {
            self.srt_overlap_label.set_text(&format!("✅ No overlaps ({} subtitles)", times.len()));
        } else {
            self.srt_overlap_label.set_text(&format!("⚠️ {} overlap(s) found ({} subtitles)", overlap_count, times.len()));
        }
    }

    /// Add SRT as virtual stream to the list (additive)
    fn add_srt_to_stream_list(&mut self, filename: &str, file_path: &str) {
        {
            let mut state = self.state.borrow_mut();
            state.add_srt_stream(filename, file_path);
        }

        // Refresh stream list UI
        self.refresh_streams_list_ui();
        println!("🆕 SRT '{}' added to stream list", filename);
    }

    /// Create update callback that checks process button + resets external file labels if removed
    pub fn create_streams_update_callback(&self) -> impl Fn() + Clone {
        let process_button = self.process_button.clone();
        let state = self.state.clone();
        let srt_label = self.srt_file_label.clone();
        let audio_label = self.external_audio_file_label.clone();

        move || {
            let state_ref = state.borrow();
            process_button.set_sensitive(state_ref.is_ready_for_processing());

            // Reset external file labels if no external streams exist
            if !state_ref.has_srt_external() {
                srt_label.set_text("No SRT file selected");
                srt_label.remove_css_class("file-loaded");
                srt_label.add_css_class("dim-label");
            }
            if !state_ref.has_external_audio() {
                audio_label.set_text("No audio file selected");
                audio_label.remove_css_class("file-loaded");
                audio_label.add_css_class("dim-label");
            }
        }
    }

    /// Refresh stream list UI
    fn refresh_streams_list_ui(&self) {
        let state = self.state.borrow();
        let streams = state.streams.clone();
        drop(state);

        let update_callback = self.create_streams_update_callback();
        populate_streams_list(&self.streams_listbox, streams, self.state.clone(), update_callback);
        println!("🔄 Stream list UI refreshed");
    }

    /// Update currently selected external stream in the list UI
    pub fn update_selected_external_stream_in_list(&mut self) {
        let selected_idx = {
            let state_ref = self.state.borrow();
            state_ref.selected_external_index
        };

        if selected_idx.is_none() {
            return;
        }

        // Schedule UI refresh for next frame to avoid concurrent borrow
        let listbox_clone = self.streams_listbox.clone();
        let state_clone = self.state.clone();
        let update_callback = self.create_streams_update_callback();

        glib::timeout_add_local(std::time::Duration::from_millis(1), move || {
            let state_ref = state_clone.borrow();
            let streams = state_ref.streams.clone();
            let state_for_populate = state_clone.clone();
            drop(state_ref);

            populate_streams_list(&listbox_clone, streams, state_for_populate, update_callback.clone());
            println!("🔄 External stream updated in list (async)");

            glib::ControlFlow::Break
        });
    }

    // External audio file (additive — multiple audio supported)
    pub fn set_external_audio_file(&mut self, file_path: String) {
        let filename = get_filename_from_path(&file_path);
        let codec = detect_audio_codec(&file_path);

        self.external_audio_file_label.set_text(&format!("Audio: {}", filename));
        self.external_audio_file_label.remove_css_class("dim-label");
        self.external_audio_file_label.add_css_class("file-loaded");

        // Add external audio to stream list (additive)
        {
            let mut state = self.state.borrow_mut();
            state.add_external_audio_stream(&filename, &file_path, &codec);
        }

        self.refresh_streams_list_ui();
        self.update_process_button();
        println!("🎵 External audio file added: {}", filename);
    }

    pub fn update_process_button(&self) {
        let state = self.state.borrow();
        let should_enable = state.is_ready_for_processing();
        self.process_button.set_sensitive(should_enable);
    }

    pub fn clear_file_and_reset(&mut self, cancel_flag: Option<Arc<AtomicBool>>) {
        println!("🔄 [1] Starting clear_file_and_reset");

        self.cancel_processing.store(false, Ordering::Relaxed);
        println!("🔄 [1.1] Main application cancel flag reset");

        if let Some(flag) = &cancel_flag {
            flag.store(false, Ordering::Relaxed);
            println!("🔄 [1.5] Cancel flag reset in clear_file_and_reset");
        }

        println!("🔄 [2] Trying to borrow state...");
        match self.state.try_borrow_mut() {
            Ok(mut state_ref) => {
                println!("🔄 [3] State successfully borrowed");
                state_ref.reset();
                drop(state_ref);
                println!("✅ [4] State successfully cleared and dropped");
            }
            Err(_) => {
                println!("⚠️ [4-ALT] State currently borrowed - trying async cleanup");

                let state_clone = self.state.clone();
                let main_stack_clone = self.main_stack.clone();

                glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
                    println!("⏰ [ASYNC] Trying async cleanup...");
                    if let Ok(mut state_ref) = state_clone.try_borrow_mut() {
                        state_ref.reset();
                        drop(state_ref);

                        main_stack_clone.set_visible_child_name("drag_drop");

                        println!("✅ [ASYNC] Async state cleanup completed");
                    } else {
                        println!("❌ [ASYNC] Async cleanup failed - state still borrowed");
                    }
                    glib::ControlFlow::Break
                });
                return;
            }
        }

        println!("🔄 [5] Starting UI reset...");

        self.file_label.set_text("No file selected");
        self.file_label.remove_css_class("file-loaded");
        println!("✅ [6] File label cleared");

        while let Some(child) = self.streams_listbox.first_child() {
            self.streams_listbox.remove(&child);
        }
        println!("✅ [7] Streams listbox cleared");

        println!("🔄 [8] Hiding SRT and Advanced sections...");
        self.srt_section.set_visible(false);
        self.advanced_section.set_visible(false);
        println!("✅ [9] SRT and Advanced sections hidden");

        self.srt_file_label.set_text("No SRT file selected");
        self.srt_file_label.remove_css_class("file-loaded");
        self.srt_file_label.add_css_class("dim-label");

        // Reset external audio UI
        self.external_audio_file_label.set_text("No audio file selected");
        self.external_audio_file_label.remove_css_class("file-loaded");
        self.external_audio_file_label.add_css_class("dim-label");
        println!("✅ [10] SRT and Audio file labels reset");

        self.encoding_combo.set_selected(0);
        self.language_combo.set_selected(0);

        // Reset advanced controls
        self.external_audio_language_combo.set_selected(0);
        self.external_audio_volume_combo.set_selected(0);
        self.external_audio_quality_combo.set_selected(0);
        self.external_audio_format_combo.set_selected(0);
        self.external_audio_delay_input.set_text("0");
        println!("✅ [11] All combo boxes and checkboxes reset");

        // Reset title fields
        let buffer = self.title_textview.buffer();
        buffer.set_text("Will be auto-generated from filename");
        self.title_textview.set_editable(false);
        self.title_textview.set_cursor_visible(false);
        self.title_textview.set_can_focus(false);
        self.title_edit_button.set_icon_name("edit-symbolic");
        self.title_edit_button.set_tooltip_text(Some("Edit title"));
        println!("✅ [11.5] Title fields reset");

        self.process_button.set_label("Process file");
        self.process_button.remove_css_class("destructive-action");
        self.process_button.add_css_class("suggested-action");
        self.process_button.set_sensitive(false);
        println!("✅ [12] Process button reset");

        self.status_label.set_text("Ready for processing");
        self.progress_bar.set_visible(false);
        println!("✅ [13] Status and progress reset");

        self.clear_button_bottom.set_visible(false);
        self.clear_button_bottom.set_sensitive(false);

        self.main_stack.set_visible_child_name("drag_drop");
        println!("✅ [14] Switched to drag & drop page");

        // Reset encoding tooltip when clearing
        self.encoding_combo.set_tooltip_text(Some("Choose subtitle encoding"));

        let remux_radio_clone = self.remux_radio.clone();
        let embed_radio_clone = self.embed_radio.clone();
        let advanced_radio_clone = self.advanced_radio.clone();

        glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
            println!("⏰ [15] Setting radio buttons asynchronously...");

            remux_radio_clone.set_active(true);
            embed_radio_clone.set_active(false);
            advanced_radio_clone.set_active(false);

            println!("✅ [16] Radio buttons set");
            glib::ControlFlow::Break
        });

        println!("🔄 [17] UI reset completed - radio buttons will be set asynchronously");

        // 🎯 NOVO: Update engine indicator after reset
        update_engine_indicator_for_app(self);

        // Refresh Info tab to show placeholder
        println!("🔄 Refreshing Info tab to show placeholder");
        crate::sidebar::info_tab::refresh_info_tab_placeholder();
    }

    // Helper functions
    pub fn extract_title_from_textview(&self) -> String {
        let buffer = self.title_textview.buffer();
        buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).to_string()
    }

    pub fn set_title_in_textview(&self, title: &str) {
        let buffer = self.title_textview.buffer();
        buffer.set_text(title);
    }

    // Encoding detection UI update
    fn update_encoding_ui_with_detection(&self, detection_result: EncodingDetectionResult) {
        println!("🎯 Updating UI with detection result: {} ({})",
                 detection_result.encoding, detection_result.method);

        // Show toast message
        let message = match detection_result.confidence {
            c if c > 0.8 => format!("Auto-detected encoding: {}", detection_result.encoding),
            c if c > 0.5 => format!("Detected encoding: {} (medium confidence)", detection_result.encoding),
            _ => format!("Using fallback encoding: {}", detection_result.encoding),
        };

        let toast = adw::Toast::builder()
            .title(&message)
            .timeout(1)
            .build();

        self.toast_overlay.add_toast(toast);

        // Kanonski iconv naziv ("windows-1250" → "cp1250"); nepoznat ali validan
        // naziv se zadržava. Ako nije među aktivnima, privremeno se dodaje u meni.
        let encoding = crate::catalog::normalize_encoding(&detection_result.encoding);

        // Update state first, then UI (combo handler upisuje u izabrani SRT stream)
        if let Ok(mut state) = self.state.try_borrow_mut() {
            state.srt_encoding = encoding.clone();
            println!("💾 Updated state encoding: {}", state.srt_encoding);
        }
        catalog_combo::select_id(&self.encoding_combo, &encoding);

        // Set detailed tooltip
        let tooltip_text = format!(
            "Encoding: {}\nDetection method: {}\nConfidence: {:.0}%\nAlgorithms used: {}\nClick to change manually",
            detection_result.encoding,
            detection_result.method,
            detection_result.confidence * 100.0,
            detection_result.algorithms_used.join(", ")
        );

        self.encoding_combo.set_tooltip_text(Some(&tooltip_text));

        println!("✅ UI updated successfully");
    }

    /// Select an external stream for editing — populate SRT/Audio section with its settings
    pub fn select_external_stream(&self, stream_index: usize) {
        let mut state = self.state.borrow_mut();

        // Find the stream
        let stream = match state.streams.iter().find(|s| s.index == stream_index) {
            Some(s) => s.clone(),
            None => return,
        };

        if !stream.is_external() {
            return;
        }

        state.selected_external_index = Some(stream_index);

        match stream.stream_type.as_str() {
            "srt_external" => {
                // Update SRT defaults from stream settings
                if let Some(lang) = &stream.external_language {
                    state.srt_language = lang.clone();
                }
                if let Some(lt) = &stream.external_language_title {
                    state.srt_language_title = lt.clone();
                }
                if let Some(enc) = &stream.external_encoding {
                    state.srt_encoding = enc.clone();
                }

                // Update SRT UI labels
                if let Some(file) = &stream.external_file {
                    let filename = crate::utils::get_filename_from_path(file);
                    drop(state);
                    self.srt_file_label.set_text(&format!("SRT: {}", filename));
                    self.srt_file_label.remove_css_class("dim-label");
                    self.srt_file_label.add_css_class("file-loaded");
                    self.srt_file_label.set_tooltip_text(Some(&filename));

                    // Set encoding + language combo (po vrednosti, ne po indeksu)
                    let enc = self.state.borrow().srt_encoding.clone();
                    catalog_combo::select_id(&self.encoding_combo, &enc);

                    let lang = self.state.borrow().srt_language.clone();
                    catalog_combo::select_id(&self.language_combo, &lang);

                    println!("🎯 Selected SRT stream {} for editing", stream_index);
                }
            }
            "audio_external" => {
                // Update audio defaults from stream settings
                if let Some(lang) = &stream.external_language {
                    state.external_audio_language = lang.clone();
                }
                if let Some(lt) = &stream.external_language_title {
                    state.external_audio_language_title = lt.clone();
                }
                if let Some(vol) = stream.external_volume {
                    state.external_audio_volume = vol;
                }
                if let Some(q) = &stream.external_quality {
                    state.external_audio_quality = q.clone();
                }
                if let Some(f) = &stream.external_format {
                    state.external_audio_format = f.clone();
                }
                if let Some(d) = stream.external_delay {
                    state.external_audio_delay = d;
                }

                // Update audio UI
                if let Some(file) = &stream.external_file {
                    let filename = crate::utils::get_filename_from_path(file);
                    let vol = state.external_audio_volume;
                    let quality = state.external_audio_quality.clone();
                    let format = state.external_audio_format.clone();
                    let delay = state.external_audio_delay;
                    let lang = state.external_audio_language.clone();
                    drop(state);

                    self.external_audio_file_label.set_text(&format!("Audio: {}", filename));
                    self.external_audio_file_label.remove_css_class("dim-label");
                    self.external_audio_file_label.add_css_class("file-loaded");

                    // Set language combo
                    catalog_combo::select_id(&self.external_audio_language_combo, &lang);

                    // Set volume combo
                    let vol_idx = match vol {
                        v if (v - 1.0).abs() < 0.01 => 0,
                        v if (v - 0.5).abs() < 0.01 => 1,
                        v if (v - 0.75).abs() < 0.01 => 2,
                        v if (v - 1.25).abs() < 0.01 => 3,
                        v if (v - 1.5).abs() < 0.01 => 4,
                        _ => 0,
                    };
                    self.external_audio_volume_combo.set_selected(vol_idx);

                    // Set quality combo
                    let quality_idx = match quality.as_str() {
                        "copy" => 0,
                        "320k" => 1,
                        "256k" => 2,
                        "192k" => 3,
                        _ => 0,
                    };
                    self.external_audio_quality_combo.set_selected(quality_idx);

                    // Set format combo
                    let format_idx = match format.as_str() {
                        "copy" => 0,
                        "aac" => 1,
                        "ac3" => 2,
                        "mp3" => 3,
                        _ => 0,
                    };
                    self.external_audio_format_combo.set_selected(format_idx);

                    // Set delay
                    self.external_audio_delay_input.set_text(&delay.to_string());

                    println!("🎯 Selected external audio stream {} for editing", stream_index);
                }
            }
            _ => {}
        }
    }
}

// 🎯 EXISTING: FFmpeg analysis (rename for clarity)
fn analyze_with_ffmpeg(file_path: &str) -> Result<(Vec<Stream>, Option<f64>), String> {
    // Use existing ffprobe logic
    match Command::new("ffprobe")
        .args(&["-v", "quiet", "-show_streams", "-show_format", "-show_chapters", file_path])
        .output()
    {
        Ok(output) => {
            if output.status.success() {
                let output_str = String::from_utf8_lossy(&output.stdout).to_string();
                parse_streams_with_duration(&output_str)
                    .map_err(|e| format!("FFmpeg parsing error: {:?}", e))
            } else {
                let error = String::from_utf8_lossy(&output.stderr);
                Err(format!("FFprobe error: {}", error))
            }
        }
        Err(e) => Err(format!("FFprobe launch error: {}", e))
    }
}

// 🎯 HELPER: Update engine indicator from app instance
pub fn update_engine_indicator_for_app(app: &MkvProcessorApp) {
    let engine = app.state.borrow().processing_engine.clone();
    let mkvmerge = engine == "mkvmerge";

    let label = &app.engine_indicator_label;
    label.set_text(if mkvmerge { "MKVMerge" } else { "FFmpeg" });
    label.remove_css_class(if mkvmerge { "engine-ffmpeg" } else { "engine-mkvmerge" });
    label.add_css_class(if mkvmerge { "engine-mkvmerge" } else { "engine-ffmpeg" });
    label.set_tooltip_text(Some(if mkvmerge {
        "Processing engine: MKVMerge (MKVToolNix)\n\
         • Native Matroska muxing, full BCP 47 language tags\n\
         • External audio is muxed as-is (no volume or format conversion)\n\n\
         Change in Preferences › General"
    } else {
        "Processing engine: FFmpeg\n\
         • Universal format support\n\
         • External audio volume and format conversion\n\n\
         Change in Preferences › General"
    }));

    // mkvmerge ne transkoduje — konverzija eksternog audija je samo za FFmpeg
    let tooltip = mkvmerge.then_some("Requires the FFmpeg engine (Preferences › General)");
    for combo in [
        &app.external_audio_volume_combo,
        &app.external_audio_quality_combo,
        &app.external_audio_format_combo,
    ] {
        combo.set_sensitive(!mkvmerge);
        combo.set_tooltip_text(tooltip);
    }
    if mkvmerge {
        // Vrati na "bez promene" da posao ne bi pao (handleri ažuriraju izabrani stream)
        app.external_audio_volume_combo.set_selected(0);
        app.external_audio_quality_combo.set_selected(0);
        app.external_audio_format_combo.set_selected(0);
        // ...i direktno u state (combo handleri ne mogu dok je app pozajmljen)
        if let Ok(mut state) = app.state.try_borrow_mut() {
            state.external_audio_volume = 1.0;
            state.external_audio_quality = "copy".to_string();
            state.external_audio_format = "copy".to_string();
            for s in state.streams.iter_mut().filter(|s| s.stream_type == "audio_external") {
                s.external_volume = Some(1.0);
                s.external_quality = Some("copy".to_string());
                s.external_format = Some("copy".to_string());
            }
        }
    }
}

/// Detect audio codec from file extension
fn detect_audio_codec(file_path: &str) -> String {
    let extension = std::path::Path::new(file_path)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_lowercase();

    match extension.as_str() {
        "aac" => "aac",
        "ac3" => "ac3",
        "eac3" | "ec3" => "eac3",
        "dts" => "dts",
        "mp3" => "mp3",
        "opus" => "opus",
        "ogg" => "vorbis",
        "flac" => "flac",
        "wav" => "pcm_s16le",
        "m4a" => "aac",
        "wma" => "wmav2",
        "ape" => "ape",
        "truehd" => "truehd",
        _ => "unknown",
    }.to_string()
}
