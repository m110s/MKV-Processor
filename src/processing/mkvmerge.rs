// processing/mkvmerge.rs - FINALNA VERZIJA sa track order kontrolom
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;

use crate::models::AppState;
use crate::processing::generate_output_filename;

// 🎯 NOVO: Import ProgressUpdate struct
use crate::processing::progress_parser::ProgressUpdate;

#[allow(dead_code)]
pub fn run_mkvmerge_processing(
    state: AppState,
    cancel_flag: Arc<AtomicBool>,
) -> Result<String, String> {
    let input_file = state.input_file.as_ref().ok_or("No input file")?.clone();
    let output_file = generate_output_filename(&state);
    
    let args = build_mkvmerge_args(&state, &input_file, &output_file)?;
    
    crate::processing::mkvmerge_progress::run_mkvmerge_with_progress_monitoring(
        args,
        output_file,
        cancel_flag,
        state.video_duration,
        None,
    )
}

pub fn run_mkvmerge_processing_with_progress(
    state: AppState,
    cancel_flag: Arc<AtomicBool>,
    progress_tx: Option<Sender<ProgressUpdate>>,
) -> Result<String, String> {
    let input_file = state.input_file.as_ref().ok_or("No input file")?.clone();
    let output_file = generate_output_filename(&state);
    
    let args = build_mkvmerge_args(&state, &input_file, &output_file)?;
    
    crate::processing::mkvmerge_progress::run_mkvmerge_with_progress_monitoring(
        args,
        output_file,
        cancel_flag,
        state.video_duration,
        progress_tx,
    )
}

