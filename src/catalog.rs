// catalog.rs — jedini izvor istine za jezike i encoding-e.
//
// Config i state čuvaju SAMO identifikatore:
//   - jezik:    BCP 47 tag ("sr", "sr-Latn", "en", "pt-BR", ...)
//   - encoding: iconv naziv ("cp1250", "utf-8", "iso-8859-2", ...) — radi i u
//               FFmpeg-u (-sub_charenc) i u mkvmerge-u (--sub-charset)
// Prikazni tekst ("Serbian (sr)") se računa ovde i nikad se ne čuva.

#[derive(Debug)]
pub struct Language {
    /// BCP 47 tag — ono što se čuva i šalje mkvmerge-u
    pub tag: &'static str,
    /// ISO 639-2/B kod — legacy Matroska "Language" element (FFmpeg piše samo ovaj)
    pub iso639_2: &'static str,
    /// Engleski naziv za prikaz
    pub name: &'static str,
}

#[derive(Debug)]
pub struct Encoding {
    /// iconv naziv — ono što se čuva i šalje FFmpeg-u / mkvmerge-u
    pub id: &'static str,
    /// Prikazni naziv
    pub label: &'static str,
    /// Alternativni nazivi koje vraćaju detektori (chardet, encoding_rs, stari config)
    pub aliases: &'static [&'static str],
}

// ── Defaults ────────────────────────────────────────────────────────────────

pub const DEFAULT_LANGUAGES: &[&str] = &["sr", "en", "fr", "de"];
pub const DEFAULT_SUBTITLE_ENCODINGS: &[&str] = &["cp1250", "utf-8", "iso-8859-2"];

// ── Languages ───────────────────────────────────────────────────────────────

/// ISO 639-2/T → ISO 639-2/B (FFprobe i stari config ponekad vraćaju T kodove)
const ISO639_2_T_TO_B: &[(&str, &str)] = &[
    ("sqi", "alb"), ("hye", "arm"), ("eus", "baq"), ("mya", "bur"), ("zho", "chi"),
    ("ces", "cze"), ("nld", "dut"), ("fra", "fre"), ("kat", "geo"), ("deu", "ger"),
    ("ell", "gre"), ("isl", "ice"), ("mkd", "mac"), ("mri", "mao"), ("msa", "may"),
    ("fas", "per"), ("ron", "rum"), ("slk", "slo"), ("bod", "tib"), ("cym", "wel"),
];

/// Pronađi jezik po bilo kom poznatom kodu: BCP 47 tag, ISO 639-1, ISO 639-2/B ili /T.
/// Nepoznati tag sa podtagovima ("sr-Latn-RS") se ne svodi na primarni jezik —
/// za to koristi `language_name()` / `legacy_code()` koji imaju fallback.
pub fn find_language(code: &str) -> Option<&'static Language> {
    let code = code.trim();
    if code.is_empty() {
        return None;
    }
    if let Some(l) = LANGUAGES.iter().find(|l| l.tag.eq_ignore_ascii_case(code)) {
        return Some(l);
    }
    if code.len() == 3 && !code.contains('-') {
        let lower = code.to_ascii_lowercase();
        let b = ISO639_2_T_TO_B
            .iter()
            .find(|(t, _)| *t == lower)
            .map(|(_, b)| *b)
            .unwrap_or(lower.as_str());
        // Samo "čisti" unosi (bez regiona/scripta), npr. "srp" → "sr", ne "sr-Latn"
        return LANGUAGES
            .iter()
            .find(|l| l.iso639_2 == b && !l.tag.contains('-'));
    }
    None
}

/// Naziv jezika iz punog ISO 639-3 spiska (~8000 kodova) — za proizvoljne tagove
/// koji nisu u glavnom katalogu ("yue" → "Yue Chinese", "hbs" → "Serbo-Croatian")
fn iso639_3_name(code: &str) -> Option<&'static str> {
    let code = code.to_ascii_lowercase();
    if code.len() != 3 {
        return None;
    }
    crate::catalog_iso639_3::ISO639_3
        .lines()
        .find_map(|line| line.split_once('|').filter(|(c, _)| *c == code).map(|(_, n)| n))
}

