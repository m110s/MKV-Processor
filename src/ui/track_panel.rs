// track_panel.rs — panel IZABRANE UGRAĐENE trake ispod tabele stream-ova
// (video / audio / titl iz fajla): jezik, naslov i — za tekstualni titl — kodna
// strana kojom je stvarno pisan. Eksterne (dodate) trake imaju svoje panele u
// ui_creation.rs; red za naslov (`title_row`) je zajednički.
//
// Princip kao u Recast-u: vrednost jednaka izvoru = bez izmene (`None`), inače
// ručna; ↶ vraća vrednost iz izvora. Izmene se upisuju odmah u `Stream`
// (`user_language` / `user_title` / `user_charset`), a primenjuju se pri obradi
// (FFmpeg `-metadata` / `-sub_charenc`, MKVMerge `--language` / `--track-name` /
// `--sub-charset`). Panel se gradi iznova pri svakom izboru trake.

use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, Image, Label, ListBox, Orientation, SelectionMode};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::models::{AppState, Stream};
use crate::models::stream::{format_language, format_stream_type};
use crate::ui::catalog_combo::{self, CatalogKind};

thread_local! {
    /// true dok se tekst reda postavlja programski — handler ga ne sme shvatiti kao izmenu
    static QUIET: Cell<bool> = const { Cell::new(false) };
}

/// Postavi tekst EntryRow-a bez okidanja handlera (`set_text` emituje "changed" dvaput)
pub fn set_text_quietly(row: &adw::EntryRow, text: &str) {
    if row.text() == text {
        return;
    }
    QUIET.with(|q| q.set(true));
    row.set_text(text);
    QUIET.with(|q| q.set(false));
}

pub fn is_quiet() -> bool {
    QUIET.with(|q| q.get())
}

/// Dugme ↶ (vrati vrednost iz izvora) — vidljivo samo kad je vrednost menjana
fn reset_button(tooltip: &str) -> Button {
    let b = Button::from_icon_name("edit-undo-symbolic");
    b.add_css_class("flat");
    b.set_valign(Align::Center);
    b.set_tooltip_text(Some(tooltip));
    b.set_visible(false);
    b
}

/// Red "Title" sa ↶ (i za eksterne trake): (red, dugme za povratak)
pub fn title_row(reset_tooltip: &str) -> (adw::EntryRow, Button) {
    let row = adw::EntryRow::new();
    row.set_title("Title");
    let reset = reset_button(reset_tooltip);
    row.add_suffix(&reset);
    (row, reset)
}

pub struct TrackPanel {
    pub widget: GtkBox,
    icon: Image,
    heading: Label,
    note: Label,
    list: ListBox,
    state: RefCell<Option<Rc<RefCell<AppState>>>>,
    on_changed: RefCell<Option<Rc<dyn Fn()>>>,
    shown: Cell<Option<usize>>,
}

impl TrackPanel {
    pub fn new() -> Rc<Self> {
        // Isti raspored kao paneli eksternih traka: naslov iznad, lista u okviru
        let widget = GtkBox::new(Orientation::Vertical, 0);
        widget.set_margin_start(8);
        widget.set_margin_end(8);
        widget.set_margin_top(4);
        widget.set_visible(false);

        let header = GtkBox::new(Orientation::Horizontal, 8);
        header.set_margin_start(12);
        header.set_margin_end(12);
        header.set_margin_bottom(6);
        let icon = Image::new();
        icon.add_css_class("accent");
        let heading = Label::new(None);
        heading.add_css_class("heading");
        heading.set_halign(Align::Start);
        heading.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
        // Napomena (npr. "not in the output") — desno, prigušeno
        let note = Label::new(None);
        note.add_css_class("dim-label");
        note.add_css_class("caption");
        note.set_hexpand(true);
        note.set_halign(Align::End);
        header.append(&icon);
        header.append(&heading);
        header.append(&note);

        let list = ListBox::new();
        list.set_selection_mode(SelectionMode::None);
        list.add_css_class("boxed-list");
        list.add_css_class("frame");

        widget.append(&header);
        widget.append(&list);

        Rc::new(Self {
            widget,
            icon,
            heading,
            note,
            list,
            state: RefCell::new(None),
            on_changed: RefCell::new(None),
            shown: Cell::new(None),
        })
    }

