// ui/stream_table.rs
//! Lista stream-ova kao `GtkColumnView` (zamena za ListBox + Grid sa ručnim
//! marginama za poravnanje i za stari stream_drag_drop.rs).
//!
//! - Model: `gio::ListStore` sa `StreamItem` (samo indeks stream-a); podaci se
//!   čitaju iz `AppState` pri iscrtavanju. `refresh()` menja SAMO promenjene
//!   pozicije (dodat/uklonjen/premešten stream), a svim stavkama emituje
//!   "changed" — ćelije se ažuriraju u mestu, pa selekcija, fokus i scroll ostaju
//!   (ranije se cela lista pravila iznova posle svakog klika na checkbox).
//! - Kolone: izbor (✕ za eksterne), #, Type, Codec, Language, Title, Default, Forced.
//!   Default/Forced postoje samo za audio i titlove.
//! - Selekcija reda (miš/strelice) → `on_select` (panel izabranog eksternog stream-a)
//! - Redosled: prevlačenje reda (gornja/donja polovina = ispred/iza, linija u
//!   accent boji, auto-scroll kod ivice), Alt+↑/↓, kontekst meni
//! - Space = izaberi/poništi traku, Delete = ukloni eksterni stream

use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use gtk4::{gdk, gio, glib, Label, ListScrollFlags};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::Duration;

use crate::models::{format_language, format_stream_type, AppState, Stream};

const DRAG_PREFIX: &str = "mkv-processor-stream:";
const AUTOSCROLL_EDGE: f64 = 40.0;

// ── StreamItem ─────────────────────────────────────────────────────────────

mod imp {
    use super::*;
    use glib::subclass::Signal;
    use std::sync::OnceLock;

    #[derive(Default)]
    pub struct StreamItem {
        pub index: Cell<usize>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for StreamItem {
        const NAME: &'static str = "MkvStreamItem";
        type Type = super::StreamItem;
    }

    impl ObjectImpl for StreamItem {
        fn signals() -> &'static [Signal] {
            static SIGNALS: OnceLock<Vec<Signal>> = OnceLock::new();
            SIGNALS.get_or_init(|| vec![Signal::builder("changed").build()])
        }
    }
}

glib::wrapper! {
    pub struct StreamItem(ObjectSubclass<imp::StreamItem>);
}

impl StreamItem {
    fn new(index: usize) -> Self {
        let obj: Self = glib::Object::new();
        obj.imp().index.set(index);
        obj
    }

    pub fn index(&self) -> usize {
        self.imp().index.get()
    }
}

// ── StreamTable ────────────────────────────────────────────────────────────

pub struct StreamTable {
    /// Widget za ubacivanje u prozor (ScrolledWindow sa ColumnView-om)
    pub widget: gtk4::ScrolledWindow,
    view: gtk4::ColumnView,
    store: gio::ListStore,
    selection: gtk4::SingleSelection,
    state: RefCell<Option<Rc<RefCell<AppState>>>>,
    /// Objekti po indeksu stream-a (isti objekat posle refresh-a)
    cache: RefCell<HashMap<usize, StreamItem>>,
    /// Ćelije (widget, cell) — za liniju pri prevlačenju i pronalaženje reda
    cells: RefCell<Vec<(glib::WeakRef<gtk4::Widget>, glib::WeakRef<gtk4::ColumnViewCell>)>>,
    refreshing: Cell<bool>,
    on_changed: RefCell<Option<Rc<dyn Fn()>>>,
    on_select: RefCell<Option<Rc<dyn Fn(usize)>>>,
    menu: RefCell<Option<gtk4::PopoverMenu>>,
    menu_target: Cell<Option<usize>>,
    actions: gio::SimpleActionGroup,
    autoscroll_speed: Rc<Cell<f64>>,
    /// Zaključana pozicija skrola dok se panel pojavljuje/nestaje (vidi `reveal`)
    pinned_scroll: Rc<Cell<Option<f64>>>,
    pin_version: Rc<Cell<u32>>,
}

impl StreamTable {
    pub fn new() -> Rc<Self> {
        let store = gio::ListStore::new::<StreamItem>();
        let selection = gtk4::SingleSelection::new(Some(store.clone()));
        selection.set_autoselect(false);
        selection.set_can_unselect(true);

        let view = gtk4::ColumnView::new(Some(selection.clone()));
        view.add_css_class("stream-table");
        view.set_reorderable(false);
        view.set_show_column_separators(false);

        let widget = gtk4::ScrolledWindow::new();
        widget.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        widget.set_vexpand(true);
        widget.set_min_content_height(180);
        widget.set_child(Some(&view));

        let table = Rc::new(Self {
            widget,
            view,
            store,
            selection,
            state: RefCell::new(None),
            cache: RefCell::new(HashMap::new()),
            cells: RefCell::new(Vec::new()),
            refreshing: Cell::new(false),
            on_changed: RefCell::new(None),
            on_select: RefCell::new(None),
            menu: RefCell::new(None),
            menu_target: Cell::new(None),
            actions: gio::SimpleActionGroup::new(),
            autoscroll_speed: Rc::new(Cell::new(0.0)),
            pinned_scroll: Rc::new(Cell::new(None)),
            pin_version: Rc::new(Cell::new(0)),
        });

        table.build_columns();
        table.setup_selection();
        table.setup_actions();
        table.setup_shortcuts();
        table.setup_context_menu();
        table.setup_reorder();
        table.setup_scroll_pin();
        table
    }