/// Primarni jezički podtag ("sr-Latn" → "sr")
fn primary_subtag(tag: &str) -> &str {
    tag.split('-').next().unwrap_or(tag)
}

/// Naziv za prikaz; za nepoznate tagove probaj primarni podtag, inače vrati sam tag.
pub fn language_name(code: &str) -> String {
    if let Some(l) = find_language(code) {
        return l.name.to_string();
    }
    if let Some(l) = find_language(primary_subtag(code)) {
        return format!("{} ({})", l.name, code);
    }
    if let Some(name) = iso639_3_name(primary_subtag(code)) {
        return if code.contains('-') { format!("{} ({})", name, code) } else { name.to_string() };
    }
    code.to_string()
}

/// Tekst u padajućem meniju: "Serbian (Latin) — sr-Latn"
pub fn language_label(tag: &str) -> String {
    match find_language(tag) {
        Some(l) => format!("{} — {}", l.name, l.tag),
        None => format!("{} — {}", language_name(tag), tag),
    }
}

/// ISO 639-2/B kod za legacy Matroska element (FFmpeg). "und" ako je nepoznat.
pub fn legacy_code(tag: &str) -> String {
    if let Some(l) = find_language(tag).or_else(|| find_language(primary_subtag(tag))) {
        return l.iso639_2.to_string();
    }
    let p = primary_subtag(tag);
    if p.len() == 3 && p.chars().all(|c| c.is_ascii_alphabetic()) {
        p.to_ascii_lowercase()
    } else {
        "und".to_string()
    }
}

/// Normalizuj bilo koji kod u kanonski BCP 47 tag iz kataloga (ako postoji).
pub fn normalize_language(code: &str) -> Option<String> {
    find_language(code).map(|l| l.tag.to_string())
}

/// Proveri i kanonizuj korisnički unet BCP 47 tag ("SR-latn-rs" → "sr-Latn-RS").
/// Primarni podtag mora biti poznat jezik (ISO 639-1/2) ili 3 slova (ISO 639-3).
/// Podržano: jezik[-script][-region][-varijante] — dovoljno za Matroska upotrebu.
pub fn canonicalize_tag(input: &str) -> Option<String> {
    let input = input.trim();
    let mut parts = input.split('-');
    let primary = parts.next()?;
    if !(2..=3).contains(&primary.len()) || !primary.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let primary = primary.to_ascii_lowercase();
    // 2 slova moraju biti poznati ISO 639-1; 3 slova moraju postojati u ISO 639-2/3
    let primary = if primary.len() == 2 {
        find_language(&primary)?.tag.to_string()
    } else if let Some(l) = find_language(&primary).filter(|l| !l.tag.contains('-')) {
        // T → B kodovi i 639-2 se svode na 639-1 kad postoji ("deu" → "de")
        l.tag.to_string()
    } else {
        iso639_3_name(&primary)?;
        primary
    };

    let mut out = vec![primary];
    for (i, sub) in parts.enumerate() {
        if sub.is_empty() || sub.len() > 8 || !sub.chars().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        let canon = match sub.len() {
            // script: Latn, Cyrl, Hans (samo odmah posle jezika)
            4 if i == 0 && sub.chars().all(|c| c.is_ascii_alphabetic()) => {
                let mut c = sub.to_ascii_lowercase();
                c[..1].make_ascii_uppercase();
                c
            }
            // region: RS, BR ili UN M.49 kod (419)
            2 if sub.chars().all(|c| c.is_ascii_alphabetic()) => sub.to_ascii_uppercase(),
            3 if sub.chars().all(|c| c.is_ascii_digit()) => sub.to_string(),
            // varijante: 5–8 znakova, ili 4 koja počinju cifrom
            5..=8 => sub.to_ascii_lowercase(),
            4 if sub.starts_with(|c: char| c.is_ascii_digit()) => sub.to_ascii_lowercase(),
            _ => return None,
        };
        out.push(canon);
    }
    Some(out.join("-"))
}

