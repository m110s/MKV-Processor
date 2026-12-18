// Detekcija kodne strane titla (SRT / ASS / SUB).
//
// Redosled — prvi siguran rezultat pobeđuje:
//   1. BOM (UTF-8 / UTF-32 / UTF-16 LE / BE)
//   2. UTF-16 bez BOM-a — nula na svakom drugom bajtu (SRT je pun ASCII cifara)
//   3. UTF-8 — validacija CELOG fajla (ranije samo prvih 2 KB: titl čija prva
//      dijakritika dolazi posle 2 KB bio je proglašen za UTF-8)
//   4. Jednobajtne kodne strane — fajl se dekodira svakim kandidatom
//      (cp1250, iso-8859-2, cp1251, iso-8859-5, cp1252, cp1254) i boduje po kontekstu:
//      latinično slovo stoji uz ASCII slova, ćirilično u ćiriličnoj reči,
//      kontrolni / nedefinisani znak je kazna, česta ćirilična slova su bonus,
//      a za latinicu bonus dobija DOSLEDNOST jezika u celom fajlu (sva posebna
//      slova srpska, ili zapadna, ili turska — "Bergčre" uz 15× "é" je cp1252).
//      Nerešeno → redosled iz Preferences.
//   5. chardet — samo kad nijedan kandidat nije uverljiv (grčki, hebrejski, CJK …)

use std::fs::File;
use std::io::Read;

use super::codepages;

/// Titlovi su mali; veći fajl se čita do ove granice.
const MAX_READ: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct EncodingDetectionResult {
    /// iconv naziv (`cp1250`, `utf-8`, …)
    pub encoding: String,
    pub method: String,
    pub confidence: f32,
    pub algorithms_used: Vec<String>,
}

impl EncodingDetectionResult {
    fn new(encoding: &str, method: impl Into<String>, confidence: f32, algorithms: &[&str]) -> Self {
        Self {
            encoding: encoding.to_string(),
            method: method.into(),
            confidence,
            algorithms_used: algorithms.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// Kratka poruka posle detekcije (toast na Linuxu, status na Windowsu)
    pub fn summary(&self) -> String {
        let label = crate::catalog::encoding_label(&self.encoding);
        match self.confidence {
            c if c > 0.8 => format!("Subtitle encoding: {}", label),
            c if c > 0.5 => format!("Subtitle encoding: {} (probably)", label),
            _ => format!("Subtitle encoding not recognized — using {}", label),
        }
    }

    /// Objašnjenje detekcije — tooltip izbora kodne strane
    pub fn tooltip(&self) -> String {
        let algorithms = if self.algorithms_used.is_empty() { "—".to_string() } else { self.algorithms_used.join(", ") };
        format!(
            "Encoding: {}\nDetection method: {}\nConfidence: {:.0}%\nAlgorithms used: {}\nClick to change manually",
            crate::catalog::encoding_label(&self.encoding),
            self.method,
            self.confidence * 100.0,
            algorithms
        )
    }
}

/// Detekcija za fajl; redosled kodnih strana iz Preferences služi za nerešene slučajeve.
pub fn detect_srt_encoding(file_path: &str) -> EncodingDetectionResult {
    let preferred = crate::settings::get().subtitle_encodings;
    let bytes = match read_file(file_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Encoding detection: cannot read {}: {}", file_path, e);
            let fallback = preferred.first().map(String::as_str).unwrap_or("utf-8");
            return EncodingDetectionResult::new(fallback, "Fallback (file read error)", 0.0, &[]);
        }
    };
    let result = detect_encoding_bytes(&bytes, &preferred);
    println!("🔍 Encoding: {} — {} ({:.0}%)", result.encoding, result.method, result.confidence * 100.0);
    result
}

fn read_file(path: &str) -> std::io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    File::open(path)?.take(MAX_READ).read_to_end(&mut buf)?;
    Ok(buf)
}

