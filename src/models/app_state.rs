use super::Stream;

#[derive(Debug, Clone)]
pub struct AppState {
    pub input_file: Option<String>,
    pub input_format: String,
    pub streams: Vec<Stream>,
    pub info_tab_needs_refresh: bool,
    pub streams_display_order: Vec<usize>, // User-defined display order for DnD
    pub video_duration: Option<f64>, // Video duration in seconds for progress calculation
    pub operation: String,  // "remux" | "embed_srt" | "advanced"
    pub output_location_mode: String,
    pub custom_output_path: Option<String>,

    // Rename panel folder mode: "sidebar" | "video" | "custom"
    pub rename_folder_mode: String,
    pub rename_custom_folder: Option<String>,
    pub mkv_title: String,
    pub mkv_title_custom: bool,

    // 🎯 Engine Management
    pub processing_engine: String, // "ffmpeg" | "mkvmerge" - for output processing

    // External stream index counter (starts at 200, increments)
    pub next_external_index: usize,

    // Currently selected external stream index (for UI editing)
    pub selected_external_index: Option<usize>,

    // Default settings for NEW external streams (UI defaults)
    pub srt_encoding: String,
    pub srt_language: String,
    pub srt_language_title: String,
    pub srt_default: bool,
    pub srt_forced: bool,
    pub external_audio_language: String,
    pub external_audio_language_title: String,
    pub external_audio_default: bool,
    pub external_audio_forced: bool,
    pub external_audio_volume: f32,
    pub external_audio_quality: String,
    pub external_audio_format: String,
    pub external_audio_delay: i32,

    pub options: ProcessingOptions,

    #[allow(dead_code)]
    pub extract_mode: bool,
    pub clipboard_file_path: Option<String>,
    pub clipboard_operation: ClipboardOperation,
}

/// Podešavanja koja utiču na komandu obrade. Osvežavaju se iz Preferences pri
/// svakom pokretanju posla (`start_job`), pa i queue koristi trenutna podešavanja.
#[derive(Debug, Clone)]
pub struct ProcessingOptions {
    pub output_name_pattern: String,
    pub clear_video_track_name: bool,
    pub fallback_default_audio: bool,
}

impl Default for ProcessingOptions {
    fn default() -> Self {
        Self {
            output_name_pattern: crate::settings::DEFAULT_OUTPUT_NAME_PATTERN.to_string(),
            clear_video_track_name: true,
            fallback_default_audio: true,
        }
    }
}

