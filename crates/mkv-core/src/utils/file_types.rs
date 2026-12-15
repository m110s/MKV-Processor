// utils/file_types.rs
//! Jedno mesto za prepoznavanje tipa fajla po ekstenziji (file browser,
//! recent liste, drag & drop). Ranije je svako mesto imalo svoj spisak pa je
//! npr. .mov mogao da se otvori iz Files taba, ali se nije pojavljivao u Recent.

use std::path::Path;

/// Video kontejneri koje aplikacija otvara (ffprobe + ffmpeg/mkvmerge)
const VIDEO: &[&str] = &[
    "mkv", "mp4", "m4v", "mov", "avi", "webm", "ts", "m2ts", "mts",
    "mpg", "mpeg", "vob", "ogv", "flv", "wmv",
];
/// Sirovi video stream-ovi — prikazuju se u Files tabu, ali se ne otvaraju
const RAW_VIDEO: &[&str] = &["h264", "h265", "hevc", "ivf", "m2v"];
/// Eksterni audio koji može da se doda uz video
const AUDIO: &[&str] = &[
    "aac", "ac3", "eac3", "ec3", "dts", "mp3", "opus", "ogg", "flac",
    "wav", "m4a", "wma", "ape", "truehd",
];
/// Eksterni titlovi koji mogu da se dodaju uz video
const SUBTITLE: &[&str] = &["srt", "ass", "ssa", "sub"];
/// Titlovi koji se samo prikazuju (slikovni / nepodržani kao eksterni)
const SUBTITLE_SHOW_ONLY: &[&str] = &["vtt", "sup", "idx"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileKind {
    Video,
    RawVideo,
    Audio,
    Subtitle,
    SubtitleShowOnly,
    Other,
}

impl FileKind {
    pub fn of(path: impl AsRef<Path>) -> Self {
        let ext = path
            .as_ref()
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        let ext = ext.as_str();
        if VIDEO.contains(&ext) {
            FileKind::Video
        } else if RAW_VIDEO.contains(&ext) {
            FileKind::RawVideo
        } else if AUDIO.contains(&ext) {
            FileKind::Audio
        } else if SUBTITLE.contains(&ext) {
            FileKind::Subtitle
        } else if SUBTITLE_SHOW_ONLY.contains(&ext) {
            FileKind::SubtitleShowOnly
        } else {
            FileKind::Other
        }
    }

    /// Da li se prikazuje u Files tabu
    pub fn is_media(self) -> bool {
        self != FileKind::Other
    }

    pub fn icon_name(self) -> &'static str {
        match self {
            FileKind::Video | FileKind::RawVideo => "video-x-generic-symbolic",
            FileKind::Audio => "audio-x-generic-symbolic",
            FileKind::Subtitle | FileKind::SubtitleShowOnly => "media-view-subtitles-symbolic",
            FileKind::Other => "text-x-generic-symbolic",
        }
    }
}

/// "*.mkv", "*.MKV", ... za filter u dijalogu za izbor fajla
pub fn video_patterns() -> Vec<String> {
    VIDEO.iter().flat_map(|e| [format!("*.{}", e), format!("*.{}", e.to_ascii_uppercase())]).collect()
}

/// Ekstenzije eksternog audija (filter u dijalogu za izbor fajla)
pub fn audio_extensions() -> Vec<String> {
    AUDIO.iter().map(|e| e.to_string()).collect()
}

pub fn is_video(path: impl AsRef<Path>) -> bool {
    FileKind::of(path) == FileKind::Video
}

pub fn is_subtitle(path: impl AsRef<Path>) -> bool {
    FileKind::of(path) == FileKind::Subtitle
}

pub fn is_audio(path: impl AsRef<Path>) -> bool {
    FileKind::of(path) == FileKind::Audio
}

/// Prirodno poređenje imena: bez obzira na velika/mala slova, a brojevi se
/// porede kao brojevi ("Episode 2" < "Episode 10").
/// Za pretragu: mala slova, bez dijakritika i interpunkcije ("Đorđe – Čarobnjak" → "dordecarobnjak").
/// Kopija iz Recast-a / Flacsmith-a.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars().flat_map(|c| c.to_lowercase()) {
        let mapped = match ch {
            'č' | 'ć' | 'ç' => 'c',
            'š' => 's',
            'ž' => 'z',
            'đ' => 'd',
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ý' => 'y',
            'ñ' => 'n',
            c => c,
        };
        if mapped.is_alphanumeric() {
            out.push(mapped);
        }
    }
    out
}

pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;

    let mut a = a.chars().peekable();
    let mut b = b.chars().peekable();
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ca), Some(cb)) if ca.is_ascii_digit() && cb.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = a.peek().copied().filter(char::is_ascii_digit) {
                    na.push(c);
                    a.next();
                }
                let mut nb = String::new();
                while let Some(c) = b.peek().copied().filter(char::is_ascii_digit) {
                    nb.push(c);
                    b.next();
                }
                let ta = na.trim_start_matches('0');
                let tb = nb.trim_start_matches('0');
                let ord = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(ca), Some(cb)) => {
                let la = ca.to_lowercase();
                let lb = cb.to_lowercase();
                let ord = la.cmp(lb);
                if ord != Ordering::Equal {
                    return ord;
                }
                a.next();
                b.next();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering;

    #[test]
    fn kinds() {
        assert_eq!(FileKind::of("/a/B.MKV"), FileKind::Video);
        assert_eq!(FileKind::of("x.mov"), FileKind::Video);
        assert_eq!(FileKind::of("x.srt"), FileKind::Subtitle);
        assert_eq!(FileKind::of("x.sup"), FileKind::SubtitleShowOnly);
        assert_eq!(FileKind::of("x.eac3"), FileKind::Audio);
        assert_eq!(FileKind::of("x.hevc"), FileKind::RawVideo);
        assert_eq!(FileKind::of("x.txt"), FileKind::Other);
        assert_eq!(FileKind::of("noext"), FileKind::Other);
    }

    #[test]
    fn natural_order() {
        assert_eq!(fold("Đorđe – Čarobnjak"), "dordecarobnjak");
        assert_eq!(fold("The.Rings"), "therings");
        assert_eq!(natural_cmp("Episode 2", "Episode 10"), Ordering::Less);
        assert_eq!(natural_cmp("s01e09", "S01E10"), Ordering::Less);
        assert_eq!(natural_cmp("abc", "ABD"), Ordering::Less);
        assert_eq!(natural_cmp("a", "a1"), Ordering::Less);
        assert_eq!(natural_cmp("file007", "file7"), Ordering::Equal);
        let mut v = vec!["b10", "B2", "a", "b1"];
        v.sort_by(|x, y| natural_cmp(x, y));
        assert_eq!(v, vec!["a", "b1", "B2", "b10"]);
    }
}
