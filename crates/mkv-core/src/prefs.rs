//! Preferences bez UI-ja — zajedničko za GTK (app/dialogs.rs, app/prefs_lists.rs,
//! ui/catalog_combo.rs) i Windows (windows/src/preferences.rs):
//!
//! - liste jezika / encoding-a (redosled, dodavanje, uklanjanje, pretraga,
//!   proizvoljan BCP 47 tag) — `CatalogKind`
//! - primer imena izlaznog fajla, engine-i i njihova dostupnost
//!
//! Svaka izmena se odmah snima u settings.json.

use crate::{catalog, settings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogKind {
    /// Jedna lista za titlove i audio
    Language,
    SubtitleEncoding,
    /// Auto-selekcija pri učitavanju (Preferences › Streams) — bez redosleda
    AutoSelectAudio,
    AutoSelectSubtitle,
}

impl CatalogKind {
    /// Aktivna lista iz Preferences
    pub fn configured_ids(self) -> Vec<String> {
        let s = settings::get();
        match self {
            CatalogKind::Language => s.languages,
            CatalogKind::SubtitleEncoding => s.subtitle_encodings,
            CatalogKind::AutoSelectAudio => s.auto_select_audio_languages,
            CatalogKind::AutoSelectSubtitle => s.auto_select_subtitle_languages,
        }
    }

    pub fn save_ids(self, ids: &[String]) {
        let ids = ids.to_vec();
        settings::update(|s| match self {
            CatalogKind::Language => s.languages = ids,
            CatalogKind::SubtitleEncoding => s.subtitle_encodings = ids,
            CatalogKind::AutoSelectAudio => s.auto_select_audio_languages = ids,
            CatalogKind::AutoSelectSubtitle => s.auto_select_subtitle_languages = ids,
        });
    }

    /// Svi ID-jevi iz kataloga
    pub fn all_ids(self) -> Vec<String> {
        match self {
            CatalogKind::SubtitleEncoding => catalog::ENCODINGS.iter().map(|e| e.id.to_string()).collect(),
            _ => catalog::LANGUAGES.iter().map(|l| l.tag.to_string()).collect(),
        }
    }

    /// Redosled je bitan (meni + prva stavka = podrazumevana)
    pub fn ordered(self) -> bool {
        matches!(self, CatalogKind::Language | CatalogKind::SubtitleEncoding)
    }

    /// Jezička lista (Add stranica prihvata i proizvoljan BCP 47 tag)
    pub fn is_language(self) -> bool {
        !matches!(self, CatalogKind::SubtitleEncoding)
    }

    /// Liste sa redosledom moraju imati bar jednu stavku (podrazumevanu)
    pub fn min_len(self) -> usize {
        if self.ordered() { 1 } else { 0 }
    }

    /// Naslov reda u Preferences listi ("Serbian (Latin)" / "Windows-1250 (Central European)")
    pub fn row_title(self, id: &str) -> String {
        match self {
            CatalogKind::SubtitleEncoding => catalog::encoding_label(id),
            _ => catalog::language_name(id),
        }
    }

    /// Tekst u padajućem meniju ("Serbian (Latin) — sr-Latn")
    pub fn label(self, id: &str) -> String {
        match self {
            CatalogKind::SubtitleEncoding => catalog::encoding_label(id),
            _ => catalog::language_label(id),
        }
    }

    /// Tekst po kome se pretražuje u "Add" stranici (naziv, ID, alternativni kodovi)
    pub fn search_haystack(self, id: &str) -> String {
        let extra = match self {
            CatalogKind::SubtitleEncoding => catalog::find_encoding(id).map(|e| e.aliases.join(" ")).unwrap_or_default(),
            _ => catalog::find_language(id).map(|l| l.iso639_2.to_string()).unwrap_or_default(),
        };
        format!("{} {} {}", self.row_title(id), id, extra).to_lowercase()
    }

    /// Naslov "Add" stranice
    pub fn add_title(self) -> &'static str {
        match self {
            CatalogKind::SubtitleEncoding => "Add Encoding",
            _ => "Add Language",
        }
    }

    pub fn search_placeholder(self) -> &'static str {
        match self {
            CatalogKind::SubtitleEncoding => "Search encodings",
            _ => "Search languages or type a BCP 47 tag",
        }
    }

    /// Imenica za tooltip ("Add language", "Remove encoding")
    pub fn noun(self) -> &'static str {
        match self {
            CatalogKind::SubtitleEncoding => "encoding",
            _ => "language",
        }
    }

    /// Opis kad pretraga nema rezultata
    pub fn no_results_text(self) -> &'static str {
        if self.is_language() {
            "Try a different name, or type a BCP 47 tag such as sr-Latn"
        } else {
            "Try a different name"
        }
    }

    /// Stavke kataloga koje još nisu aktivne, po nazivu — varijante
    /// ("Serbian (Latin)") stoje uz osnovni jezik
    pub fn add_candidates(self, active: &[String]) -> Vec<String> {
        let mut ids: Vec<String> = self.all_ids().into_iter().filter(|id| !contains(active, id)).collect();
        ids.sort_by_key(|id| self.row_title(id).to_lowercase());
        ids
    }

    /// Kandidati koji odgovaraju upitu (sve reči upita, bez obzira na velika slova)
    pub fn filter(self, candidates: &[String], query: &str) -> Vec<String> {
        candidates.iter().filter(|id| matches(&self.search_haystack(id), query)).cloned().collect()
    }

    /// Proizvoljan tag iz upita: validan BCP 47, nije u katalogu i nije već aktivan
    pub fn custom_tag(self, query: &str, active: &[String]) -> Option<String> {
        if !self.is_language() {
            return None;
        }
        catalog::canonicalize_tag(query.trim())
            .filter(|t| catalog::find_language(t).is_none())
            .filter(|t| !contains(active, t))
    }
}