    pub fn set_state(&self, state: Rc<RefCell<AppState>>) {
        *self.state.borrow_mut() = Some(state);
    }

    /// Posle svake izmene (osvežavanje tabele)
    pub fn set_on_changed(&self, f: impl Fn() + 'static) {
        *self.on_changed.borrow_mut() = Some(Rc::new(f));
    }

    pub fn hide(&self) {
        self.shown.set(None);
        self.widget.set_visible(false);
        while let Some(row) = self.list.first_child() {
            self.list.remove(&row);
        }
    }

    /// Prikaži panel za ugrađenu traku (video / audio / titl); ostalo sakriva panel
    pub fn show(self: &Rc<Self>, index: usize) {
        let Some(state) = self.state.borrow().clone() else { return };
        let (stream, clear_video_title) = {
            let Ok(st) = state.try_borrow() else { return };
            let Some(s) = st.streams.iter().find(|s| s.index == index) else { return };
            (s.clone(), st.options.clear_video_track_name)
        };
        if !stream.is_editable_track() {
            self.hide();
            return;
        }
        self.hide();
        self.shown.set(Some(index));
        self.fill_header(&stream);
        self.list.append(&self.language_row(&stream));
        self.list.append(&self.title_row(&stream, clear_video_title));
        if stream.is_text_subtitle() {
            self.list.append(&self.encoding_row(&stream));
        }
        self.widget.set_visible(true);
    }

    fn fill_header(&self, s: &Stream) {
        let icon = match s.stream_type.as_str() {
            "video" => "video-x-generic-symbolic",
            "audio" => "audio-x-generic-symbolic",
            _ => "media-view-subtitles-symbolic",
        };
        self.icon.set_icon_name(Some(icon));
        let mut parts = vec![format_stream_type(&s.stream_type).to_string(), s.codec.to_uppercase()];
        match s.stream_type.as_str() {
            "video" => {
                if let (Some(w), Some(h)) = (s.width, s.height) {
                    parts.push(format!("{}×{}", w, h));
                }
            }
            // ffprobe daje broj kanala ("6") — prikaz kao raspored
            "audio" => parts.extend(s.channels.as_deref().map(|c| match c {
                "1" => "mono".to_string(),
                "2" => "stereo".to_string(),
                "6" => "5.1".to_string(),
                "8" => "7.1".to_string(),
                c => format!("{} ch", c),
            })),
            _ => {}
        }
        parts.push(format!("#{}", s.index));
        self.heading.set_text(&parts.join(" · "));
        self.note.set_text(if s.selected { "" } else { "not in the output — check it in the list" });
    }

    /// Izmeni prikazanu traku; `f` vraća da li je nešto promenjeno
    fn update(&self, f: impl FnOnce(&mut Stream) -> bool) {
        let (Some(state), Some(index)) = (self.state.borrow().clone(), self.shown.get()) else { return };
        let changed = match state.try_borrow_mut() {
            Ok(mut st) => st.streams.iter_mut().find(|s| s.index == index).is_some_and(f),
            Err(_) => false,
        };
        if changed {
            let f = self.on_changed.borrow().clone();
            if let Some(f) = f {
                f();
            }
        }
    }

    fn language_row(self: &Rc<Self>, s: &Stream) -> adw::ComboRow {
        let source = s.source_language_tag();
        let row = adw::ComboRow::new();
        row.set_title("Language");
        row.set_subtitle(&format!("Source: {}", format_language(&source)));
        row.set_use_subtitle(false);
        catalog_combo::setup(&row, CatalogKind::Language);
        catalog_combo::select_id(&row, s.user_language.as_deref().unwrap_or(&source));
        let reset = reset_button("Back to the language from the file");
        reset.set_visible(s.user_language.is_some());
        row.add_suffix(&reset);
        mark_changed(&row, s.user_language.is_some());

        let weak = Rc::downgrade(self);
        let (src, rst) = (source.clone(), reset.clone());
        row.connect_selected_notify(move |row| {
            if catalog_combo::is_reloading() {
                return;
            }
            let (Some(p), Some(id)) = (weak.upgrade(), catalog_combo::selected_id(row)) else { return };
            let new = (!id.eq_ignore_ascii_case(&src)).then_some(id);
            rst.set_visible(new.is_some());
            mark_changed(row, new.is_some());
            p.update(|s| {
                let changed = s.user_language != new;
                s.user_language = new;
                changed
            });
        });
        let weak_row = row.downgrade();
        reset.connect_clicked(move |_| {
            if let Some(row) = weak_row.upgrade() {
                catalog_combo::select_id(&row, &source);
            }
        });
        row
    }