// ── Encodings ───────────────────────────────────────────────────────────────

pub static ENCODINGS: &[Encoding] = &[
    Encoding { id: "utf-8", label: "UTF-8", aliases: &["utf8", "ascii", "us-ascii"] },
    Encoding { id: "utf-16", label: "UTF-16 (with BOM)", aliases: &["utf16"] },
    Encoding { id: "utf-16le", label: "UTF-16 LE", aliases: &["utf16le"] },
    Encoding { id: "utf-16be", label: "UTF-16 BE", aliases: &["utf16be"] },
    // FFmpeg ne otvara UTF-32 SRT (ni sa -sub_charenc); mkvmerge radi
    Encoding { id: "utf-32le", label: "UTF-32 LE (MKVMerge only)", aliases: &["utf32le"] },
    Encoding { id: "utf-32be", label: "UTF-32 BE (MKVMerge only)", aliases: &["utf32be"] },
    Encoding { id: "cp1250", label: "Windows-1250 (Central European)", aliases: &["windows-1250", "win1250", "x-cp1250"] },
    Encoding { id: "cp1251", label: "Windows-1251 (Cyrillic)", aliases: &["windows-1251", "win1251", "x-cp1251"] },
    Encoding { id: "cp1252", label: "Windows-1252 (Western)", aliases: &["windows-1252", "win1252"] },
    Encoding { id: "cp1253", label: "Windows-1253 (Greek)", aliases: &["windows-1253"] },
    Encoding { id: "cp1254", label: "Windows-1254 (Turkish)", aliases: &["windows-1254"] },
    Encoding { id: "cp1255", label: "Windows-1255 (Hebrew)", aliases: &["windows-1255"] },
    Encoding { id: "cp1256", label: "Windows-1256 (Arabic)", aliases: &["windows-1256"] },
    Encoding { id: "cp1257", label: "Windows-1257 (Baltic)", aliases: &["windows-1257"] },
    Encoding { id: "iso-8859-1", label: "ISO-8859-1 (Latin-1)", aliases: &["iso8859-1", "latin1", "latin-1"] },
    Encoding { id: "iso-8859-2", label: "ISO-8859-2 (Latin-2)", aliases: &["iso8859-2", "latin2", "latin-2"] },
    Encoding { id: "iso-8859-5", label: "ISO-8859-5 (Cyrillic)", aliases: &["iso8859-5"] },
    Encoding { id: "iso-8859-7", label: "ISO-8859-7 (Greek)", aliases: &["iso8859-7"] },
    Encoding { id: "iso-8859-9", label: "ISO-8859-9 (Turkish)", aliases: &["iso8859-9", "latin5"] },
    Encoding { id: "iso-8859-15", label: "ISO-8859-15 (Latin-9)", aliases: &["iso8859-15", "latin9"] },
    Encoding { id: "koi8-r", label: "KOI8-R (Russian)", aliases: &["koi8r"] },
    Encoding { id: "koi8-u", label: "KOI8-U (Ukrainian)", aliases: &["koi8u"] },
    Encoding { id: "gb18030", label: "GB18030 (Chinese Simplified)", aliases: &["gbk", "gb2312"] },
    Encoding { id: "big5", label: "Big5 (Chinese Traditional)", aliases: &["big5-hkscs"] },
    Encoding { id: "shift_jis", label: "Shift JIS (Japanese)", aliases: &["shift-jis", "sjis", "cp932"] },
    Encoding { id: "euc-kr", label: "EUC-KR (Korean)", aliases: &["cp949"] },
];

