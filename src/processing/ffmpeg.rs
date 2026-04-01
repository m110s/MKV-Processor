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
    crate::processing::progress_parser::run_ffmpeg_with_progress_monitoring(
        args,
        output_file,
        cancel_flag,
        state.video_duration,
        progress_tx, // Pass progress channel
    )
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
        let srt_file = state.srt_file.clone().ok_or("No SRT file")?;
        
        args.extend(vec![
            "-f".to_string(), "srt".to_string(),
            "-sub_charenc".to_string(), state.srt_encoding.clone(),
            "-i".to_string(), srt_file,
            "-i".to_string(), input_file.to_string()
        ]);
        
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
        
        // Map streams in display order
        let mut subtitle_streams_for_disposition: Vec<(bool, bool)> = Vec::new();
        
        for stream in &streams_in_order {
            if stream.selected {
                match stream.stream_type.as_str() {
                    "srt_external" => {
                        // Map external SRT file
                        args.push("-map".to_string());
                        args.push("0:0".to_string()); // SRT is first input
                        subtitle_streams_for_disposition.push((stream.user_default, stream.user_forced));
                        println!("🎯 Mapped SRT file as subtitle");
                    }
                    "attachment" | "cover_art" => {
                        // Skip attachments/chapters/cover art
                        continue;
                    }
                    _ => {
                        // Map regular streams from video file
                        args.push("-map".to_string());
                        args.push(format!("1:{}", stream.index)); // Video file is second input
                        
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
                        // ISPRAVKA: SRT metadata - mapira se PRVI jer je PRVI u redosledu
                        args.extend(vec![
                            format!("-metadata:s:s:{}", output_subtitle_index), 
                            format!("language={}", state.srt_language),
                            format!("-metadata:s:s:{}", output_subtitle_index), 
                            format!("title={}", state.srt_language_title)
                        ]);
                        println!("🇷🇸 Setting SRT metadata: s:{} language={}, title={}", 
                                output_subtitle_index, state.srt_language, state.srt_language_title);
                        output_subtitle_index += 1;
                    }
                    "video" => {
                        let input_video_index = video_index_map[&stream.index];
                        args.push(format!("-map_metadata:s:v:{}", output_video_index));
                        args.push(format!("1:s:v:{}", input_video_index));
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
                        args.push(format!("1:s:a:{}", input_audio_index));
                        
                        println!("🎵 Audio metadata: output a:{} ← input a:{} (global:{})", 
                                output_audio_index, input_audio_index, stream.index);
                        output_audio_index += 1;
                    }
                    "subtitle" => {
                        let input_subtitle_index = subtitle_index_map[&stream.index];
                        args.push(format!("-map_metadata:s:s:{}", output_subtitle_index));
                        args.push(format!("1:s:s:{}", input_subtitle_index));
                        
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
        // ADVANCED mode - handles external audio AND SRT
        args.push("-i".to_string());
        args.push(input_file.to_string());
        
        // Add external audio if present
        let has_external_audio = state.external_audio_file.is_some();
        if has_external_audio {
            let audio_file = state.external_audio_file.clone().unwrap();
            
            // Apply delay BEFORE input (if set)
            if state.external_audio_delay != 0 {
                args.extend(vec![
                    "-itsoffset".to_string(),
                    format!("{}ms", state.external_audio_delay)
                ]);
                println!("⏱️ Audio delay BEFORE input: {}ms", state.external_audio_delay);
            }
            
            args.push("-i".to_string());
            args.push(audio_file);
            println!("🎵 Added external audio input");
        }
        
        // Add SRT if present
        let has_srt = state.srt_file.is_some();
        let srt_input_index = if has_external_audio && has_srt {
            2 // Video=0, Audio=1, SRT=2
        } else if has_external_audio || has_srt {
            1 // Video=0, (Audio or SRT)=1
        } else {
            0 // No external inputs
        };
        
        if has_srt {
            let srt_file = state.srt_file.clone().unwrap();
            args.extend(vec![
                "-f".to_string(), "srt".to_string(),
                "-sub_charenc".to_string(), state.srt_encoding.clone(),
                "-i".to_string(), srt_file,
            ]);
            println!("📄 Added SRT input at index {}", srt_input_index);
        }
        
        let streams_in_order = state.get_streams_in_display_order();
        
        println!("🔍 Selected streams in DISPLAY ORDER (ADVANCED mode):");
        let mut video_count = 0;
        let mut audio_count = 0; 
        let mut subtitle_count = 0;

        for stream in &streams_in_order {
            if stream.selected {
                match stream.stream_type.as_str() {
                    "video" => video_count += 1,
                    "audio" => audio_count += 1,
                    "subtitle" => subtitle_count += 1,
                    "srt_external" => subtitle_count += 1,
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

        // Map all streams in display order (including external audio and SRT)
        // External audio input index: 1 if no SRT before it, or depends on input order
        let external_audio_input_idx = if has_external_audio { 1 } else { 0 };

        for stream in &streams_in_order {
            if stream.selected && stream.is_mappable() {
                match stream.stream_type.as_str() {
                    "srt_external" => {
                        if has_srt {
                            args.push("-map".to_string());
                            args.push(format!("{}:0", srt_input_index));
                            subtitle_streams_for_disposition.push((stream.user_default, stream.user_forced));
                            println!("📄 Mapped SRT stream from input {}", srt_input_index);
                        }
                    }
                    "audio_external" => {
                        if has_external_audio {
                            args.push("-map".to_string());
                            args.push(format!("{}:0", external_audio_input_idx));
                            audio_streams_for_disposition.push((stream.user_default, stream.user_forced));
                            if stream.user_default {
                                has_user_default_audio = true;
                            }
                            println!("🎵 Mapped external audio stream in display order");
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
        
        // Audio codec settings based on external audio configuration
        if has_external_audio {
            let audio_format = &state.external_audio_format;
            let audio_quality = &state.external_audio_quality;
            
            if audio_format == "copy" {
                args.extend(vec!["-c:a".to_string(), "copy".to_string()]);
            } else {
                args.extend(vec!["-c:a".to_string(), audio_format.clone()]);
                
                if audio_quality != "copy" {
                    args.extend(vec!["-b:a".to_string(), audio_quality.clone()]);
                }
            }
            
            // Audio volume adjustment
            if state.external_audio_volume != 1.0 {
                args.extend(vec![
                    "-filter:a:0".to_string(), 
                    format!("volume={}", state.external_audio_volume)
                ]);
                println!("🔊 Applied audio volume: {}%", (state.external_audio_volume * 100.0) as i32);
            }
            
            // Set external audio metadata
            let external_audio_index = audio_streams_for_disposition.len() - 1; // Last audio stream
            args.extend(vec![
                format!("-metadata:s:a:{}", external_audio_index),
                format!("language={}", state.external_audio_language),
                format!("-metadata:s:a:{}", external_audio_index),
                format!("title={}", state.external_audio_language_title)
            ]);
            println!("🎵 Set external audio metadata: {} ({})", 
                    state.external_audio_language_title, state.external_audio_language);
        } else {
            // No external audio - copy all audio
            args.extend(vec!["-c:a".to_string(), "copy".to_string()]);
        }
        
        // Set SRT metadata if present
        if has_srt {
            // Find SRT position in subtitle streams
            let srt_position = subtitle_streams_for_disposition.iter()
                .enumerate()
                .position(|(idx, _)| {
                    streams_in_order.iter()
                        .filter(|s| s.selected && (s.stream_type == "subtitle" || s.stream_type == "srt_external"))
                        .nth(idx)
                        .map(|s| s.stream_type == "srt_external")
                        .unwrap_or(false)
                })
                .unwrap_or(0);
            
            args.extend(vec![
                format!("-metadata:s:s:{}", srt_position),
                format!("language={}", state.srt_language),
                format!("-metadata:s:s:{}", srt_position),
                format!("title={}", state.srt_language_title),
            ]);
            
            println!("📄 Set SRT metadata: {} ({}) at position {}", 
                state.srt_language_title, state.srt_language, srt_position);
        }
        
        // Global MKV title
        if !state.mkv_title.is_empty() {
            args.push("-metadata".to_string());
            args.push(format!("title={}", state.mkv_title));
            println!("🎬 Setting global MKV title: {}", state.mkv_title);
        }
        
        // Copy all stream metadata from main file
        args.extend(vec![
            "-map_metadata:s".to_string(), "0".to_string(),
        ]);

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
