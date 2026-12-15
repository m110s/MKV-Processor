//! Apply to Folder: the setup of the loaded video (track selection, Default /
//! Forced, language / title / encoding edits, added subtitles and audio, engine)
//! applied to the other videos in its folder, which then go to the queue.
//!
//! - Videos: the video's folder and its direct subfolders. When that folder has
//!   no other video (one episode per folder), its parent is searched instead.
//! - Added files (subtitle / audio) are matched per video: same name as in the
//!   source (`Movie.sr.srt` → `Other.sr.srt`), then any name players accept
//!   (`Other.srt`, `Other.en.forced.srt`), then the same season + episode, then
//!   the only file of that kind next to the only video in a folder.
//! - Tracks are matched by type and language (the n-th English audio ↔ the n-th
//!   English audio), then by order within the type. Differences are reported.

use std::path::{Path, PathBuf};

use crate::models::{AppState, Stream};
use crate::queue_qc::{parse_episode, subtitle_matches_video};
use crate::utils::file_types::{natural_cmp, FileKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchKind {
    Name,
    Episode,
    Single,
}

impl MatchKind {
    pub fn label(self) -> &'static str {
        match self {
            MatchKind::Name => "same name",
            MatchKind::Episode => "same episode",
            MatchKind::Single => "only one in its folder",
        }
    }
}

/// One added (external) stream of the source and the file found for a video
#[derive(Debug, Clone)]
pub struct ExternalMatch {
    /// `Stream.index` of the external stream in the source
    pub source_index: usize,
    pub kind: FileKind,
    pub file: Option<(PathBuf, MatchKind)>,
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub video: PathBuf,
    pub is_source: bool,
    pub externals: Vec<ExternalMatch>,
}

#[derive(Debug, Clone)]
pub struct Scan {
    pub root: PathBuf,
    pub candidates: Vec<Candidate>,
}

// ── Folder scan ────────────────────────────────────────────────────────────

fn is_hidden(path: &Path) -> bool {
    path.file_name().map(|n| n.to_string_lossy().starts_with('.')).unwrap_or(true)
}

fn stem(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

fn ext_lower(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

/// Regular files of a kind directly in `dir` (no hidden files)
fn files_in(dir: &Path, kind: FileKind) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    rd.flatten()
        .map(|e| e.path())
        .filter(|p| !is_hidden(p) && p.is_file() && FileKind::of(p) == kind)
        .collect()
}

/// Direct subfolders (not hidden, not symlinks)
fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    rd.flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .map(|e| e.path())
        .filter(|p| !is_hidden(p))
        .collect()
}

/// Videos in `dir` and in its direct subfolders
fn videos_in_tree(dir: &Path) -> Vec<PathBuf> {
    let mut out = files_in(dir, FileKind::Video);
    for sub in subdirs(dir) {
        out.extend(files_in(&sub, FileKind::Video));
    }
    out
}

/// Subfolders where subtitles / audio for the videos next to them are often kept
fn is_side_folder(dir: &Path) -> bool {
    let name = dir.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    matches!(name.as_str(), "subs" | "sub" | "subtitles" | "subtitle" | "audio")
}

/// Files of a kind for videos in `dir`: the folder itself + Subs / Subtitles / Audio in it
fn pool_for(dir: &Path, kind: FileKind) -> Vec<PathBuf> {
    let mut out = files_in(dir, kind);
    for sub in subdirs(dir).into_iter().filter(|d| is_side_folder(d)) {
        out.extend(files_in(&sub, kind));
    }
    out.sort_by(|a, b| natural_cmp(&a.to_string_lossy(), &b.to_string_lossy()));
    out
}

/// Our own earlier output (`Movie_(1).mkv` next to `Movie.mp4`) is not a new video
fn is_output_of_other(video: &Path, all: &[PathBuf], pattern: &str) -> bool {
    if ext_lower(video) != "mkv" {
        return false;
    }
    let name = stem(video);
    all.iter().filter(|o| o.as_path() != video && o.parent() == video.parent()).any(|other| {
        let base = stem(other);
        (1..=20).any(|n| crate::processing::output::render_name(pattern, &base, n) == name)
    })
}

