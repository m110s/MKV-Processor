// ffmpeg.rs — gradnja FFmpeg komande. Pokretanje: processing::job + runner.

use crate::models::{AppState, Stream};

/// Izlazne media trake po redosledu mapiranja: (stream, 'v' / 'a' / 's', redni broj
/// u tipu od 0). Isto pravilo kao grane u build_ffmpeg_args: remux bez eksternih,
/// embed_srt + eksterni SRT, advanced + eksterni SRT i audio (display order,
/// selected && mappable).
pub(crate) fn output_tracks(state: &AppState) -> Vec<(&Stream, char, usize)> {
    let op = state.operation.as_str();
    let (mut v, mut a, mut s) = (0, 0, 0);
    let mut out = Vec::new();
    for stream in state.get_streams_in_display_order() {
        if !stream.selected || !stream.is_mappable() {
            continue;
        }
        let kind = match stream.stream_type.as_str() {
            "video" => 'v',
            "audio" => 'a',
            "subtitle" => 's',
            "srt_external" if op != "remux" => 's',
            "audio_external" if op == "advanced" => 'a',
            _ => continue,
        };
        let n = match kind {
            'v' => &mut v,
            'a' => &mut a,
            _ => &mut s,
        };
        out.push((stream, kind, *n));
        *n += 1;
    }
    out
}

/// Jezik koji se UPISUJE (BCP 47): eksterna traka uvek svoj, ugrađena samo kad je menjan
fn written_language(stream: &Stream) -> Option<&str> {
    if stream.is_external() {
        stream.external_language.as_deref()
    } else {
        stream.user_language.as_deref()
    }
}

/// (mkvpropedit selektor, BCP 47 tag) za trake čiji tag ne može da se izrazi kao
/// ISO 639-2 (FFmpeg piše samo legacy kod). mkvpropedit broji trake po tipu od 1.
pub(crate) fn bcp47_track_edits(state: &AppState) -> Vec<(String, String)> {
    let mut edits = Vec::new();
    for (stream, kind, n) in output_tracks(state) {
        let Some(tag) = written_language(stream) else { continue };
        let roundtrip = crate::catalog::normalize_language(&crate::catalog::legacy_code(tag));
        if roundtrip.as_deref() != Some(tag) {
            edits.push((format!("track:{}{}", kind, n + 1), tag.to_string()));
        }
    }
    edits
}

/// Izmene iz panela traka: jezik i naslov ugrađenih traka, naslov eksternih, a za
/// tekstualni titl sa ispravljenom kodnom stranom ponovno kodiranje (UTF-8).
/// Dodaje se POSLE svih grana — `-metadata` za isti ključ važi poslednji, pa ovo
/// pobeđuje i brisanje naslova videa i naziv jezika eksterne trake; isto `-c:s:N`.
pub(crate) fn track_edit_args(state: &AppState) -> Vec<String> {
    let mut args = Vec::new();
    for (stream, kind, n) in output_tracks(state) {
        let spec = format!("-metadata:s:{}:{}", kind, n);
        if !stream.is_external() {
            if let Some(tag) = stream.user_language.as_deref() {
                args.extend([spec.clone(), format!("language={}", crate::catalog::legacy_code(tag))]);
            }
        }
        if let Some(title) = stream.user_title.as_deref() {
            args.extend([spec.clone(), format!("title={}", title)]);
        }
        if stream.user_charset.is_some() && stream.is_text_subtitle() {
            let codec = if matches!(stream.codec.as_str(), "ass" | "ssa") { "ass" } else { "srt" };
            args.extend([format!("-c:s:{}", n), codec.to_string()]);
        }
    }
    args
}

/// Ulazne opcije izvornog fajla: kodna strana ugrađenih tekstualnih titlova
/// (`-sub_charenc:s:K`, K = redni broj titla u izvoru). Ide ISPRED `-i izvor`.
fn source_input_args(state: &AppState) -> Vec<String> {
    let mut args = Vec::new();
    let subtitles = state.streams.iter().filter(|s| s.stream_type == "subtitle");
    for (k, stream) in subtitles.enumerate() {
        if let (true, true, Some(cs)) = (stream.selected, stream.is_text_subtitle(), stream.user_charset.as_deref()) {
            args.extend([format!("-sub_charenc:s:{}", k), cs.to_string()]);
        }
    }
    args
}

/// Enkoder za eksterni audio koji mora ponovo da se kodira, a format nije
/// izabran: isti kodek kao izvor kad ga FFmpeg ume da kodira, inače AAC
fn reencode_codec(source: &str) -> String {
    match source {
        "aac" | "ac3" | "eac3" | "mp3" | "flac" => source.to_string(),
        _ => "aac".to_string(),
    }
}

