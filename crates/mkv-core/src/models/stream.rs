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
    pub duration: Option<f64>,        // video duration

    // Per-stream settings for external streams
    pub external_file: Option<String>,        // Path to external file (SRT or audio)
    pub external_encoding: Option<String>,    // SRT encoding (e.g. "cp1250")
    pub external_language: Option<String>,    // Language code (e.g. "srp")
    pub external_language_title: Option<String>, // Language display name (e.g. "Serbian")
    pub external_volume: Option<f32>,         // Audio volume (1.0 = 100%)
    pub external_quality: Option<String>,     // Audio quality (e.g. "320k", "copy")
    pub external_format: Option<String>,      // Audio format (e.g. "aac", "copy")
    pub external_delay: Option<i32>,          // Audio delay in ms

    // Izmene trake u panelu ispod tabele (None = bez izmene). Za ugrađene trake
    // jezik i naslov važe umesto onih iz izvora; za eksterne naslov važi umesto
    // naziva jezika (jezik eksterne trake je `external_language`).
    pub user_language: Option<String>,        // BCP 47 tag
    pub user_title: Option<String>,           // Some("") = bez naslova
    /// Ugrađen tekstualni titl: kodna strana kojom je stvarno pisan (npr. "cp1250")
    /// — pri obradi se pretvara u UTF-8. None = kopira se kakav jeste.
    pub user_charset: Option<String>,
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
            // External stream settings (not used for regular streams)
            external_file: None,
            external_encoding: None,
            external_language: None,
            external_language_title: None,
            external_volume: None,
            external_quality: None,
            external_format: None,
            external_delay: None,
            user_language: None,
            user_title: None,
            user_charset: None,
        }
    }

    /// Media traka (video/audio/titl, uključujući eksterne) — mapira se kao track.
    /// Attachment-i, cover art, chapters i data stream-ovi se obrađuju posebno.
    pub fn is_mappable(&self) -> bool {
        !matches!(self.stream_type.as_str(), "attachment" | "cover_art" | "chapters" | "data")
    }

    /// Create external SRT stream with per-stream settings
    pub fn new_srt_external(
        index: usize,
        filename: &str,
        file_path: &str,
        language: &str,
        language_title: &str,
        encoding: &str,
        is_default: bool,
        is_forced: bool,
    ) -> Self {
        Self {
            index,
            stream_type: "srt_external".to_string(),
            codec: "srt".to_string(),
            language: Some(language.to_string()),
            title: Some(format!("SRT: {} ({})", filename, language_title)),
            selected: true,
            is_default,
            is_forced,
            user_default: is_default,
            user_forced: is_forced,
            bitrate: None,
            width: None,
            height: None,
            frame_rate: None,
            sample_rate: None,
            channels: None,
            duration: None,
            external_file: Some(file_path.to_string()),
            external_encoding: Some(encoding.to_string()),
            external_language: Some(language.to_string()),
            external_language_title: Some(language_title.to_string()),
            external_volume: None,
            external_quality: None,
            external_format: None,
            external_delay: None,
            user_language: None,
            user_title: None,
            user_charset: None,
        }
    }
    /// Create external audio stream with per-stream settings
    pub fn new_external_audio(
        index: usize,
        filename: &str,
        file_path: &str,
        codec: &str,
        language: &str,
        language_title: &str,
        volume: f32,
        quality: &str,
        format: &str,
        delay: i32,
        is_default: bool,
        is_forced: bool,
    ) -> Self {
        Self {
            index,
            stream_type: "audio_external".to_string(),
            codec: codec.to_string(),
            language: Some(language.to_string()),
            title: Some(format!("External: {} ({})", filename, language_title)),
            selected: true,
            is_default,
            is_forced,
            user_default: is_default,
            user_forced: is_forced,
            bitrate: None,
            width: None,
            height: None,
            frame_rate: None,
            sample_rate: None,
            channels: None,
            duration: None,
            external_file: Some(file_path.to_string()),
            external_encoding: None,
            external_language: Some(language.to_string()),
            external_language_title: Some(language_title.to_string()),
            external_volume: Some(volume),
            external_quality: Some(quality.to_string()),
            external_format: Some(format.to_string()),
            external_delay: Some(delay),
            user_language: None,
            user_title: None,
            user_charset: None,
        }
    }

    /// Returns true if this is an external stream (SRT or audio)
    pub fn is_external(&self) -> bool {
        matches!(self.stream_type.as_str(), "srt_external" | "audio_external")
    }

    /// Ugrađena traka čiji se jezik / naslov mogu menjati u panelu
    pub fn is_editable_track(&self) -> bool {
        matches!(self.stream_type.as_str(), "video" | "audio" | "subtitle")
    }

    /// Ugrađen tekstualni titl (SRT / ASS) — samo njemu može da se ispravi kodna strana
    pub fn is_text_subtitle(&self) -> bool {
        self.stream_type == "subtitle" && matches!(self.codec.as_str(), "subrip" | "srt" | "ass" | "ssa")
    }

    /// Jezik iz izvora kao BCP 47 tag iz kataloga ("eng" → "en"); "und" kad ga nema
    pub fn source_language_tag(&self) -> String {
        let code = self.language.as_deref().filter(|l| !l.is_empty() && *l != "Unknown").unwrap_or("und");
        crate::catalog::normalize_language(code).unwrap_or_else(|| code.to_string())
    }

    /// Jezik koji će traka imati u izlazu (za prikaz)
    pub fn output_language(&self) -> String {
        if self.is_external() {
            return self.external_language.clone().or_else(|| self.language.clone()).unwrap_or_else(|| "und".into());
        }
        self.user_language.clone().or_else(|| self.language.clone()).unwrap_or_else(|| "und".into())
    }

    /// Naslov iz izvora ("No title" je zamena iz parsera); za eksternu traku naziv jezika
    pub fn source_title(&self) -> String {
        if self.is_external() {
            return self.external_language_title.clone().unwrap_or_default();
        }
        self.title.clone().filter(|t| t != "No title").unwrap_or_default()
    }

    /// Naslov koji će traka imati u izlazu (bez brisanja naslova videa iz Preferences)
    pub fn output_title(&self) -> String {
        self.user_title.clone().unwrap_or_else(|| self.source_title())
    }

    /// Tooltip ćelije Language u tabeli traka (ručna izmena pokazuje i jezik iz fajla)
    pub fn language_tooltip(&self) -> Option<String> {
        match &self.user_language {
            Some(tag) => Some(format!("{} — changed, the file has {}", tag, self.language.as_deref().unwrap_or("und"))),
            None => self.language.clone(),
        }
    }

    /// Tooltip ćelije Title: ceo naslov, putanja dodatog fajla ili naslov iz fajla
    pub fn title_tooltip(&self) -> Option<String> {
        let title = self.output_title();
        match (&self.external_file, self.user_title.is_some() && !self.is_external()) {
            (Some(file), _) => Some(if title.is_empty() { file.clone() } else { format!("{}\n{}", title, file) }),
            (None, true) => Some(format!("{} — changed, the file has “{}”", title, self.source_title())),
            (None, false) => (!title.is_empty()).then_some(title),
        }
    }
}

/// Tooltipovi tabele traka (isti u GTK i Windows verziji)
pub const INCLUDE_TOOLTIP: &str = "Include in output (Space)";
pub const REMOVE_TOOLTIP: &str = "Remove (Delete)";
pub const DEFAULT_TOOLTIP: &str = "Default track — one audio and one subtitle";
pub const FORCED_TOOLTIP: &str = "Forced subtitle — shown even when subtitles are off (one subtitle)";


/// Format stream type for display
pub fn format_stream_type(stream_type: &str) -> &str {
    match stream_type {
        "video" => "Video",
        "audio" => "Audio",
        "subtitle" => "Subtitle",
        "attachment" => "Attachment",
        "chapters" => "Chapters",
        "data" => "Data",
        "cover_art" => "Cover Art",
        "srt_external" => "SRT", // NOVO: External SRT type
        "audio_external" => "Audio (Ext)", // NOVO: External Audio type
        _ => stream_type,
    }
}

/// Format language for display — radi za ISO 639-1/2 kodove iz fajla i BCP 47 tagove
pub fn format_language(language: &str) -> String {
    match language {
        "" | "Unknown" => "Unknown".to_string(),
        "und" => "Undetermined".to_string(),
        code => crate::catalog::language_name(code),
    }
}
