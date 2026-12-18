//! Keyboard Shortcuts (Linux: dialogs.rs `show_shortcuts_dialog`, AdwShortcutsDialog).
//! Isti odeljci i nazivi kao na Linux-u, ali samo prečice koje Windows verzija
//! zaista ima (bez Bookmarks tastature i Menu / Shift+F10). Izgled kao
//! Preferences: naslov odeljka + kartica sa redovima, tasteri kao `Kbd`.

use crate::fluent::{fluent, s};
use crate::preferences::group;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::*;

/// Taster(i) jedne radnje: GPUI zapis (`ctrl-shift-a`) ili oznaka (`↑ ↓`)
enum Keys {
    /// Jedna ili više prečica za istu radnju („ili“)
    Strokes(&'static [&'static str]),
    Label(&'static str),
}

const SECTIONS: &[(&str, &[(&str, Keys)])] = &[
    (
        "General",
        &[
            ("Add Video", Keys::Strokes(&["ctrl-o"])),
            ("Add Subtitle", Keys::Strokes(&["ctrl-t"])),
            ("Add Audio Track", Keys::Strokes(&["ctrl-m"])),
            ("Apply to Folder", Keys::Strokes(&["ctrl-shift-a"])),
            ("Rename Processed Files", Keys::Strokes(&["ctrl-shift-r"])),
            ("Close Rename Files", Keys::Strokes(&["escape"])),
            ("Preferences", Keys::Strokes(&["ctrl-,"])),
            ("Keyboard Shortcuts", Keys::Strokes(&["ctrl-?"])),
        ],
    ),
    (
        "Files",
        &[
            ("Open", Keys::Strokes(&["enter"])),
            ("Parent Folder", Keys::Strokes(&["backspace", "alt-up"])),
            ("Clear Selection", Keys::Strokes(&["escape"])),
            ("Select All", Keys::Strokes(&["ctrl-a"])),
            ("Cut", Keys::Strokes(&["ctrl-x"])),
            ("Copy", Keys::Strokes(&["ctrl-c"])),
            ("Paste", Keys::Strokes(&["ctrl-v"])),
            ("Rename", Keys::Strokes(&["f2"])),
            ("New Folder", Keys::Strokes(&["ctrl-shift-n"])),
            ("Copy Path", Keys::Strokes(&["ctrl-shift-c"])),
            ("Move to Recycle Bin", Keys::Strokes(&["delete"])),
            ("Delete Permanently", Keys::Strokes(&["shift-delete"])),
            ("Refresh", Keys::Strokes(&["f5", "ctrl-r"])),
        ],
    ),
    (
        "Streams",
        &[
            ("Include / Exclude", Keys::Strokes(&["space"])),
            ("Remove Added Track", Keys::Strokes(&["delete"])),
            ("Move Up", Keys::Strokes(&["alt-up"])),
            ("Move Down", Keys::Strokes(&["alt-down"])),
        ],
    ),
    (
        "Lists",
        &[
            ("Previous / Next Stream, File or Queue Entry", Keys::Label("↑ ↓")),
        ],
    ),
];

fn keys(keys: &Keys) -> Div {
    let row = div().flex_none().flex().items_center().gap(s(6.));
    match keys {
        Keys::Label(text) => row.child(Kbd::label(*text)),
        Keys::Strokes(strokes) => row.children(strokes.iter().filter_map(|k| Keystroke::parse(k).ok()).map(Kbd::new)),
    }
}

pub fn open(window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |dialog, window, cx| {
        let f = fluent(cx).clone();
        // Kao Preferences: visok koliko prozor dozvoljava, telo se skroluje
        let height = (f32::from(window.viewport_size().height) - 150.).max(320.);
        let sections = SECTIONS.iter().map(|(title, items)| {
            let rows = items
                .iter()
                .map(|(label, k)| {
                    div()
                        .min_h(s(40.))
                        .pl(s(12.))
                        .pr(s(8.))
                        .flex()
                        .items_center()
                        .gap(s(12.))
                        .child(div().flex_1().min_w_0().child(*label))
                        .child(keys(k))
                        .into_any_element()
                })
                .collect();
            group(&f, title, None, None, rows, true)
        });
        dialog
            .bg(f.card)
            .title("Keyboard Shortcuts")
            .w(px(560.))
            .child(
                div()
                    .id("shortcuts-scroll")
                    .h(px(height))
                    .overflow_y_scroll()
                    .font_family(crate::fluent::ui_font())
                    .child(div().flex().flex_col().gap(s(24.)).pt(s(8.)).pb(s(12.)).children(sections)),
            )
    });
}
