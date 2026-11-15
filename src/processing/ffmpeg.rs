use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;

use crate::models::AppState;
use crate::processing::generate_output_filename;

// 🎯 NOVO: Import ProgressUpdate struct
use crate::processing::progress_parser::ProgressUpdate;

#[allow(dead_code)]
pub fn run_ffmpeg_processing(
    state: AppState,
    cancel_flag: Arc<AtomicBool>,
) -> Result<String, String> {
    let input_file = state.input_file.as_ref().ok_or("No input file")?.clone();
    let output_file = generate_output_filename(&state);
    
    // 🎯 KORAK 3: Minimalan ffmpeg.rs - samo poziv progress parser-a
    let args = build_ffmpeg_args(&state, &input_file, &output_file)?;
    
    // 🎯 SVA progress logika u progress_parser.rs - BEZ progress channel ovde
    crate::processing::progress_parser::run_ffmpeg_with_progress_monitoring(
        args,
        output_file,
        cancel_flag,
        state.video_duration,
        None, // No progress channel - will be handled in processing_control.rs
    )
}

// 🎯 NOVO: Function with progress channel support
pub fn run_ffmpeg_processing_with_progress(
    state: AppState,
    cancel_flag: Arc<AtomicBool>,
    progress_tx: Option<Sender<ProgressUpdate>>,
) -> Result<String, String> {
    let input_file = state.input_file.as_ref().ok_or("No input file")?.clone();
    let output_file = generate_output_filename(&state);
    
    let args = build_ffmpeg_args(&state, &input_file, &output_file)?;
    
    // 🎯 Progress monitoring sa channel
    let result = crate::processing::progress_parser::run_ffmpeg_with_progress_monitoring(
        args,
        output_file,
        cancel_flag,
        state.video_duration,
        progress_tx, // Pass progress channel
    );

    if let Ok(output) = &result {
        apply_bcp47_language_tags(&state, output);
    }
    result
}

/// FFmpeg upisuje jezik samo u legacy Matroska element (ISO 639-2), pa se BCP 47
/// tagovi sa scriptom/regionom ("sr-Latn", "pt-BR") gube. Posle muxovanja ih
/// `mkvpropedit` upisuje u mestu (sekunda, bez remuxa) — on postavlja oba elementa.
/// Ako mkvpropedit nije dostupan ili ne uspe, fajl ostaje validan sa ISO 639-2 kodom.
fn apply_bcp47_language_tags(state: &AppState, output_file: &str) {
    let edits = bcp47_track_edits(state);
    if edits.is_empty() {
        return;
    }
    if !crate::app::config::ConfigManager::is_engine_available("mkvpropedit") {
        println!("ℹ️ mkvpropedit not available — BCP 47 tags kept as ISO 639-2 only");
        return;
    }

    let mut args = vec![output_file.to_string()];
    for (selector, tag) in &edits {
        args.extend([
            "--edit".to_string(), selector.clone(),
            "--set".to_string(), format!("language={}", tag),
        ]);
    }
    println!("🏷️ mkvpropedit BCP 47 fixups: {:?}", edits);

    match std::process::Command::new("mkvpropedit").args(&args).output() {
        Ok(out) if out.status.success() || out.status.code() == Some(1) => {} // 1 = samo upozorenja
        Ok(out) => println!(
            "⚠️ mkvpropedit failed ({}): {}",
            out.status,
            String::from_utf8_lossy(&out.stdout).trim()
        ),
        Err(e) => println!("⚠️ mkvpropedit launch error: {}", e),
    }
}

/// (mkvpropedit selektor, BCP 47 tag) za eksterne stream-ove čiji tag ne može
/// da se izrazi kao ISO 639-2. Brojanje prati redosled mapiranja u build_ffmpeg_args
/// (display order, selected && mappable) — mkvpropedit broji trake po tipu od 1.
fn bcp47_track_edits(state: &AppState) -> Vec<(String, String)> {
    // Remux ne mapira eksterne stream-ove
    if state.operation == "remux" {
        return Vec::new();
    }
    let mut edits = Vec::new();
    let (mut audio_no, mut sub_no) = (0, 0);
    for stream in state.get_streams_in_display_order() {
        if !stream.selected || !stream.is_mappable() {
            continue;
        }
        let selector = match stream.stream_type.as_str() {
            "audio" | "audio_external" => { audio_no += 1; format!("track:a{}", audio_no) }
            "subtitle" | "srt_external" => { sub_no += 1; format!("track:s{}", sub_no) }
            _ => continue,
        };
        if !stream.is_external() {
            continue;
        }
        if let Some(tag) = stream.external_language.as_deref() {
            let roundtrip = crate::catalog::normalize_language(&crate::catalog::legacy_code(tag));
            if roundtrip.as_deref() != Some(tag) {
                edits.push((selector, tag.to_string()));
            }
        }
    }
    edits
}

/// 🎯 BUILD FFMPEG ARGS - čista funkcija, bez I/O operacija
fn build_ffmpeg_args(state: &AppState, input_file: &str, output_file: &str) -> Result<Vec<String>, String> {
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
                    "attachment" | "cover_art" => {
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
            if !has_user_default_audio && idx == 0 {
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
                        // Remove title metadata for videos
                        args.push(format!("-metadata:s:v:{}", output_video_index));
                        args.push("title=".to_string());
                        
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
            if !has_user_default_audio && idx == 0 {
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

                        if fmt != "copy" {
                            args.push(format!("-c:a:{}", audio_output_idx));
                            args.push(fmt.to_string());
                            if quality != "copy" {
                                args.push(format!("-b:a:{}", audio_output_idx));
                                args.push(quality.to_string());
                            }
                        }
                        if volume != 1.0 {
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
            if !has_user_default_audio && idx == 0 {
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
                        // Remove title metadata for videos (optional - možeš ostaviti)
                        args.push(format!("-metadata:s:v:{}", output_video_index));
                        args.push("title=".to_string());
                        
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
    
    args.extend(vec![
        "-avoid_negative_ts".to_string(), "make_zero".to_string(),
        output_file.to_string()
    ]);
    
    println!("🚀 FFmpeg args prepared: {:?}", args);
    
    Ok(args)
}
