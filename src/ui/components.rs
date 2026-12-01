use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, Image, Justification, Label, Orientation, ScrolledWindow, PolicyType};
use libadwaita as adw;

/// Početna stranica (nijedan fajl nije učitan) — zona za prevlačenje prepisana iz Recast-a:
/// isprekidan okvir preko celog desnog dela (12 px od ivica), akcentni okvir i pozadina
/// na hover, a dok se prevlači video pozadina pulsira (`.dnd-area.drop-active`,
/// klasu postavlja `drag_drop::setup_main_drag_and_drop`). Dugme je pravougaono.
/// Vraća zonu (na nju ide drop target); stranica u stack-u je skrol oko nje.
pub fn create_drag_drop_page() -> (ScrolledWindow, GtkBox) {
    let zone = GtkBox::new(Orientation::Vertical, 0);
    zone.add_css_class("dnd-area");
    zone.set_vexpand(true);
    zone.set_margin_top(12);
    zone.set_margin_bottom(12);
    zone.set_margin_start(12);
    zone.set_margin_end(12);

    let content = GtkBox::new(Orientation::Vertical, 12);

    let icon = Image::from_icon_name("video-x-generic-symbolic");
    icon.set_pixel_size(96);
    icon.set_halign(Align::Center);
    icon.set_margin_bottom(12);
    icon.add_css_class("accent");
    content.append(&icon);

    let title = Label::new(Some("Drop a Video Here"));
    title.set_wrap(true);
    title.set_width_chars(10);
    title.set_justify(Justification::Center);
    title.add_css_class("title-1");
    title.add_css_class("drop-title");
    content.append(&title);

    let formats = Label::new(Some("MKV, MP4, MOV, AVI, WebM, TS and more"));
    formats.set_wrap(true);
    formats.set_width_chars(10);
    formats.set_justify(Justification::Center);
    formats.add_css_class("dim-label");
    content.append(&formats);

    // Dugme i ispod njega prečica, centrirana ispod dugmeta (kao u Recast-u).
    let column = GtkBox::new(Orientation::Vertical, 6);
    column.set_halign(Align::Center);
    column.set_margin_top(18);

    let open_button = Button::with_label("Open Video…");
    open_button.add_css_class("suggested-action");
    open_button.set_width_request(170);
    open_button.set_action_name(Some("app.add-video"));
    column.append(&open_button);

    let shortcut = Label::new(Some("Ctrl+O opens a video"));
    shortcut.set_xalign(0.5);
    shortcut.add_css_class("dim-label");
    shortcut.add_css_class("caption");
    column.append(&shortcut);
    content.append(&column);

    let clamp = adw::Clamp::builder()
        .maximum_size(560)
        .valign(Align::Center)
        .vexpand(true)
        .child(&content)
        .build();
    zone.append(&clamp);

    let page = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .child(&zone)
        .build();
    (page, zone)
}
