// catalog_combo.rs — ComboRow-ovi za jezik i encoding.
//
// Model ComboRow-a sadrži ID-jeve (BCP 47 tag / iconv naziv), a factory ih
// prikazuje kao čitljiv tekst preko `crate::catalog`. Tako je izabrana vrednost
// uvek `selected_id()` — bez mapiranja indeks → tekst → kod.
//
// Redosled stavki = redosled iz Preferences; prva stavka = podrazumevana.

use gtk4::prelude::*;
use gtk4::{Align, Label, ListItem, SignalListItemFactory, StringList, StringObject};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::Cell;

use crate::app::config::ConfigManager;
use crate::catalog;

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
        match self {
            CatalogKind::Language => ConfigManager::load_languages(),
            CatalogKind::SubtitleEncoding => ConfigManager::load_subtitle_encodings(),
            CatalogKind::AutoSelectAudio => crate::settings::get().auto_select_audio_languages,
            CatalogKind::AutoSelectSubtitle => crate::settings::get().auto_select_subtitle_languages,
        }
    }

    pub fn save_ids(self, ids: &[String]) {
        match self {
            CatalogKind::Language => ConfigManager::save_languages(ids),
            CatalogKind::SubtitleEncoding => ConfigManager::save_subtitle_encodings(ids),
            CatalogKind::AutoSelectAudio => {
                let ids = ids.to_vec();
                crate::settings::update(|s| s.auto_select_audio_languages = ids);
            }
            CatalogKind::AutoSelectSubtitle => {
                let ids = ids.to_vec();
                crate::settings::update(|s| s.auto_select_subtitle_languages = ids);
            }
        }
    }

    /// Svi ID-jevi iz kataloga
    pub fn all_ids(self) -> Vec<String> {
        match self {
            CatalogKind::Language | CatalogKind::AutoSelectAudio | CatalogKind::AutoSelectSubtitle => {
                catalog::LANGUAGES.iter().map(|l| l.tag.to_string()).collect()
            }
            CatalogKind::SubtitleEncoding => {
                catalog::ENCODINGS.iter().map(|e| e.id.to_string()).collect()
            }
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

    /// Naslov reda u Preferences listi ("Serbian (Latin)" / "Windows-1250 (Central European)")
    pub fn row_title(self, id: &str) -> String {
        match self {
            CatalogKind::SubtitleEncoding => catalog::encoding_label(id),
            _ => catalog::language_name(id),
        }
    }

    /// Tekst po kome se pretražuje u "Add" stranici (naziv, ID, alternativni kodovi)
    pub fn search_haystack(self, id: &str) -> String {
        let extra = match self {
            CatalogKind::SubtitleEncoding => catalog::find_encoding(id)
                .map(|e| e.aliases.join(" "))
                .unwrap_or_default(),
            _ => catalog::find_language(id)
                .map(|l| l.iso639_2.to_string())
                .unwrap_or_default(),
        };
        format!("{} {} {}", self.row_title(id), id, extra).to_lowercase()
    }

    pub fn label(self, id: &str) -> String {
        match self {
            CatalogKind::SubtitleEncoding => catalog::encoding_label(id),
            _ => catalog::language_label(id),
        }
    }
}

thread_local! {
    /// true dok se model menja programski (reload) — handleri tada ne diraju state
    static RELOADING: Cell<bool> = const { Cell::new(false) };
}

/// Handleri combo-a treba da ignorišu promene dok je ovo true
pub fn is_reloading() -> bool {
    RELOADING.with(|r| r.get())
}

/// Postavi factory + model iz Preferences, izaberi prvu (podrazumevanu) stavku
pub fn setup(combo: &adw::ComboRow, kind: CatalogKind) {
    let make_factory = |padded: bool| {
        let factory = SignalListItemFactory::new();
        factory.connect_setup(move |_, obj| {
            let item = obj.downcast_ref::<ListItem>().unwrap();
            let label = Label::new(None);
            label.set_ellipsize(gtk4::pango::EllipsizeMode::None);
            if padded {
                label.set_halign(Align::Start);
                label.set_margin_start(8);
                label.set_margin_end(8);
                label.set_margin_top(6);
                label.set_margin_bottom(6);
            }
            item.set_child(Some(&label));
        });
        factory.connect_bind(move |_, obj| {
            let item = obj.downcast_ref::<ListItem>().unwrap();
            if let (Some(s), Some(label)) = (
                item.item().and_downcast::<StringObject>(),
                item.child().and_downcast::<Label>(),
            ) {
                label.set_text(&kind.label(&s.string()));
            }
        });
        factory
    };
    combo.set_factory(Some(&make_factory(false)));
    combo.set_list_factory(Some(&make_factory(true)));

    let ids = kind.configured_ids();
    let refs: Vec<&str> = ids.iter().map(|s| s.as_str()).collect();
    combo.set_model(Some(&StringList::new(&refs)));
    combo.set_selected(0);
}

/// ID trenutno izabrane stavke
pub fn selected_id(combo: &adw::ComboRow) -> Option<String> {
    combo
        .selected_item()
        .and_downcast::<StringObject>()
        .map(|s| s.string().to_string())
}

/// Izaberi stavku po ID-ju. Ako je nema u listi (npr. detektovan encoding koji
/// nije među aktivnima, ili stream sa jezikom koji je u međuvremenu uklonjen iz
/// Preferences), privremeno se dodaje na kraj — bez snimanja u Preferences.
pub fn select_id(combo: &adw::ComboRow, id: &str) {
    let Some(model) = combo.model().and_downcast::<StringList>() else { return };
    let pos = (0..model.n_items()).find(|&i| {
        model.string(i).map(|s| s.eq_ignore_ascii_case(id)).unwrap_or(false)
    });
    let pos = match pos {
        Some(p) => p,
        None => {
            model.append(id);
            model.n_items() - 1
        }
    };
    if combo.selected() != pos {
        combo.set_selected(pos);
    }
}

/// Ponovo učitaj listu iz Preferences, zadržavajući izabranu VREDNOST (ne indeks)
pub fn reload(combo: &adw::ComboRow, kind: CatalogKind) {
    let current = selected_id(combo);
    let ids = kind.configured_ids();
    let refs: Vec<&str> = ids.iter().map(|s| s.as_str()).collect();

    RELOADING.with(|r| r.set(true));
    combo.set_model(Some(&StringList::new(&refs)));
    match &current {
        Some(id) => select_id(combo, id),
        None => combo.set_selected(0),
    }
    RELOADING.with(|r| r.set(false));
}
