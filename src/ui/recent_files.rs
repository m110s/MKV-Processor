//! Recent popover-i: video (dugme "Recent" u zaglavlju) i titlovi (▾ pored SRT
//! dugmeta). Oba čitaju `recent_files.json`, svaki prikazuje svoju vrstu fajla.
//!
//! - ceo red je aktivan (klik / Enter); ✕ uklanja iz liste
//! - pretraga: sve reči upita, Enter otvara prvi rezultat, ↓ prelazi na listu
//! - fajl koji više ne postoji (obrisan, odmontiran disk) ostaje u listi
//!   prigušen sa "File not found" — ne može da se otvori, može da se ukloni
//! - "Clear" briše samo svoju vrstu

use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, Image, Label, ListBox, ListBoxRow, Orientation, PolicyType, Popover,
    PositionType, ScrolledWindow, SearchEntry, SelectionMode,
};
use libadwaita as adw;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use crate::app::{config::ConfigManager, MkvProcessorApp};
use crate::models::RecentFile;
use crate::utils::file_types::FileKind;

struct RecentConfig {
    kind: FileKind,
    search_placeholder: &'static str,
    empty_text: &'static str,
    no_match_text: &'static str,
    clear_label: &'static str,
    icon: &'static str,
    open: fn(&Rc<RefCell<MkvProcessorApp>>, String),
}

const VIDEO: RecentConfig = RecentConfig {
    kind: FileKind::Video,
    search_placeholder: "Search videos",
    empty_text: "No recent videos",
    no_match_text: "No videos match your search",
    clear_label: "Clear Recent Videos",
    icon: "video-x-generic-symbolic",
    open: |app, path| app.borrow_mut().load_video_file(path),
};

const SUBTITLES: RecentConfig = RecentConfig {
    kind: FileKind::Subtitle,
    search_placeholder: "Search subtitles",
    empty_text: "No recent subtitles",
    no_match_text: "No subtitles match your search",
    clear_label: "Clear Recent Subtitles",
    icon: "media-view-subtitles-symbolic",
    open: |app, path| app.borrow_mut().set_srt_file(path),
};

pub fn create_recent_files_popover(app_instance: Rc<RefCell<MkvProcessorApp>>) -> Popover {
    let popover = build_popover(app_instance, &VIDEO, 400);
    popover.set_position(PositionType::Bottom);
    popover.set_offset(180, 0); // poravnanje sa levom stranom sadržaja
    popover.add_css_class("recent-files-popover");
    popover
}

pub fn create_srt_recent_files_popover(app_instance: Rc<RefCell<MkvProcessorApp>>) -> Popover {
    // Dugme je u zaglavlju liste stream-ova — popover ispod njega
    let popover = build_popover(app_instance, &SUBTITLES, 320);
    popover.set_position(PositionType::Bottom);
    popover.add_css_class("srt-recent-files-popover");
    popover
}

/// Stanje jednog popover-a (deli se između handler-a)
struct RecentList {
    app: Rc<RefCell<MkvProcessorApp>>,
    config: &'static RecentConfig,
    popover: Popover,
    search: SearchEntry,
    listbox: ListBox,
    clear_button: Button,
    /// Putanje redova u listbox-u (indeks reda → putanja), samo postojeći fajlovi
    rows: RefCell<Vec<Option<String>>>,
}

fn build_popover(app: Rc<RefCell<MkvProcessorApp>>, config: &'static RecentConfig, height: i32) -> Popover {
    let popover = Popover::new();
    popover.set_width_request(420);
    popover.set_height_request(height);

    let main_box = GtkBox::new(Orientation::Vertical, 0);

    let search = SearchEntry::new();
    search.set_placeholder_text(Some(config.search_placeholder));
    search.set_hexpand(true);
    search.set_margin_top(12);
    search.set_margin_bottom(8);
    search.set_margin_start(12);
    search.set_margin_end(12);

    let scroll = ScrolledWindow::new();
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_vexpand(true);
    scroll.set_margin_start(8);
    scroll.set_margin_end(8);

    let listbox = ListBox::new();
    listbox.set_selection_mode(SelectionMode::None);
    listbox.add_css_class("boxed-list");
    scroll.set_child(Some(&listbox));

    let clear_button = Button::with_label(config.clear_label);
    clear_button.add_css_class("flat");
    clear_button.add_css_class("dim-label");
    clear_button.set_halign(Align::Center);
    clear_button.set_margin_top(8);
    clear_button.set_margin_bottom(12);

    main_box.append(&search);
    main_box.append(&scroll);
    main_box.append(&clear_button);
    popover.set_child(Some(&main_box));

    let list = Rc::new(RecentList {
        app,
        config,
        popover: popover.clone(),
        search,
        listbox,
        clear_button,
        rows: RefCell::new(Vec::new()),
    });
    list.connect();
    popover
}

