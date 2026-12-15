// Queue Quality Check
//
// Opt-in checks run before queue processing starts:
//   1. Subtitle presence — does every entry have an added (external) subtitle?
//   2. Name match — does each added subtitle carry its video's file name?
//      ("Movie.srt" and "Movie.sr.srt" / "Movie.sr-Latn.forced.srt" match "Movie.mkv")
//      Only entries that have a subtitle are compared; the report says how many.
//   3. Series continuity — group entries by detected show, check episode coverage
//      (gaps, missing E01, last episode in sequence). Episode patterns mirror the
//      gsubtitler rename panel: S##E##, NxN, numeric SE (101→S01E01), Part N, leading-num.

use regex::Regex;
use std::collections::BTreeMap;
use std::path::Path;

use crate::models::QueueEntry;

#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct QcSettings {
    pub check_name_match: bool,
    pub check_series_continuity: bool,
    pub check_subtitle_present: bool,
}

impl QcSettings {
    pub fn any_enabled(&self) -> bool {
        self.check_name_match || self.check_series_continuity || self.check_subtitle_present
    }
}

#[derive(Debug, Clone)]
pub struct NameMismatch {
    pub video_stem: String,
    pub subtitle_stem: String,
}

#[derive(Debug, Clone)]
pub struct SeriesGroupReport {
    pub show_name: String,
    pub season: Option<u32>,
    pub episodes_present: Vec<u32>,
    pub missing_episodes: Vec<u32>,
    pub last_episode: u32,
    pub starts_from_one: bool,
}

#[derive(Debug, Clone, Default)]
pub struct QcReport {
    /// Queue entries that were checked (entries with a video).
    pub entries_total: usize,
    /// Entries with no added subtitle (counted whatever checks are enabled).
    pub entries_without_subtitle: usize,
    /// Added subtitle files compared against their video name.
    pub subtitles_compared: usize,
    pub name_mismatches: Vec<NameMismatch>,
    pub series_groups: Vec<SeriesGroupReport>,
    /// Queue entries that produced no detectable episode pattern (skipped from continuity check).
    pub unrecognized_entries: Vec<String>,
    /// Video stems that have no attached subtitle file.
    pub missing_subtitles: Vec<String>,
}

impl QcReport {
    pub fn has_warnings(&self) -> bool {
        !self.name_mismatches.is_empty()
            || !self.missing_subtitles.is_empty()
            || self.series_groups.iter().any(|g| !g.missing_episodes.is_empty() || !g.starts_from_one)
    }
}

// ── Episode pattern parsing (mirrors gsubtitler rename) ────────────────────

#[derive(Debug, Clone)]
pub(crate) struct EpisodeMatch {
    pub season: Option<u32>,
    pub episode: u32,
    /// Show stem with the matched portion removed and normalized.
    pub show_key: String,
}

