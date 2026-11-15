// job.rs — jedan posao obrade (jedan fajl), od početka do rezultata.
//
//   1. izlazno ime se određuje JEDNOM (ranije posebno za UI/cleanup i za engine)
//   2. engine (FFmpeg ili MKVMerge) kroz runner
//   3. FFmpeg: post-korak mkvpropedit za BCP 47 tagove ("Finalizing…", nije fatalan)
//   4. provera da izlazni fajl postoji i nije prazan
//   5. greška/otkazivanje → nepotpun izlazni fajl se briše
//
// Uvek se završava TAČNO jednim `JobEvent::Finished` kao poslednjim događajem.

use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;
use std::sync::Arc;

use crate::app::config::ConfigManager;
use crate::models::AppState;
use crate::processing::generate_output_filename;
use crate::processing::runner::{run_tool, JobEvent, JobOutcome, Tool, ToolResult};

/// Pokreni posao (blokira — zovi iz pozadinskog thread-a)
pub fn run_job(state: AppState, cancel: Arc<AtomicBool>, events: Sender<JobEvent>) {
    let outcome = run(&state, &cancel, &events);

    finish(outcome, &events);
}

/// Izdvoji izabrane trake u zasebne fajlove (blokira — zovi iz pozadinskog thread-a)
pub fn run_extract_job(state: AppState, cancel: Arc<AtomicBool>, events: Sender<JobEvent>) {
    let outcome = run_extract(&state, &cancel, &events);
    finish(outcome, &events);
}

/// Neuspeh/otkazivanje → obriši nepotpune izlaze; pošalji Finished kao poslednji događaj
fn finish(outcome: JobOutcome, events: &Sender<JobEvent>) {
    let outputs = OUTPUT_GUARD.with(|g| std::mem::take(&mut *g.borrow_mut()));
    if !matches!(outcome, JobOutcome::Success { .. }) {
        // Imena su bila slobodna pre početka, pa su fajlovi naši
        for path in outputs.iter().filter(|p| std::path::Path::new(p).exists()) {
            match std::fs::remove_file(path) {
                Ok(()) => println!("🧹 Removed incomplete output: {}", path),
                Err(e) => println!("⚠️ Could not remove incomplete output {}: {}", path, e),
            }
        }
    }
    println!("🏁 Job finished: {:?}", outcome);
    let _ = events.send(JobEvent::Finished(outcome));
}