/// Videos the setup can be applied to, with the files found for each
pub fn scan(source: &AppState) -> Option<Scan> {
    let source_video = PathBuf::from(source.input_file.as_ref()?);
    let dir = source_video.parent()?.to_path_buf();

    let mut root = dir.clone();
    let mut videos = videos_in_tree(&dir);
    if videos.iter().all(|v| v == &source_video) {
        // One episode per folder: look one level up
        if let Some(parent) = dir.parent() {
            let up = videos_in_tree(parent);
            if up.iter().any(|v| v != &source_video) {
                root = parent.to_path_buf();
                videos = up;
            }
        }
    }

    let pattern = &source.options.output_name_pattern;
    let all = videos.clone();
    videos.retain(|v| v == &source_video || !is_output_of_other(v, &all, pattern));
    videos.sort_by(|a, b| {
        let (na, nb) = (a.file_name().unwrap_or_default(), b.file_name().unwrap_or_default());
        natural_cmp(&na.to_string_lossy(), &nb.to_string_lossy())
    });

    let externals: Vec<&Stream> = source
        .get_streams_in_display_order()
        .into_iter()
        .filter(|s| s.is_external() && s.selected && s.external_file.is_some())
        .collect();

    let candidates = videos
        .into_iter()
        .map(|video| {
            let is_source = video == source_video;
            let video_dir = video.parent().map(Path::to_path_buf).unwrap_or_default();
            let single_video_dir = files_in(&video_dir, FileKind::Video).len() == 1;
            let mut claimed: Vec<PathBuf> = Vec::new();
            let externals = externals
                .iter()
                .map(|s| {
                    let src_file = PathBuf::from(s.external_file.as_ref().unwrap());
                    let kind = if s.stream_type == "srt_external" { FileKind::Subtitle } else { FileKind::Audio };
                    let file = if is_source {
                        Some((src_file, MatchKind::Name))
                    } else {
                        let pool: Vec<PathBuf> =
                            pool_for(&video_dir, kind).into_iter().filter(|p| !claimed.contains(p)).collect();
                        match_file(&source_video, &src_file, &video, &pool, single_video_dir)
                    };
                    if let Some((p, _)) = &file {
                        claimed.push(p.clone());
                    }
                    ExternalMatch { source_index: s.index, kind, file }
                })
                .collect();
            Candidate { video, is_source, externals }
        })
        .collect();

    Some(Scan { root, candidates })
}