pub fn detect_encoding_bytes(bytes: &[u8], preferred: &[String]) -> EncodingDetectionResult {
    if bytes.is_empty() {
        return EncodingDetectionResult::new("utf-8", "Empty file", 1.0, &[]);
    }

    // 1. BOM
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return EncodingDetectionResult::new("utf-8", "Byte order mark", 1.0, &["BOM"]);
    }
    if bytes.starts_with(&[0xFF, 0xFE, 0x00, 0x00]) {
        return EncodingDetectionResult::new("utf-32le", "Byte order mark", 1.0, &["BOM"]);
    }
    if bytes.starts_with(&[0x00, 0x00, 0xFE, 0xFF]) {
        return EncodingDetectionResult::new("utf-32be", "Byte order mark", 1.0, &["BOM"]);
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return EncodingDetectionResult::new("utf-16le", "Byte order mark", 1.0, &["BOM"]);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return EncodingDetectionResult::new("utf-16be", "Byte order mark", 1.0, &["BOM"]);
    }

    // 2. UTF-16 bez BOM-a
    if let Some(enc) = detect_utf16_without_bom(bytes) {
        return EncodingDetectionResult::new(enc, "UTF-16 byte pattern (no BOM)", 0.9, &["UTF-16 pattern"]);
    }

    // 3. UTF-8
    let (multibyte, invalid) = utf8_stats(bytes);
    if invalid == 0 {
        return if multibyte == 0 {
            EncodingDetectionResult::new("utf-8", "Plain ASCII (no special characters)", 1.0, &["UTF-8 validation"])
        } else {
            EncodingDetectionResult::new("utf-8", "Valid UTF-8", 1.0, &["UTF-8 validation"])
        };
    }
    if multibyte >= 20 * invalid {
        // Npr. dva spojena titla, jedan sa par pogrešnih bajtova
        return EncodingDetectionResult::new(
            "utf-8",
            format!("Mostly valid UTF-8 ({} invalid byte(s))", invalid),
            0.7,
            &["UTF-8 validation"],
        );
    }

    // 4. Jednobajtne kodne strane
    let mut scores: Vec<(&'static str, f64)> = CANDIDATES.iter()
        .map(|(id, table)| (*id, score_codepage(bytes, table)))
        .collect();
    // Najbolji prvi; nerešeno → redosled iz Preferences, pa redosled kandidata
    let rank = |id: &str| preferred.iter().position(|p| p == id).unwrap_or(usize::MAX);
    scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap().then(rank(a.0).cmp(&rank(b.0))));

    let high = bytes.iter().filter(|&&b| b >= 0x80).count().max(1) as f64;
    let (best, best_score) = scores[0];
    // Kandidat koji ove bajtove čita isto (npr. š/ž u cp1250 i cp1252) nije prava
    // dvoumica — poredi se sa prvim koji daje DRUGAČIJI tekst.
    let runner = scores.iter().skip(1).find(|(id, _)| !same_text(bytes, best, id));
    if best_score > 0.0 {
        // Prednost po "posebnom" bajtu: 0 = nerešeno, ≥ 1 = jasno
        let margin = runner.map(|r| (best_score - r.1) / high).unwrap_or(1.0);
        let confidence = (0.6 + margin * 0.4).clamp(0.6, 1.0) as f32;
        let runner_up = runner.map(|r| r.0).unwrap_or("-");
        return EncodingDetectionResult::new(
            best,
            format!("Character analysis ({} ahead of {})", best, runner_up),
            confidence,
            &["UTF-8 validation", "Code page scoring"],
        );
    }

    // 5. chardet za ostala pisma
    let (charset, confidence, _) = chardet::detect(bytes);
    let enc = crate::catalog::normalize_encoding(&chardet::charset2encoding(&charset).to_string());
    if !enc.is_empty() && enc != "utf-8" && confidence > 0.3 {
        return EncodingDetectionResult::new(
            &enc,
            format!("chardet ({})", charset),
            confidence.min(0.8),
            &["UTF-8 validation", "Code page scoring", "chardet"],
        );
    }

    // Ništa uverljivo — prva kodna strana iz Preferences koja nije UTF-8
    let fallback = preferred.iter()
        .map(String::as_str)
        .find(|e| !e.starts_with("utf"))
        .unwrap_or("cp1250");
    EncodingDetectionResult::new(fallback, "Fallback (no clear result)", 0.3, &["UTF-8 validation", "Code page scoring", "chardet"])
}

// ── UTF-16 / UTF-8 ─────────────────────────────────────────────────────────