impl RecentList {
    fn connect(self: &Rc<Self>) {
        // Svako otvaranje: prazna pretraga, sveža lista (fajl je možda u
        // međuvremenu obrisan ili ponovo dostupan)
        let this = self.clone();
        self.popover.connect_show(move |_| {
            this.search.set_text("");
            this.refresh();
            this.search.grab_focus();
        });

        let weak = Rc::downgrade(self);
        self.search.connect_search_changed(move |_| {
            if let Some(this) = weak.upgrade() {
                this.refresh();
            }
        });

        // Enter u pretrazi = prvi postojeći rezultat
        let weak = Rc::downgrade(self);
        self.search.connect_activate(move |_| {
            let Some(this) = weak.upgrade() else { return };
            let first = this.rows.borrow().iter().flatten().next().cloned();
            if let Some(path) = first {
                this.open(path);
            }
        });

        // ↓ iz pretrage na prvi red liste
        let weak = Rc::downgrade(self);
        let keys = gtk4::EventControllerKey::new();
        keys.connect_key_pressed(move |_, key, _, _| {
            let Some(this) = weak.upgrade() else { return gtk4::glib::Propagation::Proceed };
            if key == gtk4::gdk::Key::Down {
                if let Some(row) = this.listbox.row_at_index(0) {
                    row.grab_focus();
                    return gtk4::glib::Propagation::Stop;
                }
            }
            gtk4::glib::Propagation::Proceed
        });
        self.search.add_controller(keys);

        let weak = Rc::downgrade(self);
        self.listbox.connect_row_activated(move |_, row| {
            let Some(this) = weak.upgrade() else { return };
            let path = this.rows.borrow().get(row.index() as usize).cloned().flatten();
            if let Some(path) = path {
                this.open(path);
            }
        });

        let weak = Rc::downgrade(self);
        self.clear_button.connect_clicked(move |_| {
            let Some(this) = weak.upgrade() else { return };
            ConfigManager::clear_recent_files(this.config.kind);
            this.popover.popdown();
        });
    }

    fn open(self: &Rc<Self>, path: String) {
        // Zatvori popover PRE učitavanja (analiza fajla može da potraje)
        self.popover.popdown();
        if Path::new(&path).exists() {
            (self.config.open)(&self.app, path.clone());
            // Prikaži fajl i u Files tabu (folder sa titlovima je odmah tu)
            let browser = self.app.try_borrow().ok().and_then(|a| a.file_browser.clone());
            if let Some(browser) = browser {
                browser.reveal(Path::new(&path));
            }
        } else {
            self.toast("File no longer exists");
            self.refresh();
        }
    }

    fn refresh(self: &Rc<Self>) {
        while let Some(child) = self.listbox.first_child() {
            self.listbox.remove(&child);
        }

        let query = self.search.text().to_string();
        let files: Vec<RecentFile> = ConfigManager::load_recent_files()
            .into_iter()
            .filter(|f| f.kind() == self.config.kind)
            .collect();
        let total = files.len();
        let shown: Vec<RecentFile> = files.into_iter().filter(|f| f.matches_search(&query)).collect();

        self.clear_button.set_sensitive(total > 0);
        let mut rows = self.rows.borrow_mut();
        rows.clear();

        if shown.is_empty() {
            let text = if total == 0 { self.config.empty_text } else { self.config.no_match_text };
            let label = Label::new(Some(text));
            label.add_css_class("dim-label");
            label.set_margin_top(20);
            label.set_margin_bottom(20);
            let row = ListBoxRow::new();
            row.set_child(Some(&label));
            row.set_activatable(false);
            row.set_selectable(false);
            row.set_focusable(false);
            self.listbox.append(&row);
            rows.push(None);
            return;
        }

        for file in &shown {
            let exists = Path::new(&file.path).exists();
            self.listbox.append(&self.create_row(file, exists));
            rows.push(exists.then(|| file.path.clone()));
        }
    }

    fn create_row(self: &Rc<Self>, file: &RecentFile, exists: bool) -> ListBoxRow {
        let row_box = GtkBox::new(Orientation::Horizontal, 12);
        row_box.set_margin_top(8);
        row_box.set_margin_bottom(8);
        row_box.set_margin_start(12);
        row_box.set_margin_end(8);

        let icon = Image::from_icon_name(if exists { self.config.icon } else { "dialog-warning-symbolic" });
        icon.add_css_class(if exists { "recent-file-icon" } else { "dim-label" });

        let info_box = GtkBox::new(Orientation::Vertical, 2);
        info_box.set_hexpand(true);

        let name_label = Label::new(Some(&file.filename));
        name_label.set_halign(Align::Start);
        name_label.add_css_class("heading");
        name_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);

        let subtitle = if exists {
            format!("{} · {}", file.folder, file.last_used_text())
        } else {
            "File not found".to_string()
        };
        let path_label = Label::new(Some(&subtitle));
        path_label.set_halign(Align::Start);
        path_label.add_css_class("dim-label");
        path_label.add_css_class("caption");
        path_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);

        info_box.append(&name_label);
        info_box.append(&path_label);
        if !exists {
            info_box.add_css_class("dim-label");
        }

        let remove_button = Button::from_icon_name("window-close-symbolic");
        remove_button.add_css_class("flat");
        remove_button.add_css_class("circular");
        remove_button.set_valign(Align::Center);
        remove_button.set_tooltip_text(Some("Remove from recent"));
        let weak = Rc::downgrade(self);
        let path = file.path.clone();
        remove_button.connect_clicked(move |_| {
            ConfigManager::remove_recent_file(&path);
            // Posle idle-a: dugme pripada redu koji refresh uklanja
            let weak = weak.clone();
            gtk4::glib::idle_add_local_once(move || {
                if let Some(this) = weak.upgrade() {
                    this.refresh();
                }
            });
        });

        row_box.append(&icon);
        row_box.append(&info_box);
        row_box.append(&remove_button);

        let row = ListBoxRow::new();
        row.set_child(Some(&row_box));
        row.set_activatable(exists);
        if exists {
            row.add_css_class("recent-file-row");
        }
        row.set_tooltip_text(Some(&if exists {
            format!("{}\n{}", file.filename, file.folder)
        } else {
            format!("{}\nNot found in: {}", file.filename, file.folder)
        }));
        row
    }

    fn toast(&self, text: &str) {
        if let Ok(app) = self.app.try_borrow() {
            app.toast_overlay.add_toast(adw::Toast::builder().title(text).timeout(3).build());
        }
    }
}