/// The file for `target` that plays the role `src_file` plays for `src_video`
fn match_file(
    src_video: &Path,
    src_file: &Path,
    target: &Path,
    pool: &[PathBuf],
    single_video_dir: bool,
) -> Option<(PathBuf, MatchKind)> {
    let src_ext = ext_lower(src_file);
    let same_ext_first = |mut v: Vec<&PathBuf>| -> Option<PathBuf> {
        v.sort_by_key(|p| ext_lower(p) != src_ext);
        v.first().map(|p| (*p).clone())
    };
    let target_stem = stem(target);
    let target_lower = target_stem.to_lowercase();

    // 1. The same suffix as in the source: "Movie" + ".sr" → "Other" + ".sr"
    let src_file_lower = stem(src_file).to_lowercase();
    if let Some(suffix) = src_file_lower.strip_prefix(&stem(src_video).to_lowercase()) {
        let wanted = format!("{target_lower}{suffix}");
        let hits: Vec<&PathBuf> = pool.iter().filter(|p| stem(p).to_lowercase() == wanted).collect();
        if let Some(p) = same_ext_first(hits) {
            return Some((p, MatchKind::Name));
        }
    }

    // 2. Any name players accept: "Other", "Other.en", "Other.sr-Latn.forced"
    let hits: Vec<&PathBuf> = pool.iter().filter(|p| subtitle_matches_video(&stem(p), &target_stem)).collect();
    if !hits.is_empty() {
        // Several (".en", ".sr"): the one with the source's last tag, else the shortest name
        let src_tag = src_file_lower.rsplit('.').next().unwrap_or("").to_string();
        let mut hits = hits;
        hits.sort_by_key(|p| (!stem(p).to_lowercase().ends_with(&format!(".{src_tag}")), stem(p).len()));
        let best_tagged = hits.first().map(|p| stem(p).to_lowercase().ends_with(&format!(".{src_tag}"))).unwrap_or(false);
        let pick = if best_tagged { hits.first().map(|p| (*p).clone()) } else { same_ext_first(hits) };
        if let Some(p) = pick {
            return Some((p, MatchKind::Name));
        }
    }

    // 3. Same season + episode ("Show.S02E01.HDTV.srt" for "Show.S02E01.1080p.mkv")
    if let Some(te) = parse_episode(&target_stem) {
        let hits: Vec<&PathBuf> = pool
            .iter()
            .filter(|p| {
                parse_episode(&stem(p)).is_some_and(|e| {
                    e.episode == te.episode && (e.season == te.season || e.season.is_none() || te.season.is_none())
                })
            })
            .collect();
        if let Some(p) = same_ext_first(hits) {
            return Some((p, MatchKind::Episode));
        }
    }

    // 4. One video and one such file in a folder (one episode per folder)
    if single_video_dir && pool.len() == 1 {
        return Some((pool[0].clone(), MatchKind::Single));
    }
    None
}

// ── Applying the setup ─────────────────────────────────────────────────────

/// A file found for an added stream, with what was measured on it
#[derive(Debug, Clone)]
pub struct ExternalFile {
    pub path: PathBuf,
    /// Subtitle: encoding to use (detected, or the source's when it was changed by hand)
    pub encoding: Option<String>,
    /// Audio: codec by extension
    pub codec: Option<String>,
}

fn track_word(stream_type: &str) -> &'static str {
    match stream_type {
        "video" => "video",
        "audio" => "audio",
        "subtitle" => "subtitle",
        _ => "other",
    }
}

fn tracks_count(n: usize, word: &str) -> String {
    format!("{n} {word} track{}", if n == 1 { "" } else { "s" })
}

pub struct Transfer {
    pub state: AppState,
    /// Differences that make the result unlike the source (row stays unchecked)
    pub warnings: Vec<String>,
    /// Differences that don't change what the source selected
    pub notes: Vec<String>,
}

