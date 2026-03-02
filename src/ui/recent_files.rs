use gtk4::prelude::*;
use gtk4::{
    Button, Entry, Label, ListBox, Popover, ScrolledWindow,
    Orientation, Align, Box as GtkBox, SelectionMode, PolicyType, PositionType,
    Image,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::path::Path;

use crate::models::RecentFile;
use crate::app::{MkvProcessorApp, config::ConfigManager};

pub fn create_recent_files_popover(app_instance: Rc<RefCell<MkvProcessorApp>>) -> Popover {
    let popover = Popover::new();
    popover.set_width_request(420);
    popover.set_height_request(400);
    
    // Pravilno pozicioniranje popover-a
    popover.set_position(PositionType::Bottom);
    
    // Koristiti offset da se pomeri popover desno
    popover.set_offset(180, 0); // 140px desno za savršeno poravnavanje sa levom stranom aplikacije
    
    // Dodaj CSS klasu za dodatno pozicioniranje
    popover.add_css_class("recent-files-popover");
    
    let main_box = GtkBox::new(Orientation::Vertical, 0);
    
    // Header with search - SA ACCENT IKONOM
    let header_box = GtkBox::new(Orientation::Horizontal, 8);
    header_box.set_margin_top(12);
    header_box.set_margin_bottom(8);
    header_box.set_margin_start(12);
    header_box.set_margin_end(12);
    
    // ACCENT SEARCH IKONA
    let search_icon = Image::from_icon_name("edit-find-symbolic");
    search_icon.set_icon_size(gtk4::IconSize::Normal);
    search_icon.add_css_class("search-icon"); // <-- ACCENT BOJA
    
    let search_entry = Entry::new();
    search_entry.set_placeholder_text(Some("Search videos"));
    search_entry.set_hexpand(true);
    
    header_box.append(&search_icon);
    header_box.append(&search_entry);
    
    // Recent files list
    let scroll = ScrolledWindow::new();
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_vexpand(true);
    scroll.set_margin_start(8);
    scroll.set_margin_end(8);
    
    let listbox = ListBox::new();
    listbox.set_selection_mode(SelectionMode::None);
    listbox.add_css_class("boxed-list");
    
    scroll.set_child(Some(&listbox));
    
    // Footer with clear button
    let footer_box = GtkBox::new(Orientation::Horizontal, 0);
    footer_box.set_margin_top(8);
    footer_box.set_margin_bottom(12);
    footer_box.set_halign(Align::Center);
    
    let clear_button = Button::with_label("Clear All Recent");
    clear_button.add_css_class("flat");
    clear_button.add_css_class("dim-label");
    
    footer_box.append(&clear_button);
    
    main_box.append(&header_box);
    main_box.append(&scroll);
    main_box.append(&footer_box);
    
    popover.set_child(Some(&main_box));
    
    // Setup handlers
    setup_recent_files_handlers(
        app_instance,
        popover.clone(),
        search_entry,
        listbox,
        clear_button
    );
    
    popover
}

// NOVA FUNKCIJA: SRT Recent Files Popover
pub fn create_srt_recent_files_popover(app_instance: Rc<RefCell<MkvProcessorApp>>) -> Popover {
    let popover = Popover::new();
    popover.set_width_request(420);
    popover.set_height_request(280); // SMANJENO sa 400 na 300 (25% manje)
    
    // NOVO: Pozicioniranje prema LEVO (suprotno od video recent-a)
    popover.set_position(PositionType::Left);
    
    // NOVO: Offset prema unutra (ka levo) - SMANJENO
    popover.set_offset(-160, 0); // Smanjeno sa -140 na -105 (25% manje)
    
    popover.add_css_class("srt-recent-files-popover");
    
    let main_box = GtkBox::new(Orientation::Vertical, 0);
    
    // Header with search - SRT themed
    let header_box = GtkBox::new(Orientation::Horizontal, 8);
    header_box.set_margin_top(12);
    header_box.set_margin_bottom(8);
    header_box.set_margin_start(12);
    header_box.set_margin_end(12);
    
    // SRT search icon
    let search_icon = Image::from_icon_name("edit-find-symbolic");
    search_icon.set_icon_size(gtk4::IconSize::Normal);
    search_icon.add_css_class("search-icon");
    
    let search_entry = Entry::new();
    search_entry.set_placeholder_text(Some("Search subtitles"));
    search_entry.set_hexpand(true);
    
    header_box.append(&search_icon);
    header_box.append(&search_entry);
    
    // Recent SRT files list
    let scroll = ScrolledWindow::new();
    scroll.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroll.set_vexpand(true);
    scroll.set_margin_start(8);
    scroll.set_margin_end(8);
    
    let listbox = ListBox::new();
    listbox.set_selection_mode(SelectionMode::None);
    listbox.add_css_class("boxed-list");
    
    scroll.set_child(Some(&listbox));
    
    // Footer with clear button
    let footer_box = GtkBox::new(Orientation::Horizontal, 0);
    footer_box.set_margin_top(8);
    footer_box.set_margin_bottom(12);
    footer_box.set_halign(Align::Center);
    
    let clear_button = Button::with_label("Clear SRT Recent");
    clear_button.add_css_class("flat");
    clear_button.add_css_class("dim-label");
    
    footer_box.append(&clear_button);
    
    main_box.append(&header_box);
    main_box.append(&scroll);
    main_box.append(&footer_box);
    
    popover.set_child(Some(&main_box));
    
    // Setup SRT-specific handlers
    setup_srt_recent_files_handlers(
        app_instance,
        popover.clone(),
        search_entry,
        listbox,
        clear_button
    );
    
    popover
}

fn setup_recent_files_handlers(
    app_instance: Rc<RefCell<MkvProcessorApp>>,
    popover: Popover,
    search_entry: Entry,
    listbox: ListBox,
    clear_button: Button,
) {
    // Load recent files when popover opens
    let app_clone_load = app_instance.clone();
    let listbox_clone_load = listbox.clone();
    let search_entry_clone_load = search_entry.clone();
    popover.connect_show(move |_| {
        update_recent_files_list(&listbox_clone_load, &search_entry_clone_load, app_clone_load.clone());
    });
    
    // Search functionality
    let app_clone_search = app_instance.clone();
    let listbox_clone_search = listbox.clone();
    search_entry.connect_changed(move |entry| {
        update_recent_files_list(&listbox_clone_search, entry, app_clone_search.clone());
    });
    
    // Clear all button
    let app_clone_clear = app_instance.clone();
    let listbox_clone_clear = listbox.clone();
    let search_entry_clone_clear = search_entry.clone();
    let popover_clone_clear = popover.clone();
    clear_button.connect_clicked(move |_| {
        ConfigManager::clear_recent_files();
        update_recent_files_list(&listbox_clone_clear, &search_entry_clone_clear, app_clone_clear.clone());
        
        // Automatski zatvori popover posle brisanja
        popover_clone_clear.popdown();
    });
}

// NOVA FUNKCIJA: SRT Recent handlers
fn setup_srt_recent_files_handlers(
    app_instance: Rc<RefCell<MkvProcessorApp>>,
    popover: Popover,
    search_entry: Entry,
    listbox: ListBox,
    clear_button: Button,
) {
    // Load SRT recent files when popover opens
    let app_clone_load = app_instance.clone();
    let listbox_clone_load = listbox.clone();
    let search_entry_clone_load = search_entry.clone();
    popover.connect_show(move |_| {
        update_srt_recent_files_list(&listbox_clone_load, &search_entry_clone_load, app_clone_load.clone());
    });
    
    // Search functionality
    let app_clone_search = app_instance.clone();
    let listbox_clone_search = listbox.clone();
    search_entry.connect_changed(move |entry| {
        update_srt_recent_files_list(&listbox_clone_search, entry, app_clone_search.clone());
    });
    
    // Clear SRT recent files only
    let app_clone_clear = app_instance.clone();
    let listbox_clone_clear = listbox.clone();
    let search_entry_clone_clear = search_entry.clone();
    let popover_clone_clear = popover.clone();
    clear_button.connect_clicked(move |_| {
        clear_srt_recent_files();
        update_srt_recent_files_list(&listbox_clone_clear, &search_entry_clone_clear, app_clone_clear.clone());
        popover_clone_clear.popdown();
    });
}

// ISPRAVKA 1: Video recent - filtriranje samo VIDEO fajlova (bez SRT)
fn update_recent_files_list(
    listbox: &ListBox, 
    search_entry: &Entry, 
    app_instance: Rc<RefCell<MkvProcessorApp>>
) {
    // Clear existing items
    while let Some(child) = listbox.first_child() {
        listbox.remove(&child);
    }
    
    let recent_files = ConfigManager::load_recent_files();
    let original_count = recent_files.len();
    
    // ISPRAVKA: Filtriranje SAMO VIDEO fajlova (NE SRT)
    let video_files: Vec<RecentFile> = recent_files.into_iter()
        .filter(|file| {
            let path_lower = file.path.to_lowercase();
            let is_video = path_lower.ends_with(".mkv") || path_lower.ends_with(".mp4");
            let exists = Path::new(&file.path).exists();
            
            if !exists {
                println!("🗑️ Removing non-existent file from recent: {}", file.path);
            }
            
            is_video && exists
        })
        .collect();
    
    // Sačuvaj očišćenu listu ako je bilo promena
    if video_files.len() != original_count {
        // Ne brišemo SRT fajlove iz konfiguracije ovde - oni ostaju za SRT recent
        println!("🔍 VIDEO Recent: Showing {} video files (filtered from {} total)", 
                 video_files.len(), original_count);
    }
    
    let search_query = search_entry.text().to_string();
    
    // Filter files based on search
    let filtered_files: Vec<&RecentFile> = if search_query.is_empty() {
        video_files.iter().collect()
    } else {
        video_files.iter()
            .filter(|file| file.matches_search(&search_query))
            .collect()
    };
    
    if filtered_files.is_empty() {
        let empty_label = Label::new(Some(if search_query.is_empty() {
            "No recent video files"
        } else {
            "No video files match search"
        }));
        empty_label.add_css_class("dim-label");
        empty_label.set_margin_top(20);
        empty_label.set_margin_bottom(20);
        listbox.append(&empty_label);
        return;
    }
    
    // Create file rows
    for file in filtered_files {
        let row = create_recent_file_row(file, app_instance.clone());
        listbox.append(&row);
    }
}

// NOVA FUNKCIJA: Update SRT recent files list - SA DEBUG-om
fn update_srt_recent_files_list(
    listbox: &ListBox, 
    search_entry: &Entry, 
    app_instance: Rc<RefCell<MkvProcessorApp>>
) {
    println!("🔍 DEBUG: Starting SRT recent files update...");
    
    // Clear existing items
    while let Some(child) = listbox.first_child() {
        listbox.remove(&child);
    }
    
    let recent_files = ConfigManager::load_recent_files();
    println!("🔍 DEBUG: Loaded {} total recent files", recent_files.len());
    
    // Debug: print all recent files
    for (i, file) in recent_files.iter().enumerate() {
        println!("🔍 DEBUG: Recent file {}: {} ({})", i, file.filename, 
                 if file.path.to_lowercase().ends_with(".srt") { "SRT" } else { "OTHER" });
    }
    
    // FILTRIRANJE: Samo SRT fajlovi koji postoje
    let srt_files: Vec<RecentFile> = recent_files.into_iter()
        .filter(|file| {
            let path_lower = file.path.to_lowercase();
            let is_srt = path_lower.ends_with(".srt");
            let exists = Path::new(&file.path).exists();
            
            println!("🔍 DEBUG: File '{}' - is_srt: {}, exists: {}", file.filename, is_srt, exists);
            
            if is_srt && !exists {
                println!("🗑️ Removing non-existent SRT file: {}", file.path);
            }
            
            is_srt && exists
        })
        .collect();
    
    println!("🔍 DEBUG: Filtered to {} SRT files", srt_files.len());
    
    let search_query = search_entry.text().to_string();
    
    // Filter SRT files based on search
    let filtered_files: Vec<&RecentFile> = if search_query.is_empty() {
        srt_files.iter().collect()
    } else {
        srt_files.iter()
            .filter(|file| file.matches_search(&search_query))
            .collect()
    };
    
    println!("🔍 DEBUG: After search filter: {} files", filtered_files.len());
    
    if filtered_files.is_empty() {
        let empty_label = Label::new(Some(if search_query.is_empty() {
            "No recent SRT files"
        } else {
            "No SRT files match search"
        }));
        empty_label.add_css_class("dim-label");
        empty_label.set_margin_top(20);
        empty_label.set_margin_bottom(20);
        listbox.append(&empty_label);
        println!("🔍 DEBUG: Showing empty message");
        return;
    }
    
    // Create SRT file rows
    for file in filtered_files {
        println!("🔍 DEBUG: Creating row for SRT file: {}", file.filename);
        let row = create_srt_recent_file_row(file, app_instance.clone());
        listbox.append(&row);
    }
    
    println!("🔍 DEBUG: SRT recent files list update completed");
}

fn create_recent_file_row(file: &RecentFile, app_instance: Rc<RefCell<MkvProcessorApp>>) -> GtkBox {
    let row_box = GtkBox::new(Orientation::Horizontal, 12);
    row_box.set_margin_top(8);
    row_box.set_margin_bottom(8);
    row_box.set_margin_start(12);
    row_box.set_margin_end(12);
    
    // NOVO: Proveri da li fajl postoji i prikaži odgovarajuću ikonu
    let file_exists = Path::new(&file.path).exists();
    
    let icon_image = if file_exists {
        let icon = Image::from_icon_name("video-x-generic-symbolic");
        icon.add_css_class("recent-file-icon"); // ACCENT BOJA
        icon
    } else {
        let icon = Image::from_icon_name("dialog-warning-symbolic");
        icon.add_css_class("dim-label"); // Dim boja za nepostojede fajlove
        icon.set_tooltip_text(Some("File no longer exists"));
        icon
    };
    icon_image.set_icon_size(gtk4::IconSize::Normal);
    icon_image.set_size_request(24, -1);
    
    // File info
    let info_box = GtkBox::new(Orientation::Vertical, 2);
    info_box.set_hexpand(true);
    
    let name_label = Label::new(Some(&file.filename));
    name_label.set_halign(Align::Start);
    name_label.add_css_class("heading");
    name_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    
    // NOVO: Dodaj status za nepostojede fajlove
    if !file_exists {
        name_label.add_css_class("dim-label");
    }
    
    let path_label = Label::new(Some(if file_exists {
        &file.folder
    } else {
        "File no longer exists"
    }));
    path_label.set_halign(Align::Start);
    path_label.add_css_class("dim-label");
    path_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    
    info_box.append(&name_label);
    info_box.append(&path_label);
    
    // Remove button
    let remove_button = Button::new();
    remove_button.set_icon_name("window-close-symbolic");
    remove_button.add_css_class("flat");
    remove_button.add_css_class("circular");
    remove_button.set_tooltip_text(Some("Remove from recent"));
    
    // ISPRAVKA 2: Clickable area - LOAD FAJL samo na info_box, X dugme za BRISANJE
    if file_exists {
        let file_path = file.path.clone();
        let app_clone_open = app_instance.clone();
        let click_gesture = gtk4::GestureClick::new();
        click_gesture.connect_pressed(move |_, _, _, _| {
            // Ponovo proveri da li fajl postoji pre učitavanja
            if Path::new(&file_path).exists() {
                app_clone_open.borrow_mut().load_video_file(file_path.clone());
                
                // Zatvori popover
                if let Some(recent_button) = app_clone_open.borrow().recent_button.popover() {
                    recent_button.popdown();
                }
            } else {
                println!("⚠️ File no longer exists: {}", file_path);
                // Možemo dodati toast notifikaciju ovde
                if let Ok(app_ref) = app_clone_open.try_borrow() {
                    let toast = libadwaita::Toast::builder()
                        .title("File no longer exists")
                        .timeout(3)
                        .build();
                    app_ref.toast_overlay.add_toast(toast);
                }
                
                // Automatski ukloni fajl iz recent liste
                ConfigManager::remove_recent_file(&file_path);
            }
        });
        // DODAJ CLICK HANDLER SAMO NA INFO_BOX, NE NA CEO ROW
        info_box.add_controller(click_gesture);
    } else {
        // NOVO: Za nepostojede fajlove, dodaj disabled vizuelni efekat
        info_box.add_css_class("dim-label");
        info_box.set_sensitive(false);
    }
    
    // X DUGME - BRISANJE (ne učitavanje) sa REFRESH-om
    let file_path_remove = file.path.clone();
    let app_instance_for_refresh = app_instance.clone();
    remove_button.connect_clicked(move |button| {
        ConfigManager::remove_recent_file(&file_path_remove);
        println!("🗑️ File removed from recent: {}", file_path_remove);
        
        // REFRESH LISTE - pronađi listbox i search_entry
        if let Some(row_widget) = button.parent() {
            if let Some(listbox) = find_parent_listbox(&row_widget) {
                if let Some(search_entry) = find_search_entry_in_popover(&listbox) {
                    println!("🔄 Refreshing video recent list after removal");
                    update_recent_files_list(&listbox, &search_entry, app_instance_for_refresh.clone());
                }
            }
        }
    });
    
    row_box.append(&icon_image);
    row_box.append(&info_box);
    row_box.append(&remove_button);
    
    // Add hover effect samo za postojede fajlove
    if file_exists {
        row_box.add_css_class("recent-file-row");
    }
    
    // NOVO: Enhanced tooltip sa status informacijom
    let tooltip_text = if file_exists {
        format!("{}\n{}", file.filename, file.folder)
    } else {
        format!("{}\nFile no longer exists at: {}", file.filename, file.folder)
    };
    row_box.set_tooltip_text(Some(&tooltip_text));
    
    row_box
}

// NOVA FUNKCIJA: Create SRT recent file row
fn create_srt_recent_file_row(file: &RecentFile, app_instance: Rc<RefCell<MkvProcessorApp>>) -> GtkBox {
    let row_box = GtkBox::new(Orientation::Horizontal, 12);
    row_box.set_margin_top(8);
    row_box.set_margin_bottom(8);
    row_box.set_margin_start(12);
    row_box.set_margin_end(12);
    
    // SRT SPECIFIC ikona
    let icon_image = Image::from_icon_name("media-view-subtitles-symbolic");
    icon_image.set_icon_size(gtk4::IconSize::Normal);
    icon_image.add_css_class("recent-file-icon"); // ACCENT BOJA
    icon_image.set_size_request(24, -1);
    
    // File info
    let info_box = GtkBox::new(Orientation::Vertical, 2);
    info_box.set_hexpand(true);
    
    let name_label = Label::new(Some(&file.filename));
    name_label.set_halign(Align::Start);
    name_label.add_css_class("heading");
    name_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    
    let path_label = Label::new(Some(&file.folder));
    path_label.set_halign(Align::Start);
    path_label.add_css_class("dim-label");
    path_label.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    
    info_box.append(&name_label);
    info_box.append(&path_label);
    
    // Remove button
    let remove_button = Button::new();
    remove_button.set_icon_name("window-close-symbolic");
    remove_button.add_css_class("flat");
    remove_button.add_css_class("circular");
    remove_button.set_tooltip_text(Some("Remove from recent"));
    
    // ISPRAVKA 2: Click handler - LOAD SRT FILE samo na info_box
    let file_path = file.path.clone();
    let app_clone_open = app_instance.clone();
    let click_gesture = gtk4::GestureClick::new();
    click_gesture.connect_pressed(move |_, _, _, _| {
        if Path::new(&file_path).exists() {
            // DIREKTNO učitaj SRT fajl
            app_clone_open.borrow_mut().set_srt_file(file_path.clone());
            
            // Zatvori popover
            if let Some(srt_recent_button) = app_clone_open.borrow().srt_recent_button.popover() {
                srt_recent_button.popdown();
            }
            
            println!("📄 Loaded SRT from recent: {}", file_path);
        } else {
            println!("⚠️ SRT file no longer exists: {}", file_path);
            if let Ok(app_ref) = app_clone_open.try_borrow() {
                let toast = libadwaita::Toast::builder()
                    .title("SRT file no longer exists")
                    .timeout(3)
                    .build();
                app_ref.toast_overlay.add_toast(toast);
            }
            
            // Automatski ukloni nepostojani fajl
            ConfigManager::remove_recent_file(&file_path);
        }
    });
    // DODAJ CLICK HANDLER SAMO NA INFO_BOX
    info_box.add_controller(click_gesture);
    
    // X DUGME - BRISANJE (ne učitavanje) sa REFRESH-om
    let file_path_remove = file.path.clone();
    let app_instance_for_refresh = app_instance.clone();
    remove_button.connect_clicked(move |button| {
        ConfigManager::remove_recent_file(&file_path_remove);
        println!("🗑️ SRT file removed from recent: {}", file_path_remove);
        
        // REFRESH LISTE - pronađi listbox i search_entry
        if let Some(row_widget) = button.parent() {
            if let Some(listbox) = find_parent_listbox(&row_widget) {
                if let Some(search_entry) = find_search_entry_in_popover(&listbox) {
                    println!("🔄 Refreshing SRT recent list after removal");
                    update_srt_recent_files_list(&listbox, &search_entry, app_instance_for_refresh.clone());
                }
            }
        }
    });
    
    row_box.append(&icon_image);
    row_box.append(&info_box);
    row_box.append(&remove_button);
    
    row_box.add_css_class("recent-file-row");
    
    // SRT-specific tooltip
    let tooltip_text = format!("SRT: {}\n{}", file.filename, file.folder);
    row_box.set_tooltip_text(Some(&tooltip_text));
    
    row_box
}

// NOVA FUNKCIJA: Clear only SRT files from recent list
fn clear_srt_recent_files() {
    let all_recent = ConfigManager::load_recent_files();
    
    // Zadrži samo non-SRT fajlove
    let non_srt_files: Vec<RecentFile> = all_recent.into_iter()
        .filter(|file| !file.path.to_lowercase().ends_with(".srt"))
        .collect();
    
    ConfigManager::save_recent_files(&non_srt_files);
    println!("🗑️ Cleared all SRT files from recent list");
}

// HELPER FUNKCIJE za pronalaženje parent widget-a - FIXED
fn find_parent_listbox(widget: &gtk4::Widget) -> Option<ListBox> {
    let mut current = Some(widget.clone());
    while let Some(widget) = current {
        if let Ok(listbox) = widget.clone().downcast::<ListBox>() {
            return Some(listbox);
        }
        current = widget.parent();
    }
    None
}

fn find_search_entry_in_popover(listbox: &ListBox) -> Option<Entry> {
    // Pronađi popover (parent chain: listbox -> scroll -> main_box -> popover)
    let mut current = listbox.parent();
    while let Some(widget) = current {
        if let Ok(popover) = widget.clone().downcast::<Popover>() {
            // Pronađi search_entry u popover-u
            return find_search_entry_recursive(popover.child().as_ref());
        }
        current = widget.parent();
    }
    None
}

fn find_search_entry_recursive(widget: Option<&gtk4::Widget>) -> Option<Entry> {
    if let Some(widget) = widget {
        // Ako je ovo Entry, vrati ga
        if let Ok(entry) = widget.clone().downcast::<Entry>() {
            return Some(entry);
        }
        
        // Ako je container, prošetaj kroz decu
        let mut child = widget.first_child();
        while let Some(current_child) = child {
            if let Some(found) = find_search_entry_recursive(Some(&current_child)) {
                return Some(found);
            }
            child = current_child.next_sibling();
        }
    }
    None
}