    fn title_row(self: &Rc<Self>, s: &Stream, clear_video_title: bool) -> adw::EntryRow {
        // Naslov videa se pri obradi briše (Preferences) — tada je "izvor" prazan naslov
        let source = if s.stream_type == "video" && clear_video_title { String::new() } else { s.source_title() };
        let (row, reset) = title_row("Back to the title from the file");
        set_text_quietly(&row, s.user_title.as_deref().unwrap_or(&source));
        reset.set_visible(s.user_title.is_some());
        mark_changed(&row, s.user_title.is_some());
        if s.stream_type == "video" && clear_video_title {
            row.set_tooltip_text(Some("Video track titles are removed (Preferences › Processing) — a title typed here is kept"));
        }

        let weak = Rc::downgrade(self);
        let (src, rst) = (source.clone(), reset.clone());
        row.connect_changed(move |row| {
            if is_quiet() {
                return;
            }
            let Some(p) = weak.upgrade() else { return };
            let text = row.text().to_string();
            let new = (text != src).then_some(text);
            rst.set_visible(new.is_some());
            mark_changed(row, new.is_some());
            p.update(|s| {
                let changed = s.user_title != new;
                s.user_title = new;
                changed
            });
        });
        let weak_row = row.downgrade();
        reset.connect_clicked(move |_| {
            if let Some(row) = weak_row.upgrade() {
                // Kroz handler: upiše None i sakrije ↶
                row.set_text(&source);
            }
        });
        row
    }

    /// Tekstualni titl sa pogrešnom kodnom stranom (npr. cp1250 umesto UTF-8 —
    /// "Ä" umesto "č"): uključeno = titl se pri obradi pretvara iz izabrane kodne
    /// strane u UTF-8 (ponovno kodiranje titla, ostale trake se kopiraju).
    fn encoding_row(self: &Rc<Self>, s: &Stream) -> adw::ExpanderRow {
        let row = adw::ExpanderRow::new();
        row.set_title("Fix Encoding");
        row.set_show_enable_switch(true);

        let combo = adw::ComboRow::new();
        combo.set_title("Written In");
        catalog_combo::setup(&combo, CatalogKind::SubtitleEncoding);
        if let Some(cs) = s.user_charset.as_deref() {
            catalog_combo::select_id(&combo, cs);
        }
        row.add_row(&combo);

        let describe = {
            let (row, combo) = (row.downgrade(), combo.downgrade());
            move || {
                let (Some(row), Some(combo)) = (row.upgrade(), combo.upgrade()) else { return None };
                let on = row.enables_expansion();
                let cs = catalog_combo::selected_id(&combo);
                row.set_subtitle(&match (&cs, on) {
                    (Some(cs), true) => format!("Converted from {} to UTF-8", crate::catalog::encoding_label(cs)),
                    _ => "Off — the text is copied as is (use when letters show wrong, e.g. \u{201c}Ä\u{201d} instead of \u{201c}č\u{201d})".to_string(),
                });
                Some(on.then_some(cs).flatten())
            }
        };
        row.set_enable_expansion(s.user_charset.is_some());
        row.set_expanded(false);
        describe();

        let apply = {
            let weak = Rc::downgrade(self);
            let describe = describe.clone();
            move || {
                let (Some(p), Some(new)) = (weak.upgrade(), describe()) else { return };
                p.update(|s| {
                    let changed = s.user_charset != new;
                    s.user_charset = new;
                    changed
                });
            }
        };
        let a = apply.clone();
        row.connect_enable_expansion_notify(move |_| a());
        combo.connect_selected_notify(move |_| {
            if !catalog_combo::is_reloading() {
                apply();
            }
        });
        row
    }
}

/// Promenjena vrednost: naslov reda u accent boji (kao "changed" u Recast-u)
fn mark_changed(row: &impl IsA<gtk4::Widget>, on: bool) {
    if on {
        row.add_css_class("changed-row");
    } else {
        row.remove_css_class("changed-row");
    }
}

