//! Keyboard Shortcuts (Linux: dialogs.rs `show_shortcuts_dialog`, AdwShortcutsDialog).
//! Isti odeljci i nazivi kao na Linux-u, ali samo prečice koje Windows verzija
//! zaista ima (bez Bookmarks tastature i Menu / Shift+F10). Izgled kao
//! Preferences: naslov odeljka + kartica sa redovima, tasteri kao `Kbd`.

use crate::settings_ui::{KeySection, Keys, SETTINGS_KEYS, Section, shortcut_sections};

const SECTIONS: &[KeySection] = &[
    (
        "General",
        &[
            ("Add Video", Keys::Strokes(&["ctrl-o"])),
            ("Add Subtitle", Keys::Strokes(&["ctrl-t"])),
            ("Add Audio Track", Keys::Strokes(&["ctrl-m"])),
            ("Apply to Folder", Keys::Strokes(&["ctrl-shift-a"])),
            ("Rename Processed Files", Keys::Strokes(&["ctrl-shift-r"])),
            ("Close Rename Files", Keys::Strokes(&["escape"])),
            ("Settings", Keys::Strokes(&["ctrl-,"])),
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
    SETTINGS_KEYS,
];

/// Settings › Keyboard shortcuts
pub fn sections() -> Vec<Section> {
    shortcut_sections(SECTIONS)
}