thread_local! {
    /// Izlazni fajlovi ovog posla (job radi u svom thread-u)
    static OUTPUT_GUARD: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn run(state: &AppState, cancel: &AtomicBool, events: &Sender<JobEvent>) -> JobOutcome {
    let Some(input_file) = state.input_file.clone() else {
        return failed("No input file", "");
    };
    let output_file = generate_output_filename(state);
    OUTPUT_GUARD.with(|g| *g.borrow_mut() = vec![output_file.clone()]);

    let (tool, args) = match state.processing_engine.as_str() {
        "mkvmerge" => (Tool::Mkvmerge, crate::processing::mkvmerge::build_mkvmerge_args(state, &input_file, &output_file)),
        _ => (Tool::Ffmpeg, crate::processing::ffmpeg::build_ffmpeg_args(state, &input_file, &output_file)),
    };
    let args = match args {
        Ok(a) => a,
        Err(e) => return failed(&format!("Cannot build {} command: {}", tool.display_name(), e), ""),
    };

    let mut warnings = match run_tool(tool, &args, state.video_duration, cancel, Some(events)) {
        ToolResult::Ok { warnings } => warnings,
        ToolResult::Cancelled => return JobOutcome::Cancelled,
        ToolResult::Failed { message, details } => return JobOutcome::Failed { message, details },
    };

    // FFmpeg piše samo ISO 639-2 — pun BCP 47 tag postavlja mkvpropedit
    if tool == Tool::Ffmpeg {
        let edits = crate::processing::ffmpeg::bcp47_track_edits(state);
        if !edits.is_empty() {
            if ConfigManager::is_engine_available("mkvpropedit") {
                let _ = events.send(JobEvent::Phase("Finalizing language tags…".to_string()));
                let mut pe_args = vec![output_file.clone()];
                for (selector, tag) in &edits {
                    pe_args.extend([
                        "--edit".to_string(), selector.clone(),
                        "--set".to_string(), format!("language={}", tag),
                    ]);
                }
                match run_tool(Tool::Mkvpropedit, &pe_args, None, cancel, None) {
                    ToolResult::Ok { warnings: w } => warnings.extend(w),
                    ToolResult::Cancelled => return JobOutcome::Cancelled,
                    // Fajl je ispravan i bez ovoga (ISO 639-2 kod) — upozorenje, ne greška
                    ToolResult::Failed { message, .. } => {
                        warnings.push(format!("BCP 47 language tags not set ({})", message))
                    }
                }
            } else {
                warnings.push("mkvpropedit not found — language tags saved as ISO 639-2 only".to_string());
            }
        }
    }

    // Izlaz mora da postoji i da nije prazan
    match std::fs::metadata(&output_file) {
        Ok(m) if m.len() > 0 => JobOutcome::Success { output_files: vec![output_file], warnings },
        Ok(_) => failed(&format!("{} finished, but the output file is empty", tool.display_name()), ""),
        Err(_) => failed(&format!("{} finished, but the output file was not created", tool.display_name()), ""),
    }
}

fn failed(message: &str, details: &str) -> JobOutcome {
    JobOutcome::Failed { message: message.to_string(), details: details.to_string() }
}

// ── Extract ─────────────────────────────────────────────────────────────────

fn run_extract(state: &AppState, cancel: &AtomicBool, events: &Sender<JobEvent>) -> JobOutcome {
    let Some(input_file) = state.input_file.clone() else {
        return failed("No input file", "");
    };
    let streams: Vec<&crate::models::Stream> = state
        .get_streams_in_display_order()
        .into_iter()
        .filter(|s| s.selected && s.is_mappable() && !s.is_external())
        .collect();
    if streams.is_empty() {
        return failed("No streams selected for extraction", "");
    }

    let input = std::path::Path::new(&input_file);
    let dir = input.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let base = input.file_stem().unwrap_or_default().to_string_lossy().to_string();

    // <ime>_<stream>.<ext>; postojeći fajl se ne prepisuje → <ime>_<stream>_(N).<ext>
    let outputs: Vec<String> = streams
        .iter()
        .map(|s| {
            let ext = stream_extension(&s.codec);
            let mut path = dir.join(format!("{}_{}.{}", base, s.index, ext));
            let mut n = 2;
            while path.exists() {
                path = dir.join(format!("{}_{}_({}).{}", base, s.index, n, ext));
                n += 1;
            }
            path.to_string_lossy().to_string()
        })
        .collect();
    OUTPUT_GUARD.with(|g| *g.borrow_mut() = outputs.clone());

    let ext = input.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let matroska = matches!(ext.as_str(), "mkv" | "mka" | "mks" | "webm");

    let (tool, args) = if matroska && ConfigManager::is_engine_available("mkvextract") {
        // mkvextract: sve trake u jednom prolazu
        let identity = match crate::processing::mkvmerge::MkvIdentity::probe(&input_file) {
            Ok(i) => i,
            Err(e) => return failed(&e, ""),
        };
        let mut args = vec![input_file.clone(), "tracks".to_string(), "--gui-mode".to_string()];
        for (stream, out) in streams.iter().zip(&outputs) {
            match crate::processing::mkvmerge::track_id(state, stream, &identity) {
                Ok(id) => args.push(format!("{}:{}", id, out)),
                Err(e) => return failed(&e, ""),
            }
        }
        (Tool::Mkvextract, args)
    } else {
        // FFmpeg: jedna komanda, po jedan izlaz za svaku traku
        let mut args: Vec<String> = ["-nostdin", "-y", "-progress", "pipe:1", "-stats_period", "0.5", "-loglevel", "error", "-i"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        args.push(input_file.clone());
        for (stream, out) in streams.iter().zip(&outputs) {
            args.extend(["-map".to_string(), format!("0:{}", stream.index)]);
            // mov_text (MP4) ne može da se kopira u .srt
            if stream.codec == "mov_text" {
                args.extend(["-c:s".to_string(), "srt".to_string()]);
            } else {
                args.extend(["-c".to_string(), "copy".to_string()]);
            }
            args.push(out.clone());
        }
        (Tool::Ffmpeg, args)
    };

    let mut warnings = match run_tool(tool, &args, state.video_duration, cancel, Some(events)) {
        ToolResult::Ok { warnings } => warnings,
        ToolResult::Cancelled => return JobOutcome::Cancelled,
        ToolResult::Failed { message, details } => return JobOutcome::Failed { message, details },
    };

    let mut created = Vec::new();
    for out in outputs {
        match std::fs::metadata(&out) {
            Ok(m) if m.len() > 0 => created.push(out),
            _ => warnings.push(format!("Not created: {}", crate::utils::get_filename_from_path(&out))),
        }
    }
    if created.is_empty() {
        return failed("Extraction finished, but no files were created", &warnings.join("\n"));
    }
    JobOutcome::Success { output_files: created, warnings }
}

/// Ekstenzija izdvojene trake po ffprobe kodeku
fn stream_extension(codec: &str) -> &'static str {
    match codec.to_lowercase().as_str() {
        "h264" | "avc" => "h264",
        "h265" | "hevc" => "h265",
        "vp8" | "vp9" | "av1" => "ivf",
        "mpeg4" => "m4v",
        "mpeg2video" => "m2v",
        "aac" => "aac",
        "ac3" => "ac3",
        "eac3" | "e-ac-3" => "eac3",
        "dts" => "dts",
        "mp3" => "mp3",
        "opus" => "opus",
        "vorbis" => "ogg",
        "flac" => "flac",
        "pcm_s16le" | "pcm_s24le" => "wav",
        "truehd" => "thd",
        "subrip" | "srt" | "mov_text" => "srt",
        "ass" => "ass",
        "ssa" => "ssa",
        "webvtt" => "vtt",
        "hdmv_pgs_subtitle" => "sup",
        "dvd_subtitle" => "sub",
        _ => "bin",
    }
}