/// The source setup on a video analysed by ffprobe
pub fn transfer(
    source: &AppState,
    target: &Path,
    target_streams: Vec<Stream>,
    duration: Option<f64>,
    externals: &[(usize, Option<ExternalFile>)],
) -> Transfer {
    let mut st = source.clone();
    let filename = target.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    st.input_file = Some(target.to_string_lossy().to_string());
    st.input_format = if ext_lower(target) == "mp4" { "mp4" } else { "mkv" }.to_string();
    st.mkv_title = crate::utils::parse_mkv_title_from_filename(&filename);
    st.mkv_title_custom = false;
    st.video_duration = duration;
    st.selected_external_index = None;

    let mut streams = target_streams;
    for s in streams.iter_mut().filter(|s| s.stream_type == "video") {
        s.duration = duration;
    }

    let mut warnings = Vec::new();
    let mut notes = Vec::new();
    // source position → target position
    let mut mapping: Vec<Option<usize>> = vec![None; source.streams.len()];
    let mut used = vec![false; streams.len()];

    let mut types: Vec<&str> = Vec::new();
    for s in source.streams.iter().filter(|s| !s.is_external()) {
        if !types.contains(&s.stream_type.as_str()) {
            types.push(&s.stream_type);
        }
    }
    for t in &types {
        let src_t: Vec<usize> = (0..source.streams.len())
            .filter(|&i| source.streams[i].stream_type == *t && !source.streams[i].is_external())
            .collect();
        let tgt_t: Vec<usize> = (0..streams.len()).filter(|&i| streams[i].stream_type == *t).collect();
        let checked = matches!(*t, "video" | "audio" | "subtitle");
        let compare_language = matches!(*t, "audio" | "subtitle");

        if checked && src_t.len() != tgt_t.len() {
            let word = track_word(t);
            notes.push(format!("{} here, {} in the source", tracks_count(tgt_t.len(), word), src_t.len()));
        }

        // 1. Same language, same position among tracks of that language
        if compare_language {
            for (k, &s) in src_t.iter().enumerate() {
                let lang = source.streams[s].source_language_tag();
                let nth = src_t[..k].iter().filter(|&&p| source.streams[p].source_language_tag() == lang).count();
                if let Some(&tp) = tgt_t.iter().filter(|&&p| streams[p].source_language_tag() == lang).nth(nth) {
                    if !used[tp] {
                        mapping[s] = Some(tp);
                        used[tp] = true;
                    }
                }
            }
        }
        // 2. The rest by order within the type
        for (k, &s) in src_t.iter().enumerate() {
            if mapping[s].is_some() {
                continue;
            }
            let Some(&tp) = tgt_t.iter().find(|&&p| !used[p]) else { continue };
            mapping[s] = Some(tp);
            used[tp] = true;
            if compare_language && source.streams[s].selected {
                let (here, there) = (
                    crate::models::format_language(&streams[tp].source_language_tag()),
                    crate::models::format_language(&source.streams[s].source_language_tag()),
                );
                let mut word = track_word(t).to_string();
                word[..1].make_ascii_uppercase();
                warnings.push(format!("{word} {} is {here} here, {there} in the source", k + 1));
            }
        }
    }

    // A selected track of the source with nothing here is a problem; extra or
    // missing unselected tracks are only noted (extras get the usual auto-selection)
    for t in &types {
        if !matches!(*t, "video" | "audio" | "subtitle") {
            continue;
        }
        let lost = (0..source.streams.len())
            .filter(|&i| {
                let s = &source.streams[i];
                s.stream_type == *t && !s.is_external() && s.selected && mapping[i].is_none()
            })
            .count();
        if lost > 0 {
            warnings.push(format!("Missing here: {} selected in the source", tracks_count(lost, track_word(t))));
        }
    }

    for (s, tp) in mapping.iter().enumerate() {
        let Some(tp) = *tp else { continue };
        let (src, dst) = (&source.streams[s], &mut streams[tp]);
        dst.selected = src.selected;
        dst.user_default = src.user_default;
        dst.user_forced = src.user_forced;
        dst.user_language = src.user_language.clone();
        dst.user_title = src.user_title.clone();
        dst.user_charset = src.user_charset.clone().filter(|_| dst.is_text_subtitle());
    }
    // Tracks the source doesn't have: subtitles lose Default / Forced when a
    // subtitle is added (as when adding one by hand), the rest keep the auto-selection
    let adds_subtitle = externals.iter().any(|(i, f)| {
        f.is_some() && source.streams.iter().any(|s| s.index == *i && s.stream_type == "srt_external")
    });
    for (tp, s) in streams.iter_mut().enumerate() {
        if !used[tp] && s.stream_type == "subtitle" && adds_subtitle {
            s.user_default = false;
            s.user_forced = false;
        }
    }

    // Added streams with the files found for this video
    for (s, src) in source.streams.iter().enumerate() {
        if !src.is_external() {
            continue;
        }
        let Some(Some(file)) = externals.iter().find(|(i, _)| *i == src.index).map(|(_, f)| f) else {
            continue;
        };
        let mut ext = src.clone();
        let path = file.path.to_string_lossy().to_string();
        let name = crate::utils::get_filename_from_path(&path);
        let lang_title = ext.external_language_title.clone().unwrap_or_default();
        ext.title = Some(match ext.stream_type.as_str() {
            "srt_external" => format!("SRT: {name} ({lang_title})"),
            _ => format!("External: {name} ({lang_title})"),
        });
        ext.external_file = Some(path);
        if let Some(enc) = &file.encoding {
            ext.external_encoding = Some(enc.clone());
        }
        if let Some(codec) = &file.codec {
            ext.codec = codec.clone();
        }
        streams.push(ext);
        mapping[s] = Some(streams.len() - 1);
    }

    // Display order of the source, then what the source doesn't have
    let mut order: Vec<usize> = source.streams_display_order.iter().filter_map(|&p| mapping.get(p).copied().flatten()).collect();
    // …placed after the last track of the same kind (an extra audio after the audio tracks)
    let group = |t: &str| t.trim_end_matches("_external").replace("srt", "subtitle");
    for tp in 0..streams.len() {
        if order.contains(&tp) {
            continue;
        }
        let kind = group(&streams[tp].stream_type);
        match order.iter().rposition(|&o| group(&streams[o].stream_type) == kind) {
            Some(pos) => order.insert(pos + 1, tp),
            None => order.push(tp),
        }
    }

    st.streams = streams;
    st.streams_display_order = order;
    st.normalize_defaults();
    st.refresh_operation();
    Transfer { state: st, warnings, notes }
}

