// prefs_lists.rs — Preferences lista sa redosledom (jezici, encoding-i).
//
// GNOME obrazac (kao Settings › Region & Language):
//   - PreferencesGroup sa "Add" dugmetom u zaglavlju
//   - boxed-list redova: ručka za prevlačenje, naziv + ID, "Default" oznaka na
//     prvom, meni (Make Default / Move Up / Move Down / Remove)
//   - "Add" otvara podstranicu u samom Preferences dijalogu sa pretragom kroz
//     ceo katalog (+ proizvoljan BCP 47 tag za jezike)
//
// Svaka izmena se odmah snima (settings.json). Redosled = redosled u
// padajućem meniju glavnog prozora; prva stavka = podrazumevana.

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use gtk4::{Align, Box as GtkBox, Button, DragIcon, DragSource, DropTarget, Image, Label, ListBox,
    MenuButton, Orientation, PolicyType, ScrolledWindow, SearchBar, SearchEntry, SelectionMode};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use crate::catalog;
use crate::ui::catalog_combo::CatalogKind;

/// Maksimalna visina liste pre nego što pređe na scroll (~5.5 redova — vidi se
/// da ima još). Ograničava i rast Preferences dijaloga.
const MAX_LIST_HEIGHT: i32 = 300;
/// Lista nikad ne prikazuje manje od ovoliko redova (ako ih ima)
const MIN_VISIBLE_ROWS: usize = 3;
const ROW_HEIGHT_FALLBACK: i32 = 56;
/// Zona uz gornju/donju ivicu u kojoj prevlačenje skroluje listu
const AUTOSCROLL_EDGE: f64 = 48.0;

struct SortableList {
    kind: CatalogKind,
    list: ListBox,
    scroller: ScrolledWindow,
    ids: RefCell<Vec<String>>,
    /// Posle dodavanja: skroluj do nove stavke na dnu
    scroll_to_end: Cell<bool>,
}

impl SortableList {
    fn texts(&self) -> (&'static str, &'static str, &'static str) {
        // (naslov Add stranice, placeholder pretrage, imenica za tooltip)
        match self.kind {
            CatalogKind::SubtitleEncoding => ("Add Encoding", "Search encodings", "encoding"),
            _ => ("Add Language", "Search languages or type a BCP 47 tag", "language"),
        }
    }

