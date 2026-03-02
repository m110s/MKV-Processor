// processing/mkvmerge_progress.rs - ISPRAVLJENA VERZIJA za GUI mode
use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use std::process::{Command, Stdio};
use std::fs;

// 🎯 Import shared ProgressUpdate struct
use crate::processing::progress_parser::ProgressUpdate;

// 🚀 MKVMerge GUI mode progress monitoring - ISPRAVLJENA VERZIJA
pub fn run_mkvmerge_with_progress_monitoring(
    args: Vec<String>,
    output_file: String,
    cancel_flag: Arc<AtomicBool>,
    _video_duration: Option<f64>, // MKVMerge koristi procenat-based progress
    progress_tx: Option<Sender<ProgressUpdate>>,
) -> Result<String, String> {
    println!("🚀 Starting MKVMerge with GUI mode progress monitoring");
    println!("🔧 MKVMerge args: {:?}", args);
    
    // Spawn MKVMerge
    let mut child = Command::new("mkvmerge")
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Error starting MKVMerge: {}", e))?;
    
    let mkvmerge_pid = child.id();
    if let Err(e) = fs::write("/tmp/mkv_processor_mkvmerge.pid", mkvmerge_pid.to_string()) {
        println!("⚠️ Error writing MKVMerge PID file: {}", e);
    } else {
        println!("💾 Saved MKVMerge PID: {}", mkvmerge_pid);
    }
    
    // 🎯 MKVMerge GUI mode progress parsing - različito od FFmpeg-a
    let stdout = child.stdout.take().ok_or("Failed to capture stdout")?;
    let stderr = child.stderr.take().ok_or("Failed to capture stderr")?;
    let cancel_flag_progress = cancel_flag.clone();
    
    // 🚀 MKVMERGE GUI MODE PROGRESS THREAD - čita GUI poruke sa stdout-a
    if let Some(progress_sender) = progress_tx {
        let cancel_for_progress = cancel_flag_progress.clone();
        thread::spawn(move || {
            mkvmerge_gui_mode_parser(
                stdout,
                cancel_for_progress,
                progress_sender,
            );
        });
    }
    
    // 🚀 ERROR MONITORING THREAD - čita sa stderr-a
    let cancel_for_stderr = cancel_flag_progress.clone();
    thread::spawn(move || {
        let reader = BufReader::new(stderr);
        for line in reader.lines() {
            if cancel_for_stderr.load(Ordering::Relaxed) {
                break;
            }
            
            if let Ok(line) = line {
                // Log MKVMerge warnings and errors
                if line.contains("Error") || line.contains("error") || 
                   line.contains("Warning") || line.contains("warning") {
                    println!("🔥 MKVMerge stderr: {}", line);
                }
                // Takođe log i normalne poruke za debug
                else if !line.trim().is_empty() {
                    println!("📝 MKVMerge stderr: {}", line);
                }
            }
        }
        println!("🔍 MKVMerge stderr monitoring stopped");
    });
    
    // Wait for MKVMerge completion
    loop {
        if cancel_flag.load(Ordering::Relaxed) {
            println!("🛑 Cancel signal received - stopping MKVMerge");
            cleanup_mkvmerge_processes(&output_file);
            return Err("Cancelled by user".to_string());
        }
        
        match child.try_wait() {
            Ok(Some(status)) => {
                let _ = fs::remove_file("/tmp/mkv_processor_mkvmerge.pid");
                
                if status.success() {
                    println!("✅ MKVMerge completed successfully");
                    return Ok(output_file);
                } else {
                    let exit_code = status.code().unwrap_or(-1);
                    if exit_code == 130 || exit_code == 143 || exit_code == 137 {
                        println!("🛑 MKVMerge cancelled by user (exit code: {})", exit_code);
                        return Err("Cancelled by user".to_string());
                    } else {
                        return Err(format!("MKVMerge error: exit code {}", exit_code));
                    }
                }
            }
            Ok(None) => {
                thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(e) => {
                cleanup_mkvmerge_processes(&output_file);
                return Err(format!("Error waiting for MKVMerge: {}", e));
            }
        }
    }
}

// 🚀 MKVMerge GUI mode parser - JEDNOSTAVNA VERZIJA koja se oslanja na main loop
fn mkvmerge_gui_mode_parser(
    stdout: std::process::ChildStdout,
    cancel_flag: Arc<AtomicBool>,
    progress_tx: Sender<ProgressUpdate>,
) {
    let reader = BufReader::new(stdout);
    let mut last_percentage = 0u8;
    let mut last_update_time = Instant::now();
    let start_time = Instant::now();
    
    println!("🔍 MKVMerge GUI mode progress monitoring started (simplified)");
    
    for line in reader.lines() {
        if cancel_flag.load(Ordering::Relaxed) {
            break;
        }
        
        if let Ok(line) = line {
            // Reduced logging - samo važne poruke
            if line.contains("#GUI#") || line.contains("Progress:") || line.contains("%") {
                println!("📥 MKVMerge: {}", line);
            }
            
            // 🎯 JEDNOSTAVNO: Samo parsiranje progress-a, completion prepuštamo main loop-u
            if let Some(percentage) = parse_mkvmerge_gui_line(&line) {
                let now = Instant::now();
                
                let should_update = percentage != last_percentage || 
                                  now.duration_since(last_update_time) >= Duration::from_secs(1);
                
                if should_update {
                    // 🎯 CLAMP na 99% - main loop će poslati 100% kada process završi
                    let clamped_percentage = percentage.min(99);
                    let eta = calculate_mkvmerge_eta(clamped_percentage, start_time);
                    
                    let update = ProgressUpdate {
                        percentage: clamped_percentage,
                        eta_seconds: eta,
                    };
                    
                    if let Err(_) = progress_tx.send(update) {
                        println!("⚠️ MKVMerge progress channel disconnected");
                        return;
                    }
                    
                    last_percentage = clamped_percentage;
                    last_update_time = now;
                    
                    if clamped_percentage % 10 == 0 && clamped_percentage > 0 {
                        println!("📊 MKVMerge Progress: {}%", clamped_percentage);
                    }
                }
            }
        }
    }
    
    println!("🔍 MKVMerge progress monitoring stopped - main loop will handle completion");
}

// 🎯 Parse MKVMerge GUI mode line - NOVA IMPLEMENTACIJA
fn parse_mkvmerge_gui_line(line: &str) -> Option<u8> {
    // MKVMerge GUI format: #GUI#progress#value
    if line.starts_with("#GUI#progress#") {
        if let Some(progress_part) = line.strip_prefix("#GUI#progress#") {
            // Format je obično #GUI#progress#50 (za 50%)
            if let Ok(percentage) = progress_part.trim().parse::<u8>() {
                return Some(percentage.min(99)); // Cap na 99% do završetka
            }
        }
    }
    
    // Alternativni format: #GUI#muxing_progress#key1=value1#key2=value2
    if line.contains("#GUI#muxing_progress#") {
        // Parse key=value parove
        let parts: Vec<&str> = line.split('#').collect();
        for part in parts {
            if part.contains("progress=") {
                if let Some(value_str) = part.strip_prefix("progress=") {
                    if let Ok(percentage) = value_str.parse::<u8>() {
                        return Some(percentage.min(99));
                    }
                }
            }
        }
    }
    
    // Legacy: Pokušaj da parsiraš i obične poruke o procentu
    if line.contains("%") {
        // Pokušaj da pronađeš "XX%" pattern
        let words: Vec<&str> = line.split_whitespace().collect();
        for word in words {
            if word.ends_with('%') {
                if let Some(percent_str) = word.strip_suffix('%') {
                    if let Ok(percentage) = percent_str.parse::<u8>() {
                        return Some(percentage.min(99));
                    }
                }
            }
        }
    }
    
    None
}

// 🎯 Izračunaj ETA za MKVMerge na osnovu procenta
fn calculate_mkvmerge_eta(percentage: u8, start_time: Instant) -> Option<u32> {
    if percentage > 0 && percentage < 100 {
        let elapsed = start_time.elapsed().as_secs_f64();
        let progress_ratio = percentage as f64 / 100.0;
        
        // Jednostavna linearna projekcija za MKVMerge
        let estimated_total_time = elapsed / progress_ratio;
        let remaining_time = estimated_total_time - elapsed;
        
        if remaining_time > 0.0 && remaining_time < 86400.0 {
            Some(remaining_time as u32)
        } else {
            None
        }
    } else {
        None
    }
}

// 🎯 FUNKCIJA ZA CLEANUP - import iz utils
fn cleanup_mkvmerge_processes(output_file: &str) {
    crate::utils::cleanup_mkvmerge_processes(output_file);
}