/// A video ready for the dialog (analysis done in the background)
#[derive(Debug, Clone)]
pub struct Prepared {
    pub candidate: Candidate,
    /// None = the video could not be analysed (`error`)
    pub state: Option<AppState>,
    pub warnings: Vec<String>,
    pub notes: Vec<String>,
    pub error: Option<String>,
}

/// ffprobe + encoding detection + `transfer` (blocking — run off the UI thread)
pub fn prepare(source: &AppState, candidate: Candidate) -> Prepared {
    if candidate.is_source {
        let mut st = source.clone();
        st.refresh_operation();
        return Prepared { candidate, state: Some(st), warnings: Vec::new(), notes: Vec::new(), error: None };
    }
    let path = candidate.video.to_string_lossy().to_string();
    let (streams, duration) = match crate::processing::probe::analyze_with_ffmpeg(&path) {
        Ok(r) => r,
        Err(e) => return Prepared { candidate, state: None, warnings: Vec::new(), notes: Vec::new(), error: Some(e) },
    };

    let externals: Vec<(usize, Option<ExternalFile>)> = candidate
        .externals
        .iter()
        .map(|m| {
            let file = m.file.as_ref().map(|(p, _)| {
                let path_str = p.to_string_lossy().to_string();
                let src = source.streams.iter().find(|s| s.index == m.source_index);
                let encoding = (m.kind == FileKind::Subtitle).then(|| {
                    // Encoding changed by hand in the source → keep it; otherwise detect
                    let src_enc = src.and_then(|s| s.external_encoding.clone());
                    let src_detected = src
                        .and_then(|s| s.external_file.as_deref())
                        .map(|f| crate::catalog::normalize_encoding(&crate::utils::detect_srt_encoding(f).encoding));
                    match (src_enc, src_detected) {
                        (Some(e), Some(d)) if e != d => e,
                        _ => crate::catalog::normalize_encoding(&crate::utils::detect_srt_encoding(&path_str).encoding),
                    }
                });
                let codec = (m.kind == FileKind::Audio)
                    .then(|| crate::processing::probe::detect_audio_codec(&path_str));
                ExternalFile { path: p.clone(), encoding, codec }
            });
            (m.source_index, file)
        })
        .collect();

    let t = transfer(source, &candidate.video, streams, duration, &externals);
    Prepared { candidate, state: Some(t.state), warnings: t.warnings, notes: t.notes, error: None }
}

