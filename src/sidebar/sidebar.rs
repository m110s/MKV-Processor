// sidebar/sidebar.rs - Implementacija sa ViewSwitcher tabovima
use gtk4::prelude::*;
use gtk4::{Button, Box as GtkBox, Orientation, Label, gio};
use gtk4::{Frame, ScrolledWindow, PolicyType, ListBox, Separator};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::app::MkvProcessorApp;

pub fn create_sidebar(app_instance: Rc<RefCell<MkvProcessorApp>>) -> adw::NavigationPage {
    println!("🔧 Creating sidebar with tabs...");

    // Create the main content container
    let main_content = GtkBox::new(Orientation::Vertical, 0);

    // Create ViewStack for tabs
    let view_stack = adw::ViewStack::new();
    view_stack.set_vexpand(true);
    view_stack.set_hexpand(true);

    // Create ViewSwitcher for tab navigation
    let view_switcher = adw::ViewSwitcher::new();
    view_switcher.set_stack(Some(&view_stack));
    view_switcher.set_policy(adw::ViewSwitcherPolicy::Wide);
     // DODAJ UNUTRAŠNJI HORIZONTAL PADDING za tabove
    view_switcher.set_margin_start(4);  // Unutrašnji padding levo
    view_switcher.set_margin_end(4);    // Unutrašnji padding desno

    // Add some padding/margin for better look
    let switcher_container = GtkBox::new(Orientation::Horizontal, 0);
    switcher_container.set_halign(gtk4::Align::Center);
    switcher_container.add_css_class("card");
    switcher_container.set_margin_top(16);
    switcher_container.set_margin_bottom(16);
    switcher_container.set_margin_start(16);
    switcher_container.set_margin_end(16);
    // Dodaj posebnu klasu
    switcher_container.add_css_class("tabs-background");
    switcher_container.append(&view_switcher);

    println!("🔧 Adding tabs...");

    // Create Files tab
    let files_tab = create_files_tab(app_instance.clone());
    view_stack.add_titled_with_icon(
        &files_tab,
        Some("files"),
        "Files",
        "folder-symbolic"
    );

    // Create Info tab
    let info_tab = create_info_tab(app_instance.clone());
    view_stack.add_titled_with_icon(
        &info_tab,
        Some("info"),
        "Info",
        "document-properties-symbolic"
    );

    // Create History tab
    let history_tab = create_history_tab(app_instance.clone());
    view_stack.add_titled_with_icon(
        &history_tab,
        Some("history"),
        "History",
       // "document-open-recent-symbolic"
        "view-dual-symbolic"
    );

    println!("🔧 View switcher and stack setup complete");

    // Add ViewSwitcher and ViewStack to main content
    main_content.append(&switcher_container);
    main_content.append(&view_stack);

        // Create HeaderBar for sidebar
    let header_bar = adw::HeaderBar::new();
    header_bar.set_title_widget(Some(&adw::WindowTitle::new("MKV Processor", "")));

    // ⭐ NOVA IMPLEMENTACIJA: MenuButton umesto običnog Button
    let menu_button = gtk4::MenuButton::new();
    menu_button.set_icon_name("view-more-symbolic");
    menu_button.set_tooltip_text(Some("Main Menu"));

    // Create GMenu model
    let menu_model = gio::Menu::new();
    menu_model.append(Some("Preferences"), Some("app.settings"));
    menu_model.append(Some("About MKV Processor"), Some("app.about"));

    menu_button.set_menu_model(Some(&menu_model));
    header_bar.pack_end(&menu_button);

    // Create ToolbarView and properly connect header and content
    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.add_top_bar(&header_bar);
    toolbar_view.set_content(Some(&main_content));

    // Create NavigationPage with ToolbarView as content
    let nav_page = adw::NavigationPage::new(&toolbar_view, "Media Browser");

    println!("🔧 Sidebar with tabs creation complete!");

    nav_page
}

// Files tab
fn create_files_tab(app_instance: Rc<RefCell<MkvProcessorApp>>) -> GtkBox {
    crate::sidebar::files_tab::create_files_tab(app_instance)
}

// Info tab - prikazuje informacije o trenutno učitanom fajlu
fn create_info_tab(app_instance: Rc<RefCell<MkvProcessorApp>>) -> GtkBox {
    println!("🔍 SIDEBAR: Calling info_tab::create_info_tab");
    crate::sidebar::info_tab::create_info_tab(app_instance)
}

// History tab - prikazuje istoriju procesiranih fajlova
fn create_history_tab(app_instance: Rc<RefCell<MkvProcessorApp>>) -> GtkBox {
    let container = GtkBox::new(Orientation::Vertical, 12);
    container.set_margin_start(12);
    container.set_margin_end(12);
    container.set_margin_top(12);
    container.set_margin_bottom(12);

    let label = Label::new(Some("📜 Processing History"));
    label.add_css_class("title-2");
    container.append(&label);

    let description = Label::new(Some("Recently processed files"));
    description.add_css_class("dim-label");
    container.append(&description);

    // Add separator
    let separator = gtk4::Separator::new(Orientation::Horizontal);
    separator.set_margin_top(12);
    separator.set_margin_bottom(12);
    container.append(&separator);

    // TODO: Implementirati history funkcionalnost
    let placeholder = Label::new(Some("Processing history will be here...\n\nWill show:\n• Recently processed files\n• Processing status\n• Output locations\n• Processing time"));
    placeholder.set_vexpand(true);
    placeholder.set_valign(gtk4::Align::Center);
    placeholder.add_css_class("dim-label");
    container.append(&placeholder);

    let _app = app_instance; // Za buduću upotrebu

    container
}

// Helper funkcija za dodavanje info reda
fn add_info_row(container: &GtkBox, label: &str, value: &str) {
    let row = GtkBox::new(Orientation::Horizontal, 12);

    let label_widget = Label::new(Some(label));
    label_widget.add_css_class("dim-label");
    label_widget.set_halign(gtk4::Align::Start);
    label_widget.set_size_request(100, -1);

    let value_widget = Label::new(Some(value));
    value_widget.set_halign(gtk4::Align::Start);
    value_widget.set_hexpand(true);
    value_widget.set_ellipsize(gtk4::pango::EllipsizeMode::End);

    row.append(&label_widget);
    row.append(&value_widget);
    container.append(&row);
}

// Helper funkcija za formatiranje trajanja
fn format_duration(seconds: Option<f64>) -> String {
    match seconds {
        Some(s) => {
            let hours = (s / 3600.0) as u32;
            let minutes = ((s % 3600.0) / 60.0) as u32;
            let secs = (s % 60.0) as u32;

            if hours > 0 {
                format!("{:02}:{:02}:{:02}", hours, minutes, secs)
            } else {
                format!("{:02}:{:02}", minutes, secs)
            }
        }
        None => "Unknown".to_string()
    }
}