/// Pronađi encoding po id-u ili aliasu (case-insensitive).
pub fn find_encoding(name: &str) -> Option<&'static Encoding> {
    let n = name.trim().to_ascii_lowercase();
    ENCODINGS
        .iter()
        .find(|e| e.id == n || e.aliases.iter().any(|a| *a == n))
}

/// Kanonski id; za nepoznate nazive vraća lowercase original (iconv ga možda zna).
pub fn normalize_encoding(name: &str) -> String {
    find_encoding(name)
        .map(|e| e.id.to_string())
        .unwrap_or_else(|| name.trim().to_ascii_lowercase())
}

/// Tekst u padajućem meniju
pub fn encoding_label(id: &str) -> String {
    match find_encoding(id) {
        Some(e) => e.label.to_string(),
        None => id.to_uppercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_lookup() {
        assert_eq!(find_language("srp").unwrap().tag, "sr");
        assert_eq!(find_language("sr").unwrap().tag, "sr");
        assert_eq!(find_language("sr-latn").unwrap().tag, "sr-Latn");
        assert_eq!(find_language("deu").unwrap().tag, "de");
        assert_eq!(find_language("ger").unwrap().tag, "de");
        assert_eq!(find_language("mkd").unwrap().tag, "mk");
        assert_eq!(find_language("cnr").unwrap().tag, "cnr");
        assert!(find_language("xx-Yyyy").is_none());
    }

    #[test]
    fn legacy_codes() {
        assert_eq!(legacy_code("sr-Latn"), "srp");
        assert_eq!(legacy_code("sr-Latn-RS"), "srp");
        assert_eq!(legacy_code("pt-BR"), "por");
        assert_eq!(legacy_code("de"), "ger");
        assert_eq!(legacy_code("cnr"), "cnr");
        assert_eq!(legacy_code("zz"), "und");
    }

    #[test]
    fn custom_tags() {
        assert_eq!(canonicalize_tag("SR-latn-rs").as_deref(), Some("sr-Latn-RS"));
        assert_eq!(canonicalize_tag("es-419").as_deref(), Some("es-419"));
        assert_eq!(canonicalize_tag("deu-CH").as_deref(), Some("de-CH"));
        assert_eq!(canonicalize_tag("cnr").as_deref(), Some("cnr"));
        assert_eq!(canonicalize_tag("de-1996").as_deref(), Some("de-1996"));
        assert_eq!(canonicalize_tag("xx"), None); // nepoznat ISO 639-1
        assert_eq!(canonicalize_tag("xyz"), None); // nepostojeći ISO 639-3
        assert_eq!(canonicalize_tag("hbs").as_deref(), Some("hbs"));
        assert_eq!(language_name("hbs"), "Serbo-Croatian");
        assert_eq!(language_name("hbs-Latn"), "Serbo-Croatian (hbs-Latn)");
        assert_eq!(canonicalize_tag("sr_Latn"), None);
        assert_eq!(canonicalize_tag("sr-"), None);
        assert_eq!(canonicalize_tag("serbian"), None);
    }

    #[test]
    fn encoding_lookup() {
        assert_eq!(normalize_encoding("windows-1250"), "cp1250");
        assert_eq!(normalize_encoding("ISO8859-2"), "iso-8859-2");
        assert_eq!(normalize_encoding("ascii"), "utf-8");
        assert_eq!(normalize_encoding("x-mac-cyrillic"), "x-mac-cyrillic");
    }

    #[test]
    fn unique_tags() {
        let mut tags: Vec<_> = LANGUAGES.iter().map(|l| l.tag.to_ascii_lowercase()).collect();
        tags.sort();
        let n = tags.len();
        tags.dedup();
        assert_eq!(n, tags.len());
    }
}

// GENERISANO iz `mkvmerge --list-languages` (ISO 639-1 jezici) + ručno dodate
// regionalne/script varijante. (BCP 47 tag, ISO 639-2/B kod, engleski naziv)
pub static LANGUAGES: &[Language] = &[
    Language { tag: "ab", iso639_2: "abk", name: "Abkhazian" },
    Language { tag: "aa", iso639_2: "aar", name: "Afar" },
    Language { tag: "af", iso639_2: "afr", name: "Afrikaans" },
    Language { tag: "ak", iso639_2: "aka", name: "Akan" },
    Language { tag: "sq", iso639_2: "alb", name: "Albanian" },
    Language { tag: "am", iso639_2: "amh", name: "Amharic" },
    Language { tag: "ar", iso639_2: "ara", name: "Arabic" },
    Language { tag: "an", iso639_2: "arg", name: "Aragonese" },
    Language { tag: "hy", iso639_2: "arm", name: "Armenian" },
    Language { tag: "as", iso639_2: "asm", name: "Assamese" },
    Language { tag: "av", iso639_2: "ava", name: "Avaric" },
    Language { tag: "ae", iso639_2: "ave", name: "Avestan" },
    Language { tag: "ay", iso639_2: "aym", name: "Aymara" },
    Language { tag: "az", iso639_2: "aze", name: "Azerbaijani" },
    Language { tag: "bm", iso639_2: "bam", name: "Bambara" },
    Language { tag: "ba", iso639_2: "bak", name: "Bashkir" },
    Language { tag: "eu", iso639_2: "baq", name: "Basque" },
    Language { tag: "be", iso639_2: "bel", name: "Belarusian" },
    Language { tag: "bn", iso639_2: "ben", name: "Bengali" },
    Language { tag: "bi", iso639_2: "bis", name: "Bislama" },
    Language { tag: "bs", iso639_2: "bos", name: "Bosnian" },
    Language { tag: "br", iso639_2: "bre", name: "Breton" },
    Language { tag: "bg", iso639_2: "bul", name: "Bulgarian" },
    Language { tag: "my", iso639_2: "bur", name: "Burmese" },
    Language { tag: "ca", iso639_2: "cat", name: "Catalan" },
    Language { tag: "ch", iso639_2: "cha", name: "Chamorro" },
    Language { tag: "ce", iso639_2: "che", name: "Chechen" },
    Language { tag: "zh", iso639_2: "chi", name: "Chinese" },
    Language { tag: "cu", iso639_2: "chu", name: "Church Slavonic" },
    Language { tag: "cv", iso639_2: "chv", name: "Chuvash" },
    Language { tag: "kw", iso639_2: "cor", name: "Cornish" },
    Language { tag: "co", iso639_2: "cos", name: "Corsican" },
    Language { tag: "cr", iso639_2: "cre", name: "Cree" },
    Language { tag: "hr", iso639_2: "hrv", name: "Croatian" },
    Language { tag: "cs", iso639_2: "cze", name: "Czech" },
    Language { tag: "da", iso639_2: "dan", name: "Danish" },
    Language { tag: "dv", iso639_2: "div", name: "Dhivehi" },
    Language { tag: "nl", iso639_2: "dut", name: "Dutch" },
    Language { tag: "dz", iso639_2: "dzo", name: "Dzongkha" },
    Language { tag: "en", iso639_2: "eng", name: "English" },
    Language { tag: "eo", iso639_2: "epo", name: "Esperanto" },
    Language { tag: "et", iso639_2: "est", name: "Estonian" },
    Language { tag: "ee", iso639_2: "ewe", name: "Ewe" },
    Language { tag: "fo", iso639_2: "fao", name: "Faroese" },
    Language { tag: "fj", iso639_2: "fij", name: "Fijian" },
    Language { tag: "fi", iso639_2: "fin", name: "Finnish" },
    Language { tag: "fr", iso639_2: "fre", name: "French" },
    Language { tag: "ff", iso639_2: "ful", name: "Fulah" },
    Language { tag: "gl", iso639_2: "glg", name: "Galician" },
    Language { tag: "lg", iso639_2: "lug", name: "Ganda" },
    Language { tag: "ka", iso639_2: "geo", name: "Georgian" },
    Language { tag: "de", iso639_2: "ger", name: "German" },
    Language { tag: "el", iso639_2: "gre", name: "Greek" },
    Language { tag: "gn", iso639_2: "grn", name: "Guarani" },
    Language { tag: "gu", iso639_2: "guj", name: "Gujarati" },
    Language { tag: "ht", iso639_2: "hat", name: "Haitian Creole" },
    Language { tag: "ha", iso639_2: "hau", name: "Hausa" },
    Language { tag: "he", iso639_2: "heb", name: "Hebrew" },
    Language { tag: "hz", iso639_2: "her", name: "Herero" },
    Language { tag: "hi", iso639_2: "hin", name: "Hindi" },
    Language { tag: "ho", iso639_2: "hmo", name: "Hiri Motu" },
    Language { tag: "hu", iso639_2: "hun", name: "Hungarian" },
    Language { tag: "is", iso639_2: "ice", name: "Icelandic" },
    Language { tag: "io", iso639_2: "ido", name: "Ido" },
    Language { tag: "ig", iso639_2: "ibo", name: "Igbo" },
    Language { tag: "id", iso639_2: "ind", name: "Indonesian" },
    Language { tag: "ia", iso639_2: "ina", name: "Interlingua" },
    Language { tag: "ie", iso639_2: "ile", name: "Interlingue" },
    Language { tag: "iu", iso639_2: "iku", name: "Inuktitut" },
    Language { tag: "ik", iso639_2: "ipk", name: "Inupiaq" },
    Language { tag: "ga", iso639_2: "gle", name: "Irish" },
    Language { tag: "it", iso639_2: "ita", name: "Italian" },
    Language { tag: "ja", iso639_2: "jpn", name: "Japanese" },
    Language { tag: "jv", iso639_2: "jav", name: "Javanese" },
    Language { tag: "kl", iso639_2: "kal", name: "Kalaallisut" },
    Language { tag: "kn", iso639_2: "kan", name: "Kannada" },
    Language { tag: "kr", iso639_2: "kau", name: "Kanuri" },
    Language { tag: "ks", iso639_2: "kas", name: "Kashmiri" },
    Language { tag: "kk", iso639_2: "kaz", name: "Kazakh" },
    Language { tag: "km", iso639_2: "khm", name: "Khmer" },
    Language { tag: "ki", iso639_2: "kik", name: "Kikuyu" },
    Language { tag: "rw", iso639_2: "kin", name: "Kinyarwanda" },
    Language { tag: "ky", iso639_2: "kir", name: "Kyrgyz" },
    Language { tag: "kv", iso639_2: "kom", name: "Komi" },
    Language { tag: "kg", iso639_2: "kon", name: "Kongo" },
    Language { tag: "ko", iso639_2: "kor", name: "Korean" },
    Language { tag: "kj", iso639_2: "kua", name: "Kuanyama" },
    Language { tag: "ku", iso639_2: "kur", name: "Kurdish" },
    Language { tag: "lo", iso639_2: "lao", name: "Lao" },
    Language { tag: "la", iso639_2: "lat", name: "Latin" },
    Language { tag: "lv", iso639_2: "lav", name: "Latvian" },
    Language { tag: "li", iso639_2: "lim", name: "Limburgish" },
    Language { tag: "ln", iso639_2: "lin", name: "Lingala" },
    Language { tag: "lt", iso639_2: "lit", name: "Lithuanian" },
    Language { tag: "lu", iso639_2: "lub", name: "Luba-Katanga" },
    Language { tag: "lb", iso639_2: "ltz", name: "Luxembourgish" },
    Language { tag: "mk", iso639_2: "mac", name: "Macedonian" },
    Language { tag: "mg", iso639_2: "mlg", name: "Malagasy" },
    Language { tag: "ms", iso639_2: "may", name: "Malay" },
    Language { tag: "ml", iso639_2: "mal", name: "Malayalam" },
    Language { tag: "mt", iso639_2: "mlt", name: "Maltese" },
    Language { tag: "gv", iso639_2: "glv", name: "Manx" },
    Language { tag: "mi", iso639_2: "mao", name: "Maori" },
    Language { tag: "mr", iso639_2: "mar", name: "Marathi" },
    Language { tag: "mh", iso639_2: "mah", name: "Marshallese" },
    Language { tag: "mn", iso639_2: "mon", name: "Mongolian" },
    Language { tag: "na", iso639_2: "nau", name: "Nauru" },
    Language { tag: "nv", iso639_2: "nav", name: "Navajo" },
    Language { tag: "ng", iso639_2: "ndo", name: "Ndonga" },
    Language { tag: "ne", iso639_2: "nep", name: "Nepali" },
    Language { tag: "nd", iso639_2: "nde", name: "North Ndebele" },
    Language { tag: "se", iso639_2: "sme", name: "Northern Sami" },
    Language { tag: "nb", iso639_2: "nob", name: "Norwegian Bokmål" },
    Language { tag: "nn", iso639_2: "nno", name: "Norwegian Nynorsk" },
    Language { tag: "no", iso639_2: "nor", name: "Norwegian" },
    Language { tag: "ny", iso639_2: "nya", name: "Nyanja" },
    Language { tag: "oc", iso639_2: "oci", name: "Occitan" },
    Language { tag: "oj", iso639_2: "oji", name: "Ojibwa" },
    Language { tag: "or", iso639_2: "ori", name: "Odia" },
    Language { tag: "om", iso639_2: "orm", name: "Oromo" },
    Language { tag: "os", iso639_2: "oss", name: "Ossetian" },
    Language { tag: "pi", iso639_2: "pli", name: "Pali" },
    Language { tag: "pa", iso639_2: "pan", name: "Punjabi" },
    Language { tag: "fa", iso639_2: "per", name: "Persian" },
    Language { tag: "pl", iso639_2: "pol", name: "Polish" },
    Language { tag: "pt", iso639_2: "por", name: "Portuguese" },
    Language { tag: "ps", iso639_2: "pus", name: "Pashto" },
    Language { tag: "qu", iso639_2: "que", name: "Quechua" },
    Language { tag: "ro", iso639_2: "rum", name: "Romanian" },
    Language { tag: "rm", iso639_2: "roh", name: "Romansh" },
    Language { tag: "rn", iso639_2: "run", name: "Rundi" },
    Language { tag: "ru", iso639_2: "rus", name: "Russian" },
    Language { tag: "sm", iso639_2: "smo", name: "Samoan" },
    Language { tag: "sg", iso639_2: "sag", name: "Sango" },
    Language { tag: "sa", iso639_2: "san", name: "Sanskrit" },
    Language { tag: "sc", iso639_2: "srd", name: "Sardinian" },
    Language { tag: "gd", iso639_2: "gla", name: "Scottish Gaelic" },
    Language { tag: "sr", iso639_2: "srp", name: "Serbian" },
    Language { tag: "sn", iso639_2: "sna", name: "Shona" },
    Language { tag: "ii", iso639_2: "iii", name: "Sichuan Yi" },
    Language { tag: "sd", iso639_2: "snd", name: "Sindhi" },
    Language { tag: "si", iso639_2: "sin", name: "Sinhala" },
    Language { tag: "sk", iso639_2: "slo", name: "Slovak" },
    Language { tag: "sl", iso639_2: "slv", name: "Slovenian" },
    Language { tag: "so", iso639_2: "som", name: "Somali" },
    Language { tag: "nr", iso639_2: "nbl", name: "South Ndebele" },
    Language { tag: "st", iso639_2: "sot", name: "Southern Sotho" },
    Language { tag: "es", iso639_2: "spa", name: "Spanish" },
    Language { tag: "su", iso639_2: "sun", name: "Sundanese" },
    Language { tag: "sw", iso639_2: "swa", name: "Swahili" },
    Language { tag: "ss", iso639_2: "ssw", name: "Swati" },
    Language { tag: "sv", iso639_2: "swe", name: "Swedish" },
    Language { tag: "tl", iso639_2: "tgl", name: "Tagalog" },
    Language { tag: "ty", iso639_2: "tah", name: "Tahitian" },
    Language { tag: "tg", iso639_2: "tgk", name: "Tajik" },
    Language { tag: "ta", iso639_2: "tam", name: "Tamil" },
    Language { tag: "tt", iso639_2: "tat", name: "Tatar" },
    Language { tag: "te", iso639_2: "tel", name: "Telugu" },
    Language { tag: "th", iso639_2: "tha", name: "Thai" },
    Language { tag: "bo", iso639_2: "tib", name: "Tibetan" },
    Language { tag: "ti", iso639_2: "tir", name: "Tigrinya" },
    Language { tag: "to", iso639_2: "ton", name: "Tongan" },
    Language { tag: "ts", iso639_2: "tso", name: "Tsonga" },
    Language { tag: "tn", iso639_2: "tsn", name: "Tswana" },
    Language { tag: "tr", iso639_2: "tur", name: "Turkish" },
    Language { tag: "tk", iso639_2: "tuk", name: "Turkmen" },
    Language { tag: "tw", iso639_2: "twi", name: "Twi" },
    Language { tag: "ug", iso639_2: "uig", name: "Uyghur" },
    Language { tag: "uk", iso639_2: "ukr", name: "Ukrainian" },
    Language { tag: "ur", iso639_2: "urd", name: "Urdu" },
    Language { tag: "uz", iso639_2: "uzb", name: "Uzbek" },
    Language { tag: "ve", iso639_2: "ven", name: "Venda" },
    Language { tag: "vi", iso639_2: "vie", name: "Vietnamese" },
    Language { tag: "vo", iso639_2: "vol", name: "Volapük" },
    Language { tag: "wa", iso639_2: "wln", name: "Walloon" },
    Language { tag: "cy", iso639_2: "wel", name: "Welsh" },
    Language { tag: "fy", iso639_2: "fry", name: "Western Frisian" },
    Language { tag: "wo", iso639_2: "wol", name: "Wolof" },
    Language { tag: "xh", iso639_2: "xho", name: "Xhosa" },
    Language { tag: "yi", iso639_2: "yid", name: "Yiddish" },
    Language { tag: "yo", iso639_2: "yor", name: "Yoruba" },
    Language { tag: "za", iso639_2: "zha", name: "Zhuang" },
    Language { tag: "zu", iso639_2: "zul", name: "Zulu" },
    Language { tag: "sr-Latn", iso639_2: "srp", name: "Serbian (Latin)" },
    Language { tag: "sr-Cyrl", iso639_2: "srp", name: "Serbian (Cyrillic)" },
    Language { tag: "cnr", iso639_2: "cnr", name: "Montenegrin" },
    Language { tag: "en-US", iso639_2: "eng", name: "English (United States)" },
    Language { tag: "en-GB", iso639_2: "eng", name: "English (United Kingdom)" },
    Language { tag: "es-ES", iso639_2: "spa", name: "Spanish (Spain)" },
    Language { tag: "es-419", iso639_2: "spa", name: "Spanish (Latin America)" },
    Language { tag: "pt-PT", iso639_2: "por", name: "Portuguese (Portugal)" },
    Language { tag: "pt-BR", iso639_2: "por", name: "Portuguese (Brazil)" },
    Language { tag: "fr-CA", iso639_2: "fre", name: "French (Canada)" },
    Language { tag: "zh-Hans", iso639_2: "chi", name: "Chinese (Simplified)" },
    Language { tag: "zh-Hant", iso639_2: "chi", name: "Chinese (Traditional)" },
    Language { tag: "yue", iso639_2: "chi", name: "Cantonese" },
    Language { tag: "fil", iso639_2: "fil", name: "Filipino" },
];
