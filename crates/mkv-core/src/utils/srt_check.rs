//! Provera SRT titla: koliko ima titlova i koliko se preklapa sa prethodnim
//! (red "Overlaps" u panelu eksternog titla). Ista logika kao GTK
//! `check_srt_overlaps`, bez UI-ja.

use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SrtCheck {
    pub subtitles: usize,
    pub overlaps: usize,
}

impl SrtCheck {
    /// Tekst za prikaz ("✅ No overlaps (76 subtitles)")
    pub fn describe(&self) -> String {
        match (self.subtitles, self.overlaps) {
            (0, _) => "⚠️ No subtitles found".to_string(),
            (n, 0) => format!("✅ No overlaps ({} subtitles)", n),
            (n, o) => format!("⚠️ {} overlap(s) found ({} subtitles)", o, n),
        }
    }
}

fn time_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(\d{2}):(\d{2}):(\d{2})[,.](\d{3})\s*-->\s*(\d{2}):(\d{2}):(\d{2})[,.](\d{3})").unwrap()
    })
}

/// Preklapanje = kraj prethodnog titla posle početka sledećeg
pub fn check_text(content: &str) -> SrtCheck {
    let ms = |c: &regex::Captures, i: usize| -> i64 {
        let n = |k: usize| c[i + k].parse::<i64>().unwrap_or(0);
        n(0) * 3_600_000 + n(1) * 60_000 + n(2) * 1_000 + n(3)
    };
    let times: Vec<(i64, i64)> = time_re().captures_iter(content).map(|c| (ms(&c, 1), ms(&c, 5))).collect();
    let overlaps = times.windows(2).filter(|w| w[0].1 > w[1].0).count();
    SrtCheck { subtitles: times.len(), overlaps }
}

pub fn check_file(path: &str) -> Result<SrtCheck, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(check_text(&String::from_utf8_lossy(&bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_overlaps() {
        let srt = "1\n00:00:01,000 --> 00:00:03,000\na\n\n2\n00:00:02,500 --> 00:00:04,000\nb\n\n3\n00:00:05.000 --> 00:00:06.000\nc\n";
        let c = check_text(srt);
        assert_eq!(c, SrtCheck { subtitles: 3, overlaps: 1 });
        assert_eq!(c.describe(), "⚠️ 1 overlap(s) found (3 subtitles)");
        assert_eq!(check_text("").describe(), "⚠️ No subtitles found");
    }
}