    /// Dok je pozicija zaključana, svaki pokušaj GTK-a da je promeni (lista se
    /// skrati/izduži kad se pojavi/nestane panel, pa ListView pomeri skrol da
    /// zadrži kliknuti red) vraća se ODMAH, u istom frejmu — bez trzaja.
    fn setup_scroll_pin(&self) {
        let adj = self.widget.vadjustment();
        let pin = |pinned: &Rc<Cell<Option<f64>>>| {
            let pinned = pinned.clone();
            move |adj: &gtk4::Adjustment| {
                let Some(v) = pinned.get() else { return };
                let target = v.min((adj.upper() - adj.page_size()).max(0.0));
                if (adj.value() - target).abs() > 0.5 {
                    adj.set_value(target);
                }
            }
        };
        adj.connect_value_changed(pin(&self.pinned_scroll));
        adj.connect_changed(pin(&self.pinned_scroll));
    }

    pub fn set_state(&self, state: Rc<RefCell<AppState>>) {
        *self.state.borrow_mut() = Some(state);
    }

    /// Posle svake izmene iz tabele (process dugme, režim, paneli)
    pub fn set_on_changed(&self, f: impl Fn() + 'static) {
        *self.on_changed.borrow_mut() = Some(Rc::new(f));
    }

    /// Korisnik je izabrao red (indeks stream-a)
    pub fn set_on_select(&self, f: impl Fn(usize) + 'static) {
        *self.on_select.borrow_mut() = Some(Rc::new(f));
    }

    fn state(&self) -> Option<Rc<RefCell<AppState>>> {
        self.state.borrow().clone()
    }

    fn changed(&self) {
        let f = self.on_changed.borrow().clone();
        if let Some(f) = f {
            f();
        }
    }

    /// Prazna tabela (nov fajl / Remove file)
    pub fn clear(&self) {
        self.refreshing.set(true);
        self.store.remove_all();
        self.cache.borrow_mut().clear();
        self.refreshing.set(false);
    }

    /// Uskladi tabelu sa AppState: dodaj/ukloni/premesti samo ono što se
    /// promenilo, a sve ćelije ažuriraj u mestu.
    pub fn refresh(&self) {
        let Some(state) = self.state() else { return };
        let (order, selected_external) = match state.try_borrow() {
            Ok(st) => (
                st.get_streams_in_display_order().iter().map(|s| s.index).collect::<Vec<_>>(),
                st.selected_external_index,
            ),
            Err(_) => return,
        };

        self.refreshing.set(true);
        let current: Vec<usize> = (0..self.store.n_items())
            .filter_map(|i| self.store.item(i).and_downcast::<StreamItem>())
            .map(|it| it.index())
            .collect();

        if current != order {
            // Najduži zajednički prefiks/sufiks → splice samo sredine
            let prefix = current.iter().zip(&order).take_while(|(a, b)| a == b).count();
            let suffix = current[prefix..]
                .iter()
                .rev()
                .zip(order[prefix..].iter().rev())
                .take_while(|(a, b)| a == b)
                .count();
            let removed = (current.len() - prefix - suffix) as u32;
            let added: Vec<glib::Object> = order[prefix..order.len() - suffix]
                .iter()
                .map(|&idx| {
                    self.cache
                        .borrow_mut()
                        .entry(idx)
                        .or_insert_with(|| StreamItem::new(idx))
                        .clone()
                        .upcast()
                })
                .collect();
            self.store.splice(prefix as u32, removed, &added);
            self.cache.borrow_mut().retain(|idx, _| order.contains(idx));
        }

        for i in 0..self.store.n_items() {
            if let Some(item) = self.store.item(i) {
                item.emit_by_name::<()>("changed", &[]);
            }
        }

        if let Some(sel) = selected_external {
            if let Some(pos) = order.iter().position(|&i| i == sel) {
                // Bez scroll_to: lista se posle skraćuje (pojavi se panel) i
                // GTK bi zadržao red pri dnu — video na vrhu bi nestao
                if self.selection.selected() != pos as u32 {
                    self.selection.set_selected(pos as u32);
                }
                self.reveal_later(sel);
            }
        }
        self.refreshing.set(false);
    }

    /// Posle layout-a (panel ispod liste je možda upravo prikazan) pomeri listu
    /// najmanje što treba da red bude vidljiv — ako je već vidljiv, ne dira se.
    /// Redovi su iste visine: pozicija se računa iz adjustment-a (widget reda
    /// van vidljivog dela zadržava staru, netačnu poziciju).
    ///
    /// Pozicija skrola se pamti ODMAH: kad se pojavi panel, lista se skrati i GTK
    /// pomeri skrol da zadrži kliknuti red (pa video nestane sa vrha) — vraćamo je.
    pub fn reveal(&self, index: usize) {
        self.reveal_later(index);
    }