pub(crate) fn parse_episode(stem: &str) -> Option<EpisodeMatch> {
    // Pattern 1: S01E01 / s01e01 / 01x01
    // NxN only between non-digits — "1920x1080" is a resolution, not S20E10.
    let re_se = Regex::new(r"(?i)(?:s(\d{1,2})e(\d{1,3})|(?:^|[^0-9])(\d{1,2})x(\d{1,3})(?:[^0-9]|$))").unwrap();
    if let Some(caps) = re_se.captures(stem) {
        let (s, e) = if caps.get(1).is_some() {
            (caps[1].parse().unwrap_or(0u32), caps[2].parse().unwrap_or(0u32))
        } else {
            (caps[3].parse().unwrap_or(0u32), caps[4].parse().unwrap_or(0u32))
        };
        // Show name = everything before the season number (group 1 or 3).
        let num_start = caps.get(1).or_else(|| caps.get(3)).unwrap().start();
        let show_end = if caps.get(1).is_some() { num_start - 1 } else { num_start };
        let show = normalize_show(&stem[..show_end]);
        return Some(EpisodeMatch { season: Some(s), episode: e, show_key: show });
    }

    // Pattern 2: numeric SE "101" at start (1 digit season, 2 digit episode)
    let re_numeric = Regex::new(r"^(\d)(\d{2})(?:\D|$)").unwrap();
    if let Some(caps) = re_numeric.captures(stem) {
        let s: u32 = caps[1].parse().unwrap_or(0);
        let e: u32 = caps[2].parse().unwrap_or(0);
        if s >= 1 && e >= 1 {
            let m = caps.get(0).unwrap();
            // Keep trailing non-digit char (separator) out of the show name.
            let after = &stem[m.end()..];
            let show = normalize_show(after);
            return Some(EpisodeMatch { season: Some(s), episode: e, show_key: show });
        }
    }

    // Pattern 3: leading "01.", "01 -", "01_", "01 "
    let re_leading = Regex::new(r"^\s*0*(\d{1,2})[\s\.\-_]").unwrap();
    if let Some(caps) = re_leading.captures(stem) {
        let n: u32 = caps[1].parse().unwrap_or(0);
        if (1..=99).contains(&n) {
            let m = caps.get(0).unwrap();
            let after = &stem[m.end()..];
            let show = normalize_show(after);
            return Some(EpisodeMatch { season: None, episode: n, show_key: show });
        }
    }

    // Pattern 4: "Part 1", "part_2", "part-3"
    let re_part = Regex::new(r"(?i)\bpart[-_.\s]?(\d+)").unwrap();
    if let Some(caps) = re_part.captures(stem) {
        let n: u32 = caps[1].parse().unwrap_or(0);
        if (1..=999).contains(&n) {
            let m = caps.get(0).unwrap();
            let before = &stem[..m.start()];
            let show = normalize_show(before);
            return Some(EpisodeMatch { season: None, episode: n, show_key: show });
        }
    }

    None
}

/// Normalize a show name fragment for grouping: lowercase, strip junk, collapse separators.
fn normalize_show(raw: &str) -> String {
    let lower = raw.to_lowercase();
    // Strip common technical tags and separators
    let cleaned: String = lower
        .replace(['(', ')', '[', ']', '.', '_', '-'], " ")
        .split_whitespace()
        .filter(|w| !is_tech_tag(w))
        .collect::<Vec<_>>()
        .join(" ");
    cleaned.trim().to_string()
}

fn is_tech_tag(w: &str) -> bool {
    matches!(w,
        "1080p" | "720p" | "2160p" | "4k" | "uhd"
        | "bluray" | "bdrip" | "webrip" | "web" | "dl" | "hdtv" | "dvdrip"
        | "x264" | "x265" | "hevc" | "h264" | "h265"
        | "aac" | "ac3" | "dts" | "remux"
        | "yify" | "rarbg" | "ettv" | "fgt" | "tigole"
    )
}

// ── Per-entry check helpers ────────────────────────────────────────────────

/// Added subtitle files that go into the output (external, checked in the list).
fn extract_subtitle_paths(entry: &QueueEntry) -> Vec<String> {
    entry.state_snapshot.streams.iter()
        .filter(|s| s.stream_type == "srt_external" && s.selected)
        .filter_map(|s| s.external_file.clone())
        .collect()
}

