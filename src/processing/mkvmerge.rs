// mkvmerge.rs — gradnja mkvmerge komande. Pokretanje: processing::job + runner.
//
// Stream-ovi u state-u dolaze iz ffprobe-a, a mkvmerge ima SVOJE ID-jeve traka
// (npr. MP4: ffprobe broji data/tmcd i cover art, mkvmerge ne). Zato se pre
// gradnje pokreće `mkvmerge -J` i trake se mapiraju po redosledu unutar tipa:
// n-ti ffprobe audio ↔ n-ti mkvmerge audio. Attachment-i isto (ffprobe
// attachment/cover_art ↔ mkvmerge attachments).
//
// Režimi (isti kao FFmpeg):
//   remux     — samo izabrane trake iz ulaza
//   embed_srt — + eksterni SRT-ovi
//   advanced  — + eksterni SRT-ovi i eksterni audio (jezik, naziv, flagovi, delay);
//               volume/format konverzija nije moguća (mkvmerge ne transkoduje)

use std::process::Command;

use crate::models::{AppState, Stream};

/// Šta mkvmerge vidi u ulaznom fajlu
#[derive(Debug, Default, Clone)]
pub(crate) struct MkvIdentity {
    pub video: Vec<u64>,
    pub audio: Vec<u64>,
    pub subtitles: Vec<u64>,
    pub attachments: Vec<u64>,
}

impl MkvIdentity {
    pub fn probe(input: &str) -> Result<Self, String> {
        let out = Command::new("mkvmerge")
            .args(["-J", input])
            .output()
            .map_err(|e| format!("Could not run mkvmerge -J: {}", e))?;
        let json: serde_json::Value = serde_json::from_slice(&out.stdout)
            .map_err(|e| format!("Could not parse mkvmerge -J output: {}", e))?;
        if json["container"]["recognized"].as_bool() == Some(false) {
            return Err("MKVMerge does not recognize this file format".to_string());
        }
        let mut id = MkvIdentity::default();
        for t in json["tracks"].as_array().into_iter().flatten() {
            let Some(tid) = t["id"].as_u64() else { continue };
            match t["type"].as_str() {
                Some("video") => id.video.push(tid),
                Some("audio") => id.audio.push(tid),
                Some("subtitles") => id.subtitles.push(tid),
                _ => {}
            }
        }
        for a in json["attachments"].as_array().into_iter().flatten() {
            if let Some(aid) = a["id"].as_u64() {
                id.attachments.push(aid);
            }
        }
        Ok(id)
    }
}

pub(crate) fn build_mkvmerge_args(state: &AppState, input_file: &str, output_file: &str) -> Result<Vec<String>, String> {
    let identity = MkvIdentity::probe(input_file)?;
    build_with_identity(state, input_file, output_file, &identity)
}

/// mkvmerge ID trake iz ulaza (po redosledu unutar tipa)
pub(crate) fn track_id(state: &AppState, stream: &Stream, identity: &MkvIdentity) -> Result<u64, String> {
    let (ids, kind): (&[u64], &str) = match stream.stream_type.as_str() {
        "video" => (&identity.video, "video"),
        "audio" => (&identity.audio, "audio"),
        "subtitle" => (&identity.subtitles, "subtitle"),
        other => return Err(format!("Stream {} ({}) is not a track", stream.index, other)),
    };
    let ordinal = state
        .streams
        .iter()
        .filter(|s| s.stream_type == stream.stream_type)
        .position(|s| s.index == stream.index)
        .ok_or("Stream not found")?;
    ids.get(ordinal).copied().ok_or_else(|| {
        format!(
            "MKVMerge does not see {} track #{} (stream {}). Try the FFmpeg engine for this file.",
            kind, ordinal + 1, stream.index
        )
    })
}

fn flag(id: impl std::fmt::Display, on: bool) -> String {
    format!("{}:{}", id, if on { 1 } else { 0 })
}

