use crate::models::Stream;

// NOVO: Simple duration parsing function (moved from progress_parser)
pub fn parse_duration_from_ffprobe(output: &str) -> Option<f64> {
    // Parse duration from ffprobe output
    // Look for format section and duration field
    let mut in_format_section = false;

    for line in output.lines() {
        if line == "[FORMAT]" {
            in_format_section = true;
            continue;
        } else if line == "[/FORMAT]" {
            in_format_section = false;
            continue;
        }

        if in_format_section && line.starts_with("duration=") {
            if let Some(duration_str) = line.strip_prefix("duration=") {
                if let Ok(duration) = duration_str.parse::<f64>() {
                    if duration > 0.0 {
                        println!("📏 Parsed duration: {:.2}s ({:.2}min)", duration, duration / 60.0);
                        return Some(duration);
                    }
                }
            }
        }
    }

    None
}

pub fn parse_streams_bash_style(output: &str) -> Result<Vec<Stream>, String> {
    let mut streams = Vec::new();
    let mut current_codec = String::new();
    let mut current_codec_type = String::new();
    let mut current_title = String::new();
    let mut current_language = String::new();
    let mut current_filename = String::new();
    let mut current_disposition = String::new();
    let mut stream_index = 0;
    let mut chapter_count = 0;
    // Varijable za detaljne stream podatke
    let mut current_bitrate: Option<String> = None;
    let mut current_width: Option<u32> = None;
    let mut current_height: Option<u32> = None;
    let mut current_frame_rate: Option<String> = None;
    let mut current_sample_rate: Option<String> = None;
    let mut current_channels: Option<String> = None;

    // Count chapters first
    for line in output.lines() {
        if line == "[CHAPTER]" {
            chapter_count += 1;
        }
    }

    // Parse streams
    for line in output.lines() {
        match line {
            "[STREAM]" => {
                current_codec.clear();
                current_codec_type.clear();
                current_title.clear();
                current_language.clear();
                current_filename.clear();
                current_disposition.clear();
                // Reset detaljne podatke
                current_bitrate = None;
                current_width = None;
                current_height = None;
                current_frame_rate = None;
                current_sample_rate = None;
                current_channels = None;
            }
            line if line.starts_with("codec_name=") => {
                current_codec = line.strip_prefix("codec_name=").unwrap_or("").to_string();
            }
            line if line.starts_with("codec_type=") => {
                current_codec_type = line.strip_prefix("codec_type=").unwrap_or("").to_string();
            }
            line if line.starts_with("bit_rate=") => {
                println!("🔍 PARSING: Raw bit_rate line: '{}'", line);
                let rate = line.strip_prefix("bit_rate=").unwrap_or("");
                println!("🔍 PARSING: Extracted rate: '{}'", rate);
                if !rate.is_empty() && rate != "N/A" {
                    if let Ok(bitrate_num) = rate.parse::<u64>() {
                        current_bitrate = Some(format!("{} kb/s", bitrate_num / 1000));
                        println!("🔍 PARSING: Set bitrate to {:?}", current_bitrate);
                    } else {
                        println!("🔍 PARSING: Failed to parse bitrate: '{}'", rate);
                    }
                }
            }
            line if line.starts_with("width=") => {
                if let Ok(w) = line.strip_prefix("width=").unwrap_or("").parse::<u32>() {
                    current_width = Some(w);
                }
            }
            line if line.starts_with("height=") => {
                if let Ok(h) = line.strip_prefix("height=").unwrap_or("").parse::<u32>() {
                    current_height = Some(h);
                }
            }
            line if line.starts_with("r_frame_rate=") => {
                let rate_str = line.strip_prefix("r_frame_rate=").unwrap_or("");
                if !rate_str.is_empty() && rate_str != "0/0" {
                    // Parse fraction like "24000/1001" to "23.976 fps"
                    if let Some((num, den)) = rate_str.split_once('/') {
                        if let (Ok(n), Ok(d)) = (num.parse::<f64>(), den.parse::<f64>()) {
                            if d != 0.0 {
                                current_frame_rate = Some(format!("{:.3} fps", n / d));
                            }
                        }
                    }
                }
            }
            line if line.starts_with("sample_rate=") => {
                let rate = line.strip_prefix("sample_rate=").unwrap_or("");
                if !rate.is_empty() {
                    current_sample_rate = Some(format!("{} Hz", rate));
                }
            }
            line if line.starts_with("channels=") => {
                let ch = line.strip_prefix("channels=").unwrap_or("");
                if !ch.is_empty() {
                    current_channels = Some(ch.to_string());
                }
            }
            line if line.starts_with("TAG:title=") => {
                current_title = line.strip_prefix("TAG:title=").unwrap_or("").to_string();
            }
            line if line.starts_with("TAG:filename=") => {
                current_filename = line.strip_prefix("TAG:filename=").unwrap_or("").to_string();
            }
            line if line.starts_with("TAG:language=") => {
                current_language = line.strip_prefix("TAG:language=").unwrap_or("").to_string();
            }
            line if line.starts_with("DISPOSITION:default=") => {
                if line.contains("DISPOSITION:default=1") {
                    current_disposition.push_str("default=1;");
                }
            }
            line if line.starts_with("DISPOSITION:forced=") => {
                if line.contains("DISPOSITION:forced=1") {
                    current_disposition.push_str("forced=1;");
                }
            }
            "[/STREAM]" => {
                    println!("🔍 PARSING: Stream {} complete - bitrate: {:?}, width: {:?}, height: {:?}",
                             stream_index, current_bitrate, current_width, current_height);
                    if !current_codec_type.is_empty() {
                    if current_title.is_empty() {
                        // Attachment (font i sl.) — prikaži ime fajla
                        current_title = if current_codec_type == "attachment" && !current_filename.is_empty() {
                            current_filename.clone()
                        } else {
                            "No title".to_string()
                        };
                    }
                    if current_language.is_empty() {
                        current_language = "Unknown".to_string();
                    }

                    let is_default = current_disposition.contains("default=1");
                    let is_forced = current_disposition.contains("forced=1");

                    // Detect embedded cover art: video stream with image codec (mjpeg/png)
                    // or no bitrate + portrait/square dimensions typical of poster art
                    let is_cover_art = current_codec_type == "video" && (
                        matches!(current_codec.as_str(), "mjpeg" | "png" | "bmp" | "gif" | "tiff" | "webp" | "jpegls")
                        || (current_bitrate.is_none()
                            && current_width.is_some()
                            && current_height.is_some()
                            && current_height.unwrap_or(0) > current_width.unwrap_or(0))
                    );

                    let effective_stream_type = if is_cover_art {
                        println!("🖼️ Stream {} detected as cover art ({}x{}, codec={}), reclassifying as cover_art",
                            stream_index,
                            current_width.unwrap_or(0), current_height.unwrap_or(0),
                            current_codec);
                        "cover_art".to_string()
                    } else {
                        current_codec_type.clone()
                    };

                    // Auto-select uses effective type so cover_art won't match "video" => true
                    let should_select = should_auto_select_stream(
                        &effective_stream_type,
                        &current_language,
                        &current_title,
                        is_default
                    );

                    let mut stream = Stream::new(
                        stream_index,
                        effective_stream_type,
                        current_codec.clone(),
                        Some(current_language.clone()),
                        Some(current_title.clone()),
                        is_default,
                        is_forced,
                    );
                    // Postavi detaljne podatke
                    stream.bitrate = current_bitrate.clone();
                    stream.width = current_width;
                    stream.height = current_height;
                    stream.frame_rate = current_frame_rate.clone();
                    stream.sample_rate = current_sample_rate.clone();
                    stream.channels = current_channels.clone();

                    // Postavi duration za video streamove
                    if stream.stream_type == "video" {
                    }

                    // Debug - privremeno
                    if let Some(ref br) = stream.bitrate {
                        println!("Stream {}: bitrate = {}", stream_index, br);
                    }

                    // Override selection ako treba
                    stream.selected = should_select;

                    streams.push(stream);
                    stream_index += 1;
                }
            }
            _ => {}
        }
    }

    // Add chapters if present - automatski selektovan
    if chapter_count > 0 {
        let mut chapter_stream = Stream::new(
            stream_index,
            "chapters".to_string(),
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

    Ok(streams)
}

// NOVO: Enhanced version that also returns duration
pub fn parse_streams_with_duration(output: &str) -> Result<(Vec<Stream>, Option<f64>), String> {
    let streams = parse_streams_bash_style(output)?;
    let duration = parse_duration_from_ffprobe(output);

    if let Some(dur) = duration {
        println!("📏 Video duration: {:.2}s ({:.2}min)", dur, dur / 60.0);
    } else {
        println!("⚠️ Could not determine video duration");
    }

    Ok((streams, duration))
}

/// Da li traku treba automatski izabrati pri učitavanju fajla.
/// Pravila su u Preferences › Streams (settings: auto_select_*).
pub fn should_auto_select_stream(stream_type: &str, language: &str, title: &str, is_default: bool) -> bool {
    let cfg = crate::settings::get();
    let commentary = cfg.auto_select_skip_commentary && is_commentary_title(title);
    match stream_type {
        "video" => true,
        // Fontovi i sl. — potrebni ASS titlovima, podrazumevano se zadržavaju
        "attachment" => true,
        "audio" => {
            (cfg.auto_select_default_audio && is_default)
                || (!commentary && language_matches(language, &cfg.auto_select_audio_languages))
        }
        "subtitle" => !commentary && language_matches(language, &cfg.auto_select_subtitle_languages),
        _ => is_default,
    }
}

/// Jezik trake iz fajla (ISO 639-2 "srp", 639-1 "sr", BCP 47 "sr-Latn"…) u odnosu
/// na listu BCP 47 tagova iz podešavanja — poredi se primarni jezik
/// ("srp" odgovara i "sr" i "sr-Latn" u listi).
pub fn language_matches(language: &str, wanted: &[String]) -> bool {
    let lang = language.trim();
    if lang.is_empty() || wanted.is_empty() {
        return false;
    }
    // Zastareli ISO 639-2 kodovi koji se i dalje sreću u fajlovima
    let lang = match lang.to_ascii_lowercase().as_str() {
        "scc" => "sr".to_string(),
        "scr" => "hr".to_string(),
        other => other.to_string(),
    };
    let primary = |code: &str| -> String {
        let p = code.split('-').next().unwrap_or(code);
        crate::catalog::find_language(p)
            .map(|l| l.tag.to_string())
            .unwrap_or_else(|| p.to_ascii_lowercase())
    };
    let lang_primary = primary(&lang);
    wanted
        .iter()
        .any(|w| w.eq_ignore_ascii_case(&lang) || primary(w) == lang_primary)
}

/// Proverava da li title sadrži "commentary"
fn is_commentary_title(title: &str) -> bool {
    let title_lower = title.to_lowercase();
    title_lower.contains("commentary") || title_lower.contains("comment")
}

#[cfg(test)]
mod tests {
    use super::language_matches;

    #[test]
    fn language_matching() {
        let want = vec!["sr-Latn".to_string(), "en".to_string()];
        assert!(language_matches("srp", &want));
        assert!(language_matches("sr", &want));
        assert!(language_matches("scc", &want));
        assert!(language_matches("eng", &want));
        assert!(!language_matches("hrv", &want));
        assert!(!language_matches("und", &want));
        assert!(!language_matches("Unknown", &want));
        assert!(!language_matches("srp", &[]));
        assert!(language_matches("cnr", &["cnr".to_string()]));
    }
}
