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


// Vrsta liste (jezici / encoding-i / auto-selekcija) je u mkv-core — ista i za Windows
pub use mkv_core::prefs::CatalogKind;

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
