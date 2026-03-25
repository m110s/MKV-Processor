use gtk4::prelude::*;
use gtk4::glib;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::process::Command;
use serde_json;

use crate::app::MkvProcessorApp;
use crate::processing::parse_streams_with_duration;
use crate::ui::populate_streams_list;
use crate::utils::{get_filename_from_path, parse_mkv_title_from_filename, detect_srt_encoding, EncodingDetectionResult};
use crate::app::config::ConfigManager;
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

        // 🎯 NOVO: Smart engine detection for file analysis
    let processing_engine = {
    let state_ref = self.state.borrow();
    state_ref.processing_engine.clone()
    };

    let (streams, duration, read_engine_used) = match detect_and_analyze_file(&file_path, &processing_engine) {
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
            state.read_engine = read_engine_used; // 🎯 Store which engine was used for reading
            // Initialize display order after loading streams
            state.initialize_display_order();
        }

        let process_button_clone = self.process_button.clone();
        let state_for_update = self.state.clone();
        let update_callback = move || {
            let state = state_for_update.borrow();
            let should_enable = state.is_ready_for_processing();
            process_button_clone.set_sensitive(should_enable);
        };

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

        // SRT label
        if let Some(ref srt_file) = state.srt_file {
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

        // External audio label
        if let Some(ref audio_file) = state.external_audio_file {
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

        let process_button_clone = self.process_button.clone();
        let state_for_update = self.state.clone();
        let update_callback = move || {
            let state = state_for_update.borrow();
            let should_enable = state.is_ready_for_processing();
            process_button_clone.set_sensitive(should_enable);
        };

        populate_streams_list(&self.streams_listbox, streams, self.state.clone(), update_callback);
        self.update_process_button();

        // Engine indicator
        update_engine_indicator_for_app(self);

        // Status
        self.status_label.set_text("Ready for processing");
    }

    /// Reset SRT state and UI when loading new video
    fn reset_srt_state(&mut self) {
        // Reset SRT state
        {
            let mut state = self.state.borrow_mut();
            state.srt_file = None;
            // Keep SRT operation mode if it was selected
            // but reset the file itself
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
        self.state.borrow_mut().srt_file = Some(file_path.clone());

        // 🎯 EXTERNAL SRT AUTO-CLEAR: Skini default+forced sa SVIH subtitle-ova
        {
            let mut state_ref = self.state.borrow_mut();
            let mut cleared_count = 0;

            for stream in &mut state_ref.streams {
                if stream.stream_type == "subtitle" {
                    let had_flags = stream.user_default || stream.user_forced;

                    // 🚫 CLEAR ALL disposition flags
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

        // Add SRT to stream list
        self.add_srt_to_stream_list(&filename);

        self.update_process_button();

        // Add SRT file to recent files
        ConfigManager::add_recent_file(file_path.clone());
        println!("📄 Added SRT file to recent: {}", file_path);

        // Start encoding detection
        println!("🔍 Starting encoding detection for SRT file...");
        let detection_result = detect_srt_encoding(&file_path);

        // Update UI with detection result
        self.update_encoding_ui_with_detection(detection_result);

        // 🎯 REFRESH UI to show cleared flags
        self.refresh_streams_list_ui();

        // Check for subtitle overlaps
        self.check_srt_overlaps(&file_path);

        println!("✅ SRT file set with EXTERNAL auto-clear of all subtitle dispositions");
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

    /// Add SRT as virtual stream to the list
    fn add_srt_to_stream_list(&mut self, filename: &str) {
        {
            let mut state = self.state.borrow_mut();
            state.add_srt_stream(filename);
        }

        // Refresh stream list UI
        self.refresh_streams_list_ui();
        println!("🆕 SRT '{}' added to stream list", filename);
    }

    /// Refresh stream list UI
    fn refresh_streams_list_ui(&self) {
        let state = self.state.borrow();
        let streams = state.streams.clone();
        let state_clone = self.state.clone();

        let process_button_clone = self.process_button.clone();
        let update_callback = move || {
            let state = state_clone.borrow();
            let should_enable = state.is_ready_for_processing();
            process_button_clone.set_sensitive(should_enable);
        };

        populate_streams_list(&self.streams_listbox, streams, self.state.clone(), update_callback);
        println!("🔄 Stream list UI refreshed");
    }

    /// Update SRT stream in list with new settings - FIXED VERSION
    pub fn update_srt_stream_in_list(&mut self) {
        // Step 1: Extract filename safely
        let srt_filename = {
            let state_ref = self.state.borrow();
            if let Some(srt_file) = &state_ref.srt_file {
                Some(get_filename_from_path(srt_file))
            } else {
                None
            }
        };

        // Step 2: Update stream if we have SRT file
        if let Some(filename) = srt_filename {
            {
                let mut state_ref = self.state.borrow_mut();
                state_ref.update_srt_stream(&filename);
            }

            // Step 3: Schedule UI refresh for next frame to avoid concurrent borrow
            let listbox_clone = self.streams_listbox.clone();
            let state_clone = self.state.clone();
            let process_button_clone = self.process_button.clone();

            glib::timeout_add_local(std::time::Duration::from_millis(1), move || {
                let state_ref = state_clone.borrow();
                let streams = state_ref.streams.clone();
                let state_for_callback = state_clone.clone();
                let state_for_populate = state_clone.clone();
                drop(state_ref); // Important: drop before calling callback

                // Clone for nested closure
                let process_button_for_callback = process_button_clone.clone();
                let update_callback = move || {
                    let state = state_for_callback.borrow();
                    let should_enable = state.is_ready_for_processing();
                    process_button_for_callback.set_sensitive(should_enable);
                };

                populate_streams_list(&listbox_clone, streams, state_for_populate, update_callback);
                println!("🔄 SRT stream updated in list (async)");

                glib::ControlFlow::Break
            });
        }
    }

    /// Update external audio stream in list with new settings
    pub fn update_external_audio_stream_in_list(&mut self) {
        // Step 1: Extract filename and codec safely
        let audio_info = {
            let state_ref = self.state.borrow();
            if let Some(audio_file) = &state_ref.external_audio_file {
                let filename = get_filename_from_path(audio_file);
                let codec = detect_audio_codec(audio_file);
                Some((filename, codec))
            } else {
                None
            }
        };

        // Return early if no audio file
        if audio_info.is_none() {
            return;
        }

        let (audio_filename, audio_codec) = audio_info.unwrap();

        // Step 2: Update stream if we have external audio file
        {
            let mut state_ref = self.state.borrow_mut();
            state_ref.update_external_audio_stream(&audio_filename, &audio_codec);
        }

        // Step 3: Schedule UI refresh for next frame to avoid concurrent borrow
        let listbox_clone = self.streams_listbox.clone();
        let state_clone = self.state.clone();
        let process_button_clone = self.process_button.clone();

        glib::timeout_add_local(std::time::Duration::from_millis(1), move || {
            let state_ref = state_clone.borrow();
            let streams = state_ref.streams.clone();
            let state_for_callback = state_clone.clone();
            let state_for_populate = state_clone.clone();
            drop(state_ref);

            let process_button_for_callback = process_button_clone.clone();
            let update_callback = move || {
                let state = state_for_callback.borrow();
                let should_enable = state.is_ready_for_processing();
                process_button_for_callback.set_sensitive(should_enable);
            };

            populate_streams_list(&listbox_clone, streams, state_for_populate, update_callback);
            println!("🔄 External audio stream updated in list (async)");

            glib::ControlFlow::Break
        });
    }

    // External audio file
    pub fn set_external_audio_file(&mut self, file_path: String) {
        let filename = get_filename_from_path(&file_path);

        // Detect codec from file extension
        let codec = detect_audio_codec(&file_path);

        self.external_audio_file_label.set_text(&format!("Audio: {}", filename));
        self.external_audio_file_label.remove_css_class("dim-label");
        self.external_audio_file_label.add_css_class("file-loaded");
        self.state.borrow_mut().external_audio_file = Some(file_path);

        // Add external audio to stream list
        self.add_external_audio_to_stream_list(&filename, &codec);

        self.update_process_button();
        println!("🎵 External audio file set: {}", filename);
    }

    /// Add external audio as virtual stream to the list
    fn add_external_audio_to_stream_list(&mut self, filename: &str, codec: &str) {
        {
            let mut state = self.state.borrow_mut();
            state.add_external_audio_stream(filename, codec);
        }

        // Refresh stream list UI
        self.refresh_streams_list_ui();
        println!("🆕 External audio '{}' added to stream list", filename);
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

        // Update dropdown selection
        let encoding_index = get_encoding_index_by_name(&detection_result.encoding);
        self.encoding_combo.set_selected(encoding_index);

        // Update state
        if let Ok(mut state) = self.state.try_borrow_mut() {
            state.srt_encoding = map_encoding_name_to_value(&detection_result.encoding).to_string();
            println!("💾 Updated state encoding: {}", state.srt_encoding);
        }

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
}

// 🎯 NOVA FUNKCIJA: Smart file detection - ISPRAVLJENA LOGIKA
fn detect_and_analyze_file(file_path: &str, processing_engine: &str) -> Result<(Vec<Stream>, Option<f64>, String), String> {
    println!("🔍 Analyzing file with engine preference: {}", processing_engine);

    match processing_engine {
        "mkvmerge" => {
            // 🎯 NOVA LOGIKA: MKVMerge pokušaj za SVE formate (ne samo MKV)
            if ConfigManager::is_engine_available("mkvmerge") {
                println!("🔍 Using MKVMerge JSON to analyze file (engine preference)");
                match analyze_with_mkvmerge_json(file_path) {
                    Ok((streams, duration)) => {
                        println!("✅ MKVMerge JSON analysis successful");
                        return Ok((streams, duration, "mkvmerge".to_string()));
                    }
                    Err(e) => {
                        println!("⚠️ MKVMerge analysis failed, falling back to FFmpeg: {}", e);
                    }
                }
            } else {
                println!("⚠️ MKVMerge not available, falling back to FFmpeg");
            }

            // Fallback to FFmpeg
            println!("🔍 Using FFmpeg to analyze file (fallback)");
            analyze_with_ffmpeg(file_path)
                .map(|(streams, duration)| (streams, duration, "ffmpeg".to_string()))
        }
        "ffmpeg" | _ => {
            // 🎯 NOVA LOGIKA: FFmpeg za sve (default)
            println!("🔍 Using FFmpeg to analyze file (engine preference)");
            analyze_with_ffmpeg(file_path)
                .map(|(streams, duration)| (streams, duration, "ffmpeg".to_string()))
        }
    }
}

// 🎯 NOVA FUNKCIJA: MKVMerge JSON file analysis - KOMPLETAN SA AUTO-SELECTION
fn analyze_with_mkvmerge_json(file_path: &str) -> Result<(Vec<Stream>, Option<f64>), String> {
    let output = Command::new("mkvmerge")
        .args(&["-J", file_path]) // JSON format
        .output()
        .map_err(|e| format!("MKVMerge JSON error: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("MKVMerge JSON failed: {}", stderr));
    }

    let output_str = String::from_utf8_lossy(&output.stdout);
    parse_mkvmerge_json(&output_str, file_path)
}

// 🎯 NOVA FUNKCIJA: Parse MKVMerge JSON output
fn parse_mkvmerge_json(json_str: &str, file_path: &str) -> Result<(Vec<Stream>, Option<f64>), String> {
    let json: serde_json::Value = serde_json::from_str(json_str)
        .map_err(|e| format!("JSON parse error: {}", e))?;

    let mut streams = Vec::new();
    let mut stream_index = 0;

    // Parse tracks
    if let Some(tracks_array) = json["tracks"].as_array() {
        for track in tracks_array {
            if let Some(stream) = parse_mkvmerge_json_track(track, stream_index) {
                streams.push(stream);
                stream_index += 1;
            }
        }
    }

    // Parse chapters (if present)
    let mut chapter_count = 0;
    if let Some(chapters_array) = json["chapters"].as_array() {
    // MKVMerge JSON format ima "num_entries" unutar svakog chapter objekta
    for chapter_object in chapters_array {
        if let Some(num_entries) = chapter_object["num_entries"].as_u64() {
            chapter_count += num_entries as usize;
            println!("📖 Found chapter section with {} entries", num_entries);
        }
    }
}

    // Add chapters if present - automatski selektovan
    if chapter_count > 0 {
        let mut chapter_stream = Stream::new(
            stream_index,
            "attachment".to_string(),
            "chapters".to_string(),
            Some("Unknown".to_string()),
            Some(format!("{} chapters", chapter_count)),
            false,
            false,
        );
        chapter_stream.selected = true;
        streams.push(chapter_stream);
        println!("📖 Auto-selected {} chapters", chapter_count);
    }

    // Try to get duration from container (fallback)
    let duration = json["container"]["properties"]["duration"]
        .as_i64()
        .map(|d| d as f64 / 1_000_000_000.0); // nanoseconds to seconds

    if let Some(dur) = duration {
        println!("📏 MKVMerge duration: {:.2}s ({:.2}min)", dur, dur / 60.0);
    } else {
        println!("⚠️ MKVMerge could not determine duration - will try ffprobe fallback");
        // FALLBACK: pokušaj sa ffprobe
        let ffmpeg_duration = get_duration_with_ffprobe(file_path)?;
        if let Some(d) = ffmpeg_duration {
            println!("📏 FFprobe fallback duration: {:.2}s ({:.2}min)", d, d / 60.0);
            return Ok((streams, Some(d)));
        }
    }

    println!("🎯 MKVMerge JSON found {} streams", streams.len());
    Ok((streams, duration))
}

// 🎯 NOVA FUNKCIJA: Parse individual MKVMerge JSON track - SA AUTO-SELECTION
fn parse_mkvmerge_json_track(track: &serde_json::Value, index: usize) -> Option<Stream> {
    let track_type = track["type"].as_str()?;
    let codec = track["codec"].as_str().unwrap_or("unknown");

    // Extract properties
    let properties = &track["properties"];
    let language = properties["language"].as_str().unwrap_or("Unknown");
    let track_name = properties["track_name"].as_str();
    let default_track = properties["default_track"].as_bool().unwrap_or(false);
    let forced_track = properties["forced_track"].as_bool().unwrap_or(false);

    // Map MKVMerge type to our stream type
    let stream_type = match track_type {
        "video" => "video",
        "audio" => "audio",
        "subtitles" => "subtitle",
        _ => track_type,
    };

    // Create title (use track_name if available, otherwise default)
    let title = track_name
        .map(|name| name.to_string())
        .unwrap_or_else(|| "No title".to_string());

    // 🎯 NOVO: Auto-select logiku - ISTA kao u FFmpeg!
    let should_select = should_auto_select_stream(
        stream_type,
        language,
        &title,
        default_track
    );

    let mut stream = Stream::new(
        index,
        stream_type.to_string(),
        codec.to_string(),
        Some(language.to_string()),
        Some(title.clone()),
        default_track,
        forced_track,
    );

    // 🎯 NOVO: Apply auto-selection
    stream.selected = should_select;

    if should_select {
        println!("✅ MKVMerge auto-selected: {} - {} ({})", stream_type, language, title);
    }

    Some(stream)
}

// 🎯 NOVA FUNKCIJA: Fallback duration sa ffprobe
fn get_duration_with_ffprobe(file_path: &str) -> Result<Option<f64>, String> {
    let output = Command::new("ffprobe")
        .args(&["-v", "quiet", "-show_format", file_path])
        .output()
        .map_err(|e| format!("FFprobe fallback error: {}", e))?;

    if output.status.success() {
        let output_str = String::from_utf8_lossy(&output.stdout);
        Ok(crate::processing::streams::parse_duration_from_ffprobe(&output_str))
    } else {
        Ok(None)
    }
}

// 🎯 Auto-selection logic (shared between FFmpeg and MKVMerge)
fn should_auto_select_stream(
    stream_type: &str,
    language: &str,
    title: &str,
    is_default: bool
) -> bool {
    match stream_type {
        "video" => {
            // 🔧 ISPRAVKA: Video streamovi se UVEK selektuju
            true
        }
        "audio" => {
            // Audio streamovi - selektuj default ili English (ali ne commentary)
            if is_default {
                true
            } else if is_english_language(language) && !is_commentary_title(title) {
                println!("🇬🇧 Auto-selecting English audio: {} ({})", language, title);
                true
            } else {
                false
            }
        }
        "subtitle" => {
            // Subtitle streamovi - prioritizuj srpski/hrvatski, zatim engleski (ali ne commentary)
            if is_serbian_or_croatian_language(language) {
                println!("🇷🇸🇭🇷 Auto-selecting subtitle: {} ({})", language, title);
                true
            } else if is_english_language(language) && !is_commentary_title(title) {
                println!("🇬🇧 Auto-selecting English subtitle: {} ({})", language, title);
                true
            } else {
                false
            }
        }
        _ => is_default  // Ostali streamovi - samo default
    }
}

/// Proverava da li je language srpski ili hrvatski
fn is_serbian_or_croatian_language(language: &str) -> bool {
    let lang_lower = language.to_lowercase();
    // Srpski: srp, ser, sr
    // Hrvatski: hrv, cro, hr
    matches!(lang_lower.as_str(),
        "srp" | "ser" | "sr" | "serbian" |
        "hrv" | "cro" | "hr" | "croatian"
    )
}

/// Proverava da li je language engleski
fn is_english_language(language: &str) -> bool {
    let lang_lower = language.to_lowercase();
    matches!(lang_lower.as_str(),
        "eng" | "en" | "english"
    )
}

/// Proverava da li title sadrži "commentary"
fn is_commentary_title(title: &str) -> bool {
    let title_lower = title.to_lowercase();
    title_lower.contains("commentary") || title_lower.contains("comment")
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
    let state_ref = app.state.borrow();
    let current_engine = &state_ref.processing_engine;
    let read_engine = &state_ref.read_engine;

    // Update label text and CSS class
    match current_engine.as_str() {
        "ffmpeg" => {
            app.engine_indicator_label.set_text("FFmpeg");
            app.engine_indicator_label.remove_css_class("engine-mkvmerge");
            app.engine_indicator_label.add_css_class("engine-ffmpeg");
        }
        "mkvmerge" => {
            app.engine_indicator_label.set_text("MKVMerge");
            app.engine_indicator_label.remove_css_class("engine-ffmpeg");
            app.engine_indicator_label.add_css_class("engine-mkvmerge");
        }
        _ => {
            app.engine_indicator_label.set_text("Unknown");
        }
    }

    // 🎯 Comprehensive tooltip
    let tooltip_text = format!(
        "File Analysis: {}\nProcessing: {}\n\n{}\n\nClick Settings to change engine",
        match read_engine.as_str() {
            "mkvmerge" => "MKVMerge (optimal for MKV)",
            "ffmpeg" => "FFmpeg (universal support)",
            _ => "Unknown"
        },
        match current_engine.as_str() {
            "ffmpeg" => "FFmpeg",
            "mkvmerge" => "MKVMerge",
            _ => "Unknown"
        },
        match current_engine.as_str() {
            "ffmpeg" => "• Universal format support\n• Advanced audio features\n• All operations supported",
            "mkvmerge" => "• Optimized for MKV files\n• Better metadata handling\n• Smaller output files",
            _ => "• Unknown engine capabilities"
        }
    );

    app.engine_indicator_label.set_tooltip_text(Some(&tooltip_text));

    println!("🔧 Engine indicator updated: read={}, process={}", read_engine, current_engine);
}

/// Maps encoding name to dropdown index based on saved order
fn get_encoding_index_by_name(encoding_name: &str) -> u32 {
    let saved_order = ConfigManager::load_encoding_order();

    // Map detection result to display names
    let display_name = match encoding_name {
        "cp1250" => "CP1250 (Windows-1250)",
        "utf-8" => "UTF-8 (recommended)",
        "iso8859-1" => "ISO-8859-1 (Latin-1)",
        "iso8859-2" => "ISO-8859-2 (Latin-2)",
        "cp1251" => "CP1251 (Windows Cyrillic)",
        "cp1252" => "CP1252 (Windows Latin)",
        _ => "CP1250 (Windows-1250)", // fallback
    };

    // Find index in saved order
    saved_order.iter()
        .position(|item| item == display_name)
        .map(|pos| pos as u32)
        .unwrap_or(0) // fallback to first item
}

/// Maps encoding name to internal value used by FFmpeg
fn map_encoding_name_to_value(encoding_name: &str) -> &'static str {
    match encoding_name {
        "cp1250" => "cp1250",
        "utf-8" => "utf-8",
        "iso8859-1" => "iso8859-1",
        "iso8859-2" => "iso8859-2",
        "cp1251" => "cp1251",
        "cp1252" => "cp1252",
        _ => "cp1250", // fallback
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
