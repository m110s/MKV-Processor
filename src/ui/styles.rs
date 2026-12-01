use gtk4::{CssProvider, gdk::Display};

pub fn setup_css() {
    let css_provider = CssProvider::new();
    let css_content = "
         /* Osnovni stilovi */
         .dim-label { opacity: 0.7; font-size: 0.9em; }
         .bold { font-weight: bold; }
         .rename-entry { margin-left: -7px; }
        /* .heading { font-weight: bold; font-size: 1.1em; } */
         .srt-filename { font-size: 0.7em; opacity: 0.55; }
         .wide-preferences { margin-left: -48px; margin-right: -48px; }
         button { margin: 2px; }
         frame { margin: 4px; padding: 8px; }

         /* File loaded - adaptivan na temu */
         .file-loaded {
             font-weight: bold;
             font-size: 1.1em;
         }

         /* Tabela stream-ova (ColumnView, ui/stream_table.rs) */
         columnview.stream-table {
             background: transparent;
         }
         columnview.stream-table > listview > row > cell {
             padding-top: 4px;
             padding-bottom: 4px;
         }
         /* Linija ispod naslova kolona — ne ide do samih ivica kartice */
         columnview.stream-table > header {
             background-image: linear-gradient(to right,
                 transparent 1.5%, alpha(@view_fg_color, 0.85) 1.5%,
                 alpha(@view_fg_color, 0.85) 98.5%, transparent 98.5%);
             background-size: 100% 1px;
             background-position: bottom;
             background-repeat: no-repeat;
             padding-bottom: 3px;
         }
         /* Naslovi kolona: normalna boja, podebljano (kao stara tabela) */
         /* Manji razmak oko naslova — naslov Default staje u kolonu od 50px */
         columnview.stream-table > header > button {
             padding-left: 2px;
             padding-right: 2px;
         }
         columnview.stream-table > header > button,
         columnview.stream-table > header > button label {
             color: @view_fg_color;
             font-weight: bold;
             font-size: 1em;
             opacity: 1;
         }
         /* Manji checkbox/radio — u proporciji sa tekstom */
         columnview.stream-table checkbutton {
             padding: 0;
             min-height: 0;
         }
         columnview.stream-table check,
         columnview.stream-table radio {
             min-width: 12px;
             min-height: 12px;
             padding: 1px;
             -gtk-icon-size: 12px;
         }
         /* Checkbox ostaje kvadrat (na ovoj veličini Adwaita radijus izgleda kao radio) */
         columnview.stream-table check {
             border-radius: 4px;
         }
         /* Linija ispred/iza reda pri prevlačenju (klasa na ćeliji) */
         columnview.stream-table cell.stream-drop-before {
             box-shadow: inset 0 2px 0 0 @accent_color;
         }
         columnview.stream-table cell.stream-drop-after {
             box-shadow: inset 0 -2px 0 0 @accent_color;
         }
         .stream-drag-icon {
             padding: 6px 12px;
             border-radius: 6px;
             background: @card_bg_color;
             color: @card_fg_color;
             box-shadow: 0 1px 4px alpha(black, 0.3);
         }
         /* ✕ za dodate (eksterne) stream-ove — plavi krug sa belim ✕,
            iste mere kao checkbox u koloni (12px + 2 × 1px padding = 14px) */
         button.stream-remove-btn {
             min-width: 14px;
             min-height: 14px;
             padding: 0;
             margin: 0;
             border: none;
             border-radius: 9999px;
             -gtk-icon-size: 12px;
             color: @accent_fg_color;
             background: @accent_bg_color;
             box-shadow: none;
         }
         button.stream-remove-btn:hover {
             color: @destructive_fg_color;
             background: @destructive_bg_color;
         }
         button.stream-remove-btn:active {
             color: @destructive_fg_color;
             background: shade(@destructive_bg_color, 0.85);
         }

         /* Add ▾ meni uz listu stream-ova — prostran kao glavni meni */
         popover.add-stream-menu > contents {
             min-width: 160px;
         }
         popover.add-stream-menu modelbutton {
             min-height: 38px;
         }

         /* Početna stranica — zona za prevlačenje kao u Recast-u (i Flacsmith-u):
          * isprekidan okvir 3 px, akcentna boja na hover, a dok se prevlači
          * jača pozadina koja pulsira. */
         .dnd-area {
             border: 3px dashed alpha(@borders, 0.5);
             border-radius: 12px;
             background-color: transparent;
             padding: 36px 24px;
             transition: all 200ms cubic-bezier(0.25, 0.46, 0.45, 0.94);
         }
         .dnd-area:hover {
             border-color: @accent_bg_color;
             background-color: alpha(@accent_bg_color, 0.08);
         }
         .dnd-area.drop-active {
             border-color: @accent_bg_color;
             background-color: alpha(@accent_bg_color, 0.15);
             animation: drop-pulse 1.5s ease-in-out infinite;
         }
         /* Adwaita-in okvir za :drop(active) se ne crta preko zone */
         .dnd-area:drop(active) {
             box-shadow: none;
         }
         @keyframes drop-pulse {
             0%, 100% { background-color: alpha(@accent_bg_color, 0.15); }
             50% { background-color: alpha(@accent_bg_color, 0.25); }
         }

         /* Panel trake: menjana vrednost (jezik / naslov / kodna strana) u accent boji */
         row.changed-row .title,
         row.changed-row .subtitle {
             color: @accent_color;
             opacity: 1;
         }

         /* SRT Drop Area */
         .srt-drop-area {
             border: 3px dashed alpha(currentColor, 0.3);
             border-radius: 8px;
             padding: 8px;
             margin: -4px;
             transition: all 0.2s ease;
             background-color: alpha(currentColor, 0.02);
         }
         .srt-drop-area:hover {
             border-color: @accent_color;
             background-color: alpha(@accent_color, 0.05);
         }
         .srt-drop-active {
             border-color: @accent_color;
             background-color: alpha(@accent_color, 0.12);
         }

         /* Main Drop Area Active */
         .drop-area-active {
             border-color: @accent_color;
             background-color: alpha(@accent_color, 0.12);
         }

         /* File Drop Area */
         .file-drop-area {
             border: 3px dashed alpha(currentColor, 0.3);
             border-radius: 12px;
             padding: 16px;
             margin: 8px;
             transition: all 0.2s ease;
             background-color: alpha(currentColor, 0.02);
             min-height: 40px;
         }
         .file-drop-area:hover {
             border-color: @accent_color;
             background-color: alpha(@accent_color, 0.05);
         }
         .file-drop-active {
             border-color: @accent_color;
             background-color: alpha(@accent_color, 0.12);
         }

         /* Files tab lista — padding je na sadržaju reda (desni klik /
            prevlačenje rade na celoj površini reda). Samo za .file-browser,
            ne za sve ListView-e (popup-i ComboRow-a su takođe listview). */
         listview.file-browser > row {
             padding: 0;
             min-height: 0;
         }
         /* Izabran red je već istaknut — bez dodatnog okvira fokusa */
         listview.file-browser > row:selected:focus-visible {
             outline-color: transparent;
         }

         /* Bookmarks (AdwSidebar) — ikonice u accent boji kao u listi fajlova */
         .bookmarks-sidebar row image.icon {
             color: @accent_color;
         }

         /* Recent Files Styles */
         .recent-file-row {
             padding: 4px;
             border-radius: 6px;
             transition: background-color 0.2s ease;
         }
         .recent-file-row:hover {
             background-color: alpha(@accent_color, 0.1);
         }

         /* Recent Files Popover Positioning */
         .recent-files-popover {
             /* Additional styling if needed */
         }

         /* SRT Recent Mini Button - kompaktno dugme */
         .srt-recent-mini-button {
             min-width: 18px;
             min-height: 18px;
             padding: 2px;
             margin: 2px;
             border: 1px solid alpha(currentColor, 0.2);
             border-radius: 50%;
             background: alpha(currentColor, 0.05);
             transition: background-color 0.2s ease, border-color 0.2s ease, color 0.2s ease;
         }

         .srt-recent-mini-button:hover {
             background: alpha(@accent_color, 0.15);
             border-color: @accent_color;
             color: @accent_color;
         }

         .srt-recent-mini-button:active {
             background: alpha(@accent_color, 0.25);
         }

         /* SRT Recent Files Popover */
         .srt-recent-files-popover {
             /* SRT-specific styling if needed */
         }

         /* SRT recent file row */
         .srt-recent-files-popover .recent-file-row {
             padding: 4px;
             border-radius: 6px;
             transition: background-color 0.2s ease;
         }

         .srt-recent-files-popover .recent-file-row:hover {
             background-color: alpha(@accent_color, 0.1);
         }

         /* Settings tab ikone - accent boja */
         preferencespage tab image {
             color: @accent_color;
         }

         /* Sidebar tabovi — standardni AdwInlineViewSwitcher (toggle-group).
            Visina 40px = 2 × 3px padding grupe + 34px toggle (default grupa 34px).
            Ikonice u accent boji (toggle nije `button` čvor). */
         .sidebar-switcher toggle-group > toggle {
             min-height: 34px;
         }

         .sidebar-switcher toggle-group > toggle image {
             color: @accent_color;
         }

         /* Preferences > Appearance: Light/Auto/Dark AdwToggleGroup,
            ista mera (40px grupa, 34px toggle). */
         toggle-group.theme-toggle-group > toggle {
             min-height: 34px;
         }

         /* Stack switcher styling */
         stackswitcher button image {
             color: @accent_color;
         }

         /* Properties dialog tab accent colors */
         .accent-tab tab {
             color: @accent_color;
         }

         .accent-tab tab image {
             color: @accent_color;
         }

         /* Recent Files ikone - accent boja */
         .recent-file-icon {
             color: @accent_color;
         }

         .search-icon {
             color: @accent_color;
         }

         /* Generalno sve ikone u recent files popover */
         .recent-files-popover image {
             color: @accent_color;
         }



         /* Preferences: liste sa redosledom (src/app/prefs_lists.rs) */
         .default-badge {
             font-size: 0.8em;
             font-weight: 700;
             color: @accent_color;
             background-color: alpha(@accent_bg_color, 0.15);
             border-radius: 999px;
             padding: 2px 8px;
         }

         /* Lista je u scroller-u koji nosi izgled kartice (.card) — lista bez svoje */
         .sortable-scroller > viewport > list.boxed-list {
             box-shadow: none;
             border-radius: 0;
             background: transparent;
         }

         .sortable-list row.drag-source-row {
             opacity: 0.4;
         }

         .sortable-list row.drop-before {
             box-shadow: inset 0 2px 0 0 @accent_color;
         }

         .sortable-list row.drop-after {
             box-shadow: inset 0 -2px 0 0 @accent_color;
         }



         /* Engine Indicator Styles */
         .engine-indicator {
             font-size: 0.85em;
             font-weight: 500;
             padding: 2px 6px;
             border-radius: 4px;
             background-color: alpha(currentColor, 0.08);
             border: 1px solid alpha(currentColor, 0.2);
             transition: all 0.2s ease;
         }

         .engine-ffmpeg {
             color: @accent_color;
             background-color: alpha(@accent_color, 0.12);
             border-color: alpha(@accent_color, 0.3);
         }

         .engine-mkvmerge {
             color: @accent_color;
             background-color: alpha(@accent_color, 0.12);
             border-color: alpha(@accent_color, 0.3);
         }

         .engine-indicator:hover {
             background-color: alpha(@accent_color, 0.15);
             border-color: @accent_color;
         }

         /* Status section layout */
         .status-section {
             padding: 4px 8px;
             border-radius: 6px;
             background-color: alpha(currentColor, 0.03);
         }

        /* info-header za naslove u header sekciji */
         .info-header {
             font-weight: bold;
             font-size: 13px;
         }

         /* za podešavanje radiusa na gtk boxu */
         .box-radius {
            border-radius: 8px;          /* da se malo uklopi */
        }

        /* Context menu styling - dodati u postojeći CSS string
        .file-context-menu {
            min-width: 120px;
        }

        /* ========== TOOLTIPS ========== */
        /* Tamna accent boja sa belim tekstom */
        tooltip {
        /* background-color: shade(@accent_bg_color, 0.8);
            color: white;
            border: 1px solid alpha(@accent_bg_color, 0.9); */
            border-radius: 10px;
            padding: 16px 16px;
            box-shadow: 0 2px 6px rgba(0, 0, 0, 0.2);
        }

        tooltip label {
            color: white;
        }

         /* Rename panel icon colors */
         .destructive-color-icon {
             color: @destructive_color;
         }
         .success-color-icon {
             color: @success_color;
         }

         ";

    css_provider.load_from_string(css_content);

    gtk4::style_context_add_provider_for_display(
        &Display::default().unwrap(),
        &css_provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}
