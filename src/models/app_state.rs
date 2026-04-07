use super::Stream;

#[derive(Debug, Clone)]
pub struct AppState {
    pub input_file: Option<String>,
    pub input_format: String,
    pub streams: Vec<Stream>,
    pub info_tab_needs_refresh: bool,
    pub streams_display_order: Vec<usize>, // User-defined display order for DnD
    pub video_duration: Option<f64>, // Video duration in seconds for progress calculation
    pub srt_file: Option<String>,
    pub srt_encoding: String,
    pub operation: String,  // "remux" | "embed_srt" | "advanced"
    pub srt_language: String,
    pub srt_language_title: String,
    pub srt_default: bool,
    pub srt_forced: bool,
    pub output_location_mode: String,
    pub custom_output_path: Option<String>,
    pub mkv_title: String,
    pub mkv_title_custom: bool,

    // 🎯 Engine Management
    pub processing_engine: String, // "ffmpeg" | "mkvmerge" - for output processing
    pub read_engine: String,       // "ffmpeg" | "mkvmerge" - which analyzed the file

    // Advanced opcije
    pub external_audio_file: Option<String>,
    pub external_audio_language: String,
    pub external_audio_language_title: String,
    pub external_audio_default: bool,
    pub external_audio_forced: bool,
    pub external_audio_volume: f32,
    pub external_audio_quality: String,
    pub external_audio_format: String,
    pub external_audio_delay: i32,
    #[allow(dead_code)]
    pub extract_mode: bool, // Da li je extract mode aktivan
    pub clipboard_file_path: Option<String>,
    pub clipboard_operation: ClipboardOperation, // Copy ili Cut
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClipboardOperation {
    None,
    Copy,
    Cut,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            input_file: None,
            input_format: "mkv".to_string(),
            streams: Vec::new(),
            info_tab_needs_refresh: false,
            streams_display_order: Vec::new(),
            video_duration: None,
            srt_file: None,
            srt_encoding: "cp1250".to_string(),
            operation: "remux".to_string(),
            srt_language: "srp".to_string(),
            srt_language_title: "Serbian".to_string(),
            srt_default: true,
            srt_forced: true,
            output_location_mode: "same_as_source".to_string(),
            custom_output_path: None,
            mkv_title: String::new(),
            mkv_title_custom: false,

            // 🎯 Default engines
            processing_engine: "ffmpeg".to_string(),
            read_engine: "ffmpeg".to_string(),

            // Default vrednosti za advanced opcije
            external_audio_file: None,
            external_audio_language: "srp".to_string(),
            external_audio_language_title: "Serbian".to_string(),
            external_audio_default: true,
            external_audio_forced: false,
            external_audio_volume: 1.0,
            external_audio_quality: "copy".to_string(),
            external_audio_format: "copy".to_string(),
            external_audio_delay: 0,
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

    /// Add SRT as virtual stream at first subtitle position
    pub fn add_srt_stream(&mut self, filename: &str) {
        // Remove existing SRT stream if present
        if let Some(srt_pos) = self.streams.iter().position(|s| s.stream_type == "srt_external") {
            self.streams.remove(srt_pos);
            // Remove from display order
            self.streams_display_order.retain(|&idx| idx != srt_pos);
            // Adjust indices in display order
            for idx in &mut self.streams_display_order {
                if *idx > srt_pos {
                    *idx -= 1;
                }
            }
        }

        // Create new SRT stream
        let srt_stream = Stream::new_srt_external(
            999, // Special index for SRT
            filename,
            &self.srt_language,
            &self.srt_language_title,
            self.srt_default,
            self.srt_forced,
        );

        self.streams.push(srt_stream);
        let srt_index = self.streams.len() - 1;

        // Find first subtitle position in display order
        let first_subtitle_pos = self.streams_display_order.iter()
            .position(|&idx| {
                if let Some(stream) = self.streams.get(idx) {
                    stream.stream_type == "subtitle"
                } else {
                    false
                }
            })
            .unwrap_or(self.streams_display_order.len());

        // Insert SRT at first subtitle position
        self.streams_display_order.insert(first_subtitle_pos, srt_index);

        println!("🆕 Added SRT '{}' as first subtitle at display position {}", filename, first_subtitle_pos);
    }

    /// Update existing SRT stream with new settings
    pub fn update_srt_stream(&mut self, filename: &str) {
        if let Some(srt_stream) = self.streams.iter_mut()
            .find(|s| s.stream_type == "srt_external") {

            srt_stream.language = Some(self.srt_language.clone());
            srt_stream.title = Some(format!("SRT: {} ({})", filename, self.srt_language_title));
            srt_stream.user_default = self.srt_default;
            srt_stream.user_forced = self.srt_forced;
            srt_stream.is_default = self.srt_default;
            srt_stream.is_forced = self.srt_forced;

            println!("🔄 Updated SRT stream: {} ({})", filename, self.srt_language_title);
        }
    }

    /// Add external audio as a virtual stream to the list
    pub fn add_external_audio_stream(&mut self, filename: &str, codec: &str) {
        // Remove existing external audio stream if present
        if let Some(audio_pos) = self.streams.iter().position(|s| s.stream_type == "audio_external") {
            self.streams.remove(audio_pos);
            // Remove from display order
            self.streams_display_order.retain(|&idx| idx != audio_pos);
            // Adjust indices in display order
            for idx in &mut self.streams_display_order {
                if *idx > audio_pos {
                    *idx -= 1;
                }
            }
        }

        // Create new external audio stream
        let audio_stream = Stream::new_external_audio(
            998, // Special index for external audio
            filename,
            codec,
            &self.external_audio_language,
            &self.external_audio_language_title,
            self.external_audio_default,
            self.external_audio_forced,
        );

        self.streams.push(audio_stream);
        let audio_index = self.streams.len() - 1;

        // Find last audio position in display order
        let last_audio_pos = self.streams_display_order.iter()
            .rposition(|&idx| {
                if let Some(stream) = self.streams.get(idx) {
                    stream.stream_type == "audio"
                } else {
                    false
                }
            })
            .map(|pos| pos + 1) // Insert after last audio
            .unwrap_or(self.streams_display_order.len());

        // Insert external audio after last audio stream
        self.streams_display_order.insert(last_audio_pos, audio_index);

        println!("🆕 Added external audio '{}' after last audio at display position {}", filename, last_audio_pos);
    }

    /// Update existing external audio stream with new settings
    pub fn update_external_audio_stream(&mut self, filename: &str, codec: &str) {
        if let Some(audio_stream) = self.streams.iter_mut()
            .find(|s| s.stream_type == "audio_external") {

            audio_stream.codec = codec.to_string();
            audio_stream.language = Some(self.external_audio_language.clone());
            audio_stream.title = Some(format!("External: {} ({})", filename, self.external_audio_language_title));
            audio_stream.user_default = self.external_audio_default;
            audio_stream.user_forced = self.external_audio_forced;
            audio_stream.is_default = self.external_audio_default;
            audio_stream.is_forced = self.external_audio_forced;

            println!("🔄 Updated external audio stream: {} ({})", filename, self.external_audio_language_title);
        }
    }

    /// Remove an external stream (srt_external or audio_external) by stream type
    pub fn remove_external_stream(&mut self, stream_type: &str) {
        if let Some(pos) = self.streams.iter().position(|s| s.stream_type == stream_type) {
            self.streams.remove(pos);
            self.streams_display_order.retain(|&idx| idx != pos);
            for idx in &mut self.streams_display_order {
                if *idx > pos {
                    *idx -= 1;
                }
            }
            println!("🗑️ Removed external stream: {}", stream_type);

            // Reset related state
            match stream_type {
                "srt_external" => {
                    self.srt_file = None;
                }
                "audio_external" => {
                    self.external_audio_file = None;
                }
                _ => {}
            }
        }
    }

    /// Check if the app state is ready for processing
    pub fn is_ready_for_processing(&self) -> bool {
        let has_input = self.input_file.is_some();
        let selected_streams: Vec<_> = self.streams.iter().filter(|s| s.selected).collect();
        let has_streams = !selected_streams.is_empty();

        match self.operation.as_str() {
            "embed_srt" => {
                has_input && has_streams && self.srt_file.is_some()
            }
            "advanced" => {
                // 🎯 Advanced mode not yet supported for MKVMerge
                if self.processing_engine == "mkvmerge" {
                    false // Disable advanced for MKVMerge for now
                } else {
                    has_input && has_streams
                }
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

    /// 🎯 Check if current engine supports the selected operation
    pub fn is_operation_supported(&self) -> bool {
        match (self.processing_engine.as_str(), self.operation.as_str()) {
            ("ffmpeg", _) => true, // FFmpeg supports all operations
            ("mkvmerge", "remux") => true,
            ("mkvmerge", "embed_srt") => true,
            ("mkvmerge", "advanced") => false, // Not yet implemented
            _ => false,
        }
    }

    /// Reset state to default values
    pub fn reset(&mut self) {
        let processing_engine = self.processing_engine.clone(); // Keep processing engine setting
        *self = Self::default();
        self.processing_engine = processing_engine; // Restore processing engine
        self.read_engine = "ffmpeg".to_string(); // Reset read engine to default
    }
}