    fn reveal_later(&self, index: usize) {
        let Some(pos) = self.position_of(index) else { return };
        let n = self.store.n_items();
        let adj = self.widget.vadjustment();

        // Zaključaj trenutnu poziciju dok se layout ne smiri
        if self.pinned_scroll.get().is_none() {
            self.pinned_scroll.set(Some(adj.value()));
        }
        let version = self.pin_version.get().wrapping_add(1);
        self.pin_version.set(version);
        let (pinned, pin_version) = (self.pinned_scroll.clone(), self.pin_version.clone());

        glib::timeout_add_local_once(Duration::from_millis(150), move || {
            if pin_version.get() != version {
                return; // novi izbor u međuvremenu — on otključava
            }
            pinned.set(None);
            if n == 0 || adj.upper() <= 0.0 {
                return;
            }
            // Pomeri samo ako izabrani red stvarno nije vidljiv
            let row_h = adj.upper() / n as f64;
            let (top, bottom) = (pos as f64 * row_h, (pos + 1) as f64 * row_h);
            if top < adj.value() {
                adj.set_value(top);
            } else if bottom > adj.value() + adj.page_size() {
                adj.set_value(bottom - adj.page_size());
            }
        });
    }

    fn position_of(&self, index: usize) -> Option<u32> {
        (0..self.store.n_items()).find(|&i| {
            self.store.item(i).and_downcast::<StreamItem>().is_some_and(|it| it.index() == index)
        })
    }

    fn selected_index(&self) -> Option<usize> {
        self.selection.selected_item().and_downcast::<StreamItem>().map(|it| it.index())
    }

    // ── Kolone ─────────────────────────────────────────────────────────────

    fn build_columns(self: &Rc<Self>) {
        // Sve kolone se šire ravnomerno (simetrično, kao stara tabela);
        // osnovna širina je minimum, Title ima nešto veću
        self.add_select_column();
        self.add_label_column("Index", 50, |s| s.index.to_string(), |_| None, |_| false);
        self.add_label_column("Type", 70, |s| format_stream_type(&s.stream_type).to_string(), |_| None, |_| false);
        self.add_label_column("Codec", 80, |s| s.codec.clone(), |s| Some(s.codec.clone()), |_| false);
        // Jezik i naslov koje će traka imati u IZLAZU (izmene iz panela su u accent boji)
        self.add_label_column(
            "Language",
            80,
            |s| format_language(&s.output_language()),
            |s| match &s.user_language {
                Some(tag) => Some(format!("{} — changed, the file has {}", tag, s.language.as_deref().unwrap_or("und"))),
                None => s.language.clone(),
            },
            |s| s.user_language.is_some(),
        );
        self.add_label_column(
            "Title",
            120,
            |s| s.output_title(),
            |s| {
                let title = s.output_title();
                match (&s.external_file, s.user_title.is_some() && !s.is_external()) {
                    (Some(file), _) => Some(if title.is_empty() { file.clone() } else { format!("{}\n{}", title, file) }),
                    (None, true) => Some(format!("{} — changed, the file has “{}”", title, s.source_title())),
                    (None, false) => (!title.is_empty()).then_some(title),
                }
            },
            |s| s.user_title.is_some(),
        );
        self.add_radio_column(
            "Default",
            "Default track — one audio and one subtitle",
            |s| matches!(s.stream_type.as_str(), "audio" | "subtitle" | "audio_external" | "srt_external"),
            |s| s.user_default,
            AppState::set_default,
        );
        self.add_radio_column(
            "Forced",
            "Forced subtitle — shown even when subtitles are off (one subtitle)",
            |s| matches!(s.stream_type.as_str(), "subtitle" | "srt_external"),
            |s| s.user_forced,
            AppState::set_forced,
        );

        // Naslovi kolona centrirani kao sadržaj (GTK ih poravnava levo)
        let view = self.view.clone();
        glib::idle_add_local_once(move || center_header_labels(view.upcast_ref()));
    }

    fn add_column(&self, title: &str, width: i32, factory: &gtk4::SignalListItemFactory) {
        let column = gtk4::ColumnViewColumn::new(Some(title), Some(factory.clone()));
        column.set_fixed_width(width);
        // Uske kolone sa kontrolama (Select, Default, Forced) se ne šire
        column.set_expand(!matches!(title, "Select" | "Default" | "Forced"));
        self.view.append_column(&column);
    }

