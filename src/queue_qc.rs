// Queue Quality Check
//
// Two opt-in checks run before queue processing starts:
//   1. Name match — does the video stem equal the attached subtitle stem?
//      (99% of the time subtitle is prepared with same filename, just different extension)
//   2. Series continuity — group entries by detected show, check episode coverage
//      (gaps, missing E01, last episode in sequence). Episode patterns mirror the
//      gsubtitler rename panel: S##E##, NxN, numeric SE (101→S01E01), Part N, leading-num.

use regex::Regex;
use std::collections::BTreeMap;
use std::path::Path;

use crate::models::QueueEntry;

#[derive(Debug, Clone, Copy, Default)]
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
struct EpisodeMatch {
    season: Option<u32>,
    episode: u32,
    /// Show stem with the matched portion removed and normalized.
    show_key: String,
}

fn parse_episode(stem: &str) -> Option<EpisodeMatch> {
    // Pattern 1: S01E01 / s01e01 / 01x01
    let re_se = Regex::new(r"(?i)(?:[sS](\d{1,2})[eE](\d{1,2})|(\d{1,2})[xX](\d{1,2}))").unwrap();
    if let Some(caps) = re_se.captures(stem) {
        let (s, e) = if caps.get(1).is_some() {
            (caps[1].parse().unwrap_or(0u32), caps[2].parse().unwrap_or(0u32))
        } else {
            (caps[3].parse().unwrap_or(0u32), caps[4].parse().unwrap_or(0u32))
        };
        let m = caps.get(0).unwrap();
        let show = normalize_show(&stem[..m.start()]);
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
    let re_part = Regex::new(r"(?i)part[-_.\s]?(\d+)").unwrap();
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

fn extract_subtitle_paths(entry: &QueueEntry) -> Vec<String> {
    entry.state_snapshot.streams.iter()
        .filter(|s| s.stream_type == "srt_external")
        .filter_map(|s| s.external_file.clone())
        .collect()
}

fn stem_of(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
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

    // ── Check 1: name match ───────────────────────────────────────────────
    if settings.check_name_match {
        for info in &infos {
            for sub_stem in &info.subtitle_stems {
                if sub_stem != &info.video_stem {
                    report.name_mismatches.push(NameMismatch {
                        video_stem: info.video_stem.clone(),
                        subtitle_stem: sub_stem.clone(),
                    });
                }
            }
        }
    }

    // ── Check 3: subtitle presence ───────────────────────────────────────
    if settings.check_subtitle_present {
        for info in &infos {
            if info.subtitle_stems.is_empty() {
                report.missing_subtitles.push(info.video_stem.clone());
            }
        }
    }

    // ── Check 2: series continuity ────────────────────────────────────────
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
            let last = *episodes.last().unwrap();
            let starts_from_one = episodes.first() == Some(&1);
            let mut missing: Vec<u32> = Vec::new();
            let first = *episodes.first().unwrap();
            for n in first..=last {
                if !episodes.contains(&n) {
                    missing.push(n);
                }
            }
            // Also report missing E01 if sequence starts from 2+
            if !starts_from_one {
                for n in 1..first {
                    missing.insert((n - 1) as usize, n);
                }
            }

            // Pretty show name: replace underscores/dots with spaces, title-case-ish
            let display = pretty_show(&show_name);
            report.series_groups.push(SeriesGroupReport {
                show_name: display,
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

// ── Settings persistence ─────────────────────────────────────────────────

use std::fs;
use std::path::PathBuf;

fn settings_path() -> PathBuf {
    let mut p = crate::app::config::ConfigManager::get_config_dir();
    p.push("queue_qc.txt");
    p
}

pub fn load_settings() -> QcSettings {
    let path = settings_path();
    let mut s = QcSettings::default();
    if let Ok(content) = fs::read_to_string(&path) {
        for line in content.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let val = v.trim() == "1" || v.trim().eq_ignore_ascii_case("true");
                match k.trim() {
                    "name_match" => s.check_name_match = val,
                    "series_continuity" => s.check_series_continuity = val,
                    "subtitle_present" => s.check_subtitle_present = val,
                    _ => {}
                }
            }
        }
    }
    s
}

pub fn save_settings(s: &QcSettings) {
    let path = settings_path();
    let content = format!(
        "name_match={}\nseries_continuity={}\nsubtitle_present={}\n",
        if s.check_name_match { 1 } else { 0 },
        if s.check_series_continuity { 1 } else { 0 },
        if s.check_subtitle_present { 1 } else { 0 },
    );
    let _ = fs::write(path, content);
}

// ── Summary text (Pango markup for AlertDialog body) ─────────────────────
//
// Icon legend:
//   ✓ green  — check passed
//   ✗ red    — definite error (name mismatch)
//   ⚠ orange — potential issue (missing episodes, doesn't start from E01)

const OK_ICON: &str = "<span foreground=\"#26a269\" weight=\"bold\">✓</span>";
const ERR_ICON: &str = "<span foreground=\"#c01c28\" weight=\"bold\">✗</span>";
const WARN_ICON: &str = "<span foreground=\"#e66100\" weight=\"bold\">⚠</span>";

fn h2(text: &str) -> String {
    format!("<span size=\"large\" weight=\"bold\">{}</span>", text)
}

pub fn format_summary(report: &QcReport, settings: &QcSettings) -> String {
    // Body uses default size; subheadings bump up one step via h2().
    let mut out = String::new();

    if settings.check_subtitle_present {
        out.push_str(&h2("Subtitle presence check"));
        out.push('\n');
        if report.missing_subtitles.is_empty() {
            out.push_str(&format!("{} All entries have a subtitle attached.\n", OK_ICON));
        } else {
            out.push_str(&format!(
                "{} {} entry(ies) without subtitle:\n",
                ERR_ICON,
                report.missing_subtitles.len(),
            ));
            for stem in report.missing_subtitles.iter().take(8) {
                out.push_str(&format!("  • <tt>{}</tt>\n", escape_pango(stem)));
            }
            if report.missing_subtitles.len() > 8 {
                out.push_str(&format!("  … and {} more\n", report.missing_subtitles.len() - 8));
            }
        }
        out.push('\n');
    }

    if settings.check_name_match {
        out.push_str(&h2("Name match check"));
        out.push('\n');
        if report.name_mismatches.is_empty() {
            out.push_str(&format!("{} All subtitles match their video filenames.\n", OK_ICON));
        } else {
            out.push_str(&format!(
                "{} {} mismatch(es):\n",
                ERR_ICON,
                report.name_mismatches.len(),
            ));
            for m in report.name_mismatches.iter().take(8) {
                out.push_str(&format!(
                    "  • <tt>{}</tt>\n     ↳ <tt>{}</tt>\n",
                    escape_pango(&m.video_stem),
                    escape_pango(&m.subtitle_stem),
                ));
            }
            if report.name_mismatches.len() > 8 {
                out.push_str(&format!("  … and {} more\n", report.name_mismatches.len() - 8));
            }
        }
        out.push('\n');
    }

    if settings.check_series_continuity {
        out.push_str(&h2("Series continuity check"));
        out.push('\n');
        if report.series_groups.is_empty() {
            out.push_str("No series detected in queue.\n");
        } else {
            for g in &report.series_groups {
                let title = match g.season {
                    Some(s) => format!("{} — Season {:02}", g.show_name, s),
                    None => g.show_name.clone(),
                };
                let group_clean = g.starts_from_one && g.missing_episodes.is_empty();
                let bullet_icon = if group_clean { OK_ICON } else { WARN_ICON };
                out.push_str(&format!(
                    "{} <b>{}</b>\n",
                    bullet_icon,
                    escape_pango(&title),
                ));
                out.push_str(&format!(
                    "    Episodes present: {} (last: E{:02})\n",
                    g.episodes_present.len(),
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
            out.push_str(&format!(
                "\n{} entry(ies) without recognizable episode pattern (excluded from check).\n",
                report.unrecognized_entries.len(),
            ));
        }
    }

    out.trim_end().to_string()
}

fn escape_pango(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