/// Lista auto-selekcije je prazna
pub const EMPTY_AUTO_SELECT: &str = "None — no tracks are selected by language";

/// Grupe sa listama: (vrsta, naslov, opis)
pub const LANGUAGE_GROUPS: [(CatalogKind, &str, &str); 2] = [
    (
        CatalogKind::Language,
        "Languages",
        "Offered for external subtitles and audio, in this order. \
         The first one is the default for new streams. Drag to reorder.",
    ),
    (
        CatalogKind::SubtitleEncoding,
        "Subtitle Encodings",
        "Offered for external subtitle files. The first one is the fallback \
         when automatic detection is not confident. Drag to reorder.",
    ),
];
pub const AUTO_SELECT_GROUPS: [(CatalogKind, &str, &str); 2] = [
    (CatalogKind::AutoSelectAudio, "Audio Languages", "Audio tracks in these languages are selected"),
    (CatalogKind::AutoSelectSubtitle, "Subtitle Languages", "Subtitle tracks in these languages are selected"),
];

fn contains(ids: &[String], id: &str) -> bool {
    ids.iter().any(|x| x.eq_ignore_ascii_case(id))
}

/// Sve reči upita su u tekstu (tekst je već malim slovima); prazan upit = sve
pub fn matches(haystack: &str, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.split_whitespace().all(|w| haystack.contains(w))
}

// ── Izmene liste (true = lista je promenjena, treba je snimiti) ─────────────

/// Premesti stavku na mesto `to` (ostale se pomeraju)
pub fn move_item(ids: &mut Vec<String>, from: usize, to: usize) -> bool {
    if from >= ids.len() || to >= ids.len() || from == to {
        return false;
    }
    let item = ids.remove(from);
    ids.insert(to, item);
    true
}

pub fn remove_item(kind: CatalogKind, ids: &mut Vec<String>, index: usize) -> bool {
    if ids.len() <= kind.min_len() || index >= ids.len() {
        return false;
    }
    ids.remove(index);
    true
}

/// Dodaj na kraj (duplikat se ne dodaje)
pub fn add_item(ids: &mut Vec<String>, id: &str) -> bool {
    if contains(ids, id) {
        return false;
    }
    ids.push(id.to_string());
    true
}

// ── Processing ──────────────────────────────────────────────────────────────

/// Primer ispod šablona imena: "Movie_(1).mkv, then Movie_(2).mkv"
pub fn name_example(pattern: &str) -> String {
    let pattern = settings::sanitize_name_pattern(pattern);
    let first = crate::processing::render_name(&pattern, "Movie", 1);
    let second = crate::processing::render_name(&pattern, "Movie", 2);
    format!("{}.mkv, then {}.mkv", first, second)
}

pub struct Engine {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
}

pub const ENGINES: [Engine; 2] = [
    Engine { id: "ffmpeg", title: "FFmpeg", subtitle: "Universal; can change volume and convert external audio" },
    Engine { id: "mkvmerge", title: "MKVMerge", subtitle: "MKVToolNix; native Matroska muxing and full language tags" },
];

pub const ENGINE_NOT_INSTALLED: &str = "Not installed";