    /// Fabrika ćelije: `setup` pravi widget, `update` ga puni iz stream-a —
    /// poziva se pri bind-u i na svaki "changed" stavke.
    fn factory<W: IsA<gtk4::Widget>>(
        self: &Rc<Self>,
        setup: impl Fn(&Rc<Self>, &gtk4::ColumnViewCell) -> W + 'static,
        update: impl Fn(&W, &Stream) + 'static,
    ) -> gtk4::SignalListItemFactory {
        let factory = gtk4::SignalListItemFactory::new();
        let weak = Rc::downgrade(self);
        factory.connect_setup(move |_, obj| {
            let Some(table) = weak.upgrade() else { return };
            let cell = obj.downcast_ref::<gtk4::ColumnViewCell>().unwrap();
            let widget = setup(&table, cell);
            cell.set_child(Some(&widget));
            table.cells.borrow_mut().push((widget.upcast_ref::<gtk4::Widget>().downgrade(), cell.downgrade()));
        });

        let update = Rc::new(update);
        let weak = Rc::downgrade(self);
        factory.connect_bind(move |_, obj| {
            let Some(table) = weak.upgrade() else { return };
            let cell = obj.downcast_ref::<gtk4::ColumnViewCell>().unwrap();
            let (Some(item), Some(widget)) = (cell.item().and_downcast::<StreamItem>(), cell.child().and_downcast::<W>()) else {
                return;
            };
            let run = {
                let (table, item, widget, update) = (Rc::downgrade(&table), item.clone(), widget.clone(), update.clone());
                move || {
                    let Some(table) = table.upgrade() else { return };
                    let Some(state) = table.state() else { return };
                    let Ok(st) = state.try_borrow() else { return };
                    if let Some(stream) = st.streams.iter().find(|s| s.index == item.index()) {
                        update(&widget, stream);
                    }
                }
            };
            run();
            let id = item.connect_local("changed", false, move |_| {
                run();
                None
            });
            unsafe { widget.set_data("mkv-changed-handler", (item.downgrade(), id)) };
        });

        factory.connect_unbind(|_, obj| {
            let cell = obj.downcast_ref::<gtk4::ColumnViewCell>().unwrap();
            if let Some(widget) = cell.child() {
                let data: Option<(glib::WeakRef<StreamItem>, glib::SignalHandlerId)> =
                    unsafe { widget.steal_data("mkv-changed-handler") };
                if let Some((item, id)) = data {
                    if let Some(item) = item.upgrade() {
                        item.disconnect(id);
                    }
                }
            }
        });
        factory
    }

    fn add_label_column(
        self: &Rc<Self>,
        title: &str,
        width: i32,
        text: fn(&Stream) -> String,
        tooltip: fn(&Stream) -> Option<String>,
        edited: fn(&Stream) -> bool,
    ) {
        let factory = self.factory(
            move |_, _| {
                let label = Label::new(None);
                label.set_xalign(0.5);
                label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                label.set_single_line_mode(true);
                label
            },
            move |label: &Label, s| {
                let t = text(s);
                let empty = t.is_empty();
                label.set_text(if empty { "—" } else { &t });
                if empty {
                    label.add_css_class("dim-label");
                } else {
                    label.remove_css_class("dim-label");
                }
                label.set_tooltip_text(tooltip(s).as_deref());
                // Ručno menjano u panelu trake
                if edited(s) {
                    label.add_css_class("accent");
                } else {
                    label.remove_css_class("accent");
                }
                // Isključene trake su prigušene
                label.set_opacity(if s.selected { 1.0 } else { 0.55 });
            },
        );
        self.add_column(title, width, &factory);
    }

    /// Kolona izbora: checkbox za trake iz fajla, ✕ za dodate (eksterne)
    fn add_select_column(self: &Rc<Self>) {
        let factory = self.factory(
            |table, cell| {
                let stack = gtk4::Stack::new();
                stack.set_halign(gtk4::Align::Center);
                stack.set_valign(gtk4::Align::Center);
                // Visina reda (ranije ju je određivalo ✕ dugme od 24px + ivica) — ✕ je
                // sada veličine checkbox-a, a razmak među redovima ostaje isti
                stack.set_size_request(28, 28);

                let check = gtk4::CheckButton::new();
                check.set_halign(gtk4::Align::Center);
                check.set_valign(gtk4::Align::Center);
                check.set_tooltip_text(Some("Include in output (Space)"));
                let weak = Rc::downgrade(table);
                let cell_weak = cell.downgrade();
                check.connect_toggled(move |cb| {
                    let (Some(t), Some(cell)) = (weak.upgrade(), cell_weak.upgrade()) else { return };
                    if let Some(item) = cell.item().and_downcast::<StreamItem>() {
                        t.set_selected_flag(item.index(), cb.is_active());
                    }
                });

                let remove = gtk4::Button::from_icon_name("window-close-symbolic");
                remove.add_css_class("circular");
                remove.add_css_class("stream-remove-btn");
                remove.set_halign(gtk4::Align::Center);
                remove.set_valign(gtk4::Align::Center);
                remove.set_tooltip_text(Some("Remove (Delete)"));
                let weak = Rc::downgrade(table);
                let cell_weak = cell.downgrade();
                remove.connect_clicked(move |_| {
                    let (Some(t), Some(cell)) = (weak.upgrade(), cell_weak.upgrade()) else { return };
                    if let Some(item) = cell.item().and_downcast::<StreamItem>() {
                        t.remove_external(item.index());
                    }
                });

                stack.add_named(&check, Some("check"));
                stack.add_named(&remove, Some("remove"));
                stack
            },
            |stack: &gtk4::Stack, s| {
                if s.is_external() {
                    stack.set_visible_child_name("remove");
                } else {
                    stack.set_visible_child_name("check");
                    if let Some(check) = stack.child_by_name("check").and_downcast::<gtk4::CheckButton>() {
                        if check.is_active() != s.selected {
                            check.set_active(s.selected);
                        }
                    }
                }
            },
        );
        self.add_column("Select", 56, &factory);
    }