/// 🎯 BUILD FFMPEG ARGS - čista funkcija, bez I/O operacija
pub(crate) fn build_ffmpeg_args(state: &AppState, input_file: &str, output_file: &str) -> Result<Vec<String>, String> {
    let mut args: Vec<String> = vec![
        "-nostdin".to_string(),
        "-y".to_string(),
        "-progress".to_string(), "pipe:1".to_string(), // 🎯 Progress to stdout
        "-stats_period".to_string(), "0.5".to_string(), // 🚀 KEY FIX: Update every 0.5 seconds
        "-loglevel".to_string(), "error".to_string(),   // 🎯 Errors to stderr only
    ];
    
    if state.operation == "embed_srt" {
        // Collect SRT files from external streams (supports multiple)
        let srt_streams: Vec<_> = state.streams.iter()
            .filter(|s| s.stream_type == "srt_external" && s.selected)
            .collect();

        if srt_streams.is_empty() {
            return Err("No SRT file".to_string());
        }

        // Add each SRT as input (input indices 0..N-1, video file is input N)
        for srt_stream in &srt_streams {
            let srt_file = srt_stream.external_file.as_ref().ok_or("SRT stream has no file path")?;
            let encoding = srt_stream.external_encoding.as_deref().unwrap_or("utf-8");
            args.extend(vec![
                "-f".to_string(), "srt".to_string(),
                "-sub_charenc".to_string(), encoding.to_string(),
                "-i".to_string(), srt_file.clone(),
            ]);
        }
        let video_input_idx = srt_streams.len(); // Video file is after all SRT inputs
        args.extend(source_input_args(state));
        args.push("-i".to_string());
        args.push(input_file.to_string());
        
        // Use display order instead of natural order
        let streams_in_order = state.get_streams_in_display_order();
        
        // Create stream index mapping for metadata
        let mut video_index_map = std::collections::HashMap::new();
        let mut audio_index_map = std::collections::HashMap::new();
        let mut subtitle_index_map = std::collections::HashMap::new();
        
        let mut video_counter = 0;
        let mut audio_counter = 0;
        let mut subtitle_counter = 0;
        
        // Map all streams to create type-specific indices
        for stream in &state.streams {
            match stream.stream_type.as_str() {
                "video" => {
                    video_index_map.insert(stream.index, video_counter);
                    video_counter += 1;
                }
                "audio" => {
                    audio_index_map.insert(stream.index, audio_counter);
                    audio_counter += 1;
                }
                "subtitle" => {
                    subtitle_index_map.insert(stream.index, subtitle_counter);
                    subtitle_counter += 1;
                }
                _ => {}
            }
        }
        
        println!("🗺️ Stream index mapping created:");
        println!("   Video map: {:?}", video_index_map);
        println!("   Audio map: {:?}", audio_index_map);
        println!("   Subtitle map: {:?}", subtitle_index_map);
        
        // Debug: Print selected streams in display order
        println!("🔍 Selected streams in DISPLAY ORDER:");
        let mut video_count = 0;
        let mut audio_count = 0; 
        let mut subtitle_count = 0;
        let mut srt_count = 0;

        for stream in &streams_in_order {
            if stream.selected {
                match stream.stream_type.as_str() {
                    "video" => video_count += 1,
                    "audio" => audio_count += 1,
                    "subtitle" => subtitle_count += 1,
                    "srt_external" => srt_count += 1,
                    _ => {}
                }
                println!("  Stream {}: {} ({})", stream.index, stream.stream_type, 
                         stream.title.as_deref().unwrap_or("No title"));
            }
        }

        println!("📊 Total selected: {} video, {} audio, {} subtitle, {} SRT", 
                 video_count, audio_count, subtitle_count, srt_count);
        
        // Build SRT stream index → FFmpeg input index map
        let mut srt_input_map: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        for (input_idx, srt_s) in srt_streams.iter().enumerate() {
            srt_input_map.insert(srt_s.index, input_idx);
        }

        // Map streams in display order
        let mut subtitle_streams_for_disposition: Vec<(bool, bool)> = Vec::new();

        for stream in &streams_in_order {
            if stream.selected {
                match stream.stream_type.as_str() {
                    "srt_external" => {
                        // Map external SRT file using its input index
                        if let Some(&input_idx) = srt_input_map.get(&stream.index) {
                            args.push("-map".to_string());
                            args.push(format!("{}:0", input_idx));
                            subtitle_streams_for_disposition.push((stream.user_default, stream.user_forced));
                            println!("🎯 Mapped SRT file (index {}) from input {}", stream.index, input_idx);
                        }
                    }
                    // attachment-i i chapters idu kroz attachment_and_chapter_args
                    _ if !stream.is_mappable() => {
                        continue;
                    }
                    _ => {
                        // Map regular streams from video file
                        args.push("-map".to_string());
                        args.push(format!("{}:{}", video_input_idx, stream.index));
                        
                        if stream.stream_type == "subtitle" {
                            subtitle_streams_for_disposition.push((stream.user_default, stream.user_forced));
                        }
                    }
                }
            }
        }
        
        // Apply disposition for all subtitle streams
        for (idx, (is_default, is_forced)) in subtitle_streams_for_disposition.iter().enumerate() {
            let disposition = if *is_default && *is_forced {
                "default+forced".to_string()
            } else if *is_default {
                "default".to_string()
            } else if *is_forced {
                "forced".to_string()
            } else {
                "0".to_string()
            };
            
            args.push(format!("-disposition:s:{}", idx));
            args.push(disposition);
            
            println!("🏷️ Subtitle stream {} disposition: {}", idx, 
                if *is_default && *is_forced { "default+forced" }
                else if *is_default { "default" }
                else if *is_forced { "forced" }
                else { "none" });
        }

        // Add audio disposition handling for EMBED_SRT mode
        let mut audio_streams_for_disposition: Vec<(bool, bool)> = Vec::new();
        let mut has_user_default_audio = false;

        // Collect audio disposition info
        for stream in &streams_in_order {
            if stream.selected && stream.stream_type == "audio" {
                audio_streams_for_disposition.push((stream.user_default, stream.user_forced));
                if stream.user_default {
                    has_user_default_audio = true;
                }
            }
        }

        // Apply audio disposition with fallback logic
        for (idx, (is_default, is_forced)) in audio_streams_for_disposition.iter().enumerate() {
            let mut final_default = *is_default;
            
            // FALLBACK: If no user set default, make first audio default
            if state.options.fallback_default_audio && !has_user_default_audio && idx == 0 {
                final_default = true;
                println!("🎵 FALLBACK: Setting first audio as default (no user preference)");
            }
            
            let disposition = if final_default && *is_forced {
                "default+forced".to_string()
            } else if final_default {
                "default".to_string()
            } else if *is_forced {
                "forced".to_string()
            } else {
                "0".to_string()
            };
            
            args.push(format!("-disposition:a:{}", idx));
            args.push(disposition);
            
            println!("🎵 Audio stream {} disposition: {}", idx, 
                if final_default && *is_forced { "default+forced" }
                else if final_default { "default" }
                else if *is_forced { "forced" }
                else { "none" });
        }
        
        // Global MKV title
        if !state.mkv_title.is_empty() {
            args.push("-metadata".to_string());
            args.push(format!("title={}", state.mkv_title));
            println!("🎬 Setting global MKV title: {}", state.mkv_title);
        }
        
        // 🔧 KRITIČNA ISPRAVKA: Map metadata u ISTOM redosledu kao stream mapiranje!
        let mut output_video_index = 0;
        let mut output_audio_index = 0;
        let mut output_subtitle_index = 0;
        
        // ISPRAVKA: Koristi isti redosled kao za mapiranje stream-ova
        for stream in &streams_in_order {
            if stream.selected && stream.is_mappable() {
                match stream.stream_type.as_str() {
                    "srt_external" => {
                        // Per-stream SRT metadata
                        let lang = stream.external_language.as_deref().unwrap_or("und");
                        let lang_title = stream.external_language_title.as_deref().unwrap_or("");
                        args.extend(vec![
                            format!("-metadata:s:s:{}", output_subtitle_index),
                            format!("language={}", crate::catalog::legacy_code(lang)),
                            format!("-metadata:s:s:{}", output_subtitle_index),
                            format!("title={}", lang_title)
                        ]);
                        println!("🇷🇸 Setting SRT metadata: s:{} language={}, title={}",
                                output_subtitle_index, lang, lang_title);
                        output_subtitle_index += 1;
                    }
                    "video" => {
                        let input_video_index = video_index_map[&stream.index];
                        args.push(format!("-map_metadata:s:v:{}", output_video_index));
                        args.push(format!("{}:s:v:{}", video_input_idx, input_video_index));
                        // Remove title metadata for videos (Preferences › Processing)
                        if state.options.clear_video_track_name {
                            args.push(format!("-metadata:s:v:{}", output_video_index));
                            args.push("title=".to_string());
                        }
                        
                        println!("🎥 Video metadata: output v:{} ← input v:{} (global:{})", 
                                output_video_index, input_video_index, stream.index);
                        output_video_index += 1;
                    }
                    "audio" => {
                        let input_audio_index = audio_index_map[&stream.index];
                        args.push(format!("-map_metadata:s:a:{}", output_audio_index));
                        args.push(format!("{}:s:a:{}", video_input_idx, input_audio_index));

                        println!("🎵 Audio metadata: output a:{} ← input a:{} (global:{})",
                                output_audio_index, input_audio_index, stream.index);
                        output_audio_index += 1;
                    }
                    "subtitle" => {
                        let input_subtitle_index = subtitle_index_map[&stream.index];
                        args.push(format!("-map_metadata:s:s:{}", output_subtitle_index));
                        args.push(format!("{}:s:s:{}", video_input_idx, input_subtitle_index));
                        
                        println!("📺 Subtitle metadata: output s:{} ← input s:{} (global:{})", 
                                output_subtitle_index, input_subtitle_index, stream.index);
                        output_subtitle_index += 1;
                    }
                    _ => {}
                }
            }
        }
        
        // Codec settings
        args.extend(vec![
            "-c".to_string(), "copy".to_string(),
        ]);

        // Set subtitle codec overrides: SRT for external SRT, convert mov_text→srt for MKV compatibility
        let mut sub_output_idx = 0;
        for stream in &streams_in_order {
            if stream.selected && (stream.stream_type == "subtitle" || stream.stream_type == "srt_external") {
                if stream.stream_type == "srt_external" {
                    args.push(format!("-c:s:{}", sub_output_idx));
                    args.push("srt".to_string());
                } else if stream.codec == "mov_text" {
                    args.push(format!("-c:s:{}", sub_output_idx));
                    args.push("srt".to_string());
                    println!("🔄 Converting mov_text subtitle at s:{} to srt for MKV compatibility", sub_output_idx);
                }
                sub_output_idx += 1;
            }
        }

        // 🔧 NOVA ISPRAVKA: Dodaj max_interleave_delta za subtitle probleme
        args.extend(vec![
            "-max_interleave_delta".to_string(), 
            "0".to_string()
        ]);
        println!("🔧 Added max_interleave_delta=0 for SRT embedding");
        
    } else if state.operation == "advanced" {
        // ADVANCED mode - handles multiple external audio AND SRT
        // Input 0: video file
        args.extend(source_input_args(state));
        args.push("-i".to_string());
        args.push(input_file.to_string());

        // Build input map: stream_index → ffmpeg_input_index
        let mut external_input_map: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        let mut next_input_idx: usize = 1; // 0 is video

        // Collect external streams in display order for consistent input ordering
        let streams_in_order = state.get_streams_in_display_order();
        for stream in &streams_in_order {
            if !stream.selected || !stream.is_external() { continue; }
            match stream.stream_type.as_str() {
                "audio_external" => {
                    let file = stream.external_file.as_ref().ok_or("External audio has no file path")?;
                    let delay = stream.external_delay.unwrap_or(0);
                    if delay != 0 {
                        args.extend(vec![
                            "-itsoffset".to_string(),
                            format!("{}ms", delay)
                        ]);
                        println!("⏱️ Audio delay BEFORE input: {}ms", delay);
                    }
                    args.push("-i".to_string());
                    args.push(file.clone());
                    external_input_map.insert(stream.index, next_input_idx);
                    println!("🎵 Added external audio input {} at ffmpeg index {}", stream.index, next_input_idx);
                    next_input_idx += 1;
                }
                "srt_external" => {
                    let file = stream.external_file.as_ref().ok_or("SRT stream has no file path")?;
                    let encoding = stream.external_encoding.as_deref().unwrap_or("utf-8");
                    args.extend(vec![
                        "-f".to_string(), "srt".to_string(),
                        "-sub_charenc".to_string(), encoding.to_string(),
                        "-i".to_string(), file.clone(),
                    ]);
                    external_input_map.insert(stream.index, next_input_idx);
                    println!("📄 Added SRT input {} at ffmpeg index {}", stream.index, next_input_idx);
                    next_input_idx += 1;
                }
                _ => {}
            }
        }

        println!("🔍 Selected streams in DISPLAY ORDER (ADVANCED mode):");
        let mut video_count = 0;
        let mut audio_count = 0;
        let mut subtitle_count = 0;

        for stream in &streams_in_order {
            if stream.selected {
                match stream.stream_type.as_str() {
                    "video" => video_count += 1,
                    "audio" | "audio_external" => audio_count += 1,
                    "subtitle" | "srt_external" => subtitle_count += 1,
                    _ => {}
                }
                println!("  Stream {}: {} ({})", stream.index, stream.stream_type,
                         stream.title.as_deref().unwrap_or("No title"));
            }
        }

        println!("📊 Total selected: {} video, {} audio, {} subtitle",
                 video_count, audio_count, subtitle_count);

        let mut audio_streams_for_disposition: Vec<(bool, bool)> = Vec::new();
        let mut subtitle_streams_for_disposition: Vec<(bool, bool)> = Vec::new();
        let mut has_user_default_audio = false;

        // Map all streams in display order
        for stream in &streams_in_order {
            if stream.selected && stream.is_mappable() {
                match stream.stream_type.as_str() {
                    "srt_external" => {
                        if let Some(&input_idx) = external_input_map.get(&stream.index) {
                            args.push("-map".to_string());
                            args.push(format!("{}:0", input_idx));
                            subtitle_streams_for_disposition.push((stream.user_default, stream.user_forced));
                            println!("📄 Mapped SRT stream {} from input {}", stream.index, input_idx);
                        }
                    }
                    "audio_external" => {
                        if let Some(&input_idx) = external_input_map.get(&stream.index) {
                            args.push("-map".to_string());
                            args.push(format!("{}:0", input_idx));
                            audio_streams_for_disposition.push((stream.user_default, stream.user_forced));
                            if stream.user_default {
                                has_user_default_audio = true;
                            }
                            println!("🎵 Mapped external audio stream {} from input {}", stream.index, input_idx);
                        }
                    }
                    _ => {
                        args.push("-map".to_string());
                        args.push(format!("0:{}", stream.index));

                        if stream.stream_type == "audio" {
                            audio_streams_for_disposition.push((stream.user_default, stream.user_forced));
                            if stream.user_default {
                                has_user_default_audio = true;
                            }
                        }

                        if stream.stream_type == "subtitle" {
                            subtitle_streams_for_disposition.push((stream.user_default, stream.user_forced));
                        }
                    }
                }
            }
        }

        // Apply audio disposition with fallback logic for ADVANCED mode
        for (idx, (is_default, is_forced)) in audio_streams_for_disposition.iter().enumerate() {
            let mut final_default = *is_default;
            
            // FALLBACK: If no user set default, make first audio default
            if state.options.fallback_default_audio && !has_user_default_audio && idx == 0 {
                final_default = true;
                println!("🎵 FALLBACK: Setting first audio as default (no user preference)");
            }
            
            let disposition = if final_default && *is_forced {
                "default+forced".to_string()
            } else if final_default {
                "default".to_string()
            } else if *is_forced {
                "forced".to_string()
            } else {
                "0".to_string()
            };
            
            args.push(format!("-disposition:a:{}", idx));
            args.push(disposition);
            
            println!("🎵 Audio stream {} disposition: {}", idx, 
                if final_default && *is_forced { "default+forced" }
                else if final_default { "default" }
                else if *is_forced { "forced" }
                else { "none" });
        }
        
        // Apply subtitle disposition
        for (idx, (is_default, is_forced)) in subtitle_streams_for_disposition.iter().enumerate() {
            let disposition = if *is_default && *is_forced {
                "default+forced".to_string()
            } else if *is_default {
                "default".to_string()
            } else if *is_forced {
                "forced".to_string()
            } else {
                "0".to_string()
            };
            
            args.push(format!("-disposition:s:{}", idx));
            args.push(disposition);
            
            println!("📄 Subtitle stream {} disposition: {}", idx,
                if *is_default && *is_forced { "default+forced" }
                else if *is_default { "default" }
                else if *is_forced { "forced" }
                else { "none" });
        }
        
        // Naziv video trake se briše — isto kao remux/embed i MKVMerge
        let video_outputs = streams_in_order.iter().filter(|s| s.selected && s.stream_type == "video").count();
        for v in (0..video_outputs).filter(|_| state.options.clear_video_track_name) {
            args.extend([format!("-metadata:s:v:{}", v), "title=".to_string()]);
        }

        // Codec settings
        args.extend(vec!["-c:v".to_string(), "copy".to_string()]);
        
        // Subtitle codec: default copy, then override SRT and mov_text streams
        args.extend(vec!["-c:s".to_string(), "copy".to_string()]);

        let mut sub_output_idx = 0;
        for stream in &streams_in_order {
            if stream.selected && (stream.stream_type == "subtitle" || stream.stream_type == "srt_external") {
                if stream.stream_type == "srt_external" {
                    args.push(format!("-c:s:{}", sub_output_idx));
                    args.push("srt".to_string());
                    println!("📄 Set SRT codec at subtitle position {}", sub_output_idx);
                } else if stream.codec == "mov_text" {
                    args.push(format!("-c:s:{}", sub_output_idx));
                    args.push("srt".to_string());
                    println!("🔄 Converting mov_text subtitle at s:{} to srt for MKV compatibility", sub_output_idx);
                }
                sub_output_idx += 1;
            }
        }
        
        // Audio codec settings — per-stream for external audio
        let external_audio_streams: Vec<_> = streams_in_order.iter()
            .filter(|s| s.selected && s.stream_type == "audio_external")
            .collect();

        if !external_audio_streams.is_empty() {
            // Default copy for all audio, then per-stream overrides
            args.extend(vec!["-c:a".to_string(), "copy".to_string()]);

            let mut audio_output_idx = 0;
            for stream in &streams_in_order {
                if !stream.selected { continue; }
                match stream.stream_type.as_str() {
                    "audio" => { audio_output_idx += 1; }
                    "audio_external" => {
                        let fmt = stream.external_format.as_deref().unwrap_or("copy");
                        let quality = stream.external_quality.as_deref().unwrap_or("copy");
                        let volume = stream.external_volume.unwrap_or(1.0);

                        // Jačina zvuka i bitrate traže ponovno kodiranje — filter i
                        // `-c:a copy` FFmpeg odbija ("Error opening output files").
                        // Bez izabranog formata ostaje kodek izvora (ako ga FFmpeg kodira).
                        let reencode = fmt != "copy" || quality != "copy" || (volume - 1.0).abs() > 0.001;
                        if reencode {
                            let codec = if fmt != "copy" { fmt.to_string() } else { reencode_codec(&stream.codec) };
                            args.push(format!("-c:a:{}", audio_output_idx));
                            args.push(codec);
                            if quality != "copy" {
                                args.push(format!("-b:a:{}", audio_output_idx));
                                args.push(quality.to_string());
                            }
                        }
                        if (volume - 1.0).abs() > 0.001 {
                            args.push(format!("-filter:a:{}", audio_output_idx));
                            args.push(format!("volume={}", volume));
                            println!("🔊 Applied volume {}% to audio stream {}", (volume * 100.0) as i32, audio_output_idx);
                        }

                        // Per-stream metadata
                        let lang = stream.external_language.as_deref().unwrap_or("und");
                        let lang_title = stream.external_language_title.as_deref().unwrap_or("");
                        args.extend(vec![
                            format!("-metadata:s:a:{}", audio_output_idx),
                            format!("language={}", crate::catalog::legacy_code(lang)),
                            format!("-metadata:s:a:{}", audio_output_idx),
                            format!("title={}", lang_title),
                        ]);
                        println!("🎵 Set external audio metadata at a:{}: {} ({})", audio_output_idx, lang_title, lang);
                        audio_output_idx += 1;
                    }
                    _ => {}
                }
            }
        } else {
            args.extend(vec!["-c:a".to_string(), "copy".to_string()]);
        }

        // Set per-stream SRT metadata
        {
            let mut sub_out_idx = 0;
            for stream in &streams_in_order {
                if !stream.selected { continue; }
                match stream.stream_type.as_str() {
                    "srt_external" => {
                        let lang = stream.external_language.as_deref().unwrap_or("und");
                        let lang_title = stream.external_language_title.as_deref().unwrap_or("");
                        args.extend(vec![
                            format!("-metadata:s:s:{}", sub_out_idx),
                            format!("language={}", crate::catalog::legacy_code(lang)),
                            format!("-metadata:s:s:{}", sub_out_idx),
                            format!("title={}", lang_title),
                        ]);
                        println!("📄 Set SRT metadata at s:{}: {} ({})", sub_out_idx, lang_title, lang);
                        sub_out_idx += 1;
                    }
                    "subtitle" => { sub_out_idx += 1; }
                    _ => {}
                }
            }
        }
        
        // Global MKV title
        if !state.mkv_title.is_empty() {
            args.push("-metadata".to_string());
            args.push(format!("title={}", state.mkv_title));
            println!("🎬 Setting global MKV title: {}", state.mkv_title);
        }
        
        // NAPOMENA: bez `-map_metadata:s 0` — on kopira metapodatke po INDEKSU ulaza,
        // pa svaki eksterni stream ubačen ispred postojećeg pomera jezik/naziv na
        // pogrešnu traku (npr. postojeći titl dobije "und"). FFmpeg podrazumevano
        // kopira metapodatke sa stvarno mapiranog stream-a, a eksternima ih
        // postavljamo eksplicitno iznad.

        // Ensure proper interleaving for large video streams (AV1/HEVC with DV/HDR)
        args.extend(vec![
            "-max_interleave_delta".to_string(),
            "0".to_string()
        ]);
        println!("🔧 Added max_interleave_delta=0 for ADVANCED mode");

    } else {
        // REMUX mode - also use display order
        args.extend(source_input_args(state));
        args.push("-i".to_string());
        args.push(input_file.to_string());
        
        let streams_in_order = state.get_streams_in_display_order();
        
        println!("🔍 Selected streams in DISPLAY ORDER (REMUX mode):");
        let mut video_count = 0;
        let mut audio_count = 0; 
        let mut subtitle_count = 0;

        for stream in &streams_in_order {
            if stream.selected {
                match stream.stream_type.as_str() {
                    "video" => video_count += 1,
                    "audio" => audio_count += 1,
                    "subtitle" => subtitle_count += 1,
                    _ => {}
                }
                println!("  Stream {}: {} ({})", stream.index, stream.stream_type, 
                         stream.title.as_deref().unwrap_or("No title"));
            }
        }

        println!("📊 Total selected: {} video, {} audio, {} subtitle", 
                 video_count, audio_count, subtitle_count);
        
        let mut subtitle_index = 0;
        let mut audio_streams_for_disposition: Vec<(bool, bool)> = Vec::new();
        let mut has_user_default_audio = false;
        let mut has_subtitles = false;

        for stream in &streams_in_order {
            if stream.selected && stream.is_mappable() && stream.stream_type != "srt_external" {
                args.push("-map".to_string());
                args.push(format!("0:{}", stream.index));
                
                // Collect audio disposition info
                if stream.stream_type == "audio" {
                    audio_streams_for_disposition.push((stream.user_default, stream.user_forced));
                    if stream.user_default {
                        has_user_default_audio = true;
                    }
                }
                
                if stream.stream_type == "subtitle" {
                    has_subtitles = true;
                    let disposition = if stream.user_default && stream.user_forced {
                        "default+forced".to_string()
                    } else if stream.user_default {
                        "default".to_string()
                    } else if stream.user_forced {
                        "forced".to_string()
                    } else {
                        "0".to_string()
                    };
                    
                    args.push(format!("-disposition:s:{}", subtitle_index));
                    args.push(disposition);
                    
                    subtitle_index += 1;
                }
            }
        }

        // Apply audio disposition with fallback logic for REMUX mode
        for (idx, (is_default, is_forced)) in audio_streams_for_disposition.iter().enumerate() {
            let mut final_default = *is_default;
            
            // FALLBACK: If no user set default, make first audio default
            if state.options.fallback_default_audio && !has_user_default_audio && idx == 0 {
                final_default = true;
                println!("🎵 FALLBACK: Setting first audio as default (no user preference)");
            }
            
            let disposition = if final_default && *is_forced {
                "default+forced".to_string()
            } else if final_default {
                "default".to_string()
            } else if *is_forced {
                "forced".to_string()
            } else {
                "0".to_string()
            };
            
            args.push(format!("-disposition:a:{}", idx));
            args.push(disposition);
            
            println!("🎵 Audio stream {} disposition: {}", idx, 
                if final_default && *is_forced { "default+forced" }
                else if final_default { "default" }
                else if *is_forced { "forced" }
                else { "none" });
        }
        
        // Copy codec and metadata
        args.extend(vec!["-c".to_string(), "copy".to_string()]);

        // Convert mov_text subtitles to srt for MKV compatibility
        let mut sub_output_idx = 0;
        for stream in &streams_in_order {
            if stream.selected && stream.stream_type == "subtitle" {
                if stream.codec == "mov_text" {
                    args.push(format!("-c:s:{}", sub_output_idx));
                    args.push("srt".to_string());
                    println!("🔄 Converting mov_text subtitle at s:{} to srt for MKV compatibility", sub_output_idx);
                }
                sub_output_idx += 1;
            }
        }

        // Global MKV title
        if !state.mkv_title.is_empty() {
            args.push("-metadata".to_string());
            args.push(format!("title={}", state.mkv_title));
            println!("🎬 Setting global MKV title: {}", state.mkv_title);
        }
        
        // 🔧 KRITIČNA ISPRAVKA: DETALJNO MAPIRANJE METAPODATAKA UMESTO OSNOVNOG map_metadata:s
        // Kreiranje mapova za indekse (potrebno za metadata mapiranje)
        let mut video_index_map = std::collections::HashMap::new();
        let mut audio_index_map = std::collections::HashMap::new(); 
        let mut subtitle_index_map = std::collections::HashMap::new();

        let mut video_counter = 0;
        let mut audio_counter = 0;
        let mut subtitle_counter = 0;

        for stream in &state.streams {
            match stream.stream_type.as_str() {
                "video" => {
                    video_index_map.insert(stream.index, video_counter);
                    video_counter += 1;
                }
                "audio" => {
                    audio_index_map.insert(stream.index, audio_counter);  
                    audio_counter += 1;
                }
                "subtitle" => {
                    subtitle_index_map.insert(stream.index, subtitle_counter);
                    subtitle_counter += 1;
                }
                _ => {}
            }
        }

        // Mapiranje metapodataka u istom redosledu kao stream mapiranje
        let mut output_video_index = 0;
        let mut output_audio_index = 0;
        let mut output_subtitle_index = 0;

        for stream in &streams_in_order {
            if stream.selected && stream.is_mappable() && stream.stream_type != "srt_external" {
                match stream.stream_type.as_str() {
                    "video" => {
                        let input_video_index = video_index_map[&stream.index];
                        args.push(format!("-map_metadata:s:v:{}", output_video_index));
                        args.push(format!("0:s:v:{}", input_video_index));
                        // Remove title metadata for videos (Preferences › Processing)
                        if state.options.clear_video_track_name {
                            args.push(format!("-metadata:s:v:{}", output_video_index));
                            args.push("title=".to_string());
                        }
                        
                        println!("🎥 Video metadata: output v:{} ← input v:{} (global:{})", 
                                output_video_index, input_video_index, stream.index);
                        output_video_index += 1;
                    }
                    "audio" => {
                        let input_audio_index = audio_index_map[&stream.index];
                        args.push(format!("-map_metadata:s:a:{}", output_audio_index));
                        args.push(format!("0:s:a:{}", input_audio_index));
                        
                        println!("🎵 Audio metadata: output a:{} ← input a:{} (global:{})", 
                                output_audio_index, input_audio_index, stream.index);
                        output_audio_index += 1;
                    }
                    "subtitle" => {
                        let input_subtitle_index = subtitle_index_map[&stream.index];
                        args.push(format!("-map_metadata:s:s:{}", output_subtitle_index));
                        args.push(format!("0:s:s:{}", input_subtitle_index));
                        
                        println!("📺 Subtitle metadata: output s:{} ← input s:{} (global:{})", 
                                output_subtitle_index, input_subtitle_index, stream.index);
                        output_subtitle_index += 1;
                    }
                    _ => {}
                }
            }
        }

        // 🔧 NOVA ISPRAVKA: Dodaj max_interleave_delta i za REMUX ako ima subtitle-ova
        if has_subtitles {
            args.extend(vec![
                "-max_interleave_delta".to_string(), 
                "0".to_string()
            ]);
            println!("🔧 Added max_interleave_delta=0 for subtitle streams in REMUX mode");
        }
    }
    
    // Izmene iz panela traka (jezik, naslov, kodna strana titla) — posle svih grana
    args.extend(track_edit_args(state));

    // Attachment-i i chapters — isto za sve režime; izvorni fajl je posle SRT
    // ulaza u embed_srt režimu
    let source_input = if state.operation == "embed_srt" {
        state.streams.iter().filter(|s| s.stream_type == "srt_external" && s.selected).count()
    } else {
        0
    };
    args.extend(attachment_and_chapter_args(state, source_input, state.operation != "advanced"));

    args.extend(vec![
        "-avoid_negative_ts".to_string(), "make_zero".to_string(),
        output_file.to_string()
    ]);
    
    println!("🚀 FFmpeg args prepared: {:?}", args);
    
    Ok(args)
}

