// sidebar/sidebar.rs - Implementacija sa ViewSwitcher tabovima
use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Orientation, Label, gio};
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;

use crate::app::MkvProcessorApp;

/// Returns (NavigationPage, rename_toggle_button)
pub fn create_sidebar(app_instance: Rc<RefCell<MkvProcessorApp>>) -> (adw::NavigationPage, gtk4::Button) {
    println!("🔧 Creating sidebar with tabs...");

    // Create the main content container
    let main_content = GtkBox::new(Orientation::Vertical, 0);

    // Create ViewStack for tabs
    let view_stack = adw::ViewStack::new();
    view_stack.set_vexpand(true);
    view_stack.set_hexpand(true);

    // Tab navigacija: standardni AdwInlineViewSwitcher (AdwToggleGroup vezan za stack).
    // Puna širina sidebara (poravnato sa karticama ispod, margine 12), visina 40px
    // preko CSS-a `.sidebar-switcher` (styles.rs) — isti standard kao flacsmith/gsubtitler.
    let view_switcher = adw::InlineViewSwitcher::new();
    view_switcher.set_stack(Some(&view_stack));
    view_switcher.set_display_mode(adw::InlineViewSwitcherDisplayMode::Both);
    view_switcher.set_homogeneous(true);
    view_switcher.set_hexpand(true);
    view_switcher.set_margin_top(12);
    view_switcher.set_margin_bottom(12);
    view_switcher.set_margin_start(12);
    view_switcher.set_margin_end(12);
    view_switcher.add_css_class("sidebar-switcher");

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

    // Create Queue tab
    let queue_tab = create_queue_tab(app_instance.clone());
    view_stack.add_titled_with_icon(
        &queue_tab,
        Some("queue"),
        "Queue",
        "view-dual-symbolic"
    );

    println!("🔧 View switcher and stack setup complete");

    // Add ViewSwitcher and ViewStack to main content
    main_content.append(&view_switcher);
    main_content.append(&view_stack);

        // Create HeaderBar for sidebar
    let header_bar = adw::HeaderBar::new();
    header_bar.set_title_widget(Some(&adw::WindowTitle::new("MKV Processor", "")));

    // Rename toggle button (left side)
    let rename_button = gtk4::Button::new();
    rename_button.set_icon_name("document-edit-symbolic");
    rename_button.set_tooltip_text(Some("Rename Processed Files (Ctrl+Shift+R)"));
    rename_button.add_css_class("flat");
    header_bar.pack_start(&rename_button);

    // ⭐ NOVA IMPLEMENTACIJA: MenuButton umesto običnog Button
    let menu_button = gtk4::MenuButton::new();
    menu_button.set_icon_name("open-menu-symbolic");
    menu_button.set_tooltip_text(Some("Main Menu"));

    // Create GMenu model
    let menu_model = gio::Menu::new();

    let add_section = gio::Menu::new();
    add_section.append(Some("Add Video"), Some("app.add-video"));
    add_section.append(Some("Add Audio"), Some("app.add-audio"));
    add_section.append(Some("Add Subtitle"), Some("app.add-subtitle"));
    menu_model.append_section(None, &add_section);

    let tools_section = gio::Menu::new();
    tools_section.append(Some("Apply to Folder…"), Some("app.apply-to-folder"));
    tools_section.append(Some("Rename Processed Files…"), Some("app.rename-processed"));
    menu_model.append_section(None, &tools_section);

    let settings_section = gio::Menu::new();
    settings_section.append(Some("Preferences"), Some("app.settings"));
    settings_section.append(Some("Keyboard Shortcuts"), Some("app.shortcuts"));
    menu_model.append_section(None, &settings_section);

    let about_section = gio::Menu::new();
    about_section.append(Some("About MKV Processor"), Some("app.about"));
    menu_model.append_section(None, &about_section);

    menu_button.set_menu_model(Some(&menu_model));
    header_bar.pack_end(&menu_button);

    // Create ToolbarView and properly connect header and content
    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.add_top_bar(&header_bar);
    toolbar_view.set_content(Some(&main_content));

    // Create NavigationPage with ToolbarView as content
    let nav_page = adw::NavigationPage::new(&toolbar_view, "Media Browser");

    println!("🔧 Sidebar with tabs creation complete!");

    (nav_page, rename_button)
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

// Queue tab - batch processing queue
fn create_queue_tab(app_instance: Rc<RefCell<MkvProcessorApp>>) -> GtkBox {
    crate::sidebar::queue_tab::create_queue_tab(app_instance)
}

// Helper funkcija za dodavanje info reda
#[allow(dead_code)]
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
#[allow(dead_code)]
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
