// runner.rs — pokretanje spoljnih alata (ffmpeg, mkvmerge, mkvpropedit).
//
// Jedan `run_tool()` za sve alate:
//   - drži `Child` i otkazuje SAMO svoj proces (`child.kill()`) — bez pkill-a i PID fajlova
//   - stdout i stderr čitaju zasebni thread-ovi; posle izlaska procesa se čeka da
//     oba pročitaju sve (join) → poslednji progress uvek stiže PRE rezultata
//   - uspeh = exit kod (mkvmerge/mkvpropedit: 1 = uspeh sa upozorenjima)
//   - greška nosi pravu poruku alata + poslednje redove loga za "Details"
//
// Progress se šalje kao `JobEvent::Progress` kroz isti kanal kao i
// `JobEvent::Finished`, pa UI događaje obrađuje redom i ništa ne može da
// pregazi rezultat.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Događaji jednog posla, redom: Progress/Phase…, pa tačno jedan Finished
#[derive(Debug, Clone)]
pub enum JobEvent {
    /// `fraction: None` = trajanje nepoznato (UI prikazuje "pulse")
    Progress {
        fraction: Option<f64>,
        speed: Option<f64>,
        eta_secs: Option<u64>,
    },
    /// Novi korak posla (npr. "Finalizing…" za mkvpropedit)
    Phase(String),
    Finished(JobOutcome),
}

#[derive(Debug, Clone)]
pub enum JobOutcome {
    /// Obrada: jedan fajl; Extract: po jedan fajl za svaku traku
    Success { output_files: Vec<String>, warnings: Vec<String> },
    Failed { message: String, details: String },
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Ffmpeg,
    Mkvmerge,
    Mkvpropedit,
    Mkvextract,
}

impl Tool {
    fn binary(self) -> &'static str {
        match self {
            Tool::Ffmpeg => "ffmpeg",
            Tool::Mkvmerge => "mkvmerge",
            Tool::Mkvpropedit => "mkvpropedit",
            Tool::Mkvextract => "mkvextract",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Tool::Ffmpeg => "FFmpeg",
            Tool::Mkvmerge => "MKVMerge",
            Tool::Mkvpropedit => "mkvpropedit",
            Tool::Mkvextract => "mkvextract",
        }
    }
}

#[derive(Debug)]
pub enum ToolResult {
    Ok { warnings: Vec<String> },
    Failed { message: String, details: String },
    Cancelled,
}

const LOG_TAIL_LINES: usize = 40;
const PROGRESS_MIN_INTERVAL: Duration = Duration::from_millis(200);

/// Zajedničko stanje reader thread-ova
#[derive(Default)]
struct Collected {
    log: VecDeque<String>,
    warnings: Vec<String>,
    errors: Vec<String>,
}

impl Collected {
    fn push_log(&mut self, line: String) {
        if self.log.len() == LOG_TAIL_LINES {
            self.log.pop_front();
        }
        self.log.push_back(line);
    }
}

/// Throttle + ETA za progress događaje
struct ProgressSink<'a> {
    events: Option<&'a Sender<JobEvent>>,
    start: Instant,
    last_sent: Option<Instant>,
    last_fraction: Option<f64>,
}

impl<'a> ProgressSink<'a> {
    fn send(&mut self, fraction: Option<f64>, speed: Option<f64>, force: bool) {
        let Some(tx) = self.events else { return };
        let now = Instant::now();
        let due = self.last_sent.map(|t| now - t >= PROGRESS_MIN_INTERVAL).unwrap_or(true);
        if !force && !due {
            return;
        }
        let fraction = fraction.map(|f| f.clamp(0.0, 1.0));
        if !force && fraction.is_some() && fraction == self.last_fraction {
            return;
        }
        let eta_secs = fraction.filter(|f| *f > 0.01 && *f < 1.0).map(|f| {
            let elapsed = self.start.elapsed().as_secs_f64();
            (elapsed * (1.0 - f) / f) as u64
        });
        let _ = tx.send(JobEvent::Progress { fraction, speed, eta_secs });
        self.last_sent = Some(now);
        self.last_fraction = fraction;
    }
}