impl ProcessingOptions {
    pub fn from_settings() -> Self {
        let s = crate::settings::get();
        Self {
            output_name_pattern: s.output_name_pattern,
            clear_video_track_name: s.clear_video_track_name,
            fallback_default_audio: s.fallback_default_audio,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClipboardOperation {
    None,
    Copy,
    Cut,
}

impl Default for AppState {
    fn default() -> Self {
        // Podrazumevani jezik/encoding za NOVE eksterne stream-ove = prvi u listi
        // iz Preferences (isti redosled kao u padajućem meniju)
        let cfg = crate::settings::get();
        let srt_language = cfg.default_language();
        let audio_language = cfg.default_language();
        Self {
            input_file: None,
            input_format: "mkv".to_string(),
            streams: Vec::new(),
            info_tab_needs_refresh: false,
            streams_display_order: Vec::new(),
            video_duration: None,
            operation: "remux".to_string(),
            output_location_mode: "same_as_source".to_string(),
            custom_output_path: None,

            rename_folder_mode: "sidebar".to_string(),
            rename_custom_folder: None,
            mkv_title: String::new(),
            mkv_title_custom: false,

            processing_engine: "ffmpeg".to_string(),

            next_external_index: 200,
            selected_external_index: None,

            // Default settings for new external streams
            srt_encoding: cfg.default_subtitle_encoding(),
            srt_language_title: crate::catalog::language_name(&srt_language),
            srt_language,
            srt_default: cfg.srt_default,
            srt_forced: cfg.srt_forced,
            external_audio_language_title: crate::catalog::language_name(&audio_language),
            external_audio_language: audio_language,
            external_audio_default: cfg.external_audio_default,
            external_audio_forced: false,
            external_audio_volume: 1.0,
            external_audio_quality: "copy".to_string(),
            external_audio_format: "copy".to_string(),
            external_audio_delay: 0,

            options: ProcessingOptions::from_settings(),
            extract_mode: false,
            clipboard_file_path: None,
            clipboard_operation: ClipboardOperation::None,
        }
    }
}

impl AppState {
    /// Get streams in user-defined display order
    pub fn get_streams_in_display_order(&self) -> Vec<&Stream> {
        self.streams_display_order.iter()
            .filter_map(|&index| self.streams.get(index))
            .collect()
    }

    /// Initialize display order with natural order (0, 1, 2, ...)
    pub fn initialize_display_order(&mut self) {
        self.streams_display_order = (0..self.streams.len()).collect();
        println!("🔄 Initialized display order: {:?}", self.streams_display_order);
    }

    /// Move stream from one position to another in display order
    pub fn move_stream_in_display_order(&mut self, from_pos: usize, to_pos: usize) {
        if from_pos < self.streams_display_order.len() && to_pos < self.streams_display_order.len() {
            let moved_index = self.streams_display_order.remove(from_pos);
            self.streams_display_order.insert(to_pos, moved_index);
            println!("🔄 Moved stream from position {} to {} in display order", from_pos, to_pos);
            println!("🔄 New display order: {:?}", self.streams_display_order);
        }
    }

    /// Allocate next external stream index (200, 201, 202, ...)
    fn next_external_idx(&mut self) -> usize {
        let idx = self.next_external_index;
        self.next_external_index += 1;
        idx
    }

    /// Add SRT as virtual stream (additive — supports multiple SRT streams)
    pub fn add_srt_stream(&mut self, filename: &str, file_path: &str) -> usize {
        let idx = self.next_external_idx();

        let srt_stream = Stream::new_srt_external(
            idx,
            filename,
            file_path,
            &self.srt_language,
            &self.srt_language_title,
            &self.srt_encoding,
            self.srt_default,
            self.srt_forced,
        );

        self.streams.push(srt_stream);
        let vec_index = self.streams.len() - 1;

        // Find first subtitle position in display order
        let first_subtitle_pos = self.streams_display_order.iter()
            .position(|&i| {
                self.streams.get(i)
                    .map(|s| s.stream_type == "subtitle")
                    .unwrap_or(false)
            })
            .unwrap_or(self.streams_display_order.len());

        self.streams_display_order.insert(first_subtitle_pos, vec_index);
        self.selected_external_index = Some(idx);

        println!("🆕 Added SRT '{}' (index {}) at display position {}", filename, idx, first_subtitle_pos);
        idx
    }

    /// Update an external stream's settings by its stream index
    pub fn update_external_stream_settings(&mut self, stream_index: usize,
        language: Option<&str>, language_title: Option<&str>,
        encoding: Option<&str>, volume: Option<f32>,
        quality: Option<&str>, format: Option<&str>, delay: Option<i32>,
    ) {
        if let Some(stream) = self.streams.iter_mut().find(|s| s.index == stream_index) {
            if let Some(lang) = language {
                stream.external_language = Some(lang.to_string());
                stream.language = Some(lang.to_string());
            }
            if let Some(lt) = language_title {
                stream.external_language_title = Some(lt.to_string());
                // Update display title
                let fname = stream.external_file.as_deref().unwrap_or("").to_string();
                let fname = crate::utils::get_filename_from_path(&fname);
                match stream.stream_type.as_str() {
                    "srt_external" => stream.title = Some(format!("SRT: {} ({})", fname, lt)),
                    "audio_external" => stream.title = Some(format!("External: {} ({})", fname, lt)),
                    _ => {}
                }
            }
            if let Some(enc) = encoding {
                stream.external_encoding = Some(enc.to_string());
            }
            if let Some(vol) = volume {
                stream.external_volume = Some(vol);
            }
            if let Some(q) = quality {
                stream.external_quality = Some(q.to_string());
            }
            if let Some(f) = format {
                stream.external_format = Some(f.to_string());
            }
            if let Some(d) = delay {
                stream.external_delay = Some(d);
            }
            println!("🔄 Updated external stream {} settings", stream_index);
        }
    }

    /// Add external audio as virtual stream (additive — supports multiple)
    pub fn add_external_audio_stream(&mut self, filename: &str, file_path: &str, codec: &str) -> usize {
        let idx = self.next_external_idx();

        let audio_stream = Stream::new_external_audio(
            idx,
            filename,
            file_path,
            codec,
            &self.external_audio_language,
            &self.external_audio_language_title,
            self.external_audio_volume,
            &self.external_audio_quality,
            &self.external_audio_format,
            self.external_audio_delay,
            self.external_audio_default,
            self.external_audio_forced,
        );

        self.streams.push(audio_stream);
        let vec_index = self.streams.len() - 1;

        // Find last audio position in display order
        let last_audio_pos = self.streams_display_order.iter()
            .rposition(|&i| {
                self.streams.get(i)
                    .map(|s| s.stream_type == "audio" || s.stream_type == "audio_external")
                    .unwrap_or(false)
            })
            .map(|pos| pos + 1)
            .unwrap_or(self.streams_display_order.len());

        self.streams_display_order.insert(last_audio_pos, vec_index);
        self.selected_external_index = Some(idx);

        println!("🆕 Added external audio '{}' (index {}) at display position {}", filename, idx, last_audio_pos);
        idx
    }

    /// Remove a specific external stream by its stream index
    pub fn remove_external_stream_by_index(&mut self, stream_index: usize) {
        if let Some(pos) = self.streams.iter().position(|s| s.index == stream_index) {
            let stream_type = self.streams[pos].stream_type.clone();
            self.streams.remove(pos);
            self.streams_display_order.retain(|&idx| idx != pos);
            for idx in &mut self.streams_display_order {
                if *idx > pos {
                    *idx -= 1;
                }
            }
            // Clear selection if we removed the selected stream
            if self.selected_external_index == Some(stream_index) {
                self.selected_external_index = None;
            }
            println!("🗑️ Removed external stream {} ({})", stream_index, stream_type);
        }
    }

    /// Remove an external stream by stream type (backward compat — removes first match)
    #[allow(dead_code)]
    pub fn remove_external_stream(&mut self, stream_type: &str) {
        if let Some(stream_index) = self.streams.iter()
            .find(|s| s.stream_type == stream_type)
            .map(|s| s.index)
        {
            self.remove_external_stream_by_index(stream_index);
        }
    }

    /// Get all external SRT file paths (for processing)
    #[allow(dead_code)]
    pub fn get_srt_files(&self) -> Vec<(&Stream, &str)> {
        self.streams.iter()
            .filter(|s| s.stream_type == "srt_external" && s.selected)
            .filter_map(|s| s.external_file.as_deref().map(|f| (s, f)))
            .collect()
    }

    /// Get all external audio file paths (for processing)
    #[allow(dead_code)]
    pub fn get_external_audio_files(&self) -> Vec<(&Stream, &str)> {
        self.streams.iter()
            .filter(|s| s.stream_type == "audio_external" && s.selected)
            .filter_map(|s| s.external_file.as_deref().map(|f| (s, f)))
            .collect()
    }

    /// Check if any SRT external stream exists
    pub fn has_srt_external(&self) -> bool {
        self.streams.iter().any(|s| s.stream_type == "srt_external")
    }

    /// Check if any external audio stream exists
    pub fn has_external_audio(&self) -> bool {
        self.streams.iter().any(|s| s.stream_type == "audio_external")
    }

    /// Get first SRT file path (backward compat for embed_srt mode)
    pub fn get_first_srt_file(&self) -> Option<&str> {
        self.streams.iter()
            .find(|s| s.stream_type == "srt_external" && s.selected)
            .and_then(|s| s.external_file.as_deref())
    }

    /// Get first external audio file path (backward compat)
    pub fn get_first_external_audio_file(&self) -> Option<&str> {
        self.streams.iter()
            .find(|s| s.stream_type == "audio_external" && s.selected)
            .and_then(|s| s.external_file.as_deref())
    }

    /// Check if the app state is ready for processing
    pub fn is_ready_for_processing(&self) -> bool {
        let has_input = self.input_file.is_some();
        let selected_streams: Vec<_> = self.streams.iter().filter(|s| s.selected).collect();
        let has_streams = !selected_streams.is_empty();

        match self.operation.as_str() {
            "embed_srt" => {
                has_input && has_streams && self.has_srt_external()
            }
            _ => {
                has_input && has_streams
            }
        }
    }

    /// 🎯 Get display name for processing engine
    pub fn get_engine_display_name(&self) -> &str {
        match self.processing_engine.as_str() {
            "ffmpeg" => "FFmpeg",
            "mkvmerge" => "MKVMerge",
            _ => "Unknown",
        }
    }

    /// Reset state to default values
    pub fn reset(&mut self) {
        let processing_engine = self.processing_engine.clone(); // Keep processing engine setting
        *self = Self::default();
        self.processing_engine = processing_engine; // Restore processing engine
    }
}
