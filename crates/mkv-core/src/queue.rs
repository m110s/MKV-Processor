//! Red za obradu (Queue tab): logika zajednička za GTK i Windows UI.
//!
//! UI drži `Vec<QueueEntry>` i redom pokreće obradu: `start_run` → za svaki
//! `next_pending` posao pokreni obradu snapshot-a → `record_outcome` → … →
//! `Summary::of`. Završeni (Completed) poslovi se pri ponovnom pokretanju
//! preskaču — ranije su se obrađivali opet i pravili duplikate `_(2)`.

use std::time::Duration;

use crate::models::{AppState, QueueEntry, QueueStatus};
use crate::processing::runner::JobOutcome;
use crate::utils::get_filename_from_path;

pub const EMPTY_TEXT: &str = "Queue is empty\n\nLoad a file, configure settings,\nthen click \"Add to Queue\"";
pub const NO_FILE_TEXT: &str = "No file loaded \u{2014} load a file first";
pub const CANCELLED: &str = "Cancelled";

/// Posao iz snapshot-a stanja (oznaka „Embed SRT → FFmpeg“)
pub fn make_entry(state: &AppState) -> QueueEntry {
    let mut snapshot = state.clone();
    snapshot.refresh_operation();
    let operation_name = match snapshot.derived_operation() {
        "remux" => "Remux",
        "embed_srt" => "Embed SRT",
        "advanced" => "Advanced",
        _ => "Unknown",
    };
    let operation_label = format!("{} \u{2192} {}", operation_name, snapshot.get_engine_display_name());
    QueueEntry {
        display_name: get_filename_from_path(snapshot.input_file.as_deref().unwrap_or("")),
        state_snapshot: snapshot,
        operation_label,
        status: QueueStatus::Pending,
        error_message: None,
        processing_time: None,
        processing_duration_secs: None,
    }
}

/// Toast posle „Add to Queue“
pub fn added_text(entry: &QueueEntry) -> String {
    format!("Added to queue: {}", entry.display_name)
}

/// Drugi red stavke: operacija, pa greška ili vreme obrade
pub fn subtitle(entry: &QueueEntry) -> String {
    match (&entry.status, &entry.error_message, &entry.processing_time) {
        (QueueStatus::Failed, Some(err), _) => format!("{} \u{2014} {}", entry.operation_label, err),
        (QueueStatus::Completed, _, Some(time)) => format!("{} \u{2192} {}", entry.operation_label, time),
        _ => entry.operation_label.clone(),
    }
}

/// Ima li šta da se obradi (Process Queue je inače neaktivan)
pub fn has_pending(entries: &[QueueEntry]) -> bool {
    entries.iter().any(|e| e.status != QueueStatus::Completed)
}

/// Početak obrade: sve što nije završeno ponovo čeka (i neuspeli poslovi)
pub fn start_run(entries: &mut [QueueEntry]) {
    for entry in entries.iter_mut().filter(|e| e.status != QueueStatus::Completed) {
        entry.status = QueueStatus::Pending;
        entry.error_message = None;
    }
}

/// Sledeći posao koji čeka, od indeksa `from`
pub fn next_pending(entries: &[QueueEntry], from: usize) -> Option<usize> {
    entries.iter().enumerate().skip(from).find(|(_, e)| e.status == QueueStatus::Pending).map(|(i, _)| i)
}

/// Rezultat obrade jednog posla
pub fn record_outcome(entry: &mut QueueEntry, outcome: &JobOutcome, elapsed: Duration) {
    let secs = elapsed.as_secs();
    entry.processing_duration_secs = Some(elapsed.as_secs_f64());
    match outcome {
        JobOutcome::Success { .. } => {
            entry.status = QueueStatus::Completed;
            entry.error_message = None;
            entry.processing_time = Some(if secs >= 60 { format!("{}m {}s", secs / 60, secs % 60) } else { format!("{}s", secs) });
        }
        JobOutcome::Failed { message, .. } => {
            entry.status = QueueStatus::Failed;
            entry.error_message = Some(message.clone());
        }
        JobOutcome::Cancelled => {
            entry.status = QueueStatus::Failed;
            entry.error_message = Some(CANCELLED.to_string());
        }
    }
}

/// „Cancel Queue“: posao u toku i oni koji čekaju → Failed (Cancelled)
pub fn cancel_run(entries: &mut [QueueEntry]) {
    for entry in entries
        .iter_mut()
        .filter(|e| matches!(e.status, QueueStatus::Processing | QueueStatus::Pending))
    {
        entry.status = QueueStatus::Failed;
        entry.error_message = Some(CANCELLED.to_string());
    }
}