/// Pokreni alat i sačekaj kraj. `duration` (sekunde) služi za FFmpeg procenat.
pub fn run_tool(
    tool: Tool,
    args: &[String],
    duration: Option<f64>,
    cancel: &AtomicBool,
    events: Option<&Sender<JobEvent>>,
) -> ToolResult {
    println!("▶️ {} {:?}", tool.binary(), args);

    let mut child = match Command::new(tool.binary())
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            return ToolResult::Failed {
                message: format!("Could not start {}: {}", tool.display_name(), e),
                details: String::new(),
            }
        }
    };

    let collected = Arc::new(Mutex::new(Collected::default()));
    let (progress_tx, progress_rx) = std::sync::mpsc::channel::<(Option<f64>, Option<f64>, bool)>();

    // stdout: progress (ffmpeg -progress pipe:1 / mkvmerge --gui-mode) + mkvmerge poruke
    let stdout = child.stdout.take().expect("stdout piped");
    let stdout_thread = {
        let collected = collected.clone();
        thread::spawn(move || {
            let mut ff = FfmpegProgress::default();
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                match tool {
                    Tool::Ffmpeg => {
                        if let Some((time, speed, end)) = ff.feed(&line) {
                            let fraction = duration.filter(|d| *d > 0.0).map(|d| time / d);
                            let _ = progress_tx.send((if end { Some(1.0) } else { fraction }, speed, end));
                        }
                    }
                    Tool::Mkvmerge | Tool::Mkvpropedit | Tool::Mkvextract => {
                        let mut c = collected.lock().unwrap();
                        match parse_mkvtoolnix_line(&line) {
                            MkvLine::Progress(p) => {
                                drop(c);
                                let _ = progress_tx.send((Some(p as f64 / 100.0), None, p >= 100));
                            }
                            MkvLine::Warning(w) => {
                                c.push_log(format!("Warning: {}", w));
                                c.warnings.push(w);
                            }
                            MkvLine::Error(e) => {
                                c.push_log(format!("Error: {}", e));
                                c.errors.push(e);
                            }
                            MkvLine::Other(o) => c.push_log(o),
                        }
                    }
                }
            }
        })
    };

    // stderr: sve u log (ffmpeg sa -loglevel error šalje samo greške)
    let stderr = child.stderr.take().expect("stderr piped");
    let stderr_thread = {
        let collected = collected.clone();
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let line = line.trim_end().to_string();
                if !line.is_empty() {
                    println!("🔥 {}: {}", tool.binary(), line);
                    collected.lock().unwrap().push_log(line);
                }
            }
        })
    };

    let mut sink = ProgressSink { events, start: Instant::now(), last_sent: None, last_fraction: None };
    let forward_progress = |sink: &mut ProgressSink| {
        while let Ok((fraction, speed, force)) = progress_rx.try_recv() {
            sink.send(fraction, speed, force);
        }
    };

    // Čekaj kraj (ili otkazivanje)
    let status = loop {
        forward_progress(&mut sink);
        if cancel.load(Ordering::Relaxed) {
            println!("🛑 Cancelling {} (pid {})", tool.binary(), child.id());
            let _ = child.kill();
            let _ = child.wait();
            let _ = stdout_thread.join();
            let _ = stderr_thread.join();
            return ToolResult::Cancelled;
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => thread::sleep(Duration::from_millis(50)),
            Err(e) => {
                let _ = child.kill();
                return ToolResult::Failed {
                    message: format!("Error waiting for {}: {}", tool.display_name(), e),
                    details: String::new(),
                };
            }
        }
    };

    // Proces je završio — pročitaj SVE preostale linije pre odluke o rezultatu
    let _ = stdout_thread.join();
    let _ = stderr_thread.join();
    forward_progress(&mut sink);

    let c = collected.lock().unwrap();
    let details = c.log.iter().cloned().collect::<Vec<_>>().join("\n");
    let code = status.code();
    println!("⏹️ {} exited with {:?}", tool.binary(), code);

    let ok = match tool {
        Tool::Ffmpeg => code == Some(0),
        // MKVToolNix: 0 = OK, 1 = OK uz upozorenja, 2 = greška
        Tool::Mkvmerge | Tool::Mkvpropedit | Tool::Mkvextract => matches!(code, Some(0) | Some(1)),
    };

    if ok {
        return ToolResult::Ok { warnings: c.warnings.clone() };
    }

    let message = c
        .errors
        .first()
        .cloned()
        .or_else(|| c.log.iter().rev().find(|l| !l.trim().is_empty()).cloned())
        .map(|m| format!("{}: {}", tool.display_name(), m))
        .unwrap_or_else(|| match code {
            Some(n) => format!("{} exited with code {}", tool.display_name(), n),
            None => format!("{} was terminated by a signal", tool.display_name()),
        });
    ToolResult::Failed { message, details }
}