/// 🎯 FINALNA MKVMERGE SINTAKSA - sa track order kontrolom
fn build_mkvmerge_args(state: &AppState, input_file: &str, output_file: &str) -> Result<Vec<String>, String> {
    let mut args: Vec<String> = vec![
        "--output".to_string(), output_file.to_string(),
        "--gui-mode".to_string(),
    ];
    
    // Global title
    if !state.mkv_title.is_empty() {
        args.extend(vec![
            "--title".to_string(), 
            state.mkv_title.clone()
        ]);
        println!("🎬 Setting global MKV title: {}", state.mkv_title);
    }
    
    // 🎯 NOVO: Calculate and add track order parameter
    let track_order = calculate_mkvmerge_track_order(state);
    if !track_order.is_empty() {
        args.extend(vec![
            "--track-order".to_string(),
            track_order.clone()
        ]);
        println!("🔄 Setting track order: {}", track_order);
    }
    
    if state.operation == "embed_srt" {
        let srt_file = state.srt_file.clone().ok_or("No SRT file")?;
        let streams_in_order = state.get_streams_in_display_order();
        
        println!("🔍 Selected streams in DISPLAY ORDER (MKVMERGE SRT mode):");
        for stream in &streams_in_order {
            if stream.selected {
                println!("  Stream {}: {} ({})", stream.index, stream.stream_type, 
                         stream.title.as_deref().unwrap_or("No title"));
            }
        }
        
        // Collect selected tracks from main file
        let mut selected_video_tracks = Vec::new();
        let mut selected_audio_tracks = Vec::new(); 
        let mut selected_subtitle_tracks = Vec::new();
        
        // Track info for disposition mapping
        let mut audio_track_info = Vec::new(); // (original_index, user_default, user_forced)
        let mut subtitle_track_info = Vec::new(); // (original_index, user_default, user_forced)
        
        for stream in &streams_in_order {
            if stream.selected && stream.stream_type != "attachment" && stream.stream_type != "srt_external" {
                match stream.stream_type.as_str() {
                    "video" => selected_video_tracks.push(stream.index.to_string()),
                    "audio" => {
                        selected_audio_tracks.push(stream.index.to_string());
                        audio_track_info.push((stream.index, stream.user_default, stream.user_forced));
                    }
                    "subtitle" => {
                        selected_subtitle_tracks.push(stream.index.to_string());
                        subtitle_track_info.push((stream.index, stream.user_default, stream.user_forced));
                    }
                    _ => {}
                }
            }
        }
        
        // ========== INPUT 0: MAIN VIDEO FILE ========== 
        
        // Track selection for main file
        if !selected_video_tracks.is_empty() {
            args.extend(vec!["--video-tracks".to_string(), selected_video_tracks.join(",")]);
        }
        if !selected_audio_tracks.is_empty() {
            args.extend(vec!["--audio-tracks".to_string(), selected_audio_tracks.join(",")]);
        }
        if !selected_subtitle_tracks.is_empty() {
            args.extend(vec!["--subtitle-tracks".to_string(), selected_subtitle_tracks.join(",")]);
        }
        
        // 🎯 ISPRAVKA: Pokušaj alternativnu sintaksu za disposition
        let mut has_user_default_audio = false;
        
        // Check if user set any audio as default
        for (_, is_default, _) in &audio_track_info {
            if *is_default {
                has_user_default_audio = true;
                break;
            }
        }
        
        // 🚀 ALTERNATIVNA SINTAKSA 1: --default-track umesto --default-track-flag
        for (i, (original_track_id, user_default, user_forced)) in audio_track_info.iter().enumerate() {
            let mut final_default = *user_default;
            
            // FALLBACK: First audio = default if no user preference
            if !has_user_default_audio && i == 0 {
                final_default = true;
                println!("🎵 FALLBACK: Setting first audio as default");
            }
            
            if final_default {
                args.extend(vec![
                    "--default-track".to_string(),
                    format!("{}:1", original_track_id), // 1 = yes, 0 = no
                ]);
            } else {
                args.extend(vec![
                    "--default-track".to_string(),
                    format!("{}:0", original_track_id),
                ]);
            }
            
            if *user_forced {
                args.extend(vec![
                    "--forced-track".to_string(),
                    format!("{}:1", original_track_id),
                ]);
            }
            
            println!("🎵 Audio track {} disposition: default={}, forced={}", 
                     original_track_id, final_default, user_forced);
        }
        
        // Subtitle disposition for main file tracks 
        for (original_track_id, user_default, user_forced) in &subtitle_track_info {
            if *user_default {
                args.extend(vec![
                    "--default-track".to_string(),
                    format!("{}:1", original_track_id),
                ]);
            } else {
                args.extend(vec![
                    "--default-track".to_string(),
                    format!("{}:0", original_track_id),
                ]);
            }
            
            if *user_forced {
                args.extend(vec![
                    "--forced-track".to_string(),
                    format!("{}:1", original_track_id),
                ]);
            }
            
            println!("📺 Subtitle track {} disposition: default={}, forced={}", 
                     original_track_id, user_default, user_forced);
        }
        
        // 🚀 ADD MAIN VIDEO FILE (input 0) - POSLE svih argumenata za njega
        args.push(input_file.to_string());
        
        // ========== INPUT 1: SRT FILE ========== 
        
        // 🚀 SRT args - MORA PRE SRT fajla!
        args.extend(vec![
            "--sub-charset".to_string(), format!("0:{}", state.srt_encoding),
            "--language".to_string(), format!("0:{}", state.srt_language),
            "--track-name".to_string(), format!("0:{}", state.srt_language_title),
        ]);
        
        // SRT disposition (track 0 u SRT fajlu) - ALTERNATIVNA SINTAKSA
        if state.srt_default {
            args.extend(vec![
                "--default-track".to_string(), 
                "0:1".to_string() // track 0 iz SRT fajla = default
            ]);
        }
        if state.srt_forced {
            args.extend(vec![
                "--forced-track".to_string(), 
                "0:1".to_string() // track 0 iz SRT fajla = forced
            ]);
        }
        
        // 🚀 ADD SRT FILE (input 1) - POSLE svih argumenata za njega
        args.push(srt_file);
        
        println!("🎯 Correct MKVMerge syntax: args before each input file");
        
    } else {
        // REMUX mode - single input file
        let streams_in_order = state.get_streams_in_display_order();
        
        println!("🔍 Selected streams in DISPLAY ORDER (MKVMERGE REMUX mode):");
        for stream in &streams_in_order {
            if stream.selected {
                println!("  Stream {}: {} ({})", stream.index, stream.stream_type, 
                         stream.title.as_deref().unwrap_or("No title"));
            }
        }
        
        let mut selected_video_tracks = Vec::new();
        let mut selected_audio_tracks = Vec::new();
        let mut selected_subtitle_tracks = Vec::new();
        let mut has_user_default_audio = false;
        
        // Track info for disposition
        let mut audio_track_info = Vec::new();
        let mut subtitle_track_info = Vec::new();
        
        // Collect tracks
        for stream in &streams_in_order {
            if stream.selected && stream.stream_type != "attachment" && stream.stream_type != "srt_external" {
                match stream.stream_type.as_str() {
                    "video" => selected_video_tracks.push(stream.index.to_string()),
                    "audio" => {
                        selected_audio_tracks.push(stream.index.to_string());
                        audio_track_info.push((stream.index, stream.user_default, stream.user_forced));
                        if stream.user_default { has_user_default_audio = true; }
                    }
                    "subtitle" => {
                        selected_subtitle_tracks.push(stream.index.to_string());
                        subtitle_track_info.push((stream.index, stream.user_default, stream.user_forced));
                    }
                    _ => {}
                }
            }
        }
        
        // Track selection
        if !selected_video_tracks.is_empty() {
            args.extend(vec!["--video-tracks".to_string(), selected_video_tracks.join(",")]);
        }
        if !selected_audio_tracks.is_empty() {
            args.extend(vec!["--audio-tracks".to_string(), selected_audio_tracks.join(",")]);
        }
        if !selected_subtitle_tracks.is_empty() {
            args.extend(vec!["--subtitle-tracks".to_string(), selected_subtitle_tracks.join(",")]);
        }
        
        // 🚀 ALTERNATIVNA SINTAKSA za REMUX disposition
        for (i, (original_track_id, user_default, user_forced)) in audio_track_info.iter().enumerate() {
            let mut final_default = *user_default;
            
            if !has_user_default_audio && i == 0 {
                final_default = true;
                println!("🎵 FALLBACK: Setting first audio as default");
            }
            
            if final_default {
                args.extend(vec![
                    "--default-track".to_string(),
                    format!("{}:1", original_track_id),
                ]);
            } else {
                args.extend(vec![
                    "--default-track".to_string(),
                    format!("{}:0", original_track_id),
                ]);
            }
            
            if *user_forced {
                args.extend(vec![
                    "--forced-track".to_string(),
                    format!("{}:1", original_track_id),
                ]);
            }
            
            println!("🎵 REMUX Audio track {} disposition: default={}, forced={}", 
                     original_track_id, final_default, user_forced);
        }
        
        // Subtitle disposition for REMUX
        for (original_track_id, user_default, user_forced) in &subtitle_track_info {
            if *user_default {
                args.extend(vec![
                    "--default-track".to_string(),
                    format!("{}:1", original_track_id),
                ]);
            } else {
                args.extend(vec![
                    "--default-track".to_string(),
                    format!("{}:0", original_track_id),
                ]);
            }
            
            if *user_forced {
                args.extend(vec![
                    "--forced-track".to_string(),
                    format!("{}:1", original_track_id),
                ]);
            }
            
            println!("📺 REMUX Subtitle track {} disposition: default={}, forced={}", 
                     original_track_id, user_default, user_forced);
        }
        
        // Add input file
        args.push(input_file.to_string());
    }
    
    println!("🚀 MKVMerge args prepared: {:?}", args);
    
    Ok(args)
}