    /// Radio kolona (isključiva): Default (jedan audio + jedan titl) i Forced
    /// (jedan titl). Klik na uključeno dugme ga isključuje.
    fn add_radio_column(
        self: &Rc<Self>,
        title: &'static str,
        tooltip: &'static str,
        applies: fn(&Stream) -> bool,
        get: fn(&Stream) -> bool,
        set: fn(&mut AppState, usize, bool) -> bool,
    ) {
        let factory = self.factory(
            move |table, cell| {
                let radio = gtk4::CheckButton::new();
                radio.set_halign(gtk4::Align::Center);
                radio.set_tooltip_text(Some(tooltip));
                // Grupa sa skrivenim dugmetom → izgled radio dugmeta
                let anchor = gtk4::CheckButton::new();
                radio.set_group(Some(&anchor));
                unsafe { radio.set_data("mkv-radio-anchor", anchor) };

                // Radio u grupi se klikom ne isključuje — ovde da
                let click = gtk4::GestureClick::new();
                click.set_propagation_phase(gtk4::PropagationPhase::Capture);
                click.connect_released(|gesture, _, _, _| {
                    let Some(radio) = gesture.widget().and_downcast::<gtk4::CheckButton>() else { return };
                    if radio.is_active() {
                        gesture.set_state(gtk4::EventSequenceState::Claimed);
                        radio_off(&radio);
                    }
                });
                radio.add_controller(click);

                let weak = Rc::downgrade(table);
                let cell_weak = cell.downgrade();
                radio.connect_toggled(move |rb| {
                    let (Some(t), Some(cell)) = (weak.upgrade(), cell_weak.upgrade()) else { return };
                    let Some(item) = cell.item().and_downcast::<StreamItem>() else { return };
                    t.set_exclusive(item.index(), rb.is_active(), get, set);
                });
                radio
            },
            move |radio: &gtk4::CheckButton, s| {
                radio.set_visible(applies(s));
                radio.set_sensitive(s.selected);
                if radio.is_active() != get(s) {
                    if get(s) {
                        radio.set_active(true);
                    } else {
                        radio_off(radio);
                    }
                }
            },
        );
        // Default uži (manji razmak između radio dugmadi); Forced je poslednja
        // kolona — 60px da naslov ne pređe kraj linije ispod zaglavlja
        self.add_column(title, if title == "Forced" { 60 } else { 50 }, &factory);
    }

    fn set_exclusive(&self, index: usize, on: bool, get: fn(&Stream) -> bool, set: fn(&mut AppState, usize, bool) -> bool) {
        let Some(state) = self.state() else { return };
        let changed = match state.try_borrow_mut() {
            Ok(mut st) => {
                let current = st.streams.iter().find(|s| s.index == index).map(get);
                current.is_some_and(|c| c != on) && set(&mut st, index, on)
            }
            Err(_) => false,
        };
        if changed {
            // I druge trake iste grupe su se možda promenile
            for i in 0..self.store.n_items() {
                if let Some(item) = self.store.item(i) {
                    item.emit_by_name::<()>("changed", &[]);
                }
            }
            self.changed();
        }
    }

    // ── Izmene ─────────────────────────────────────────────────────────────

    /// Izmeni stream; `f` vraća da li je nešto promenjeno
    fn update_stream(&self, index: usize, f: impl FnOnce(&mut Stream) -> bool) {
        let Some(state) = self.state() else { return };
        let changed = match state.try_borrow_mut() {
            Ok(mut st) => st.streams.iter_mut().find(|s| s.index == index).is_some_and(f),
            Err(_) => false,
        };
        if changed {
            if let Some(item) = self.cache.borrow().get(&index).cloned() {
                item.emit_by_name::<()>("changed", &[]);
            }
            self.changed();
        }
    }

    fn set_selected_flag(&self, index: usize, selected: bool) {
        self.update_stream(index, |s| {
            if s.is_external() || s.selected == selected {
                return false;
            }
            s.selected = selected;
            // Isključena traka ne može biti default/forced
            if !selected {
                s.user_default = false;
                s.user_forced = false;
            }
            true
        });
    }

    fn remove_external(&self, index: usize) {
        let Some(state) = self.state() else { return };
        let is_external = state.borrow().streams.iter().any(|s| s.index == index && s.is_external());
        if !is_external {
            return;
        }
        state.borrow_mut().remove_external_stream_by_index(index);
        self.refresh();
        self.changed();
    }

