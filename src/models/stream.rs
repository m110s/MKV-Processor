#[derive(Debug, Clone)]
pub struct Stream {
    pub index: usize,
    pub stream_type: String,
    pub codec: String,
    pub language: Option<String>,
    pub title: Option<String>,
    pub selected: bool,
    pub is_default: bool,
    pub is_forced: bool,
    pub user_default: bool,
    pub user_forced: bool,
    // Dodaj nova polja za detaljne informacije
    pub bitrate: Option<String>,      // "192 kb/s"
    pub width: Option<u32>,           // 1920
    pub height: Option<u32>,          // 1080
    pub frame_rate: Option<String>,   // "23.976 fps"
    pub sample_rate: Option<String>,  // "48000 Hz"
    pub channels: Option<String>,     // "5.1"
    pub duration: Option<f64>,        // video dutation
}

impl Stream {
    pub fn new(
        index: usize,
        stream_type: String,
        codec: String,
        language: Option<String>,
        title: Option<String>,
        is_default: bool,
        is_forced: bool,
    ) -> Self {
        Self {
            index,
            stream_type,
            codec,
            language,
            title,
            selected: is_default, // Initially select if it's default
            is_default,
            is_forced,
            user_default: is_default,
            user_forced: is_forced,
            // Default values za nova polja
            bitrate: None,
            width: None,
            height: None,
            frame_rate: None,
            sample_rate: None,
            channels: None,
            duration: None,
        }
    }

    /// Returns true if this stream is a mappable media stream (not attachment/cover art)
    pub fn is_mappable(&self) -> bool {
        !matches!(self.stream_type.as_str(), "attachment" | "cover_art")
    }

    /// NOVO: Create external SRT stream
    pub fn new_srt_external(
        index: usize,
        filename: &str,
        language: &str,
        language_title: &str,
        is_default: bool,
        is_forced: bool,
    ) -> Self {
        Self {
            index,
            stream_type: "srt_external".to_string(),
            codec: "srt".to_string(),
            language: Some(language.to_string()),
            title: Some(format!("SRT: {} ({})", filename, language_title)),
            selected: true, // SRT is always selected when added
            is_default,
            is_forced,
            user_default: is_default,
            user_forced: is_forced,
            // Default values za nova polja
            bitrate: None,
            width: None,
            height: None,
            frame_rate: None,
            sample_rate: None,
            channels: None,
            duration: None,
        }
    }
    pub fn new_external_audio(
        index: usize,
        filename: &str,
        codec: &str,
        language: &str,
        language_title: &str,
        is_default: bool,
        is_forced: bool,
    ) -> Self {
        Self {
            index,
            stream_type: "audio_external".to_string(),
            codec: codec.to_string(),
            language: Some(language.to_string()),
            title: Some(format!("External: {} ({})", filename, language_title)),
            selected: true, // External audio is always selected when added
            is_default,
            is_forced,
            user_default: is_default,
            user_forced: is_forced,
            // Default values
            bitrate: None,
            width: None,
            height: None,
            frame_rate: None,
            sample_rate: None,
            channels: None,
            duration: None,
        }
    }
}


/// Format stream type for display
pub fn format_stream_type(stream_type: &str) -> &str {
    match stream_type {
        "video" => "Video",
        "audio" => "Audio",
        "subtitle" => "Subtitle",
        "attachment" => "Chapters",
        "cover_art" => "Cover Art",
        "srt_external" => "SRT", // NOVO: External SRT type
        "audio_external" => "Audio (Ext)", // NOVO: External Audio type
        _ => stream_type,
    }
}

/// Format language for display
pub fn format_language(language: &str) -> String {
    match language {
        lang if lang.contains("eng") || lang.contains("en") => "English".to_string(),
        lang if lang.contains("srp") || lang.contains("sr") => "Serbian".to_string(),
        "Unknown" => "Unknown".to_string(),
        _ => language.to_string(),
    }
}