/// Kartica „Summary“ i toast posle obrade
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub jobs: String,
    pub time: String,
    pub toast: String,
}

impl Summary {
    pub fn of(entries: &[QueueEntry]) -> Self {
        let completed = entries.iter().filter(|e| e.status == QueueStatus::Completed).count();
        let failed = entries.iter().filter(|e| e.status == QueueStatus::Failed).count();
        let total_secs: f64 = entries.iter().filter_map(|e| e.processing_duration_secs).sum();
        let total_jobs = completed + failed;
        let (jobs, toast) = if failed == 0 {
            (format!("Jobs: {}", total_jobs), format!("Queue complete: {} files processed", completed))
        } else {
            (
                format!("Jobs: {} ({} succeeded, {} failed)", total_jobs, completed, failed),
                format!("Queue complete: {} succeeded, {} failed", completed, failed),
            )
        };
        Summary { jobs, time: format!("Total time: {}", format_total_duration(total_secs)), toast }
    }
}

pub fn format_total_duration(total_secs: f64) -> String {
    let total = total_secs as u64;
    let (hours, minutes, seconds) = (total / 3600, (total % 3600) / 60, total % 60);
    if hours > 0 {
        format!("{}h {}m {}s", hours, minutes, seconds)
    } else if minutes > 0 {
        format!("{}m {}s", minutes, seconds)
    } else {
        format!("{}s", seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str) -> QueueEntry {
        let mut st = AppState::default();
        st.processing_engine = "ffmpeg".into();
        st.input_file = Some(format!("/v/{name}"));
        make_entry(&st)
    }

    fn ok() -> JobOutcome {
        JobOutcome::Success { output_files: vec!["out.mkv".into()], warnings: vec![] }
    }

    #[test]
    fn entry_label_and_name() {
        let e = entry("Movie.mkv");
        assert_eq!(e.display_name, "Movie.mkv");
        assert_eq!(e.operation_label, "Remux \u{2192} FFmpeg");
        assert_eq!(subtitle(&e), e.operation_label);
    }

    #[test]
    fn rerun_skips_completed() {
        let mut entries = vec![entry("a.mkv"), entry("b.mkv"), entry("c.mkv")];
        start_run(&mut entries);
        record_outcome(&mut entries[0], &ok(), Duration::from_secs(5));
        record_outcome(
            &mut entries[1],
            &JobOutcome::Failed { message: "boom".into(), details: String::new() },
            Duration::from_secs(1),
        );
        record_outcome(&mut entries[2], &ok(), Duration::from_secs(70));
        assert_eq!(subtitle(&entries[1]), "Remux \u{2192} FFmpeg \u{2014} boom");
        assert_eq!(subtitle(&entries[2]), "Remux \u{2192} FFmpeg \u{2192} 1m 10s");

        // Drugi put: samo neuspeli
        assert!(has_pending(&entries));
        start_run(&mut entries);
        assert_eq!(next_pending(&entries, 0), Some(1));
        record_outcome(&mut entries[1], &ok(), Duration::from_secs(2));
        assert_eq!(next_pending(&entries, 2), None);
        assert!(!has_pending(&entries));
    }

    #[test]
    fn cancel_marks_waiting_and_running() {
        let mut entries = vec![entry("a.mkv"), entry("b.mkv"), entry("c.mkv")];
        start_run(&mut entries);
        record_outcome(&mut entries[0], &ok(), Duration::from_secs(1));
        entries[1].status = QueueStatus::Processing;
        cancel_run(&mut entries);
        assert_eq!(entries[0].status, QueueStatus::Completed);
        assert!(entries[1..].iter().all(|e| e.status == QueueStatus::Failed && e.error_message.as_deref() == Some(CANCELLED)));
    }

    #[test]
    fn summary_texts() {
        let mut entries = vec![entry("a.mkv"), entry("b.mkv")];
        record_outcome(&mut entries[0], &ok(), Duration::from_secs(3661));
        let s = Summary::of(&entries[..1]);
        assert_eq!(s.jobs, "Jobs: 1");
        assert_eq!(s.time, "Total time: 1h 1m 1s");
        assert_eq!(s.toast, "Queue complete: 1 files processed");
        record_outcome(&mut entries[1], &JobOutcome::Cancelled, Duration::from_secs(2));
        let s = Summary::of(&entries);
        assert_eq!(s.jobs, "Jobs: 2 (1 succeeded, 1 failed)");
        assert_eq!(s.toast, "Queue complete: 1 succeeded, 1 failed");
    }
}
