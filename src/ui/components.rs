use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, Orientation};
use libadwaita as adw;

/// Početna stranica (nijedan fajl nije učitan): AdwStatusPage u okviru sa
/// isprekidanom ivicom; prevlačenje videa ističe okvir (`:drop(active)`).
pub fn create_drag_drop_page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 0);
    page.add_css_class("start-page");
    page.set_margin_top(24);
    page.set_margin_bottom(24);
    page.set_margin_start(24);
    page.set_margin_end(24);

    let open_button = Button::with_label("Open Video…");
    open_button.add_css_class("pill");
    open_button.add_css_class("suggested-action");
    open_button.set_halign(Align::Center);
    open_button.set_action_name(Some("app.add-video"));
    open_button.set_tooltip_text(Some("Ctrl+O"));

    let status = adw::StatusPage::builder()
        .icon_name("video-x-generic-symbolic")
        .title("Drop a Video Here")
        .description("or open one from your files\nMKV, MP4, MOV, AVI, WebM, TS and more")
        .child(&open_button)
        .vexpand(true)
        .build();
    status.add_css_class("start-status");

    page.append(&status);
    page
}
