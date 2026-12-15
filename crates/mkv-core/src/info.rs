//! info.rs — sažetak učitanog fajla za Info tab (bez UI-ja): brojke traka,
//! Source (kontejner, trajanje, veličina, video…), audio i titlovi po trakama.
//! Tekstovi i formati su isti kao u GTK Info tabu (src/sidebar/info_tab.rs).

use crate::models::{format_language, AppState, Stream};

pub struct InfoSummary {
    pub path: String,
    pub file_name: String,
    pub folder: String,
    /// (broj, natpis, tooltip): Video / Audio / Subs / Other
    pub counts: Vec<(usize, &'static str, &'static str)>,
    /// (ključ, vrednost)
    pub source: Vec<(&'static str, String)>,
    /// (naslov, podnaslov) po traci
    pub audio: Vec<(String, String)>,
    pub subtitles: Vec<(String, String)>,
}

/// None dok fajl nije učitan
pub fn summary(state: &AppState) -> Option<InfoSummary> {
    let path = state.input_file.clone()?;
    let source: Vec<&Stream> = state
        .streams
        .iter()
        .filter(|s| s.external_file.is_none() && !s.stream_type.ends_with("_external"))
        .collect();
    let size = std::fs::metadata(&path).map(|m| m.len()).ok();
    let p = std::path::Path::new(&path);
    let file_name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let folder = p.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();

    let count = |types: &[&str]| source.iter().filter(|s| types.contains(&s.stream_type.as_str())).count();
    let counts = vec![
        (count(&["video"]), "Video", "Video streams (cover art is counted under Other)"),
        (count(&["audio"]), "Audio", "Audio tracks"),
        (count(&["subtitle"]), "Subs", "Subtitle tracks"),
        (count(&["attachment", "data", "cover_art"]), "Other", "Attachments (fonts), data streams and cover art"),
    ];

    Some(InfoSummary {
        source: source_rows(&path, state, &source, size),
        audio: source.iter().filter(|s| s.stream_type == "audio").map(|s| audio_row(s)).collect(),
        subtitles: source.iter().filter(|s| s.stream_type == "subtitle").map(|s| subtitle_row(s)).collect(),
        path,
        file_name,
        folder,
        counts,
    })
}

fn source_rows(path: &str, state: &AppState, source: &[&Stream], size: Option<u64>) -> Vec<(&'static str, String)> {
    let mut rows: Vec<(&'static str, String)> = vec![("Container", container_label(path, &state.input_format))];
    if let Some(d) = state.video_duration {
        rows.push(("Duration", format_duration(d)));
    }
    if let Some(s) = size {
        let br = state
            .video_duration
            .filter(|d| *d > 0.0)
            .map(|d| format!(" · {}", format_bitrate(s as f64 * 8.0 / d)))
            .unwrap_or_default();
        rows.push(("Size", format!("{}{br}", format_size(s))));
    }
    if let Some(v) = source.iter().find(|s| s.stream_type == "video") {
        let res = match (v.width, v.height) {
            (Some(w), Some(h)) => format!(" · {w}×{h}"),
            _ => String::new(),
        };
        rows.push(("Video", format!("{}{res}", codec_label(&v.codec))));
        if let Some(f) = v.frame_rate.as_deref().and_then(format_fps) {
            rows.push(("Frame rate", f));
        }
        if let Some(b) = v.bitrate.as_deref().and_then(kbps).map(|k| format_bitrate(k * 1000.0)) {
            rows.push(("Video bitrate", b));
        }
    }
    if let Some(n) = source
        .iter()
        .find(|s| s.stream_type == "chapters")
        .and_then(|s| s.title.as_deref())
        .and_then(|t| t.split_whitespace().next())
        .and_then(|n| n.parse::<u32>().ok())
    {
        rows.push(("Chapters", n.to_string()));
    }
    rows
}

/// „AC-3 · 5.1“ / „English · default · 448 kb/s · naslov“.
fn audio_row(s: &Stream) -> (String, String) {
    let mut title = codec_label(&s.codec);
    if let Some(ch) = s.channels.as_deref() {
        title.push_str(&format!(" · {}", channels_label(ch)));
    }
    let mut sub = vec![language(s)];
    if s.is_default {
        sub.push("default".into());
    }
    if let Some(b) = s.bitrate.as_deref().and_then(kbps).map(|k| format_bitrate(k * 1000.0)) {
        sub.push(b);
    }
    if let Some(t) = track_title(s) {
        sub.push(t);
    }
    (title, sub.join(" · "))
}

/// „SRT · text“ / „English · forced · default · naslov“.
fn subtitle_row(s: &Stream) -> (String, String) {
    let kind = if is_image_subtitle(&s.codec) { "image" } else { "text" };
    let mut sub = vec![language(s)];
    if s.is_forced {
        sub.push("forced".into());
    }
    if s.is_default {
        sub.push("default".into());
    }
    if let Some(t) = track_title(s) {
        sub.push(t);
    }
    (format!("{} · {kind}", codec_label(&s.codec)), sub.join(" · "))
}

pub fn track_title(s: &Stream) -> Option<String> {
    s.title.as_deref().map(str::trim).filter(|t| !t.is_empty() && *t != "No title").map(String::from)
}

pub fn language(s: &Stream) -> String {
    format_language(s.language.as_deref().unwrap_or("und"))
}

pub fn container_label(path: &str, format: &str) -> String {
    let ext = std::path::Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_else(|| format.to_lowercase());
    match ext.as_str() {
        "mkv" | "mka" | "mks" => "Matroska".into(),
        "webm" => "WebM".into(),
        "mp4" | "m4v" => "MP4".into(),
        "mov" => "QuickTime".into(),
        "ts" | "m2ts" | "mts" => "MPEG-TS".into(),
        "avi" => "AVI".into(),
        other => other.to_uppercase(),
    }
}

pub fn codec_label(codec: &str) -> String {
    match codec {
        "h264" => "H.264",
        "hevc" | "h265" => "HEVC",
        "av1" => "AV1",
        "vp9" => "VP9",
        "vp8" => "VP8",
        "mpeg2video" => "MPEG-2",
        "mpeg4" => "MPEG-4",
        "vc1" => "VC-1",
        "ac3" => "AC-3",
        "eac3" => "E-AC-3",
        "truehd" => "TrueHD",
        "dts" => "DTS",
        "aac" => "AAC",
        "flac" => "FLAC",
        "opus" => "Opus",
        "vorbis" => "Vorbis",
        "mp3" => "MP3",
        "mp2" => "MP2",
        "alac" => "ALAC",
        "subrip" | "srt" => "SRT",
        "ass" => "ASS",
        "ssa" => "SSA",
        "webvtt" => "WebVTT",
        "mov_text" => "TX3G",
        "hdmv_pgs_subtitle" => "PGS",
        "dvd_subtitle" => "VobSub",
        "dvb_subtitle" => "DVB",
        c if c.starts_with("pcm_") => "PCM",
        c => return c.to_uppercase(),
    }
    .to_string()
}

pub fn is_image_subtitle(codec: &str) -> bool {
    matches!(codec, "hdmv_pgs_subtitle" | "dvd_subtitle" | "dvb_subtitle" | "xsub")
}

pub fn channels_label(ch: &str) -> String {
    match ch.trim().trim_end_matches(" ch").trim() {
        "1" => "mono".into(),
        "2" => "stereo".into(),
        "3" => "2.1".into(),
        "6" => "5.1".into(),
        "7" => "6.1".into(),
        "8" => "7.1".into(),
        n => format!("{n} ch"),
    }
}

/// „448 kb/s“ → 448.0
pub fn kbps(s: &str) -> Option<f64> {
    s.split_whitespace().next()?.parse::<f64>().ok().filter(|v| *v > 0.0)
}

/// bit/s → „448 kb/s“ / „4.82 Mb/s“
pub fn format_bitrate(bps: f64) -> String {
    if bps >= 1_000_000.0 {
        format!("{:.2} Mb/s", bps / 1_000_000.0)
    } else {
        format!("{:.0} kb/s", bps / 1000.0)
    }
}

/// „23.976 fps“ / „24.000 fps“ → „23.976 fps“ / „24 fps“
pub fn format_fps(s: &str) -> Option<String> {
    let v: f64 = s.split_whitespace().next()?.parse().ok()?;
    let t = format!("{v:.3}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    Some(format!("{t} fps"))
}

/// Decimalne jedinice (GB = 10⁹), jedna decimala — kao Files tab.
pub fn format_size(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1e9 {
        format!("{:.1} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.1} MB", b / 1e6)
    } else if b >= 1e3 {
        format!("{:.1} kB", b / 1e3)
    } else {
        format!("{bytes} B")
    }
}

pub fn format_duration(seconds: f64) -> String {
    let s = seconds.round() as u64;
    let (h, m, s) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting() {
        assert_eq!(format_fps("24.000 fps").as_deref(), Some("24 fps"));
        assert_eq!(format_fps("23.976 fps").as_deref(), Some("23.976 fps"));
        assert_eq!(channels_label("6"), "5.1");
        assert_eq!(format_bitrate(448_000.0), "448 kb/s");
        assert_eq!(format_bitrate(4_820_000.0), "4.82 Mb/s");
        assert_eq!(format_duration(734.2), "12:14");
        assert_eq!(format_duration(3725.0), "1:02:05");
        assert_eq!(container_label("/a/b.mkv", "mkv"), "Matroska");
        assert_eq!(codec_label("eac3"), "E-AC-3");
    }
}
