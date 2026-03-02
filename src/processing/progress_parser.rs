use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use std::process::{Command, Stdio};
use std::fs;
use crate::utils::cleanup_ffmpeg_processes;

// 🎯 FIXED: Real-time progress update struct
#[derive(Debug, Clone)]
pub struct ProgressUpdate {
    pub percentage: u8,
    pub eta_seconds: Option<u32>,
}

// 🚀 COMPLETELY REWRITTEN: Professional-grade FFmpeg progress monitoring
pub fn run_ffmpeg_with_progress_monitoring(
    args: Vec<String>,
    output_file: String,
    cancel_flag: Arc<AtomicBool>,
    video_duration: Option<f64>,
    progress_tx: Option<Sender<ProgressUpdate>>,
) -> Result<String, String> {
    println!("🚀 Starting FFmpeg with PROFESSIONAL progress monitoring");
    
    // 🎯 KEY FIX 1: Use -stats_period for more frequent progress updates
    let mut modified_args = args.clone();
    
    // Find position of -progress and insert stats period right after
    if let Some(progress_pos) = modified_args.iter().position(|arg| arg == "-progress") {
        // Insert -stats_period after -progress pipe:1
        modified_args.insert(progress_pos + 2, "-stats_period".to_string());
        modified_args.insert(progress_pos + 3, "0.5".to_string()); // Update every 0.5 seconds
    }
    
    println!("🔧 Modified FFmpeg args with stats_period: {:?}", modified_args);
    
    // Spawn FFmpeg with modified args
    let mut child = Command::new("ffmpeg")
        .args(&modified_args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Error starting FFmpeg: {}", e))?;
    
    let ffmpeg_pid = child.id();
    if let Err(e) = fs::write("/tmp/mkv_processor_ffmpeg.pid", ffmpeg_pid.to_string()) {
        println!("⚠️ Error writing PID file: {}", e);
    } else {
        println!("💾 Saved FFmpeg PID: {}", ffmpeg_pid);
    }
    
    // 🎯 KEY FIX 2: DUAL PARSING - stdout for progress, stderr for errors
    let stdout = child.stdout.take().ok_or("Failed to capture stdout")?;
    let stderr = child.stderr.take().ok_or("Failed to capture stderr")?;
    let cancel_flag_progress = cancel_flag.clone();
    
    // 🚀 MAIN PROGRESS THREAD - reads from stdout WITH CARRIAGE RETURN HANDLING
    if let Some(progress_sender) = progress_tx {
        let cancel_for_progress = cancel_flag_progress.clone();
        thread::spawn(move || {
            carriage_return_aware_parser(
                stdout,
                cancel_for_progress,
                video_duration,
                progress_sender,
            );
        });
    }
    
    // 🚀 ERROR MONITORING THREAD - reads from stderr
    let cancel_for_stderr = cancel_flag_progress.clone();
    thread::spawn(move || {
        let reader = BufReader::new(stderr);
        for line in reader.lines() {
            if cancel_for_stderr.load(Ordering::Relaxed) {
                break;
            }
            
            if let Ok(line) = line {
                // Only log important stderr messages
                if line.contains("Error") || line.contains("error") || 
                   line.contains("Warning") || line.contains("warning") {
                    println!("🔥 FFmpeg: {}", line);
                }
            }
        }
        println!("🔍 FFmpeg stderr monitoring stopped");
    });
    
    // Wait for FFmpeg completion (unchanged)
    loop {
        if cancel_flag.load(Ordering::Relaxed) {
            println!("🛑 Cancel signal received - stopping FFmpeg");
            cleanup_ffmpeg_processes(&output_file);
            return Err("Cancelled by user".to_string());
        }
        
        match child.try_wait() {
            Ok(Some(status)) => {
                let _ = fs::remove_file("/tmp/mkv_processor_ffmpeg.pid");
                
                if status.success() {
                    println!("✅ FFmpeg completed successfully");
                    return Ok(output_file);
                } else {
                    let exit_code = status.code().unwrap_or(-1);
                    if exit_code == 130 || exit_code == 143 || exit_code == 137 {
                        println!("🛑 FFmpeg cancelled by user (exit code: {})", exit_code);
                        return Err("Cancelled by user".to_string());
                    } else {
                        return Err(format!("FFmpeg error: exit code {}", exit_code));
                    }
                }
            }
            Ok(None) => {
                thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(e) => {
                cleanup_ffmpeg_processes(&output_file);
                return Err(format!("Error waiting for FFmpeg: {}", e));
            }
        }
    }
}

// 🚀 COMPLETELY NEW: Carriage return aware parser - THE REAL FIX!
fn carriage_return_aware_parser(
    stdout: std::process::ChildStdout,
    cancel_flag: Arc<AtomicBool>,
    video_duration: Option<f64>,
    progress_tx: Sender<ProgressUpdate>,
) {
    use std::io::Read;
    
    let mut reader = stdout;
    let mut buffer = [0u8; 8192]; // 8KB buffer
    let mut line_buffer = String::new();
    let mut progress_data = ProgressState::new();
    let start_time = Instant::now();
    
    println!("🔍 CARRIAGE-RETURN-AWARE progress monitoring started");
    
    loop {
        if cancel_flag.load(Ordering::Relaxed) {
            break;
        }
        
        // Read chunk of data
        match reader.read(&mut buffer) {
            Ok(0) => break, // EOF
            Ok(bytes_read) => {
                let chunk = String::from_utf8_lossy(&buffer[..bytes_read]);
                
                for ch in chunk.chars() {
                    match ch {
                        '\r' => {
                            // Carriage return - process the line
                            if !line_buffer.is_empty() {
                                process_progress_line(&line_buffer, &mut progress_data, video_duration, &progress_tx, start_time);
                                line_buffer.clear();
                            }
                        }
                        '\n' => {
                            // Newline - also process the line
                            if !line_buffer.is_empty() {
                                process_progress_line(&line_buffer, &mut progress_data, video_duration, &progress_tx, start_time);
                                line_buffer.clear();
                            }
                        }
                        _ => {
                            // Regular character - add to buffer
                            line_buffer.push(ch);
                        }
                    }
                }
            }
            Err(e) => {
                println!("❌ Error reading FFmpeg output: {}", e);
                break;
            }
        }
        
        // Small sleep to prevent 100% CPU usage
        thread::sleep(Duration::from_millis(50));
    }
    
    // Process any remaining data
    if !line_buffer.is_empty() {
        process_progress_line(&line_buffer, &mut progress_data, video_duration, &progress_tx, start_time);
    }
    
    println!("🔍 CARRIAGE-RETURN-AWARE progress monitoring stopped");
}

// 🎯 NEW: Process individual progress line
fn process_progress_line(
    line: &str,
    progress_data: &mut ProgressState,
    video_duration: Option<f64>,
    progress_tx: &Sender<ProgressUpdate>,
    start_time: Instant,
) {
    let line = line.trim();
    if line.is_empty() {
        return;
    }
    
    // Parse multiple fields from the same line (FFmpeg often sends multiple values)
    for field in line.split_whitespace() {
        if let Some(update) = parse_progress_field(field) {
            progress_data.update(update);
        }
    }
    
    // Also try parsing as a single field
    if let Some(update) = parse_progress_field(line) {
        progress_data.update(update);
    }
    
    // Calculate percentage and send update
    if let Some(percentage) = calculate_percentage(progress_data, video_duration) {
        if progress_data.should_send_update(percentage) {
            let eta = calculate_eta(progress_data, percentage, start_time);
            
            let update = ProgressUpdate {
                percentage,
                eta_seconds: eta,
            };
            
            if let Err(_) = progress_tx.send(update) {
                println!("⚠️ Progress channel disconnected");
                return;
            }
            
            // Console output every 5%
            if percentage % 5 == 0 && percentage > 0 {
                println!("📊 REAL-TIME Progress: {}% (frame: {}, time: {:.1}s, speed: {:.1}x)", 
                         percentage, progress_data.frame, progress_data.time_seconds, progress_data.speed);
            }
        }
    }
    
    // Check for completion
    if line.contains("progress=end") {
        let final_update = ProgressUpdate {
            percentage: 100,
            eta_seconds: Some(0),
        };
        let _ = progress_tx.send(final_update);
        println!("✅ REAL-TIME Progress: COMPLETE");
    }
}

// 🎯 ENHANCED: Better field parsing
fn parse_progress_field(field: &str) -> Option<ProgressField> {
    if let Some((key, value)) = field.split_once('=') {
        match key {
            "frame" => {
                if let Ok(frame) = value.parse::<u32>() {
                    return Some(ProgressField::Frame(frame));
                }
            }
            "out_time" => {
                if let Some(seconds) = parse_time_to_seconds(value) {
                    return Some(ProgressField::Time(seconds));
                }
            }
            "out_time_ms" => {
                if let Ok(ms) = value.parse::<u64>() {
                    return Some(ProgressField::Time(ms as f64 / 1000.0));
                }
            }
            "speed" => {
                let speed_str = value.trim_end_matches('x');
                if speed_str != "N/A" && !speed_str.is_empty() {
                    if let Ok(speed) = speed_str.parse::<f64>() {
                        return Some(ProgressField::Speed(speed));
                    }
                }
            }
            "fps" => {
                if let Ok(fps) = value.parse::<f64>() {
                    return Some(ProgressField::Fps(fps));
                }
            }
            "bitrate" => {
                let bitrate_str = value.trim_end_matches("kbits/s");
                if bitrate_str != "N/A" && !bitrate_str.is_empty() {
                    if let Ok(bitrate) = bitrate_str.parse::<f64>() {
                        return Some(ProgressField::Bitrate(bitrate));
                    }
                }
            }
            "total_size" | "size" => {
                if value != "N/A" && !value.is_empty() {
                    if let Ok(size) = value.parse::<u64>() {
                        return Some(ProgressField::Size(size));
                    }
                }
            }
            _ => {}
        }
    }
    None
}

// 🎯 NEW: Comprehensive progress state tracking
#[derive(Debug)]
struct ProgressState {
    frame: u32,
    time_seconds: f64,
    speed: f64,
    fps: f64,
    bitrate: f64,
    size_bytes: u64,
    last_percentage: u8,
    last_update_time: Instant,
}

impl ProgressState {
    fn new() -> Self {
        Self {
            frame: 0,
            time_seconds: 0.0,
            speed: 0.0,
            fps: 0.0,
            bitrate: 0.0,
            size_bytes: 0,
            last_percentage: 0,
            last_update_time: Instant::now(),
        }
    }
    
    fn update(&mut self, update: ProgressField) {
        match update {
            ProgressField::Frame(f) => self.frame = f,
            ProgressField::Time(t) => self.time_seconds = t,
            ProgressField::Speed(s) => self.speed = s,
            ProgressField::Fps(f) => self.fps = f,
            ProgressField::Bitrate(b) => self.bitrate = b,
            ProgressField::Size(s) => self.size_bytes = s,
        }
    }
    
    fn should_send_update(&mut self, percentage: u8) -> bool {
        let now = Instant::now();
        let time_threshold = now.duration_since(self.last_update_time) >= Duration::from_millis(500);
        let percentage_changed = percentage != self.last_percentage;
        
        if time_threshold || percentage_changed {
            self.last_percentage = percentage;
            self.last_update_time = now;
            true
        } else {
            false
        }
    }
}

// 🎯 NEW: Structured progress field parsing
#[derive(Debug)]
enum ProgressField {
    Frame(u32),
    Time(f64),
    Speed(f64),
    Fps(f64),
    Bitrate(f64),
    Size(u64),
}

// 🚀 ENHANCED: Better line parsing based on professional tools
#[allow(dead_code)]
fn parse_progress_line_professional(line: &str) -> Option<ProgressField> {
    // This function is now replaced by parse_progress_field
    // Keep for backward compatibility but redirect to new implementation
    parse_progress_field(line)
}

// 🎯 ENHANCED: Better percentage calculation
fn calculate_percentage(progress: &ProgressState, video_duration: Option<f64>) -> Option<u8> {
    if let Some(duration) = video_duration {
        if duration > 0.0 {
            if progress.time_seconds > 0.0 {
                // Time-based calculation (most reliable)
                let percentage = ((progress.time_seconds / duration) * 100.0).min(99.0).max(0.0);
                return Some(percentage as u8);
            } else if progress.frame > 0 {
                // Frame-based fallback (estimate 25 fps)
                let estimated_time = progress.frame as f64 / 25.0;
                let percentage = ((estimated_time / duration) * 100.0).min(99.0).max(0.0);
                return Some(percentage as u8);
            }
        }
    }
    None
}

// 🎯 ENHANCED: Better ETA calculation
fn calculate_eta(progress: &ProgressState, percentage: u8, start_time: Instant) -> Option<u32> {
    if percentage > 0 && percentage < 100 {
        let elapsed = start_time.elapsed().as_secs_f64();
        let progress_ratio = percentage as f64 / 100.0;
        
        // Use speed for more accurate ETA if available
        if progress.speed > 0.1 {
            let estimated_total_time = elapsed / progress.speed;
            let remaining_time = estimated_total_time - elapsed;
            
            if remaining_time > 0.0 && remaining_time < 86400.0 {
                return Some(remaining_time as u32);
            }
        }
        
        // Fallback to simple linear projection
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

// UNCHANGED: Time parsing function
pub fn parse_time_to_seconds(time_str: &str) -> Option<f64> {
    if time_str.contains(':') {
        let parts: Vec<&str> = time_str.split(':').collect();
        if parts.len() == 3 {
            if let (Ok(hours), Ok(minutes)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>()) {
                if let Ok(seconds) = parts[2].parse::<f64>() {
                    return Some(hours as f64 * 3600.0 + minutes as f64 * 60.0 + seconds);
                }
            }
        }
    } else {
        if let Ok(microseconds) = time_str.parse::<u64>() {
            return Some(microseconds as f64 / 1_000_000.0);
        }
    }
    None
}