/// Izabrani attachment-i (fontovi) + chapters.
/// `explicit_metadata`: režim koristi `-map_metadata:s:...` za trake, što gasi
/// podrazumevano kopiranje metapodataka za SVE stream-ove — tada attachment mora
/// dobiti svoje (filename/mimetype), inače Matroska muxer odbija fajl.
fn attachment_and_chapter_args(state: &AppState, input: usize, explicit_metadata: bool) -> Vec<String> {
    let mut args = Vec::new();
    let attachments: Vec<&crate::models::Stream> =
        state.streams.iter().filter(|s| s.stream_type == "attachment").collect();
    let mut out_t = 0;
    for (in_t, stream) in attachments.iter().enumerate() {
        if !stream.selected {
            continue;
        }
        args.extend([format!("-map"), format!("{}:{}", input, stream.index)]);
        if explicit_metadata {
            args.extend([format!("-map_metadata:s:t:{}", out_t), format!("{}:s:t:{}", input, in_t)]);
        }
        out_t += 1;
    }
    if out_t > 0 {
        args.extend(["-c:t".to_string(), "copy".to_string()]);
    }

    if let Some(ch) = state.streams.iter().find(|s| s.stream_type == "chapters") {
        let source = if ch.selected { input.to_string() } else { "-1".to_string() };
        args.extend(["-map_chapters".to_string(), source]);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};
    use crate::processing::tools;

    fn stream(index: usize, kind: &str, codec: &str, lang: &str, title: &str) -> Stream {
        let mut s = Stream::new(index, kind.into(), codec.into(), Some(lang.into()), Some(title.into()), false, false);
        s.selected = true;
        s
    }

    /// Izvor: video, audio eng "Main", audio ger, SRT eng u cp1250 (bajtovi kakvi jesu) + eksterni SRT
    fn state_with_edits(dir: &Path) -> AppState {
        let mut st = AppState::default();
        st.options = Default::default();
        st.options.clear_video_track_name = true;
        st.streams = vec![
            stream(0, "video", "h264", "und", "Rip by X"),
            stream(1, "audio", "aac", "eng", "Main"),
            stream(2, "audio", "aac", "ger", "No title"),
            stream(3, "subtitle", "subrip", "eng", "Old title"),
        ];
        st.initialize_display_order();
        st.streams[0].user_title = Some("Feature".into());
        st.streams[1].user_language = Some("sr-Latn".into());
        st.streams[1].user_title = Some("Srpski".into());
        st.streams[3].user_language = Some("sr".into());
        st.streams[3].user_title = Some("Srpski titl".into());
        st.streams[3].user_charset = Some("cp1250".into());
        st.srt_language = "en".into();
        st.srt_language_title = "English".into();
        let ext = dir.join("ext.srt").to_string_lossy().to_string();
        let idx = st.add_srt_stream("ext.srt", &ext);
        st.streams.iter_mut().find(|s| s.index == idx).unwrap().user_title = Some("Custom SRT".into());
        st.refresh_operation();
        st
    }

    #[test]
    fn external_audio_volume_reencodes() {
        let mut st = AppState::default();
        st.streams = vec![stream(0, "video", "h264", "und", ""), stream(1, "audio", "aac", "eng", "Main")];
        st.initialize_display_order();
        let idx = st.add_external_audio_stream("c.m4a", "/tmp/c.m4a", "aac");
        st.update_external_stream_settings(idx, None, None, None, Some(1.25), None, None, None);
        st.refresh_operation();
        let a = build_ffmpeg_args(&st, "in.mkv", "out.mkv").unwrap().join(" ");
        // Eksterni audio je posle ugrađenog: a:1
        assert!(a.contains("-c:a:1 aac -filter:a:1 volume=1.25"), "{a}");

        // Samo kvalitet: kodek izvora sa novim bitrate-om
        st.update_external_stream_settings(idx, None, None, None, Some(1.0), Some("192k"), None, None);
        let a = build_ffmpeg_args(&st, "in.mkv", "out.mkv").unwrap().join(" ");
        assert!(a.contains("-c:a:1 aac -b:a:1 192k"), "{a}");
        assert!(!a.contains("volume="), "{a}");

        // Bez izmena: kopija
        st.update_external_stream_settings(idx, None, None, None, None, Some("copy"), None, None);
        let a = build_ffmpeg_args(&st, "in.mkv", "out.mkv").unwrap().join(" ");
        assert!(!a.contains("-c:a:1"), "{a}");
    }

    #[test]
    fn edits_are_written_after_everything_else() {
        let st = state_with_edits(Path::new("/tmp"));
        let a = build_ffmpeg_args(&st, "in.mkv", "out.mkv").unwrap().join(" ");
        assert!(a.contains("-sub_charenc:s:0 cp1250 -i in.mkv"), "{a}");
        let tail = &a[a.find("-metadata:s:v:0 title=Feature").expect(&a)..];
        assert!(tail.contains("-metadata:s:a:0 language=srp -metadata:s:a:0 title=Srpski"), "{a}");
        // Eksterni SRT ide ispred ugrađenog titla: s:0 eksterni, s:1 ugrađeni
        assert!(tail.contains("-metadata:s:s:0 title=Custom SRT"), "{a}");
        assert!(tail.contains("-metadata:s:s:1 language=srp -metadata:s:s:1 title=Srpski titl -c:s:1 srt"), "{a}");
        let edits = bcp47_track_edits(&st);
        assert!(edits.contains(&("track:a1".to_string(), "sr-Latn".to_string())), "{edits:?}");
    }

    fn run(cmd: &str, args: &[&str]) {
        let out = tools::command(cmd).args(args).output().unwrap();
        assert!(out.status.success(), "{cmd} {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    fn probe(file: &Path) -> serde_json::Value {
        let out = tools::command("ffprobe")
            .args(["-v", "error", "-show_streams", "-of", "json"])
            .arg(file)
            .output()
            .unwrap();
        serde_json::from_slice(&out.stdout).unwrap()
    }

    fn subtitle_text(file: &Path, n: usize) -> String {
        let out = tools::command("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(file)
            .args(["-map", &format!("0:s:{n}"), "-f", "srt", "-"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn make_source(dir: &Path) -> PathBuf {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).unwrap();
        let srt = "1\n00:00:01,000 --> 00:00:03,000\nČaša šećera đak\n\n";
        // cp1250 bez dodatnog crate-a: samo slova iz teksta
        let cp: Vec<u8> = srt
            .chars()
            .map(|c| match c {
                'Č' => 0xC8,
                'š' => 0x9A,
                'ć' => 0xE6,
                'đ' => 0xF0,
                c => c as u8,
            })
            .collect();
        std::fs::write(dir.join("cp1250.srt"), &cp).unwrap();
        std::fs::write(dir.join("ext.srt"), "1\n00:00:02,000 --> 00:00:04,000\nExternal\n\n").unwrap();
        let src = dir.join("src.mkv");
        run("ffmpeg", &[
            "-v", "error", "-y",
            "-f", "lavfi", "-i", "testsrc2=size=160x120:rate=25:duration=5",
            "-f", "lavfi", "-i", "sine=duration=5",
            "-i", dir.join("cp1250.srt").to_str().unwrap(),
            "-map", "0", "-map", "1", "-map", "1", "-map", "2",
            "-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac", "-c:s", "copy",
            "-metadata:s:v:0", "title=Rip by X",
            "-metadata:s:a:0", "language=eng", "-metadata:s:a:0", "title=Main",
            "-metadata:s:a:1", "language=ger",
            "-metadata:s:s:0", "language=eng", "-metadata:s:s:0", "title=Old title",
            src.to_str().unwrap(),
        ]);
        src
    }

    fn check_output(out: &Path) {
        let j = probe(out);
        let streams = j["streams"].as_array().unwrap();
        let tag = |i: usize, k: &str| streams[i]["tags"][k].as_str().unwrap_or("").to_string();
        assert_eq!(tag(0, "title"), "Feature");
        assert_eq!(tag(1, "title"), "Srpski");
        assert_eq!(tag(2, "language"), "ger", "nedirnuta traka ostaje");
        // Eksterni SRT je u listi ispred ugrađenog titla
        assert_eq!(tag(3, "title"), "Custom SRT");
        assert_eq!(tag(4, "title"), "Srpski titl");
        assert_eq!(tag(4, "language"), "srp");
        assert!(subtitle_text(out, 0).contains("External"));
        assert!(subtitle_text(out, 1).contains("Čaša šećera đak"), "{}", subtitle_text(out, 1));
    }

    /// Pravi ffmpeg / mkvmerge na sintetičkom fajlu: cargo test -- --ignored
    #[test]
    #[ignore]
    fn edits_end_to_end() {
        let dir = std::env::temp_dir().join(format!("mkvp-edits-{}", std::process::id()));
        let src = make_source(&dir);
        let st = state_with_edits(&dir);
        let src_s = src.to_string_lossy().to_string();

        // FFmpeg + mkvpropedit (BCP 47)
        let out = dir.join("ff.mkv");
        let args = build_ffmpeg_args(&st, &src_s, out.to_str().unwrap()).unwrap();
        let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        run("ffmpeg", &refs);
        check_output(&out);
        if !tools::is_available("mkvpropedit") || !tools::is_available("mkvmerge") {
            eprintln!("MKVToolNix not installed: skipping the mkvpropedit/mkvmerge part");
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        for (sel, tag) in bcp47_track_edits(&st) {
            run("mkvpropedit", &[out.to_str().unwrap(), "--edit", &sel, "--set", &format!("language={tag}")]);
        }
        let mk = tools::command("mkvmerge").arg("-J").arg(&out).output().unwrap();
        let mk: serde_json::Value = serde_json::from_slice(&mk.stdout).unwrap();
        assert_eq!(mk["tracks"][1]["properties"]["language_ietf"], "sr-Latn");

        // MKVMerge
        let out = dir.join("mm.mkv");
        let args = crate::processing::mkvmerge::build_mkvmerge_args(&st, &src_s, out.to_str().unwrap()).unwrap();
        let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let status = tools::command("mkvmerge").args(&refs).status().unwrap();
        assert!(status.code().unwrap_or(2) < 2, "mkvmerge {refs:?}");
        check_output(&out);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
