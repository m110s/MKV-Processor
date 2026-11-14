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

         /* Streams tabela - adaptivno */
         .stream-header {
             font-weight: bold;
             padding: 8px;
             border-bottom: 2px solid alpha(currentColor, 0.3);
             background-color: alpha(currentColor, 0.05);
         }
         .stream-row {
             padding: 6px;
         }
         .stream-row-even {
             background-color: alpha(currentColor, 0.03);
         }
         .stream-row:hover {
             background-color: alpha(@accent_color, 0.1);
         }
         .stream-cell {
             padding: 4px 8px;
             font-size: 0.9em;
         }
         .stream-index {
             font-weight: bold;
             min-width: 40px;
         }
         .stream-type {
             font-weight: 500;
             min-width: 60px;
         }
         .stream-codec {
             min-width: 100px;
         }
         .stream-language {
             min-width: 80px;
         }
         .stream-title {
             opacity: 0.7;
             min-width: 120px;
         }

         /* 🎯 FLAT: Stream Drag & Drop Styles - BEZ animacija pomeranja */
         .stream-row-container {
             border-radius: 6px;
             margin: 1px 2px;
             /* UKLONJENO: transition za position/transform animacije */
         }

         .stream-row-container:hover {
             background-color: alpha(@accent_color, 0.08);
         }

         /* Dragging state - semi-transparent sa accent border (STATIČNO) */
         .stream-row-dragging {
             opacity: 0.6;
             background-color: alpha(@accent_color, 0.15);
             border: 2px dashed @accent_color;
             border-radius: 8px;
             box-shadow: 0 4px 12px alpha(@accent_color, 0.3);
             /* UKLONJENO: transform ili position animacije */
         }

         /* Drop target active - accent top border STATIČNO */
         .stream-row-drop-target {
             background-color: alpha(@accent_color, 0.12);
             border-top: 3px solid @accent_color;
             border-radius: 6px;
             box-shadow: 0 -2px 8px alpha(@accent_color, 0.2);
             /* UKLONJENO: sve animacije */
         }

         /* External stream remove button — mimics checkbox indicator */
         .stream-remove-btn {
             min-width: 20px;
             min-height: 20px;
             padding: 0 0 0 1px;
             border-radius: 6px;
             background: @accent_bg_color;
             color: white;
             font-size: 18px;
             font-weight: bold;
         }
         .stream-remove-btn:hover {
             background: @destructive_color;
         }

         /* Drag & Drop oblasti - adaptivno */
         .drop-area {
             border: 3px dashed alpha(currentColor, 0.3);
             border-radius: 12px;
             padding: 40px;
             background: alpha(currentColor, 0.02);
             transition: all 0.3s ease;
         }
         .drop-area:hover {
             border-color: @accent_color;
             background: alpha(@accent_color, 0.05);
         }
         .drop-icon { font-size: 48px; }
         .drop-main-text {
             font-size: 18px;
             font-weight: bold;
             opacity: 0.8;
         }
         .drop-or-text {
             font-size: 14px;
             opacity: 0.6;
         }
         .drop-desc-text {
             font-size: 12px;
             opacity: 0.5;
         }
         .browse-button { font-size: 14px; }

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

         /* MKV Title Styles */
         .title-input-box {
             background-color: alpha(currentColor, 0.02);
             border: 1px solid alpha(currentColor, 0.2);
             border-radius: 8px;
             padding: 4px 0;
             min-height: 40px;
         }
         .title-prefix {
             font-weight: bold;
             color: currentColor;
         }

         /* MKV Title TextView */
         .title-textview {
             background: transparent;
             border: none;
             border-radius: 8px;
             font-family: inherit;
             font-size: inherit;
             margin: 2px;
         }
         .title-textview:focus {
             background-color: alpha(@accent_color, 0.15);
             border: 2px solid @accent_color;
             border-radius: 12px;
             margin: 0px;
         }
         .title-textview text {
             background: transparent;
             color: inherit;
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

         /* Title edit button - accent boja */
         .title-edit-button {
             color: @accent_color;
         }

         .title-edit-button:hover {
             background-color: alpha(@accent_color, 0.1);
         }

         /* Twin Panel Settings Styles */
         .available-panel-header {
             color: currentColor;
             opacity: 0.8;
             font-weight: 600;
         }

         .active-panel-header {
             color: @accent_color;
             font-weight: 700;
         }

         /* Fiksni wrapper sa okvirom */
         .available-panel-list {
             border: 2px solid alpha(currentColor, 0.25);
             border-radius: 12px;
             background-color: alpha(currentColor, 0.02);
             transition: all 0.2s ease;
         }

         .active-panel-list {
             border: 2px solid @accent_color;
             border-radius: 12px;
             background-color: alpha(@accent_color, 0.05);
             box-shadow: 0 0 0 1px alpha(@accent_color, 0.1);
             transition: all 0.2s ease;
         }

         /* Button stilovi */
         .twin-panel-button {
             border: 1.5px solid alpha(currentColor, 0.3);
             background: alpha(currentColor, 0.02);
             color: currentColor;
             transition: all 0.25s ease;
             margin: 2px;
         }

         .twin-panel-button:hover {
             background: alpha(@accent_color, 0.12);
             border-color: @accent_color;
             color: @accent_color;
             box-shadow: 0 2px 6px alpha(@accent_color, 0.2);
         }

         /* Hover efekti za wrapper-e */
         .available-panel-list:hover {
             border-color: alpha(currentColor, 0.4);
             background-color: alpha(currentColor, 0.04);
         }

         .active-panel-list:hover {
             border-color: @accent_color;
             background-color: alpha(@accent_color, 0.08);
             box-shadow: 0 0 0 2px alpha(@accent_color, 0.15);
         }

         /* Lista unutar wrapper-a */
         .twin-panel-wrapper > scrolledwindow > listbox {
             background: transparent;
             border: none;
         }

         /* Twin panel row efekti */
         .twin-panel-wrapper row {
             transition: all 0.2s ease;
             border-radius: 6px;
             margin: 1px 4px;
         }

         .twin-panel-wrapper row:hover {
             background-color: alpha(@accent_color, 0.08);
         }

         .twin-panel-wrapper row.row-selected {
             background-color: alpha(@accent_color, 0.15);
             box-shadow: 2px 0 0 @accent_color;
         }

         .twin-panel-wrapper row.row-selected:hover {
             background-color: alpha(@accent_color, 0.18);
         }

         .twin-panel-wrapper row.row-active {
             transition: background-color 0.1s ease;
         }

         /* Settings Drag & Drop stilovi */
         .dragging-row {
             opacity: 0.5;
             background-color: alpha(@accent_color, 0.2);
             border: 2px dashed @accent_color;
             border-radius: 8px;
             transition: all 0.2s ease;
             box-shadow: 0 4px 12px alpha(@accent_color, 0.3);
         }

         .drop-target-active {
             background-color: alpha(@accent_color, 0.15);
             border-top: 3px solid @accent_color;
             border-radius: 6px;
             transition: all 0.15s ease;
             box-shadow: 0 -2px 8px alpha(@accent_color, 0.2);
         }

         .end-drop-target {
             opacity: 0.6;
             border: 2px dashed alpha(@accent_color, 0.4);
             border-radius: 8px;
             background-color: alpha(@accent_color, 0.02);
             transition: all 0.2s ease;
         }

         .end-drop-active {
             opacity: 1;
             border-color: @accent_color;
             background-color: alpha(@accent_color, 0.1);
         }

         .scroll-drop-active {
             background-color: alpha(@accent_color, 0.08);
             border: 2px solid @accent_color;
         }

         .end-padding {
             opacity: 0.3;
         }

         /* ComboRow - centered layout with inset padding */
         .combo-row-wide {
             padding-left: 50px;
             padding-right: 60px;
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

    css_provider.load_from_data(css_content);

    gtk4::style_context_add_provider_for_display(
        &Display::default().unwrap(),
        &css_provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}