pub fn engine_available(id: &str) -> bool {
    matches!(id, "ffmpeg" | "mkvmerge") && crate::processing::tools::is_available(id)
}

/// Engine za sledeći posao: izabran u Preferences ako je instaliran, inače FFmpeg
pub fn effective_engine() -> String {
    let chosen = settings::get().processing_engine;
    if chosen != "ffmpeg" && engine_available(&chosen) {
        chosen
    } else {
        "ffmpeg".to_string()
    }
}

/// Tooltip oznake engine-a u zaglavlju (klik prebacuje na drugi)
pub fn engine_tooltip(id: &str) -> &'static str {
    if id == "mkvmerge" {
        "Processing engine: MKVMerge (MKVToolNix)\n\
         • Native Matroska muxing, full BCP 47 language tags\n\
         • External audio is muxed as-is (no volume or format conversion)\n\n\
         Click to switch to FFmpeg"
    } else {
        "Processing engine: FFmpeg\n\
         • Universal format support\n\
         • External audio volume and format conversion\n\n\
         Click to switch to MKVMerge"
    }
}

/// Drugi engine (klik na oznaku u zaglavlju)
pub fn other_engine(id: &str) -> &'static str {
    if id == "mkvmerge" { "ffmpeg" } else { "mkvmerge" }
}

/// Volume / Quality / Format eksternog audija kad je izabran MKVMerge
pub const CONVERSION_NEEDS_FFMPEG: &str = if cfg!(windows) {
    "Requires the FFmpeg engine (Settings › Processing)"
} else {
    "Requires the FFmpeg engine (Preferences › Processing)"
};

pub fn engine_title(id: &str) -> &'static str {
    ENGINES.iter().find(|e| e.id == id).map(|e| e.title).unwrap_or("FFmpeg")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn list_operations() {
        let mut v = ids(&["sr", "hr", "en"]);
        assert!(move_item(&mut v, 2, 0));
        assert_eq!(v, ids(&["en", "sr", "hr"]));
        assert!(!move_item(&mut v, 1, 1));
        assert!(!move_item(&mut v, 3, 0));

        assert!(!add_item(&mut v, "EN"));
        assert!(add_item(&mut v, "de"));
        assert_eq!(v.len(), 4);

        // Lista sa redosledom zadržava bar jednu stavku, auto-selekcija može biti prazna
        let mut one = ids(&["sr"]);
        assert!(!remove_item(CatalogKind::Language, &mut one, 0));
        assert!(remove_item(CatalogKind::AutoSelectAudio, &mut one, 0));
        assert!(one.is_empty());
    }

    #[test]
    fn search_and_custom_tags() {
        let kind = CatalogKind::Language;
        let active = ids(&["sr", "en"]);
        let candidates = kind.add_candidates(&active);
        assert!(!candidates.iter().any(|c| c == "sr" || c == "en"));
        assert!(candidates.iter().any(|c| c == "sr-Latn"));

        // Reči u bilo kom redosledu, naziv ili ISO 639-2
        let found = kind.filter(&candidates, "latin serbian");
        assert!(found.iter().any(|c| c == "sr-Latn"));
        assert!(kind.filter(&candidates, "ger").iter().any(|c| c == "de"));
        assert_eq!(kind.filter(&candidates, "").len(), candidates.len());

        // Proizvoljan tag: kanonski oblik, samo ako nije u katalogu ni aktivan
        assert_eq!(kind.custom_tag("sr-latn-me", &active).as_deref(), Some("sr-Latn-ME"));
        assert_eq!(kind.custom_tag("sr-Latn", &active), None);
        assert_eq!(kind.custom_tag("not a tag", &active), None);
        assert_eq!(CatalogKind::SubtitleEncoding.custom_tag("sr-Latn-ME", &active), None);

        let enc = CatalogKind::SubtitleEncoding;
        assert!(enc.filter(&enc.all_ids(), "windows-1250").iter().any(|c| c == "cp1250"));
    }

    #[test]
    fn engine_tooltip_has_no_indent() {
        for id in ["ffmpeg", "mkvmerge"] {
            assert!(engine_tooltip(id).lines().all(|l| !l.starts_with(' ')));
        }
        assert!(engine_tooltip("ffmpeg").ends_with("\n\nClick to switch to MKVMerge"));
    }

    #[test]
    fn name_example_follows_pattern() {
        assert_eq!(name_example("{name}_({n})"), "Movie_(1).mkv, then Movie_(2).mkv");
        assert_eq!(name_example("{name} remux"), "Movie remux.mkv, then Movie remux_(2).mkv");
    }
}
