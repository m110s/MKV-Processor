use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, Label, Orientation};

pub fn create_drag_drop_page() -> GtkBox {
    let drag_drop_page = GtkBox::new(Orientation::Vertical, 20);
    drag_drop_page.set_valign(Align::Center);
    drag_drop_page.set_halign(Align::Center);
    drag_drop_page.set_margin_top(50);
    drag_drop_page.set_margin_bottom(50);
    drag_drop_page.set_margin_start(50);
    drag_drop_page.set_margin_end(50);

    let drop_area = GtkBox::new(Orientation::Vertical, 16);
    drop_area.add_css_class("drop-area");
    drop_area.set_size_request(400, 600); // visina 600
    drop_area.set_valign(Align::Center);
    drop_area.set_halign(Align::Center);

    // Spacer iznad sadržaja (prazan, samo se širi po visini)
    let top_spacer = GtkBox::new(Orientation::Vertical, 0);
    top_spacer.set_vexpand(true);

    // Sadržaj
    let content_box = GtkBox::new(Orientation::Vertical, 16);
    content_box.set_halign(Align::Center); // horizontalno centriranje
    // NE stavljati vexpand na content_box, da ostane kompaktan

    let icon_label = Label::new(Some("🎬"));
    icon_label.add_css_class("drop-icon");

    let main_label = Label::new(Some("Drag video file here"));
    main_label.add_css_class("drop-main-text");

    let or_label = Label::new(Some("or"));
    or_label.add_css_class("drop-or-text");

    let browse_button = Button::with_label("Choose file");
    browse_button.add_css_class("browse-button");
    browse_button.add_css_class("suggested-action");
    browse_button.set_size_request(140, 40);

    let desc_label = Label::new(Some("Supported formats: MKV, MP4, AVI"));
    desc_label.add_css_class("drop-desc-text");

    content_box.append(&icon_label);
    content_box.append(&main_label);
    content_box.append(&or_label);
    content_box.append(&browse_button);
    content_box.append(&desc_label);

    // Spacer ispod sadržaja
    let bottom_spacer = GtkBox::new(Orientation::Vertical, 0);
    bottom_spacer.set_vexpand(true);

    // Redosled: spacer gore → sadržaj → spacer dole
    drop_area.append(&top_spacer);
    drop_area.append(&content_box);
    drop_area.append(&bottom_spacer);

    drag_drop_page.append(&drop_area);

    drag_drop_page
}