fn detect_utf16_without_bom(bytes: &[u8]) -> Option<&'static str> {
    let sample = &bytes[..bytes.len().min(4096) & !1];
    let pairs = sample.len() / 2;
    if pairs < 16 {
        return None;
    }
    let even_zero = sample.iter().step_by(2).filter(|&&b| b == 0).count();
    let odd_zero = sample.iter().skip(1).step_by(2).filter(|&&b| b == 0).count();
    let (e, o) = (even_zero as f64 / pairs as f64, odd_zero as f64 / pairs as f64);
    if o > 0.3 && e < 0.05 {
        Some("utf-16le")
    } else if e > 0.3 && o < 0.05 {
        Some("utf-16be")
    } else {
        None
    }
}

/// (broj višebajtnih UTF-8 znakova, broj neispravnih mesta); nepotpuna sekvenca na kraju se ne računa
fn utf8_stats(bytes: &[u8]) -> (usize, usize) {
    let mut multibyte = 0;
    let mut invalid = 0;
    let mut rest = bytes;
    loop {
        match std::str::from_utf8(rest) {
            Ok(s) => {
                multibyte += s.chars().filter(|c| !c.is_ascii()).count();
                break;
            }
            Err(e) => {
                let valid = &rest[..e.valid_up_to()];
                // SAFETY-free: valid_up_to garantuje ispravan UTF-8
                multibyte += std::str::from_utf8(valid).map(|s| s.chars().filter(|c| !c.is_ascii()).count()).unwrap_or(0);
                match e.error_len() {
                    Some(len) => {
                        invalid += 1;
                        rest = &rest[e.valid_up_to() + len..];
                    }
                    None => break, // odsečeno na kraju (MAX_READ)
                }
            }
        }
    }
    (multibyte, invalid)
}

// ── Jednobajtne kodne strane ──────────────────────────────────────────────

const CANDIDATES: &[(&str, &[char; 128])] = &[
    ("cp1250", &codepages::CP1250),
    ("iso-8859-2", &codepages::ISO_8859_2),
    ("cp1251", &codepages::CP1251),
    ("iso-8859-5", &codepages::ISO_8859_5),
    ("cp1252", &codepages::CP1252),
    ("cp1254", &codepages::CP1254),
];

fn table_of(id: &str) -> &'static [char; 128] {
    CANDIDATES.iter().find(|(c, _)| *c == id).map(|(_, t)| *t).unwrap()
}

/// Da li dve kodne strane ovaj fajl dekodiraju u isti tekst
fn same_text(bytes: &[u8], a: &str, b: &str) -> bool {
    let (ta, tb) = (table_of(a), table_of(b));
    let mut seen = [false; 128];
    for &x in bytes.iter().filter(|&&x| x >= 0x80) {
        let i = (x - 0x80) as usize;
        if !seen[i] {
            seen[i] = true;
            if ta[i] != tb[i] {
                return false;
            }
        }
    }
    true
}

/// Posebna latinična slova po jeziku (profil). Fajl je uverljiv kad su skoro
/// sva njegova posebna slova iz JEDNOG profila.
const LATIN_PROFILES: &[&str] = &[
    // srpski / hrvatski / bosanski / crnogorski / slovenački
    "šđčćžŠĐČĆŽ",
    // zapadni jezici (francuski, nemački, španski, portugalski, italijanski …)
    "éèàùâêîôûçëïüöäßñáíóúãõœæÉÈÀÙÂÊÎÔÛÇËÏÜÖÄÑÁÍÓÚÃÕŒÆ",
    // turski
    "ışğçöüâîİŞĞÇÖÜÂÎ",
];
/// Najčešća ćirilična slova (srpski, ruski, makedonski, bugarski …)
const CYRILLIC_FREQUENT: &str = "аеиоунстрвАЕИОУНСТРВ";
/// Ostala česta + srpska / makedonska slova
const CYRILLIC_COMMON: &str = "лкдмпзгбчшжцхјљњћђџѓќѕЛКДМПЗГБЧШЖЦХЈЉЊЋЂЏЃЌЅ";
/// Tipografski znaci koji su česti u titlovima
const TYPOGRAPHIC: &str = "’‘“”„‚…–—«»‹›•°·€";

fn is_cyrillic(c: char) -> bool {
    ('\u{0400}'..='\u{04FF}').contains(&c)
}

fn is_latin_letter(c: char) -> bool {
    c.is_alphabetic() && (c.is_ascii() || ('\u{00C0}'..='\u{024F}').contains(&c)) && c != '×' && c != '÷'
}