/// 🎯 NOVA FUNKCIJA: Calculate track order for mkvmerge based on display order
fn calculate_mkvmerge_track_order(state: &AppState) -> String {
    let streams_in_order = state.get_streams_in_display_order();
    let mut track_order_pairs = Vec::new();
    
    // For embed_srt mode, we have 2 input files:
    // - Input 0: Main video file  
    // - Input 1: SRT file
    
    if state.operation == "embed_srt" {
        println!("🔄 Calculating track order for EMBED_SRT mode");
        
        // Map each selected stream to its file_id:track_id format
        for stream in &streams_in_order {
            if stream.selected {
                match stream.stream_type.as_str() {
                    "srt_external" => {
                        // SRT file is input 1, track 0
                        track_order_pairs.push("1:0".to_string());
                        println!("🔄   SRT: 1:0 (input 1, track 0)");
                    }
                    "attachment" => {
                        // Skip chapters for track order
                        continue;
                    }
                    _ => {
                        // All other streams come from main video file (input 0)
                        track_order_pairs.push(format!("0:{}", stream.index));
                        println!("🔄   {}: 0:{} (input 0, track {})", 
                                 stream.stream_type, stream.index, stream.index);
                    }
                }
            }
        }
    } else {
        // For remux mode, we have 1 input file:
        // - Input 0: Main video file
        println!("🔄 Calculating track order for REMUX mode");
        
        for stream in &streams_in_order {
            if stream.selected && stream.stream_type != "attachment" && stream.stream_type != "srt_external" {
                track_order_pairs.push(format!("0:{}", stream.index));
                println!("🔄   {}: 0:{} (input 0, track {})", 
                         stream.stream_type, stream.index, stream.index);
            }
        }
    }
    
    let result = track_order_pairs.join(",");
    println!("🔄 Final track order: {}", result);
    result
}
