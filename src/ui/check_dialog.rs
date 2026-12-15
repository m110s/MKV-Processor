// check_dialog.rs — dijalog provere pre obrade (Queue Quality Check, Check Before
// Processing): naslov, Pango tekst po sredini, Cancel / potvrda.
//
// Namerno adw::Dialog a ne AdwAlertDialog — AlertDialog ima interni clamp koji
// ignoriše content_width i tera usko prelamanje teksta; adw::Dialog je običan
// kontejner čiju širinu određuje max_width_chars labele.

use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Button, Label, Orientation};
use libadwaita as adw;
use libadwaita::prelude::AdwDialogExt;

/// `destructive` = postoje upozorenja (crveno dugme za potvrdu), inače suggested.
/// `on_proceed` se poziva posle zatvaranja dijaloga.
pub fn present(
    parent: Option<&gtk4::Widget>,
    title: &str,
    body_markup: &str,
    proceed_label: &str,
    destructive: bool,
    on_proceed: impl Fn() + 'static,
) {
    let dialog = adw::Dialog::new();
    dialog.set_title(title);
    dialog.set_can_close(true);
    // Bez set_content_width — adw::Dialog ga tretira kao fiksnu širinu i ignoriše
    // prirodnu veličinu sadržaja. Širinu određuje max_width_chars labele.

    let content = GtkBox::new(Orientation::Vertical, 12);
    content.set_margin_start(24);
    content.set_margin_end(24);
    content.set_margin_top(24);
    content.set_margin_bottom(12);

    let heading = Label::new(Some(title));
    heading.add_css_class("title-2");
    heading.set_halign(gtk4::Align::Center);
    content.append(&heading);

    let body_label = Label::new(None);
    body_label.set_markup(body_markup);
    body_label.set_use_markup(true);
    body_label.set_wrap(true);
    body_label.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
    // width_chars = minimalna prirodna širina; max_width_chars = prag prelamanja
    body_label.set_width_chars(50);
    body_label.set_max_width_chars(80);
    body_label.set_justify(gtk4::Justification::Center);
    body_label.set_xalign(0.5);
    body_label.set_halign(gtk4::Align::Center);
    body_label.set_hexpand(true);
    body_label.set_selectable(false);
    content.append(&body_label);

    let button_box = GtkBox::new(Orientation::Horizontal, 8);
    button_box.set_margin_top(12);
    button_box.set_homogeneous(true);

    let cancel_btn = Button::with_label("Cancel");
    cancel_btn.set_hexpand(true);

    let proceed_btn = Button::with_label(proceed_label);
    proceed_btn.set_hexpand(true);
    proceed_btn.add_css_class(if destructive { "destructive-action" } else { "suggested-action" });

    button_box.append(&cancel_btn);
    button_box.append(&proceed_btn);
    content.append(&button_box);

    dialog.set_child(Some(&content));

    let dialog_cancel = dialog.clone();
    cancel_btn.connect_clicked(move |_| {
        dialog_cancel.close();
    });

    let dialog_proceed = dialog.clone();
    proceed_btn.connect_clicked(move |_| {
        dialog_proceed.close();
        on_proceed();
    });

    // Upozorenje: Enter ne sme slučajno da potvrdi — fokus na Cancel
    if destructive {
        dialog.set_focus(Some(&cancel_btn));
    }

    dialog.present(parent);
}