    /// Izmeni listu, snimi i (odloženo) ponovo iscrtaj.
    /// Odloženo jer se poziva iz handlera reda koji će rebuild uništiti
    /// (drop target, akcija iz popover menija).
    fn mutate(self: &Rc<Self>, f: impl FnOnce(&mut Vec<String>)) {
        {
            let mut ids = self.ids.borrow_mut();
            f(&mut ids);
            self.kind.save_ids(&ids);
        }
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            if let Some(me) = weak.upgrade() {
                me.rebuild();
            }
        });
    }

    fn move_item(self: &Rc<Self>, from: usize, to: usize) {
        self.mutate(|ids| {
            if from < ids.len() && to < ids.len() && from != to {
                let item = ids.remove(from);
                ids.insert(to, item);
            }
        });
    }

    fn remove_item(self: &Rc<Self>, index: usize) {
        self.mutate(|ids| {
            // Liste sa redosledom moraju imati bar jednu stavku (podrazumevanu)
            let min = if self.kind.ordered() { 1 } else { 0 };
            if ids.len() > min && index < ids.len() {
                ids.remove(index);
            }
        });
    }

    fn add_item(self: &Rc<Self>, id: String) {
        self.scroll_to_end.set(true);
        self.mutate(|ids| {
            if !ids.iter().any(|x| x.eq_ignore_ascii_case(&id)) {
                ids.push(id);
            }
        });
    }

    fn rebuild(self: &Rc<Self>) {
        // Zapamti poziciju scroll-a — remove/move ne sme da vrati listu na vrh
        let saved_scroll = self.scroller.vadjustment().value();

        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        let ids = self.ids.borrow().clone();
        let n = ids.len();
        for (i, id) in ids.iter().enumerate() {
            self.list.append(&self.make_row(i, id, n));
        }

        // Minimum 3 reda (ili koliko ih ima) — lista nikad ne pada na jedan red
        self.update_min_height();

        // Pozicija se postavlja i odmah i posle layout-a (nova visina liste,
        // pa i granice adjustment-a, poznate su tek tada)
        let scroll_to_end = self.scroll_to_end.replace(false);
        let restore = move |adj: &gtk4::Adjustment| {
            let max = (adj.upper() - adj.page_size()).max(adj.lower());
            adj.set_value(if scroll_to_end { max } else { saved_scroll.min(max) });
        };
        restore(&self.scroller.vadjustment());
        let scroller = self.scroller.clone();
        glib::idle_add_local_once(move || restore(&scroller.vadjustment()));
    }

    fn update_min_height(&self) {
        let mut height = 0;
        let mut row = self.list.first_child();
        let mut shown = 0;
        while let Some(r) = row {
            if shown == MIN_VISIBLE_ROWS {
                break;
            }
            let (_, natural, _, _) = r.measure(Orientation::Vertical, -1);
            height += if natural > 0 { natural } else { ROW_HEIGHT_FALLBACK };
            shown += 1;
            row = r.next_sibling();
        }
        // Prazna lista: placeholder određuje visinu
        self.scroller.set_min_content_height(if shown == 0 { -1 } else { height.min(MAX_LIST_HEIGHT) });
    }

    /// Auto-scroll tokom prevlačenja: dok je kursor uz ivicu, timer pomera listu
    fn attach_autoscroll(&self) {
        let direction = Rc::new(Cell::new(0.0f64)); // px po tick-u, 0 = stoji
        let ticking = Rc::new(Cell::new(false));

        let motion = gtk4::DropControllerMotion::new();
        {
            let direction = direction.clone();
            let ticking = ticking.clone();
            let scroller = self.scroller.clone();
            motion.connect_motion(move |_, _, y| {
                let h = scroller.height() as f64;
                let speed = if y < AUTOSCROLL_EDGE {
                    -(AUTOSCROLL_EDGE - y) / 4.0
                } else if y > h - AUTOSCROLL_EDGE {
                    (y - (h - AUTOSCROLL_EDGE)) / 4.0
                } else {
                    0.0
                };
                direction.set(speed);
                if speed != 0.0 && !ticking.get() {
                    ticking.set(true);
                    let direction = direction.clone();
                    let ticking = ticking.clone();
                    let scroller = scroller.clone();
                    glib::timeout_add_local(std::time::Duration::from_millis(16), move || {
                        let d = direction.get();
                        if d == 0.0 {
                            ticking.set(false);
                            return glib::ControlFlow::Break;
                        }
                        let adj = scroller.vadjustment();
                        adj.set_value((adj.value() + d).clamp(adj.lower(), adj.upper() - adj.page_size()));
                        glib::ControlFlow::Continue
                    });
                }
            });
        }
        {
            let direction = direction.clone();
            motion.connect_leave(move |_| direction.set(0.0));
        }
        motion.connect_drop_notify(move |m| {
            if !m.is_pointer() {
                direction.set(0.0);
            }
        });
        self.scroller.add_controller(motion);
    }

    fn make_row(self: &Rc<Self>, index: usize, id: &str, count: usize) -> adw::ActionRow {
        let row = adw::ActionRow::builder()
            .title(self.kind.row_title(id))
            .subtitle(id)
            .use_markup(false)
            .build();

        // Lista bez redosleda: samo dugme za uklanjanje
        if !self.kind.ordered() {
            let remove = Button::builder()
                .icon_name("user-trash-symbolic")
                .tooltip_text("Remove")
                .valign(Align::Center)
                .css_classes(["flat"])
                .build();
            let weak = Rc::downgrade(self);
            remove.connect_clicked(move |_| {
                if let Some(me) = weak.upgrade() {
                    me.remove_item(index);
                }
            });
            row.add_suffix(&remove);
            self.scroll_to_keyboard_focus(&row);
            return row;
        }

        let handle = Image::from_icon_name("list-drag-handle-symbolic");
        handle.add_css_class("dim-label");
        handle.set_tooltip_text(Some("Drag to reorder"));
        row.add_prefix(&handle);

        if index == 0 {
            let badge = Label::new(Some("Default"));
            badge.add_css_class("default-badge");
            badge.set_valign(Align::Center);
            badge.set_tooltip_text(Some("Selected automatically for new streams"));
            row.add_suffix(&badge);
        }

        row.add_suffix(&self.make_menu_button(&row, index, count));
        self.attach_dnd(&row, index);
        self.scroll_to_keyboard_focus(&row);
        row
    }

    /// Tab/strelice do reda van vidljivog dela → skroluj da se vidi.
    /// Samo kad je fokus vidljiv (tastatura) — programski fokus posle klika mišem
    /// ne sme da pomera listu.
    fn scroll_to_keyboard_focus(&self, row: &adw::ActionRow) {
        let focus = gtk4::EventControllerFocus::new();
        let row_weak = row.downgrade();
        let list = self.list.clone();
        let scroller = self.scroller.clone();
        focus.connect_enter(move |_| {
            let Some(row) = row_weak.upgrade() else { return };
            let keyboard = row
                .root()
                .and_downcast::<gtk4::Window>()
                .map(|w| w.gets_focus_visible())
                .unwrap_or(false);
            if !keyboard {
                return;
            }
            let Some(top) = row.compute_point(&list, &gtk4::graphene::Point::new(0.0, 0.0)) else { return };
            let (top, bottom) = (top.y() as f64, top.y() as f64 + row.height() as f64);
            let adj = scroller.vadjustment();
            if top < adj.value() {
                adj.set_value(top);
            } else if bottom > adj.value() + adj.page_size() {
                adj.set_value(bottom - adj.page_size());
            }
        });
        row.add_controller(focus);
    }

    fn make_menu_button(self: &Rc<Self>, row: &adw::ActionRow, index: usize, count: usize) -> MenuButton {
        let actions = gio::SimpleActionGroup::new();
        let add_action = |name: &str, enabled: bool, f: Box<dyn Fn(&Rc<SortableList>)>| {
            let action = gio::SimpleAction::new(name, None);
            action.set_enabled(enabled);
            let weak: Weak<SortableList> = Rc::downgrade(self);
            action.connect_activate(move |_, _| {
                if let Some(me) = weak.upgrade() {
                    f(&me);
                }
            });
            actions.add_action(&action);
        };
        add_action("make-default", index > 0, Box::new(move |me| me.move_item(index, 0)));
        add_action("move-up", index > 0, Box::new(move |me| me.move_item(index, index - 1)));
        add_action("move-down", index + 1 < count, Box::new(move |me| me.move_item(index, index + 1)));
        add_action("remove", count > 1, Box::new(move |me| me.remove_item(index)));
        row.insert_action_group("row", Some(&actions));

        let menu = gio::Menu::new();
        let order = gio::Menu::new();
        order.append(Some("Make Default"), Some("row.make-default"));
        order.append(Some("Move Up"), Some("row.move-up"));
        order.append(Some("Move Down"), Some("row.move-down"));
        menu.append_section(None, &order);
        let danger = gio::Menu::new();
        danger.append(Some("Remove"), Some("row.remove"));
        menu.append_section(None, &danger);

        MenuButton::builder()
            .icon_name("view-more-symbolic")
            .menu_model(&menu)
            .valign(Align::Center)
            .tooltip_text("More")
            .css_classes(["flat"])
            .build()
    }

    fn attach_dnd(self: &Rc<Self>, row: &adw::ActionRow, index: usize) {
        // ── Source ──
        let source = DragSource::new();
        source.set_actions(gdk::DragAction::MOVE);
        let hotspot = Rc::new(Cell::new((0.0f64, 0.0f64)));
        {
            let hotspot = hotspot.clone();
            source.connect_prepare(move |_, x, y| {
                hotspot.set((x, y));
                Some(gdk::ContentProvider::for_value(&(index as u32).to_value()))
            });
        }
        {
            let row_weak = row.downgrade();
            source.connect_drag_begin(move |_, drag| {
                let Some(row) = row_weak.upgrade() else { return };
                // Pregled koji "visi" na kursoru: kopija reda u boxed-list kartici
                let preview_list = ListBox::new();
                preview_list.add_css_class("boxed-list");
                preview_list.set_size_request(row.width(), -1);
                let preview = adw::ActionRow::builder()
                    .title(row.title())
                    .subtitle(row.subtitle().unwrap_or_default())
                    .use_markup(false)
                    .build();
                preview.add_prefix(&Image::from_icon_name("list-drag-handle-symbolic"));
                preview_list.append(&preview);

                if let Ok(icon) = DragIcon::for_drag(drag).downcast::<DragIcon>() {
                    icon.set_child(Some(&preview_list));
                }
                let (x, y) = hotspot.get();
                drag.set_hotspot(x as i32, y as i32);
                row.add_css_class("drag-source-row");
            });
        }
        {
            let row_weak = row.downgrade();
            source.connect_drag_end(move |_, _, _| {
                if let Some(row) = row_weak.upgrade() {
                    row.remove_css_class("drag-source-row");
                }
            });
        }
        row.add_controller(source);

        // ── Target: gornja polovina = ispred, donja = iza ──
        let target = DropTarget::new(u32::static_type(), gdk::DragAction::MOVE);
        {
            let row_weak = row.downgrade();
            target.connect_motion(move |_, _, y| {
                if let Some(row) = row_weak.upgrade() {
                    let top = y < row.height() as f64 / 2.0;
                    row.remove_css_class(if top { "drop-after" } else { "drop-before" });
                    row.add_css_class(if top { "drop-before" } else { "drop-after" });
                }
                gdk::DragAction::MOVE
            });
        }
        {
            let row_weak = row.downgrade();
            target.connect_leave(move |_| {
                if let Some(row) = row_weak.upgrade() {
                    row.remove_css_class("drop-before");
                    row.remove_css_class("drop-after");
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            let row_weak = row.downgrade();
            target.connect_drop(move |_, value, _, y| {
                let (Some(me), Some(row), Ok(from)) = (weak.upgrade(), row_weak.upgrade(), value.get::<u32>())
                else {
                    return false;
                };
                let from = from as usize;
                let after = y >= row.height() as f64 / 2.0;
                let mut to = if after { index + 1 } else { index };
                if from < to {
                    to -= 1;
                }
                me.move_item(from, to);
                true
            });
        }
        row.add_controller(target);
    }

    /// Podstranica "Add …" sa pretragom
    fn open_add_page(self: &Rc<Self>, prefs: &adw::PreferencesDialog) {
        let (title, placeholder, _) = self.texts();
        let kind = self.kind;
        let active = self.ids.borrow().clone();
        let is_active = |id: &str| active.iter().any(|a| a.eq_ignore_ascii_case(id));

        let entry = SearchEntry::builder().placeholder_text(placeholder).hexpand(true).build();
        let search_bar = SearchBar::builder().search_mode_enabled(true).show_close_button(false).build();
        let clamp_entry = adw::Clamp::builder().maximum_size(560).child(&entry).build();
        search_bar.set_child(Some(&clamp_entry));
        search_bar.connect_entry(&entry);

        let list = ListBox::new();
        list.set_selection_mode(SelectionMode::None);
        list.add_css_class("boxed-list");
        list.set_valign(Align::Start);

        let page = adw::NavigationPage::builder().title(title).tag("add-item").build();
        let weak_prefs = prefs.downgrade();
        let weak_me = Rc::downgrade(self);
        let pick = Rc::new(move |id: String| {
            if let Some(me) = weak_me.upgrade() {
                me.add_item(id);
            }
            if let Some(p) = weak_prefs.upgrade() {
                p.pop_subpage();
            }
        });

        // Red za proizvoljan BCP 47 tag (samo jezici) — vidljiv kad unos nije u katalogu
        let custom_row = adw::ActionRow::builder().activatable(true).use_markup(false).visible(false).build();
        custom_row.add_prefix(&Image::from_icon_name("list-add-symbolic"));
        let custom_tag: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        {
            let pick = pick.clone();
            let custom_tag = custom_tag.clone();
            custom_row.connect_activated(move |_| {
                if let Some(tag) = custom_tag.borrow().clone() {
                    pick(tag);
                }
            });
        }
        list.append(&custom_row);

        // Svi iz kataloga koji još nisu aktivni
        let mut rows: Vec<(adw::ActionRow, String, String)> = Vec::new();
        // Sortirano po nazivu — varijante ("Serbian (Latin)") stoje uz osnovni jezik
        let mut candidates: Vec<String> = kind.all_ids().into_iter().filter(|id| !is_active(id)).collect();
        candidates.sort_by_key(|id| kind.row_title(id).to_lowercase());
        for id in candidates {
            let row = adw::ActionRow::builder()
                .title(kind.row_title(&id))
                .subtitle(id.as_str())
                .use_markup(false)
                .activatable(true)
                .build();
            let pick = pick.clone();
            let id_for_click = id.clone();
            row.connect_activated(move |_| pick(id_for_click.clone()));
            list.append(&row);
            rows.push((row, kind.search_haystack(&id), id));
        }
        let rows = Rc::new(rows);

        let scrolled = ScrolledWindow::builder()
            .hscrollbar_policy(PolicyType::Never)
            .vexpand(true)
            .child(
                &adw::Clamp::builder()
                    .maximum_size(560)
                    .margin_top(12)
                    .margin_bottom(24)
                    .margin_start(12)
                    .margin_end(12)
                    .child(&list)
                    .build(),
            )
            .build();

        let empty = adw::StatusPage::builder()
            .icon_name("edit-find-symbolic")
            .title("No Results")
            .description(if kind.is_language() {
                "Try a different name, or type a BCP 47 tag such as sr-Latn"
            } else {
                "Try a different name"
            })
            .vexpand(true)
            .build();

        let stack = gtk4::Stack::new();
        stack.add_named(&scrolled, Some("list"));
        stack.add_named(&empty, Some("empty"));

        // Filtriranje
        {
            let rows = rows.clone();
            let custom_row = custom_row.clone();
            let custom_tag = custom_tag.clone();
            let stack = stack.clone();
            let active = active.clone();
            entry.connect_search_changed(move |e| {
                let query = e.text().trim().to_lowercase();
                let mut visible = 0;
                for (row, haystack, _) in rows.iter() {
                    let show = query.is_empty() || query.split_whitespace().all(|w| haystack.contains(w));
                    row.set_visible(show);
                    if show {
                        visible += 1;
                    }
                }

                // Proizvoljan tag: validan BCP 47, nije u katalogu i nije već aktivan
                let custom = if kind.is_language() {
                    catalog::canonicalize_tag(e.text().trim())
                        .filter(|t| catalog::find_language(t).is_none())
                        .filter(|t| !active.iter().any(|a| a.eq_ignore_ascii_case(t)))
                } else {
                    None
                };
                match &custom {
                    Some(tag) => {
                        custom_row.set_title(&format!("Use custom tag “{}”", tag));
                        custom_row.set_subtitle(&catalog::language_name(tag));
                        custom_row.set_visible(true);
                        visible += 1;
                    }
                    None => custom_row.set_visible(false),
                }
                *custom_tag.borrow_mut() = custom;

                stack.set_visible_child_name(if visible > 0 { "list" } else { "empty" });
            });
        }

        // Enter → prvi vidljivi rezultat
        {
            let rows = rows.clone();
            let custom_row = custom_row.clone();
            let custom_tag = custom_tag.clone();
            let pick = pick.clone();
            entry.connect_activate(move |_| {
                if custom_row.is_visible() {
                    if let Some(tag) = custom_tag.borrow().clone() {
                        pick(tag);
                        return;
                    }
                }
                if let Some((_, _, id)) = rows.iter().find(|(r, _, _)| r.is_visible()) {
                    pick(id.clone());
                }
            });
        }

        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&adw::HeaderBar::new());
        toolbar.add_top_bar(&search_bar);
        toolbar.set_content(Some(&stack));
        page.set_child(Some(&toolbar));
        search_bar.set_key_capture_widget(Some(&page));

        prefs.push_subpage(&page);
        entry.grab_focus();
    }
}

/// Grupa sa listom koja se sortira + "Add" dugme u zaglavlju
pub fn create_sortable_group(
    prefs: &adw::PreferencesDialog,
    kind: CatalogKind,
    title: &str,
    description: &str,
) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::new();
    group.set_title(title);
    group.set_description(Some(description));

    let list = ListBox::new();
    list.set_selection_mode(SelectionMode::None);
    list.add_css_class("boxed-list");
    list.add_css_class("sortable-list");
    if !kind.ordered() {
        let empty = Label::new(Some("None — no tracks are selected by language"));
        empty.add_css_class("dim-label");
        empty.set_margin_top(14);
        empty.set_margin_bottom(14);
        list.set_placeholder(Some(&empty));
    }

    // Kartica = scroller (zaobljen, sa senkom); lista unutra skroluje kad
    // pređe MAX_LIST_HEIGHT. Kratka lista zauzima samo koliko joj treba.
    let scroller = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .max_content_height(MAX_LIST_HEIGHT)
        .propagate_natural_height(true)
        .child(&list)
        .build();
    scroller.add_css_class("card");
    scroller.add_css_class("sortable-scroller");
    scroller.set_overflow(gtk4::Overflow::Hidden);
    // Bez GTK-ovog automatskog skrolovanja do fokusa (i Viewport i ListBox ga
    // rade): posle brisanja iz ⋮ menija popover vraća fokus na obrisano dugme,
    // fokus padne na prvi red i lista bi skočila na vrh. Skrolovanje do reda
    // fokusiranog TASTATUROM radi `scroll_to_keyboard_focus()` u make_row.
    if let Some(viewport) = scroller.child().and_downcast::<gtk4::Viewport>() {
        viewport.set_scroll_to_focus(false);
    }
    list.set_adjustment(None::<&gtk4::Adjustment>);
    group.add(&scroller);

    let model = Rc::new(SortableList {
        kind,
        list,
        scroller,
        ids: RefCell::new(kind.configured_ids()),
        scroll_to_end: Cell::new(false),
    });
    if kind.ordered() {
        model.attach_autoscroll();
    }
    model.rebuild();

    let (_, _, noun) = model.texts();
    let add_button = Button::builder()
        .child(&adw::ButtonContent::builder().icon_name("list-add-symbolic").label("Add").build())
        .tooltip_text(format!("Add {}", noun))
        .valign(Align::Center)
        .css_classes(["flat"])
        .build();
    {
        let weak_prefs = prefs.downgrade();
        // Grupa drži model živim (preko closure-a), redovi ga drže samo slabo
        let model = model.clone();
        add_button.connect_clicked(move |_| {
            if let Some(prefs) = weak_prefs.upgrade() {
                model.open_add_page(&prefs);
            }
        });
    }
    let header = GtkBox::new(Orientation::Horizontal, 0);
    header.append(&add_button);
    group.set_header_suffix(Some(&header));

    group
}