fn stem_of(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// One dot-separated suffix players accept after the video name:
/// a language tag (`sr`, `srp`, `sr-Latn`, `pt-BR`) or a flag (`forced`, `sdh`, …).
fn is_subtitle_tag(seg: &str) -> bool {
    let lower = seg.to_ascii_lowercase();
    if matches!(lower.as_str(), "forced" | "sdh" | "cc" | "hi" | "default" | "full" | "signs") {
        return true;
    }
    let mut parts = lower.split('-');
    let primary = parts.next().unwrap_or("");
    if !(2..=3).contains(&primary.len()) || !primary.chars().all(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    parts.all(|p| (2..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// Subtitle stem belongs to the video: same name (ignoring case), optionally
/// followed by up to two tags — `Movie.sr`, `Movie.sr-Latn.forced`.
pub(crate) fn subtitle_matches_video(sub_stem: &str, video_stem: &str) -> bool {
    let sub = sub_stem.to_lowercase();
    let video = video_stem.to_lowercase();
    if sub == video {
        return true;
    }
    match sub.strip_prefix(&video).and_then(|rest| rest.strip_prefix('.')) {
        Some(rest) => {
            let segs: Vec<&str> = rest.split('.').collect();
            segs.len() <= 2 && segs.iter().all(|s| is_subtitle_tag(s))
        }
        None => false,
    }
}

// ── Public entry point ────────────────────────────────────────────────────

pub fn run_checks(entries: &[QueueEntry], settings: &QcSettings) -> QcReport {
    let mut report = QcReport::default();

    // Per-entry video info
    struct EntryInfo {
        video_stem: String,
        subtitle_stems: Vec<String>,
    }

    let infos: Vec<EntryInfo> = entries.iter()
        .filter_map(|e| {
            let video_path = e.state_snapshot.input_file.as_ref()?;
            let video_stem = stem_of(video_path);
            let subtitle_stems = extract_subtitle_paths(e).iter()
                .map(|p| stem_of(p))
                .collect();
            Some(EntryInfo { video_stem, subtitle_stems })
        })
        .collect();
    report.entries_total = infos.len();
    report.entries_without_subtitle = infos.iter().filter(|i| i.subtitle_stems.is_empty()).count();

    // ── Check 1: subtitle presence ───────────────────────────────────────
    if settings.check_subtitle_present {
        for info in &infos {
            if info.subtitle_stems.is_empty() {
                report.missing_subtitles.push(info.video_stem.clone());
            }
        }
    }

    // ── Check 2: name match (only entries that have a subtitle) ─────────
    if settings.check_name_match {
        for info in &infos {
            for sub_stem in &info.subtitle_stems {
                report.subtitles_compared += 1;
                if !subtitle_matches_video(sub_stem, &info.video_stem) {
                    report.name_mismatches.push(NameMismatch {
                        video_stem: info.video_stem.clone(),
                        subtitle_stem: sub_stem.clone(),
                    });
                }
            }
        }
    }

    // ── Check 3: series continuity ────────────────────────────────────────
    if settings.check_series_continuity {
        // group_key → (display_show_name, season, Vec<episode>)
        let mut groups: BTreeMap<String, (String, Option<u32>, Vec<u32>)> = BTreeMap::new();

        for info in &infos {
            match parse_episode(&info.video_stem) {
                Some(m) => {
                    // Group key = show + season (so S01 and S02 of same show are separate groups)
                    let key = match m.season {
                        Some(s) => format!("{}|S{:02}", m.show_key, s),
                        None => m.show_key.clone(),
                    };
                    let entry = groups.entry(key).or_insert_with(|| (m.show_key.clone(), m.season, Vec::new()));
                    entry.2.push(m.episode);
                }
                None => {
                    report.unrecognized_entries.push(info.video_stem.clone());
                }
            }
        }

        // Only report groups with ≥2 entries — single videos aren't "series".
        for (_key, (show_name, season, mut episodes)) in groups.into_iter() {
            if episodes.len() < 2 {
                continue;
            }
            episodes.sort_unstable();
            episodes.dedup();
            let first = *episodes.first().unwrap();
            let last = *episodes.last().unwrap();
            let starts_from_one = first <= 1;
            // Every episode from E01 (or E00 if present) to the last one that isn't in the queue.
            let missing: Vec<u32> = (1..=last).filter(|n| !episodes.contains(n)).collect();

            report.series_groups.push(SeriesGroupReport {
                show_name: pretty_show(&show_name),
                season,
                episodes_present: episodes,
                missing_episodes: missing,
                last_episode: last,
                starts_from_one,
            });
        }
    }

    report
}

fn pretty_show(s: &str) -> String {
    if s.is_empty() {
        return "(unknown)".to_string();
    }
    s.split_whitespace()
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

// ── Settings (settings.json → queue_qc; menja se u Preferences › General) ──

pub fn load_settings() -> QcSettings {
    crate::settings::get().queue_qc
}


// ── Summary text (Pango markup for the dialog body) ───────────────────────
//
// Icon legend:
//   ✓ green  — check passed
//   ✗ red    — definite problem (missing subtitle, name mismatch)
//   ⚠ orange — potential issue (missing episodes, doesn't start from E01)

const OK_ICON: &str = "<span foreground=\"#26a269\" weight=\"bold\">✓</span>";
const ERR_ICON: &str = "<span foreground=\"#c01c28\" weight=\"bold\">✗</span>";
const WARN_ICON: &str = "<span foreground=\"#e66100\" weight=\"bold\">⚠</span>";
/// Nothing to check — neither good nor bad.
const NONE_ICON: &str = "<span weight=\"bold\" alpha=\"55%\">–</span>";

const LIST_LIMIT: usize = 8;

fn h2(text: &str) -> String {
    format!("<span size=\"large\" weight=\"bold\">{}</span>", text)
}

fn dim(text: &str) -> String {
    format!("<span alpha=\"60%\">{}</span>", text)
}

/// "1 entry" / "3 entries"
fn count(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", n, if n == 1 { one } else { many })
}

fn push_list(out: &mut String, items: impl ExactSizeIterator<Item = String>) {
    let total = items.len();
    for item in items.take(LIST_LIMIT) {
        out.push_str(&item);
    }
    if total > LIST_LIMIT {
        out.push_str(&format!("  … and {} more\n", total - LIST_LIMIT));
    }
}

pub fn format_summary(report: &QcReport, settings: &QcSettings) -> String {
    let mut out = String::new();
    let total = report.entries_total;

    if total == 0 {
        return format!("{} The queue has no entries to check.", NONE_ICON);
    }

    if settings.check_subtitle_present {
        out.push_str(&h2("Subtitle presence check"));
        out.push('\n');
        let missing = report.missing_subtitles.len();
        if missing == 0 {
            let text = if total == 1 {
                "The entry has a subtitle added.".to_string()
            } else {
                format!("All {} entries have a subtitle added.", total)
            };
            out.push_str(&format!("{} {}\n", OK_ICON, text));
        } else {
            let text = if missing == total {
                if total == 1 {
                    "No subtitle added to the entry:".to_string()
                } else {
                    format!("No subtitle added to any of the {} entries:", total)
                }
            } else {
                format!("{} of {} entries {} no subtitle added:", missing, total,
                    if missing == 1 { "has" } else { "have" })
            };
            out.push_str(&format!("{} {}\n", ERR_ICON, text));
            push_list(&mut out, report.missing_subtitles.iter()
                .map(|stem| format!("  • <tt>{}</tt>\n", escape_pango(stem))));
        }
        out.push('\n');
    }

    if settings.check_name_match {
        out.push_str(&h2("Name match check"));
        out.push('\n');
        let compared = report.subtitles_compared;
        let bad = report.name_mismatches.len();
        if compared == 0 {
            out.push_str(&format!("{} No subtitles added — nothing to compare.\n", NONE_ICON));
        } else if bad == 0 {
            let text = if compared == 1 {
                "The added subtitle matches its video file name.".to_string()
            } else {
                format!("All {} added subtitles match their video file names.", compared)
            };
            out.push_str(&format!("{} {}\n", OK_ICON, text));
        } else {
            let text = if bad == compared {
                if compared == 1 {
                    "The added subtitle doesn't match its video file name:".to_string()
                } else {
                    format!("None of the {} added subtitles match their video file names:", compared)
                }
            } else {
                format!("{} of {} added subtitles {}:", bad, compared, if bad == 1 {
                    "doesn't match its video file name"
                } else {
                    "don't match their video file names"
                })
            };
            out.push_str(&format!("{} {}\n", ERR_ICON, text));
            push_list(&mut out, report.name_mismatches.iter().map(|m| format!(
                "  • <tt>{}</tt>\n     ↳ <tt>{}</tt>\n",
                escape_pango(&m.video_stem),
                escape_pango(&m.subtitle_stem),
            )));
            let good = compared - bad;
            if good > 0 {
                out.push_str(&format!("{} {} match.\n", OK_ICON, count(good, "subtitle", "subtitles")));
            }
        }
        // Entries without a subtitle are not part of this check — say so, so the
        // result isn't read as covering the whole queue.
        let without = report.entries_without_subtitle;
        if compared > 0 && without > 0 {
            out.push_str(&dim(&format!(
                "{} without a subtitle not compared.",
                count(without, "entry", "entries"),
            )));
            out.push('\n');
        }
        out.push('\n');
    }

    if settings.check_series_continuity {
        out.push_str(&h2("Series continuity check"));
        out.push('\n');
        if report.series_groups.is_empty() {
            out.push_str(&format!("{} No series detected in the queue.\n", NONE_ICON));
        } else {
            for g in &report.series_groups {
                let title = match g.season {
                    Some(s) => format!("{} — Season {:02}", g.show_name, s),
                    None => g.show_name.clone(),
                };
                let group_clean = g.starts_from_one && g.missing_episodes.is_empty();
                let bullet_icon = if group_clean { OK_ICON } else { WARN_ICON };
                out.push_str(&format!("{} <b>{}</b>\n", bullet_icon, escape_pango(&title)));
                out.push_str(&format!(
                    "    {} (last: E{:02})\n",
                    count(g.episodes_present.len(), "episode", "episodes"),
                    g.last_episode,
                ));
                if !g.starts_from_one {
                    out.push_str(&format!("    {} Does not start from E01\n", WARN_ICON));
                }
                if !g.missing_episodes.is_empty() {
                    let preview: Vec<String> = g.missing_episodes.iter()
                        .take(10).map(|n| format!("E{:02}", n)).collect();
                    let extra = if g.missing_episodes.len() > 10 {
                        format!(" … (+{} more)", g.missing_episodes.len() - 10)
                    } else { String::new() };
                    out.push_str(&format!(
                        "    {} Missing: {}{}\n",
                        WARN_ICON,
                        preview.join(", "),
                        extra,
                    ));
                }
            }
        }
        if !report.unrecognized_entries.is_empty() {
            out.push_str(&dim(&format!(
                "{} without a recognizable episode number (not checked).",
                count(report.unrecognized_entries.len(), "entry", "entries"),
            )));
            out.push('\n');
        }
    }

    out.trim_end().to_string()
}

fn escape_pango(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppState, QueueStatus, Stream};

    fn entry(video: &str, subs: &[&str]) -> QueueEntry {
        let mut state = AppState::default();
        state.input_file = Some(format!("/v/{}", video));
        for (i, sub) in subs.iter().enumerate() {
            state.streams.push(Stream::new_srt_external(
                200 + i, sub, &format!("/v/{}", sub), "sr", "Serbian", "utf-8", true, true,
            ));
        }
        QueueEntry {
            state_snapshot: state,
            display_name: video.to_string(),
            operation_label: String::new(),
            status: QueueStatus::Pending,
            error_message: None,
            processing_time: None,
            processing_duration_secs: None,
        }
    }

    const BOTH: QcSettings = QcSettings {
        check_name_match: true,
        check_series_continuity: false,
        check_subtitle_present: true,
    };

    #[test]
    fn name_match_counts_only_added_subtitles() {
        // Screenshot case: 1 of 3 entries has a (matching) subtitle.
        let entries = vec![
            entry("Tears.of.Steel.mkv", &["Tears.of.Steel.srt"]),
            entry("Sintel.mkv", &[]),
            entry("Big.Buck.Bunny.mkv", &[]),
        ];
        let r = run_checks(&entries, &BOTH);
        assert_eq!(r.missing_subtitles.len(), 2);
        assert_eq!(r.subtitles_compared, 1);
        assert!(r.name_mismatches.is_empty());
        let text = format_summary(&r, &BOTH);
        assert!(text.contains("2 of 3 entries have no subtitle added:"), "{text}");
        assert!(text.contains("The added subtitle matches its video file name."), "{text}");
        assert!(text.contains("2 entries without a subtitle not compared."), "{text}");
        assert!(!text.contains("All subtitles match"), "{text}");
    }

    #[test]
    fn no_subtitles_at_all() {
        let entries = vec![entry("A.mkv", &[]), entry("B.mkv", &[])];
        let r = run_checks(&entries, &BOTH);
        let text = format_summary(&r, &BOTH);
        assert!(text.contains("No subtitle added to any of the 2 entries"), "{text}");
        assert!(text.contains("No subtitles added — nothing to compare."), "{text}");
        assert!(!text.contains('✓'), "{text}");
        assert!(r.has_warnings());
    }

    #[test]
    fn mismatches_are_counted() {
        let entries = vec![
            entry("A.mkv", &["A.srt"]),
            entry("B.mkv", &["Other.srt"]),
            entry("C.mkv", &["C.sr-Latn.forced.srt"]),
        ];
        let r = run_checks(&entries, &BOTH);
        assert_eq!(r.subtitles_compared, 3);
        assert_eq!(r.name_mismatches.len(), 1);
        let text = format_summary(&r, &BOTH);
        assert!(text.contains("All 3 entries have a subtitle added."), "{text}");
        assert!(text.contains("1 of 3 added subtitles doesn't match its video file name:"), "{text}");
        assert!(text.contains("2 subtitles match."), "{text}");
    }

    #[test]
    fn subtitle_name_rules() {
        assert!(subtitle_matches_video("Movie.2012", "Movie.2012"));
        assert!(subtitle_matches_video("movie.2012", "Movie.2012"));
        assert!(subtitle_matches_video("Movie.2012.sr", "Movie.2012"));
        assert!(subtitle_matches_video("Movie.2012.srp", "Movie.2012"));
        assert!(subtitle_matches_video("Movie.2012.pt-BR.forced", "Movie.2012"));
        assert!(!subtitle_matches_video("Movie.2012.1080p", "Movie.2012"));
        assert!(!subtitle_matches_video("Movie.2013", "Movie.2012"));
        assert!(!subtitle_matches_video("Movie", "Movie.2012"));
    }

    #[test]
    fn episode_parsing() {
        let e = parse_episode("Show.Name.S01E05.1080p").unwrap();
        assert_eq!((e.season, e.episode, e.show_key.as_str()), (Some(1), 5, "show name"));
        let e = parse_episode("Show 2x07").unwrap();
        assert_eq!((e.season, e.episode), (Some(2), 7));
        // Resolution is not an episode number.
        assert!(parse_episode("Movie.2012.1920x1080").is_none());
        assert!(parse_episode("Counterpart 2").is_none());
    }

    #[test]
    fn series_gaps() {
        let s = QcSettings { check_series_continuity: true, ..Default::default() };
        let entries = vec![
            entry("Show.S01E02.mkv", &[]),
            entry("Show.S01E05.mkv", &[]),
        ];
        let r = run_checks(&entries, &s);
        assert_eq!(r.series_groups.len(), 1);
        assert_eq!(r.series_groups[0].missing_episodes, vec![1, 3, 4]);
        assert!(!r.series_groups[0].starts_from_one);
    }
}