// ── FFmpeg `-progress pipe:1` ───────────────────────────────────────────────
//
// Blokovi key=value linija, svaki se završava sa `progress=continue|end`.

#[derive(Default)]
struct FfmpegProgress {
    time: f64,
    speed: Option<f64>,
}

impl FfmpegProgress {
    /// Vraća (vreme u sekundama, brzina, kraj) na kraju svakog bloka
    fn feed(&mut self, line: &str) -> Option<(f64, Option<f64>, bool)> {
        let (key, value) = line.trim().split_once('=')?;
        let value = value.trim();
        match key {
            // out_time_ms je (istorijski bug u FFmpeg-u) takođe u mikrosekundama
            "out_time_us" | "out_time_ms" => {
                if let Ok(us) = value.parse::<i64>() {
                    if us >= 0 {
                        self.time = us as f64 / 1_000_000.0;
                    }
                }
            }
            "out_time" => {
                if let Some(t) = parse_hms(value) {
                    self.time = t;
                }
            }
            "speed" => {
                self.speed = value.trim_end_matches('x').trim().parse::<f64>().ok().filter(|s| s.is_finite());
            }
            "progress" => return Some((self.time, self.speed, value == "end")),
            _ => {}
        }
        None
    }
}

fn parse_hms(s: &str) -> Option<f64> {
    let mut parts = s.split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let sec: f64 = parts.next()?.parse().ok()?;
    (h >= 0.0).then_some(h * 3600.0 + m * 60.0 + sec)
}

// ── MKVToolNix `--gui-mode` ─────────────────────────────────────────────────

#[derive(Debug, PartialEq)]
enum MkvLine {
    Progress(u8),
    Warning(String),
    Error(String),
    Other(String),
}

fn parse_mkvtoolnix_line(line: &str) -> MkvLine {
    let line = line.trim_end();
    if let Some(rest) = line.strip_prefix("#GUI#progress") {
        // "#GUI#progress 45%" (stariji formati: "#GUI#progress#45")
        let num: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
        if let Ok(p) = num.parse::<u8>() {
            return MkvLine::Progress(p.min(100));
        }
    }
    if let Some(w) = line.strip_prefix("#GUI#warning") {
        return MkvLine::Warning(w.trim_start_matches(['#', ' ']).to_string());
    }
    if let Some(e) = line.strip_prefix("#GUI#error") {
        return MkvLine::Error(e.trim_start_matches(['#', ' ']).to_string());
    }
    // Bez --gui-mode: "Warning: ..." / "Error: ..."
    if let Some(w) = line.strip_prefix("Warning: ") {
        return MkvLine::Warning(w.to_string());
    }
    if let Some(e) = line.strip_prefix("Error: ") {
        return MkvLine::Error(e.to_string());
    }
    MkvLine::Other(line.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffmpeg_progress_blocks() {
        let mut p = FfmpegProgress::default();
        assert_eq!(p.feed("frame=60"), None);
        assert_eq!(p.feed("out_time_us=1066000"), None);
        assert_eq!(p.feed("speed=2.84e+03x"), None);
        let (t, s, end) = p.feed("progress=continue").unwrap();
        assert!((t - 1.066).abs() < 1e-9);
        assert_eq!(s, Some(2840.0));
        assert!(!end);
        assert_eq!(p.feed("out_time_us=N/A"), None);
        assert_eq!(p.feed("speed=N/A"), None);
        let (t, s, end) = p.feed("progress=end").unwrap();
        assert!((t - 1.066).abs() < 1e-9, "N/A ne sme da poništi vreme");
        assert_eq!(s, None);
        assert!(end);
        assert_eq!(parse_hms("01:02:03.5"), Some(3723.5));
    }

    #[test]
    fn mkvtoolnix_lines() {
        assert_eq!(parse_mkvtoolnix_line("#GUI#progress 45%"), MkvLine::Progress(45));
        assert_eq!(parse_mkvtoolnix_line("#GUI#progress#7"), MkvLine::Progress(7));
        assert_eq!(
            parse_mkvtoolnix_line("#GUI#error The file 'x.mkv' could not be opened"),
            MkvLine::Error("The file 'x.mkv' could not be opened".into())
        );
        assert_eq!(parse_mkvtoolnix_line("#GUI#warning Something"), MkvLine::Warning("Something".into()));
        assert_eq!(parse_mkvtoolnix_line("Warning: plain"), MkvLine::Warning("plain".into()));
        assert!(matches!(parse_mkvtoolnix_line("mkvmerge v103.0"), MkvLine::Other(_)));
    }
}
