// probe.rs — šta je u fajlu: trake i trajanje (ffprobe), codec eksternog audija.

use crate::models::Stream;
use crate::processing::parse_streams_with_duration;
use crate::processing::tools;

/// Trake i trajanje (sekunde) ulaznog fajla preko ffprobe
pub fn analyze_with_ffmpeg(file_path: &str) -> Result<(Vec<Stream>, Option<f64>), String> {
    // Use existing ffprobe logic
    match tools::command("ffprobe")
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

/// Detect audio codec from file extension
pub fn detect_audio_codec(file_path: &str) -> String {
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