/// All candidates, a few ffprobe runs at a time; order is kept
pub fn prepare_all(source: &AppState, candidates: Vec<Candidate>) -> Vec<Prepared> {
    const PARALLEL: usize = 4;
    let mut out: Vec<Prepared> = Vec::with_capacity(candidates.len());
    for chunk in candidates.chunks(PARALLEL) {
        let results: Vec<Prepared> = std::thread::scope(|scope| {
            let handles: Vec<_> = chunk.iter().cloned().map(|c| scope.spawn(move || prepare(source, c))).collect();
            handles.into_iter().map(|h| h.join().expect("prepare thread")).collect()
        });
        out.extend(results);
    }
    out
}

// ── Dialog text (GTK and Windows show the same rows) ────────────────────────

pub const DIALOG_TITLE: &str = "Apply to Folder";
pub const BUTTON_TOOLTIP: &str = "Apply to Folder (Ctrl+Shift+A)\nUse this video's setup — tracks, flags, added subtitles — on the other videos in its folder and add them to the queue";
pub const PROBLEM_TOOLTIP: &str = "Not like the source — check it in the queue after adding";

/// Text under the title: what is applied
pub fn dialog_body(source_name: &str) -> String {
    format!(
        "The setup of “{source_name}” — selected tracks, Default and Forced, track edits, \
         added subtitles and audio, and the engine. Each video keeps its own title; \
         subtitle encodings are detected again."
    )
}

/// Folder line: `C:\Videos — and its subfolders`
pub fn folder_line(root_display: &str) -> String {
    format!("{root_display} — and its subfolders")
}

pub fn checking_text(others: usize) -> String {
    format!("Checking {} video{}…", others, if others == 1 { "" } else { "s" })
}

/// Label of the confirm button for `n` checked videos
pub fn add_button_label(n: usize) -> String {
    match n {
        0 => "Add to Queue".to_string(),
        1 => "Add 1 Video to Queue".to_string(),
        n => format!("Add {n} Videos to Queue"),
    }
}

/// Toast after adding; `n` = how many the queue accepted
pub fn added_text(n: usize) -> String {
    match n {
        0 => "Nothing was added — the queue is being processed".to_string(),
        1 => "Added 1 video to the queue".to_string(),
        n => format!("Added {n} videos to the queue"),
    }
}

