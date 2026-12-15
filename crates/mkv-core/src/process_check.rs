//! Provera pre obrade jednog fajla: upozorava na izbor traka koji je skoro sigurno
//! greška (npr. posle Extract-a ostane isključen video, pa izlaz nema sliku).
//! Ne zabranjuje ništa — dijalog nudi Cancel / Process Anyway.

use crate::models::AppState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Issue {
    /// Izvor ima video, a nijedna video traka nije čekirana
    NoVideo,
    /// Izvor ima audio, a nijedna audio traka (ni eksterna) nije čekirana
    NoAudio,
}

impl Issue {
    pub fn title(self) -> &'static str {
        match self {
            Issue::NoVideo => "No video track is checked",
            Issue::NoAudio => "No audio track is checked",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Issue::NoVideo => "The output file will have no picture.",
            Issue::NoAudio => "The output file will have no sound.",
        }
    }
}

pub const DIALOG_TITLE: &str = "Check Before Processing";
pub const PROCEED_LABEL: &str = "Process Anyway";

/// Problemi sa izborom traka za „Process file“ (Extract se ne proverava — tamo je
/// izbor jedne trake upravo cilj)
pub fn check(state: &AppState) -> Vec<Issue> {
    let has = |kind: &str| state.streams.iter().any(|s| s.stream_type == kind);
    let checked = |kinds: &[&str]| state.streams.iter().any(|s| s.selected && kinds.contains(&s.stream_type.as_str()));

    let mut issues = Vec::new();
    if has("video") && !checked(&["video"]) {
        issues.push(Issue::NoVideo);
    }
    if has("audio") && !checked(&["audio", "audio_external"]) {
        issues.push(Issue::NoAudio);
    }
    issues
}

/// Pango markup za GTK dijalog (isti stil kao Queue Quality Check)
pub fn format_markup(issues: &[Issue]) -> String {
    const WARN_ICON: &str = "<span foreground=\"#e66100\" weight=\"bold\">⚠</span>";
    let mut out = String::new();
    for issue in issues {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(&format!(
            "{} <b>{}</b>\n<span alpha=\"60%\">{}</span>",
            WARN_ICON,
            issue.title(),
            issue.detail()
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Stream;

    fn stream(index: usize, kind: &str, selected: bool) -> Stream {
        let mut s = Stream::new(index, kind.into(), "x".into(), None, None, false, false);
        s.selected = selected;
        s
    }

    fn state(streams: Vec<Stream>) -> AppState {
        let mut st = AppState::default();
        st.streams = streams;
        st
    }

    #[test]
    fn all_checked_is_fine() {
        let st = state(vec![stream(0, "video", true), stream(1, "audio", true), stream(2, "subtitle", false)]);
        assert!(check(&st).is_empty());
    }

    #[test]
    fn unchecked_video_after_extract() {
        // Kao posle Extract-a samo engleskog audija: video i ostalo isključeni
        let st = state(vec![
            stream(0, "video", false),
            stream(1, "audio", false),
            stream(2, "audio", true),
            stream(200, "srt_external", true),
        ]);
        assert_eq!(check(&st), vec![Issue::NoVideo]);
    }

    #[test]
    fn external_audio_counts_as_audio() {
        let st = state(vec![stream(0, "video", true), stream(1, "audio", false), stream(100, "audio_external", true)]);
        assert!(check(&st).is_empty());
    }

    #[test]
    fn both_missing() {
        let st = state(vec![stream(0, "video", false), stream(1, "audio", false), stream(2, "chapters", true)]);
        assert_eq!(check(&st), vec![Issue::NoVideo, Issue::NoAudio]);
        assert!(format_markup(&check(&st)).contains("no sound"));
    }

    #[test]
    fn audio_only_source_needs_no_video() {
        let st = state(vec![stream(0, "audio", true)]);
        assert!(check(&st).is_empty());
    }
}