/// Izmene iz panela traka za ugrađenu traku: jezik (BCP 47 — mkvmerge ga prima),
/// naslov (osim videa — on ide uz brisanje naslova) i kodna strana tekstualnog titla.
fn track_edits(id: u64, stream: &Stream) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(tag) = stream.user_language.as_deref() {
        args.extend(["--language".into(), format!("{}:{}", id, tag)]);
    }
    if stream.stream_type != "video" {
        if let Some(title) = stream.user_title.as_deref() {
            args.extend(["--track-name".into(), format!("{}:{}", id, title)]);
        }
    }
    if let (true, Some(cs)) = (stream.is_text_subtitle(), stream.user_charset.as_deref()) {
        args.extend(["--sub-charset".into(), format!("{}:{}", id, cs)]);
    }
    args
}

pub(crate) fn build_with_identity(
    state: &AppState,
    input_file: &str,
    output_file: &str,
    identity: &MkvIdentity,
) -> Result<Vec<String>, String> {
    let mode = state.operation.as_str();
    let order = state.get_streams_in_display_order();

    let mut args: Vec<String> = vec!["--output".into(), output_file.into(), "--gui-mode".into()];
    if !state.mkv_title.is_empty() {
        args.extend(["--title".into(), state.mkv_title.clone()]);
    }

    // Koji eksterni stream-ovi ulaze u ovaj režim
    let external_allowed = |s: &Stream| match s.stream_type.as_str() {
        "srt_external" => mode == "embed_srt" || mode == "advanced",
        "audio_external" => mode == "advanced",
        _ => false,
    };
    if mode == "embed_srt" && !order.iter().any(|s| s.selected && s.stream_type == "srt_external") {
        return Err("No SRT file".to_string());
    }

    // Default audio: korisnikov izbor; ako ga nema — prva audio traka (kao FFmpeg)
    let selected_audio: Vec<&&Stream> = order
        .iter()
        .filter(|s| s.selected && (s.stream_type == "audio" || (s.stream_type == "audio_external" && external_allowed(s))))
        .collect();
    let has_user_default_audio = selected_audio.iter().any(|s| s.user_default);
    let first_audio_index = selected_audio.first().map(|s| s.index);
    let fallback = state.options.fallback_default_audio && !has_user_default_audio;
    let audio_default = |s: &Stream| s.user_default || (fallback && Some(s.index) == first_audio_index);

    // ── Ulaz 0: izvorni fajl ──────────────────────────────────────────────
    let mut video_ids = Vec::new();
    let mut audio_ids = Vec::new();
    let mut subtitle_ids = Vec::new();
    let mut flags: Vec<String> = Vec::new();
    // display order → (file_id, track_id) za --track-order
    let mut track_order: Vec<(usize, u64)> = Vec::new();
    let mut external_files: Vec<&Stream> = Vec::new();

    for stream in &order {
        if !stream.selected {
            continue;
        }
        match stream.stream_type.as_str() {
            "video" => {
                let id = track_id(state, stream, identity)?;
                video_ids.push(id);
                // Naziv video trake: ručni iz panela, inače se briše (Preferences) — isto kao FFmpeg
                if let Some(title) = stream.user_title.as_deref() {
                    flags.extend(["--track-name".into(), format!("{}:{}", id, title)]);
                } else if state.options.clear_video_track_name {
                    flags.extend(["--track-name".into(), format!("{}:", id)]);
                }
                flags.extend(track_edits(id, stream));
                track_order.push((0, id));
            }
            "audio" => {
                let id = track_id(state, stream, identity)?;
                audio_ids.push(id);
                flags.extend([
                    "--default-track-flag".into(), flag(id, audio_default(stream)),
                    "--forced-display-flag".into(), flag(id, stream.user_forced),
                ]);
                flags.extend(track_edits(id, stream));
                track_order.push((0, id));
            }
            "subtitle" => {
                let id = track_id(state, stream, identity)?;
                subtitle_ids.push(id);
                flags.extend([
                    "--default-track-flag".into(), flag(id, stream.user_default),
                    "--forced-display-flag".into(), flag(id, stream.user_forced),
                ]);
                flags.extend(track_edits(id, stream));
                track_order.push((0, id));
            }
            "srt_external" | "audio_external" if external_allowed(stream) => {
                external_files.push(stream);
                track_order.push((external_files.len(), 0));
            }
            _ => {}
        }
    }

    let list = |ids: &[u64]| ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    args.extend(if video_ids.is_empty() { vec!["--no-video".into()] } else { vec!["--video-tracks".into(), list(&video_ids)] });
    args.extend(if audio_ids.is_empty() { vec!["--no-audio".into()] } else { vec!["--audio-tracks".into(), list(&audio_ids)] });
    args.extend(if subtitle_ids.is_empty() { vec!["--no-subtitles".into()] } else { vec!["--subtitle-tracks".into(), list(&subtitle_ids)] });

    // Attachment-i (fontovi; cover art iz MP4) — po redosledu
    let attachment_streams: Vec<&Stream> = state
        .streams
        .iter()
        .filter(|s| matches!(s.stream_type.as_str(), "attachment" | "cover_art"))
        .collect();
    let selected_attachments: Vec<u64> = attachment_streams
        .iter()
        .enumerate()
        .filter(|(_, s)| s.selected)
        .filter_map(|(i, _)| identity.attachments.get(i).copied())
        .collect();
    args.extend(if selected_attachments.is_empty() {
        vec!["--no-attachments".into()]
    } else {
        vec!["--attachments".into(), list(&selected_attachments)]
    });

    // Chapters: zadrži samo ako su izabrani
    if state.streams.iter().any(|s| s.stream_type == "chapters" && !s.selected) {
        args.push("--no-chapters".into());
    }

    args.extend(flags);
    args.push(input_file.into());

    // ── Ulazi 1..N: eksterni fajlovi (svaki ima jednu traku, ID 0) ───────────
    for stream in &external_files {
        let file = stream.external_file.as_deref().ok_or("External stream has no file path")?;
        let lang = stream.external_language.as_deref().unwrap_or("und");
        // Naslov: ručni iz panela, inače naziv jezika ("Serbian")
        let name = stream.user_title.as_deref().or(stream.external_language_title.as_deref()).unwrap_or("");
        args.extend(["--language".into(), format!("0:{}", lang), "--track-name".into(), format!("0:{}", name)]);

        match stream.stream_type.as_str() {
            "srt_external" => {
                let enc = stream.external_encoding.as_deref().unwrap_or("utf-8");
                args.extend([
                    "--sub-charset".into(), format!("0:{}", enc),
                    "--default-track-flag".into(), flag(0, stream.user_default),
                    "--forced-display-flag".into(), flag(0, stream.user_forced),
                ]);
            }
            _ => {
                let volume = stream.external_volume.unwrap_or(1.0);
                let format = stream.external_format.as_deref().unwrap_or("copy");
                if (volume - 1.0).abs() > 0.001 || format != "copy" {
                    return Err(
                        "MKVMerge cannot change volume or convert external audio. \
                         Set Volume to 'No change' and Format to 'Keep original', \
                         or switch to the FFmpeg engine in Preferences."
                            .to_string(),
                    );
                }
                args.extend([
                    "--default-track-flag".into(), flag(0, audio_default(stream)),
                    "--forced-display-flag".into(), flag(0, stream.user_forced),
                ]);
                let delay = stream.external_delay.unwrap_or(0);
                if delay != 0 {
                    // Pozitivno = kasni, negativno = ranije (isto kao FFmpeg -itsoffset)
                    args.extend(["--sync".into(), format!("0:{}", delay)]);
                }
                // Eksterni audio fajl može imati i druge trake (npr. MKA) — samo prvu audio
                args.extend(["--no-video".into(), "--no-subtitles".into(), "--no-chapters".into(), "--no-attachments".into()]);
            }
        }
        args.push(file.into());
    }

    let order_arg = track_order.iter().map(|(f, t)| format!("{}:{}", f, t)).collect::<Vec<_>>().join(",");
    if !order_arg.is_empty() {
        args.extend(["--track-order".into(), order_arg]);
    }

    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(index: usize, kind: &str, selected: bool) -> Stream {
        let mut s = Stream::new(index, kind.into(), "x".into(), None, None, false, false);
        s.selected = selected;
        s
    }

    /// MP4: ffprobe 0 video, 1 audio, 2 mov_text, 3-4 data, 5 cover → mkvmerge 0,1,2 + attachment 0
    #[test]
    fn mp4_ids_are_mapped_by_type_ordinal() {
        let mut st = AppState::default();
        st.options = Default::default();
        st.streams = vec![
            stream(0, "video", true),
            stream(1, "audio", true),
            stream(2, "subtitle", true),
            stream(3, "data", false),
            stream(4, "data", false),
            stream(5, "cover_art", false),
        ];
        st.initialize_display_order();
        let id = MkvIdentity { video: vec![0], audio: vec![1], subtitles: vec![2], attachments: vec![0] };
        let a = build_with_identity(&st, "in.mp4", "out.mkv", &id).unwrap().join(" ");
        assert!(a.contains("--video-tracks 0 --audio-tracks 1 --subtitle-tracks 2"), "{a}");
        assert!(a.contains("--no-attachments"), "cover nije izabran: {a}");
        assert!(a.contains("--default-track-flag 1:1"), "prvi audio = default: {a}");
        assert!(a.contains("--default-track-flag 2:0 --forced-display-flag 2:0"), "{a}");
        assert!(a.ends_with("--track-order 0:0,0:1,0:2"), "{a}");
    }

    #[test]
    fn advanced_external_audio_srt_and_chapters() {
        let mut st = AppState::default();
        st.options = Default::default();
        let mut sub = stream(2, "subtitle", true);
        sub.user_default = true;
        st.streams = vec![stream(0, "video", true), stream(1, "audio", true), sub, stream(3, "attachment", true)];
        let mut ch = stream(4, "chapters", false);
        ch.codec = "chapters".into();
        st.streams.push(ch);
        st.initialize_display_order();
        st.operation = "advanced".into();
        st.external_audio_language = "sr-Latn".into();
        st.external_audio_language_title = "Serbian (Latin)".into();
        st.external_audio_delay = -250;
        st.add_external_audio_stream("a.aac", "/x/a.aac", "aac");
        st.srt_language = "en".into();
        st.srt_language_title = "English".into();
        st.srt_default = false;
        st.srt_forced = false;
        st.add_srt_stream("b.srt", "/x/b.srt");
        // korisnik je označio eksterni audio kao default
        st.streams.iter_mut().find(|s| s.stream_type == "audio_external").unwrap().user_default = true;

        let id = MkvIdentity { video: vec![0], audio: vec![1], subtitles: vec![2], attachments: vec![1] };
        let a = build_with_identity(&st, "in.mkv", "out.mkv", &id).unwrap().join(" ");
        assert!(a.contains("--attachments 1"), "{a}");
        assert!(a.contains("--no-chapters"), "{a}");
        assert!(a.contains("--default-track-flag 1:0"), "originalni audio više nije default: {a}");
        assert!(a.contains("--language 0:sr-Latn --track-name 0:Serbian (Latin)"), "{a}");
        assert!(a.contains("--sync 0:-250"), "{a}");
        assert!(a.contains("--sub-charset 0:cp1250 --default-track-flag 0:0 --forced-display-flag 0:0 /x/b.srt"), "{a}");
        // display order: video, audio, ext audio (posle poslednjeg audija), SRT (pre prvog titla), titl
        assert!(a.ends_with("--track-order 0:0,0:1,1:0,2:0,0:2"), "{a}");
    }

    #[test]
    fn mkvmerge_refuses_audio_conversion() {
        let mut st = AppState::default();
        st.options = Default::default();
        st.streams = vec![stream(0, "video", true)];
        st.initialize_display_order();
        st.operation = "advanced".into();
        st.external_audio_volume = 1.5;
        st.add_external_audio_stream("a.aac", "/x/a.aac", "aac");
        let id = MkvIdentity { video: vec![0], ..Default::default() };
        assert!(build_with_identity(&st, "in.mkv", "out.mkv", &id).unwrap_err().contains("FFmpeg engine"));
    }

    #[test]
    fn missing_track_gives_clear_error() {
        let mut st = AppState::default();
        st.options = Default::default();
        st.streams = vec![stream(0, "video", true), stream(1, "audio", true)];
        st.initialize_display_order();
        let id = MkvIdentity { video: vec![0], ..Default::default() };
        assert!(build_with_identity(&st, "in", "out", &id).unwrap_err().contains("audio track #1"));
    }
}