    /// Premesti stream na poziciju `to` (u redosledu prikaza)
    fn move_to(&self, index: usize, to: usize) {
        let Some(state) = self.state() else { return };
        let Some(from) = self.position_of(index) else { return };
        let from = from as usize;
        let n = self.store.n_items() as usize;
        if from == to || to >= n {
            return;
        }
        state.borrow_mut().move_stream_in_display_order(from, to);
        self.refresh();
        self.view.scroll_to(to as u32, None, ListScrollFlags::SELECT | ListScrollFlags::FOCUS, None);
        self.changed();
    }

    // ── Selekcija, akcije, prečice ─────────────────────────────────────────

    fn setup_selection(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.selection.connect_selection_changed(move |_, _, _| {
            let Some(t) = weak.upgrade() else { return };
            if t.refreshing.get() {
                return;
            }
            if let Some(index) = t.selected_index() {
                let f = t.on_select.borrow().clone();
                if let Some(f) = f {
                    f(index);
                }
            }
        });
    }

    /// Meta akcije: stavka iz kontekst menija, inače izabrana
    fn action_target(&self) -> Option<usize> {
        self.menu_target.get().or_else(|| self.selected_index())
    }

    fn setup_actions(self: &Rc<Self>) {
        let add = |name: &str, f: fn(&StreamTable, usize)| {
            let action = gio::SimpleAction::new(name, None);
            let weak = Rc::downgrade(self);
            action.connect_activate(move |_, _| {
                let Some(t) = weak.upgrade() else { return };
                if let Some(index) = t.action_target() {
                    f(&t, index);
                }
                t.menu_target.set(None);
            });
            self.actions.add_action(&action);
        };
        add("toggle", |t, i| {
            let selected = t.state().and_then(|s| s.borrow().streams.iter().find(|x| x.index == i).map(|x| x.selected));
            if let Some(sel) = selected {
                t.set_selected_flag(i, !sel);
            }
        });
        add("remove", |t, i| t.remove_external(i));
        add("move-up", |t, i| {
            if let Some(p) = t.position_of(i).filter(|&p| p > 0) {
                t.move_to(i, p as usize - 1);
            }
        });
        add("move-down", |t, i| {
            if let Some(p) = t.position_of(i) {
                t.move_to(i, p as usize + 1);
            }
        });
        self.widget.insert_action_group("stream", Some(&self.actions));
    }

    fn setup_shortcuts(&self) {
        let controller = gtk4::ShortcutController::new();
        for (trigger, action) in [
            ("space", "stream.toggle"),
            ("Delete|KP_Delete", "stream.remove"),
            ("<Alt>Up", "stream.move-up"),
            ("<Alt>Down", "stream.move-down"),
            ("Menu|<Shift>F10", "stream.menu"),
        ] {
            if let Some(t) = gtk4::ShortcutTrigger::parse_string(trigger) {
                controller.add_shortcut(gtk4::Shortcut::new(Some(t), Some(gtk4::NamedAction::new(action))));
            }
        }
        self.view.add_controller(controller);
    }

    // ── Kontekst meni ─────────────────────────────────────────────────────

    fn setup_context_menu(self: &Rc<Self>) {
        let action = gio::SimpleAction::new("menu", None);
        let weak = Rc::downgrade(self);
        action.connect_activate(move |_, _| {
            let Some(t) = weak.upgrade() else { return };
            if let Some(index) = t.selected_index() {
                let y = t.row_bottom(index).unwrap_or(32.0);
                t.popup_menu(index, 48.0, y);
            }
        });
        self.actions.add_action(&action);

        let gesture = gtk4::GestureClick::new();
        gesture.set_button(gdk::BUTTON_SECONDARY);
        let weak = Rc::downgrade(self);
        gesture.connect_pressed(move |_, _, x, y| {
            let Some(t) = weak.upgrade() else { return };
            let Some(pos) = t.position_at(x, y) else { return };
            let Some(item) = t.store.item(pos).and_downcast::<StreamItem>() else { return };
            t.selection.set_selected(pos);
            let (wx, wy) = t.to_widget_coords(x, y);
            t.popup_menu(item.index(), wx, wy);
        });
        self.view.add_controller(gesture);
    }

    fn to_widget_coords(&self, x: f64, y: f64) -> (f64, f64) {
        self.view
            .compute_point(&self.widget, &gtk4::graphene::Point::new(x as f32, y as f32))
            .map(|p| (p.x() as f64, p.y() as f64))
            .unwrap_or((x, y))
    }

    fn row_bottom(&self, index: usize) -> Option<f64> {
        let pos = self.position_of(index)?;
        self.cells.borrow().iter().find_map(|(w, c)| {
            let (w, c) = (w.upgrade()?, c.upgrade()?);
            (c.position() == pos).then(|| w.compute_bounds(&self.widget).map(|b| (b.y() + b.height()) as f64))?
        })
    }

