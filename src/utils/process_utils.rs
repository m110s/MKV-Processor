use std::process::Command;
use std::thread;
use std::fs;

pub fn cleanup_ffmpeg_processes(output_file: &str) {
    println!("🛑 Stopping all FFmpeg processes...");
    
    // Try to stop using saved PID first
    if let Ok(pid_str) = fs::read_to_string("/tmp/mkv_processor_ffmpeg.pid") {
        if let Ok(pid) = pid_str.trim().parse::<u32>() {
            println!("📄 Found saved FFmpeg PID: {}", pid);
            
            if Command::new("kill").arg("-TERM").arg(pid.to_string()).output().is_ok() {
                println!("🔔 Sent SIGTERM to FFmpeg PID: {}", pid);
                thread::sleep(std::time::Duration::from_secs(1));
                
                // Check if process is still running
                if Command::new("kill").arg("-0").arg(pid.to_string()).output().is_ok() {
                    println!("💀 FFmpeg not stopping - using SIGKILL");
                    let _ = Command::new("kill").arg("-KILL").arg(pid.to_string()).output();
                }
            }
        }
        
        let _ = fs::remove_file("/tmp/mkv_processor_ffmpeg.pid");
    }
    
    // Find and stop processes by output file
    let output_basename = std::path::Path::new(output_file)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(output_file);
    
    if let Ok(output) = Command::new("pgrep")
        .arg("-f")
        .arg(&format!("ffmpeg.*{}", output_basename))
        .output()
    {
        if output.status.success() {
            let pids_str = String::from_utf8_lossy(&output.stdout);
            for pid_line in pids_str.lines() {
                if let Ok(pid) = pid_line.trim().parse::<u32>() {
                    println!("🎯 Stopping FFmpeg PID related to output: {}", pid);
                    let _ = Command::new("kill").arg("-KILL").arg(pid.to_string()).output();
                }
            }
        }
    }
    
    // Find and stop nostdin FFmpeg processes
    if let Ok(output) = Command::new("pgrep")
        .arg("-f")
        .arg("ffmpeg.*nostdin")
        .output()
    {
        if output.status.success() {
            let pids_str = String::from_utf8_lossy(&output.stdout);
            for pid_line in pids_str.lines() {
                if let Ok(pid) = pid_line.trim().parse::<u32>() {
                    println!("🔥 Stopping nostdin FFmpeg PID: {}", pid);
                    let _ = Command::new("kill").arg("-KILL").arg(pid.to_string()).output();
                }
            }
        }
    }
    
    println!("✅ All FFmpeg processes stopped");
}

// 🎯 NOVO: MKVMerge process cleanup
pub fn cleanup_mkvmerge_processes(output_file: &str) {
    println!("🛑 Stopping all MKVMerge processes...");
    
    // Try to stop using saved PID first
    if let Ok(pid_str) = fs::read_to_string("/tmp/mkv_processor_mkvmerge.pid") {
        if let Ok(pid) = pid_str.trim().parse::<u32>() {
            println!("📄 Found saved MKVMerge PID: {}", pid);
            
            if Command::new("kill").arg("-TERM").arg(pid.to_string()).output().is_ok() {
                println!("🔔 Sent SIGTERM to MKVMerge PID: {}", pid);
                thread::sleep(std::time::Duration::from_secs(1));
                
                // Check if process is still running
                if Command::new("kill").arg("-0").arg(pid.to_string()).output().is_ok() {
                    println!("💀 MKVMerge not stopping - using SIGKILL");
                    let _ = Command::new("kill").arg("-KILL").arg(pid.to_string()).output();
                }
            }
        }
        
        let _ = fs::remove_file("/tmp/mkv_processor_mkvmerge.pid");
    }
    
    // Find and stop processes by output file
    let output_basename = std::path::Path::new(output_file)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(output_file);
    
    if let Ok(output) = Command::new("pgrep")
        .arg("-f")
        .arg(&format!("mkvmerge.*{}", output_basename))
        .output()
    {
        if output.status.success() {
            let pids_str = String::from_utf8_lossy(&output.stdout);
            for pid_line in pids_str.lines() {
                if let Ok(pid) = pid_line.trim().parse::<u32>() {
                    println!("🎯 Stopping MKVMerge PID related to output: {}", pid);
                    let _ = Command::new("kill").arg("-KILL").arg(pid.to_string()).output();
                }
            }
        }
    }
    
    // Find and stop all mkvmerge processes
    if let Ok(output) = Command::new("pgrep")
        .arg("-f")
        .arg("mkvmerge")
        .output()
    {
        if output.status.success() {
            let pids_str = String::from_utf8_lossy(&output.stdout);
            for pid_line in pids_str.lines() {
                if let Ok(pid) = pid_line.trim().parse::<u32>() {
                    println!("🔥 Stopping MKVMerge PID: {}", pid);
                    let _ = Command::new("kill").arg("-KILL").arg(pid.to_string()).output();
                }
            }
        }
    }
    
    println!("✅ All MKVMerge processes stopped");
}