/// Koliko je tekst uverljiv kad se bajtovi pročitaju kao `table` (veće = bolje).
fn score_codepage(bytes: &[u8], table: &[char; 128]) -> f64 {
    let decode = |b: u8| if b < 0x80 { b as char } else { table[(b - 0x80) as usize] };
    let mut score = 0.0;
    // Posebna latinična slova — za doslednost jezika na kraju
    let mut latin: Vec<char> = Vec::new();
    for (i, &b) in bytes.iter().enumerate() {
        if b < 0x80 {
            continue;
        }
        let c = decode(b);
        let prev = if i > 0 { decode(bytes[i - 1]) } else { ' ' };
        let next = bytes.get(i + 1).map(|&n| decode(n)).unwrap_or(' ');

        // Nedefinisan bajt ili C1 kontrolni znak — u pravom tekstu ga nema
        if c == '\u{FFFD}' || ('\u{80}'..='\u{9F}').contains(&c) {
            score -= 20.0;
            continue;
        }

        if is_cyrillic(c) {
            // Ćirilično slovo usred latinične reči ("Љta", "radiљ") nije prirodno
            if prev.is_ascii_alphabetic() || next.is_ascii_alphabetic() {
                score -= 5.0;
            } else {
                score += 1.0;
            }
            if CYRILLIC_FREQUENT.contains(c) {
                score += 2.0;
            } else if CYRILLIC_COMMON.contains(c) {
                score += 1.0;
            }
        } else if is_latin_letter(c) {
            if prev.is_ascii_alphabetic() || next.is_ascii_alphabetic() {
                score += 1.0;
            } else if prev.is_alphabetic() && next.is_alphabetic() {
                // Reč sastavljena samo od ne-ASCII latiničnih slova — ćirilica pročitana pogrešno
                score -= 3.0;
            }
            if !c.is_ascii() {
                latin.push(c);
            }
        } else if TYPOGRAPHIC.contains(c) || c == '\u{A0}' {
            score += 1.0;
        } else if c.is_alphabetic() {
            // Drugo pismo (grčko, µ, …) — ovi kandidati ga ne pokrivaju dobro
            score -= 2.0;
        } else {
            // Simbol (©, ¤, ¦, §, ±, …) usred reči nije prirodan
            if prev.is_alphabetic() && next.is_alphabetic() {
                score -= 5.0;
            } else {
                score -= 1.0;
            }
        }

        // Veliko slovo odmah posle malog ("ШтА", "рАДИ") — pogrešno pročitana ćirilica
        if c.is_uppercase() && prev.is_lowercase() {
            score -= 3.0;
        }
    }

    // Doslednost jezika: najbolji profil, slova u njemu minus slova van njega
    if !latin.is_empty() {
        let best = LATIN_PROFILES.iter()
            .map(|profile| {
                let inside = latin.iter().filter(|c| profile.contains(**c)).count() as f64;
                inside - (latin.len() as f64 - inside)
            })
            .fold(f64::MIN, f64::max);
        score += 2.5 * best;
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prefs() -> Vec<String> {
        crate::catalog::DEFAULT_SUBTITLE_ENCODINGS.iter().map(|s| s.to_string()).collect()
    }

    fn encode(text: &str, enc: &str) -> Vec<u8> {
        // Obrnuto od tabele iz codepages.rs
        let table = CANDIDATES.iter().find(|(id, _)| *id == enc).unwrap().1;
        text.chars().map(|c| {
            if c.is_ascii() { c as u8 } else {
                0x80 + table.iter().position(|&t| t == c).unwrap_or_else(|| panic!("{c} not in {enc}")) as u8
            }
        }).collect()
    }

    fn srt(lines: &[&str]) -> String {
        lines.iter().enumerate()
            .map(|(i, l)| format!("{}\r\n00:00:{:02},000 --> 00:00:{:02},500\r\n{}\r\n\r\n", i + 1, i % 60, i % 60, l))
            .collect()
    }

    const LAT: &[&str] = &["Šta radiš ovde?", "Ćao, đače! Čekaj malo.", "Žurim, moram da idem.", "Gde si bio celu noć?",
        "Đorđe, gde ćeš?", "Čuvaj se, prijatelju.", "Kažu da će sutra padati kiša.", "Uživaj u životu!"];
    const CYR: &[&str] = &["Шта радиш овде?", "Ћао, ђаче! Чекај мало.", "Журим, морам да идем.", "Где си био целу ноћ?",
        "Ђорђе, где ћеш? Љубав и њега.", "Чувај се, пријатељу. Џак.", "Кажу да ће сутра падати киша.", "Уживај у животу!"];

    fn detect(text: &str, enc: &str) -> String {
        detect_encoding_bytes(&encode(text, enc), &prefs()).encoding
    }

    #[test]
    fn serbian_latin_and_cyrillic() {
        let lat = srt(LAT);
        let cyr = srt(CYR);
        assert_eq!(detect(&lat, "cp1250"), "cp1250");
        assert_eq!(detect(&lat, "iso-8859-2"), "iso-8859-2");
        assert_eq!(detect(&lat.to_uppercase(), "cp1250"), "cp1250");
        assert_eq!(detect(&lat.to_uppercase(), "iso-8859-2"), "iso-8859-2");
        assert_eq!(detect(&cyr, "cp1251"), "cp1251");
        assert_eq!(detect(&cyr, "iso-8859-5"), "iso-8859-5");
        assert_eq!(detect(&cyr.to_uppercase(), "cp1251"), "cp1251");
        assert_eq!(detect_encoding_bytes(lat.as_bytes(), &prefs()).encoding, "utf-8");
        assert_eq!(detect_encoding_bytes(cyr.as_bytes(), &prefs()).encoding, "utf-8");
    }

    #[test]
    fn single_letters() {
        // Samo jedno slovo sa kvačicom u celom titlu
        for (word, enc) in [("radiš", "cp1250"), ("noć", "cp1250"), ("đak", "cp1250"), ("muž", "cp1250"),
                            ("radiš", "iso-8859-2"), ("muž", "iso-8859-2"), ("ћао", "cp1251"), ("шта", "cp1251")] {
            let text = srt(&["Where have you been?", &format!("Come with me, {}.", word), "This is the key."]);
            assert_eq!(detect(&text, enc), enc, "{word}");
        }
    }

    #[test]
    fn diacritics_late_in_file() {
        let mut lines = vec!["Where have you been all night?"; 200];
        lines.push("Možeš li da mi pomogneš?");
        assert_eq!(detect(&srt(&lines), "cp1250"), "cp1250");
    }

    #[test]
    fn western() {
        let text = srt(&["It’s a café, isn’t it?", "“Where were you?” she asked.", "Voilà, très bien. Señor."]);
        assert_eq!(detect(&text, "cp1252"), "cp1252");
        // Jedno "è" uz mnogo "é" (engleski titl francuskog filma) nije srpsko "č"
        let mut lines = vec!["Monsieur Léon, Clément and Félix."; 15];
        lines.push("Folies Bergère.");
        assert_eq!(detect(&srt(&lines), "cp1252"), "cp1252");
        // Srpski titl sa francuskom reči ostaje cp1250
        let mut lines: Vec<&str> = LAT.to_vec();
        lines.push("Idemo u café.");
        assert_eq!(detect(&srt(&lines), "cp1250"), "cp1250");
    }

    #[test]
    fn turkish() {
        let text = srt(&["Benim adım Abaddon.", "Savaşçısı'da kimse yok.", "Ben senin kralınım.", "Güzel, çok iyi. Öyle mi?"]);
        assert_eq!(detect(&text, "cp1254"), "cp1254");
    }

    #[test]
    fn utf16_and_bom() {
        let lat = srt(LAT);
        let le: Vec<u8> = lat.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let be: Vec<u8> = lat.encode_utf16().flat_map(|u| u.to_be_bytes()).collect();
        assert_eq!(detect_encoding_bytes(&le, &prefs()).encoding, "utf-16le");
        assert_eq!(detect_encoding_bytes(&be, &prefs()).encoding, "utf-16be");
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend_from_slice(lat.as_bytes());
        assert_eq!(detect_encoding_bytes(&bom, &prefs()).encoding, "utf-8");
        assert_eq!(detect_encoding_bytes(b"1\r\nHello\r\n", &prefs()).encoding, "utf-8");
        assert_eq!(detect_encoding_bytes(&[0xFF, 0xFE, 0, 0, b'1', 0, 0, 0], &prefs()).encoding, "utf-32le");
        assert_eq!(detect_encoding_bytes(&[0, 0, 0xFE, 0xFF, 0, 0, 0, b'1'], &prefs()).encoding, "utf-32be");
    }
}