    fn popup_menu(&self, index: usize, x: f64, y: f64) {
        let Some(state) = self.state() else { return };
        let Some(stream) = state.borrow().streams.iter().find(|s| s.index == index).cloned() else { return };
        let pos = self.position_of(index).unwrap_or(0);
        let n = self.store.n_items();
        self.menu_target.set(Some(index));

        let item = |menu: &gio::Menu, label: &str, action: &str, accel: &str| {
            let it = gio::MenuItem::new(Some(label), Some(action));
            it.set_attribute_value("accel", Some(&accel.to_variant()));
            menu.append_item(&it);
        };
        let model = gio::Menu::new();
        let order = gio::Menu::new();
        item(&order, "Move Up", "stream.move-up", "<Alt>Up");
        item(&order, "Move Down", "stream.move-down", "<Alt>Down");
        model.append_section(None, &order);
        let main = gio::Menu::new();
        if stream.is_external() {
            item(&main, "Remove", "stream.remove", "Delete");
        } else {
            item(&main, if stream.selected { "Exclude" } else { "Include" }, "stream.toggle", "space");
        }
        model.append_section(None, &main);

        let set = |name: &str, on: bool| {
            if let Some(a) = self.actions.lookup_action(name).and_downcast::<gio::SimpleAction>() {
                a.set_enabled(on);
            }
        };
        set("move-up", pos > 0);
        set("move-down", pos + 1 < n);

        if let Some(old) = self.menu.take() {
            old.unparent();
        }
        let menu = gtk4::PopoverMenu::from_model(Some(&model));
        menu.set_has_arrow(false);
        menu.set_halign(gtk4::Align::Start);
        menu.set_parent(&self.widget);
        menu.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        let actions = self.actions.clone();
        let view = self.view.clone();
        menu.connect_closed(move |m| {
            let m = m.clone();
            let (actions, view) = (actions.clone(), view.clone());
            glib::idle_add_local_once(move || {
                if m.parent().is_some() && !m.is_visible() {
                    m.unparent();
                }
                for name in ["move-up", "move-down"] {
                    if let Some(a) = actions.lookup_action(name).and_downcast::<gio::SimpleAction>() {
                        a.set_enabled(true);
                    }
                }
                // Fokus nazad u tabelu (ne na ScrolledWindow)
                let focus = view.root().and_then(|r| r.focus());
                if focus.is_none() || focus.as_ref().is_some_and(|f| f.is::<gtk4::ScrolledWindow>()) {
                    view.grab_focus();
                }
            });
        });
        // popup() u idle-u: odmah posle pravljenja GTK izmeri premalu visinu (vidi file_browser)
        let weak = menu.downgrade();
        glib::idle_add_local_once(move || {
            if let Some(m) = weak.upgrade() {
                if m.parent().is_some() {
                    m.popup();
                }
            }
        });
        *self.menu.borrow_mut() = Some(menu);
    }

    // ── Prevlačenje (redosled) ────────────────────────────────────────────

    /// Pozicija reda ispod tačke (koordinate ColumnView-a)
    fn position_at(&self, x: f64, y: f64) -> Option<u32> {
        let mut w = self.view.pick(x, y, gtk4::PickFlags::DEFAULT);
        let cells = self.cells.borrow();
        while let Some(widget) = w {
            if let Some(cell) = cells
                .iter()
                .find(|(cw, _)| cw.upgrade().as_ref() == Some(&widget))
                .and_then(|(_, c)| c.upgrade())
            {
                let pos = cell.position();
                return (pos != gtk4::INVALID_LIST_POSITION).then_some(pos);
            }
            if widget == *self.view.upcast_ref::<gtk4::Widget>() {
                return None;
            }
            w = widget.parent();
        }
        None
    }

    /// Linija ispred/iza reda `pos` (None = ukloni)
    fn show_drop_line(&self, target: Option<(u32, bool)>) {
        for (w, c) in self.cells.borrow().iter() {
            let (Some(w), Some(c)) = (w.upgrade(), c.upgrade()) else { continue };
            // Klasa na ćeliji (roditelj našeg widget-a) — linija preko cele širine kolone
            let w = w.parent().unwrap_or(w);
            w.remove_css_class("stream-drop-before");
            w.remove_css_class("stream-drop-after");
            if let Some((pos, after)) = target {
                if c.position() == pos {
                    w.add_css_class(if after { "stream-drop-after" } else { "stream-drop-before" });
                }
            }
        }
    }

    /// (pozicija, iza) za tačku iznad reda
    fn drop_target_at(&self, x: f64, y: f64) -> Option<(u32, bool)> {
        let pos = self.position_at(x, y)?;
        let bounds = self.cells.borrow().iter().find_map(|(w, c)| {
            let (w, c) = (w.upgrade()?, c.upgrade()?);
            (c.position() == pos).then(|| w.compute_bounds(&self.view))?
        })?;
        Some((pos, y > (bounds.y() + bounds.height() / 2.0) as f64))
    }