/// One row of the dialog list
#[derive(Debug, Clone, PartialEq)]
pub struct RowText {
    /// Video name, with its subfolder (`Season 2 › Show.S02E01.mkv`)
    pub title: String,
    /// (line, is a file line) — file lines are shortened in the middle, the rest wraps
    pub lines: Vec<(String, bool)>,
    /// Not like the source: warning icon, unchecked by default
    pub problem: bool,
    /// Checkbox state when the list appears
    pub checked: bool,
    /// The video can be added (it was analysed)
    pub enabled: bool,
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

pub fn row_text(p: &Prepared, root: &Path, in_queue: bool) -> RowText {
    let video = &p.candidate.video;
    let title = match video.parent().and_then(|d| d.strip_prefix(root).ok()).filter(|r| !r.as_os_str().is_empty()) {
        Some(sub) => format!("{} › {}", sub.to_string_lossy(), file_name(video)),
        None => file_name(video),
    };

    let mut lines: Vec<(String, bool)> = Vec::new();
    let mut problem = false;
    if p.candidate.is_source {
        lines.push(("This video, as set up".to_string(), false));
    } else if let Some(err) = &p.error {
        lines.push((format!("Could not read the video: {err}"), false));
        problem = true;
    } else {
        for m in &p.candidate.externals {
            let word = if m.kind == FileKind::Subtitle { "Subtitle" } else { "Audio" };
            match &m.file {
                Some((f, how)) => lines.push((format!("{word}: {} ({})", file_name(f), how.label()), true)),
                None => {
                    lines.push((format!("No matching {} found", word.to_lowercase()), false));
                    problem = true;
                }
            }
        }
        for w in &p.warnings {
            lines.push((w.clone(), false));
            problem = true;
        }
        lines.extend(p.notes.iter().map(|n| (n.clone(), false)));
        if lines.is_empty() {
            lines.push(("Same tracks as the source".to_string(), false));
        }
    }
    if in_queue {
        lines.push(("Already in the queue".to_string(), false));
    }
    let enabled = p.state.is_some();
    RowText { title, lines, problem, checked: enabled && !problem && !in_queue, enabled }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Stream;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn subtitle_matching_rules() {
        let src_v = p("/s/Show.S02E21.1080p.WEBRip.x265.mp4");
        let src_s = p("/s/Show.S02E21.1080p.WEBRip.x265.srt");
        let target = p("/s/Show.S02E03.1080p.WEBRip.x265.mp4");
        let pool = vec![
            p("/s/Show.S02E02.1080p.WEBRip.x265.srt"),
            p("/s/Show.S02E03.1080p.WEBRip.x265.srt"),
        ];
        assert_eq!(match_file(&src_v, &src_s, &target, &pool, false), Some((pool[1].clone(), MatchKind::Name)));

        // Same suffix as in the source
        let src_sr = p("/s/Show.S02E21.1080p.WEBRip.x265.sr.srt");
        let pool = vec![p("/s/Show.S02E03.1080p.WEBRip.x265.en.srt"), p("/s/Show.S02E03.1080p.WEBRip.x265.sr.srt")];
        assert_eq!(match_file(&src_v, &src_sr, &target, &pool, false).unwrap().0, pool[1]);

        // Different release name → episode
        let pool = vec![p("/s/show.s02e02.hdtv.srt"), p("/s/show.s02e03.hdtv.srt")];
        assert_eq!(match_file(&src_v, &src_s, &target, &pool, false), Some((pool[1].clone(), MatchKind::Episode)));

        // Nothing for this episode
        let pool = vec![p("/s/show.s02e02.hdtv.srt")];
        assert_eq!(match_file(&src_v, &src_s, &target, &pool, false), None);

        // One episode per folder, unrelated name
        let target = p("/s/E03/video.mkv");
        let pool = vec![p("/s/E03/Subs/English.srt")];
        assert_eq!(match_file(&src_v, &src_s, &target, &pool, true), Some((pool[0].clone(), MatchKind::Single)));
        assert_eq!(match_file(&src_v, &src_s, &target, &pool, false), None);
    }

    fn track(i: usize, t: &str, lang: &str) -> Stream {
        let mut s = Stream::new(i, t.into(), "x".into(), Some(lang.into()), None, false, false);
        s.selected = true;
        s
    }

    fn source_state() -> AppState {
        let mut st = AppState { options: Default::default(), ..AppState::default() };
        st.input_file = Some("/s/Show.S02E21.mkv".into());
        st.srt_default = true;
        st.srt_forced = true;
        st.streams = vec![track(0, "video", "und"), track(1, "audio", "eng"), track(2, "audio", "ger")];
        st.streams[2].selected = false;
        st.streams[1].user_default = true;
        st.streams[1].user_title = Some("Main".into());
        st.initialize_display_order();
        st.add_srt_stream("Show.S02E21.srt", "/s/Show.S02E21.srt");
        st
    }

    #[test]
    fn transfer_copies_setup_and_follows_language() {
        let src = source_state();
        let srt_index = src.streams.iter().find(|s| s.stream_type == "srt_external").unwrap().index;
        // Target: the audio tracks are in the other order
        let target = vec![track(0, "video", "und"), track(1, "audio", "ger"), track(2, "audio", "eng")];
        let ext = ExternalFile { path: p("/s/Show.S02E03.srt"), encoding: Some("utf-8".into()), codec: None };
        let Transfer { state: st, warnings, notes } =
            transfer(&src, Path::new("/s/Show.S02E03.mkv"), target, Some(60.0), &[(srt_index, Some(ext))]);
        assert!(warnings.is_empty() && notes.is_empty(), "{warnings:?} {notes:?}");
        assert_eq!(st.input_file.as_deref(), Some("/s/Show.S02E03.mkv"));
        assert_eq!(st.operation, "embed_srt");
        let eng = st.streams.iter().find(|s| s.language.as_deref() == Some("eng")).unwrap();
        let ger = st.streams.iter().find(|s| s.language.as_deref() == Some("ger")).unwrap();
        assert!(eng.selected && eng.user_default && eng.user_title.as_deref() == Some("Main"));
        assert!(!ger.selected && !ger.user_default);
        let srt = st.streams.iter().find(|s| s.stream_type == "srt_external").unwrap();
        assert_eq!(srt.external_file.as_deref(), Some("/s/Show.S02E03.srt"));
        assert_eq!(srt.external_encoding.as_deref(), Some("utf-8"));
        assert!(srt.user_default && srt.user_forced);
        // Order as in the source: video, eng, ger … with the subtitle where the source had it
        let order: Vec<&str> = st.get_streams_in_display_order().iter().map(|s| s.language.as_deref().unwrap_or("")).collect();
        let src_order: Vec<&str> = src.get_streams_in_display_order().iter().map(|s| s.language.as_deref().unwrap_or("")).collect();
        assert_eq!(order, src_order);
    }

    #[test]
    fn transfer_reports_differences() {
        let src = source_state();
        let target = vec![track(0, "video", "und"), track(1, "audio", "fre")];
        let Transfer { state: st, warnings, notes } = transfer(&src, Path::new("/s/x.mkv"), target, None, &[]);
        // The selected English track went to the French one; the unselected German one is only noted
        assert_eq!(warnings, vec!["Audio 1 is French here, English in the source".to_string()]);
        assert_eq!(notes, vec!["1 audio track here, 2 in the source".to_string()]);

        // An extra track is only a note; a lost selected track is a warning
        let target = vec![track(0, "video", "und"), track(1, "audio", "eng"), track(2, "audio", "ger"), track(3, "audio", "fre")];
        let t = transfer(&src, Path::new("/s/x.mkv"), target, None, &[]);
        assert!(t.warnings.is_empty() && t.notes.len() == 1, "{:?}", t.warnings);
        let types: Vec<&str> = t.state.get_streams_in_display_order().iter().map(|s| s.stream_type.as_str()).collect();
        assert_eq!(types, ["video", "audio", "audio", "audio"]);
        let t = transfer(&src, Path::new("/s/x.mkv"), vec![track(0, "video", "und")], None, &[]);
        assert_eq!(t.warnings, vec!["Missing here: 1 audio track selected in the source".to_string()]);
        // No subtitle found → nothing external, remux
        assert_eq!(st.operation, "remux");
    }

    #[test]
    fn row_text_lines() {
        let root = p("/v");
        let mut st = AppState::default();
        st.input_file = Some("/v/S2/Show.S02E01.mkv".into());
        let prepared = Prepared {
            candidate: Candidate {
                video: p("/v/S2/Show.S02E01.mkv"),
                is_source: false,
                externals: vec![
                    ExternalMatch { source_index: 200, kind: FileKind::Subtitle, file: Some((p("/v/S2/Show.S02E01.srt"), MatchKind::Name)) },
                    ExternalMatch { source_index: 201, kind: FileKind::Audio, file: None },
                ],
            },
            state: Some(st),
            warnings: vec![],
            notes: vec!["note".into()],
            error: None,
        };
        let r = row_text(&prepared, &root, false);
        assert_eq!(r.title, format!("S2 › Show.S02E01.mkv"));
        assert_eq!(r.lines[0], ("Subtitle: Show.S02E01.srt (same name)".to_string(), true));
        assert_eq!(r.lines[1], ("No matching audio found".to_string(), false));
        assert!(r.problem && !r.checked && r.enabled);
        assert_eq!(add_button_label(3), "Add 3 Videos to Queue");
        assert_eq!(checking_text(1), "Checking 1 video…");
    }
}