    fn setup_reorder(self: &Rc<Self>) {
        let drag = gtk4::DragSource::new();
        drag.set_actions(gdk::DragAction::MOVE);
        let weak = Rc::downgrade(self);
        drag.connect_prepare(move |_, x, y| {
            let t = weak.upgrade()?;
            let pos = t.position_at(x, y)?;
            let item = t.store.item(pos).and_downcast::<StreamItem>()?;
            Some(gdk::ContentProvider::for_value(&format!("{}{}", DRAG_PREFIX, item.index()).to_value()))
        });
        let weak = Rc::downgrade(self);
        drag.connect_drag_begin(move |source, drag| {
            let Some(t) = weak.upgrade() else { return };
            let Some(index) = t.dragged_index_hint(source) else { return };
            if let Some(state) = t.state() {
                if let Some(s) = state.borrow().streams.iter().find(|s| s.index == index) {
                    let label = Label::new(Some(&format!(
                        "{} · {} · {}",
                        format_stream_type(&s.stream_type),
                        format_language(s.language.as_deref().unwrap_or("und")),
                        s.title.clone().unwrap_or_else(|| s.codec.clone())
                    )));
                    label.add_css_class("stream-drag-icon");
                    gtk4::DragIcon::for_drag(drag).set_child(Some(&label));
                }
            }
        });
        self.view.add_controller(drag);

        let drop = gtk4::DropTarget::new(String::static_type(), gdk::DragAction::MOVE);
        let weak = Rc::downgrade(self);
        drop.connect_motion(move |_, x, y| {
            let Some(t) = weak.upgrade() else { return gdk::DragAction::empty() };
            t.show_drop_line(t.drop_target_at(x, y));
            gdk::DragAction::MOVE
        });
        let weak = Rc::downgrade(self);
        drop.connect_leave(move |_| {
            if let Some(t) = weak.upgrade() {
                t.show_drop_line(None);
            }
        });
        let weak = Rc::downgrade(self);
        drop.connect_drop(move |_, value, x, y| {
            let Some(t) = weak.upgrade() else { return false };
            t.show_drop_line(None);
            let Some(index) = value
                .get::<String>()
                .ok()
                .and_then(|v| v.strip_prefix(DRAG_PREFIX).and_then(|n| n.parse::<usize>().ok()))
            else {
                return false;
            };
            let (Some((pos, after)), Some(from)) = (t.drop_target_at(x, y), t.position_of(index)) else { return false };
            // Odredište u listi BEZ prevučene stavke
            let mut to = pos as usize + usize::from(after);
            if (from as usize) < to {
                to -= 1;
            }
            // Posle idle-a: drop handler je usred obrade događaja tabele
            let weak = Rc::downgrade(&t);
            glib::idle_add_local_once(move || {
                if let Some(t) = weak.upgrade() {
                    t.move_to(index, to);
                }
            });
            true
        });
        self.view.add_controller(drop);

        self.setup_autoscroll();
    }

    /// Indeks stream-a koji se prevlači (iz sadržaja drag-a)
    fn dragged_index_hint(&self, source: &gtk4::DragSource) -> Option<usize> {
        let content = source.content()?;
        let value = content.value(String::static_type()).ok()?;
        value.get::<String>().ok()?.strip_prefix(DRAG_PREFIX)?.parse().ok()
    }

    /// Tokom prevlačenja blizu gornje/donje ivice lista se skroluje
    fn setup_autoscroll(self: &Rc<Self>) {
        let motion = gtk4::DropControllerMotion::new();
        let speed = self.autoscroll_speed.clone();
        let scroll = self.widget.clone();
        motion.connect_motion(move |_, _, y| {
            let h = scroll.height() as f64;
            let v = if y < AUTOSCROLL_EDGE {
                -(AUTOSCROLL_EDGE - y) / 2.0
            } else if y > h - AUTOSCROLL_EDGE {
                (y - (h - AUTOSCROLL_EDGE)) / 2.0
            } else {
                0.0
            };
            speed.set(v);
        });
        let speed = self.autoscroll_speed.clone();
        motion.connect_leave(move |_| speed.set(0.0));
        self.widget.add_controller(motion);

        let speed = self.autoscroll_speed.clone();
        let adj = self.widget.vadjustment();
        let weak: Weak<Self> = Rc::downgrade(self);
        glib::timeout_add_local(Duration::from_millis(16), move || {
            if weak.upgrade().is_none() {
                return glib::ControlFlow::Break;
            }
            let v = speed.get();
            if v != 0.0 {
                adj.set_value((adj.value() + v).clamp(adj.lower(), adj.upper() - adj.page_size()));
            }
            glib::ControlFlow::Continue
        });
    }
}

/// Naslovi kolona (labele u zaglavlju ColumnView-a) centrirani
fn center_header_labels(w: &gtk4::Widget) {
    if let Some(label) = w.downcast_ref::<Label>() {
        label.set_xalign(0.5);
        label.set_hexpand(true);
        return;
    }
    // Samo zaglavlje — ne ćelije (one su u listview-u)
    if w.css_name() == "listview" {
        return;
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        center_header_labels(&c);
        child = c.next_sibling();
    }
}

/// Isključi radio dugme iz grupe: aktiviraj skriveni "anchor" iste grupe
fn radio_off(radio: &gtk4::CheckButton) {
    radio.set_active(false);
    if radio.is_active() {
        let anchor: Option<std::ptr::NonNull<gtk4::CheckButton>> = unsafe { radio.data("mkv-radio-anchor") };
        if let Some(anchor) = anchor {
            unsafe { anchor.as_ref().set_active(true) };
        }
    }
}
