//! Info tab: činjenice o učitanom fajlu, bez kontrola — po uzoru na Recast (Source Details):
//! kartica fajla, brojke Video / Audio / Subs / Other, Source, Audio i Subtitles po trakama.
//! Prikazuju se samo trake iz fajla (dodate spoljne trake su u tabeli traka).

use gtk4::prelude::*;
use gtk4::{pango, Box as GtkBox, Orientation};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::app::MkvProcessorApp;
use crate::models::stream::{format_language, Stream};
use crate::models::AppState;

thread_local! {
    /// Sadržaj taba (unutar skrola) — puni se iznova pri učitavanju / uklanjanju fajla.
    static INFO_CONTENT: RefCell<Option<GtkBox>> = RefCell::new(None);
    /// Skrol taba — nov fajl kreće od vrha.
    static INFO_SCROLL: RefCell<Option<gtk4::ScrolledWindow>> = RefCell::new(None);
}

pub fn create_info_tab(app_instance: Rc<RefCell<MkvProcessorApp>>) -> GtkBox {
    let outer = GtkBox::new(Orientation::Vertical, 0);
    let scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vexpand(true)
        .build();
    let content = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .margin_start(12)
        .margin_end(12)
        .margin_bottom(12)
        .build();
    scroll.set_child(Some(&content));
    outer.append(&scroll);
    INFO_CONTENT.with(|c| *c.borrow_mut() = Some(content.clone()));
    INFO_SCROLL.with(|s| *s.borrow_mut() = Some(scroll.clone()));

    let state = app_instance.borrow().state.clone();
    let loaded = state.try_borrow().map(|s| s.input_file.is_some() && !s.streams.is_empty()).unwrap_or(false);
    if loaded {
        fill(&content, &state.borrow());
    } else {
        fill_placeholder(&content);
    }
    outer
}

/// Posle učitavanja fajla (`load_video_file`).
pub fn refresh_info_tab_with_data(state: Rc<RefCell<AppState>>) {
    // U idle-u: pozivalac u tom trenutku još drži stanje pozajmljeno.
    gtk4::glib::idle_add_local_once(move || {
        INFO_CONTENT.with(|c| {
            if let (Some(content), Ok(s)) = (c.borrow().as_ref(), state.try_borrow()) {
                if s.input_file.is_some() && !s.streams.is_empty() {
                    fill(content, &s);
                } else {
                    fill_placeholder(content);
                }
            }
        });
    });
}

/// Posle uklanjanja fajla.
pub fn refresh_info_tab_placeholder() {
    gtk4::glib::idle_add_local_once(|| {
        INFO_CONTENT.with(|c| {
            if let Some(content) = c.borrow().as_ref() {
                fill_placeholder(content);
            }
        });
    });
}

fn clear(content: &GtkBox) {
    while let Some(child) = content.first_child() {
        content.remove(&child);
    }
    INFO_SCROLL.with(|s| {
        if let Some(s) = s.borrow().as_ref() {
            s.vadjustment().set_value(0.0);
        }
    });
}

fn fill_placeholder(content: &GtkBox) {
    clear(content);
    let page = adw::StatusPage::builder()
        .icon_name("video-x-generic-symbolic")
        .title("No File Loaded")
        .description("Open a video to see its tracks and details")
        .vexpand(true)
        .build();
    page.add_css_class("compact");
    content.append(&page);
}

fn fill(content: &GtkBox, state: &AppState) {
    clear(content);
    let Some(path) = state.input_file.as_deref() else { return };
    let source: Vec<&Stream> = state
        .streams
        .iter()
        .filter(|s| s.external_file.is_none() && !s.stream_type.ends_with("_external"))
        .collect();
    let size = std::fs::metadata(path).map(|m| m.len()).ok();

    content.append(&file_card(path));
    content.append(&counts_row(&source));
    content.append(&source_card(path, state, &source, size));

    let audio: Vec<adw::ActionRow> = source.iter().filter(|s| s.stream_type == "audio").map(|s| audio_row(s)).collect();
    if !audio.is_empty() {
        content.append(&tracks_card("audio-x-generic-symbolic", "Audio", audio));
    }
    let subs: Vec<adw::ActionRow> = source.iter().filter(|s| s.stream_type == "subtitle").map(|s| subtitle_row(s)).collect();
    if !subs.is_empty() {
        content.append(&tracks_card("media-view-subtitles-symbolic", "Subtitles", subs));
    }
}

// ------------------------------------------------------------ kartice

/// Ime fajla (jedan red, elipsa u sredini) i folder ispod; tooltip cela putanja.
fn file_card(path: &str) -> gtk4::Frame {
    let p = std::path::Path::new(path);
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let folder = p.parent().map(|d| d.display().to_string()).unwrap_or_default();

    let row = GtkBox::builder()
        .spacing(10)
        .margin_top(10)
        .margin_bottom(10)
        .margin_start(12)
        .margin_end(12)
        .build();
    let icon = gtk4::Image::from_icon_name("video-x-generic-symbolic");
    icon.add_css_class("accent");
    icon.set_valign(gtk4::Align::Center);
    let text = GtkBox::new(Orientation::Vertical, 2);
    text.set_hexpand(true);
    let title = gtk4::Label::builder()
        .xalign(0.0)
        .ellipsize(pango::EllipsizeMode::Middle)
        .single_line_mode(true)
        .css_classes(["heading"])
        .build();
    title.set_text(&name);
    let sub = gtk4::Label::builder()
        .xalign(0.0)
        .ellipsize(pango::EllipsizeMode::Start)
        .single_line_mode(true)
        .css_classes(["caption", "dimmed"])
        .build();
    sub.set_text(&folder);
    text.append(&title);
    text.append(&sub);
    row.append(&icon);
    row.append(&text);

    let frame = card_frame();
    frame.set_child(Some(&row));
    frame.set_tooltip_text(Some(&format!("{name}\n{folder}")));
    frame
}

/// Video / Audio / Subs / Other — male kartice sa brojem (nula prigušena).
fn counts_row(source: &[&Stream]) -> GtkBox {
    let count = |types: &[&str]| source.iter().filter(|s| types.contains(&s.stream_type.as_str())).count();
    let row = GtkBox::builder().spacing(6).homogeneous(true).build();
    for (n, label, tip) in [
        (count(&["video"]), "Video", "Video streams (cover art is counted under Other)"),
        (count(&["audio"]), "Audio", "Audio tracks"),
        (count(&["subtitle"]), "Subs", "Subtitle tracks"),
        (count(&["attachment", "data", "cover_art"]), "Other", "Attachments (fonts), data streams and cover art"),
    ] {
        let number = gtk4::Label::builder()
            .label(n.to_string())
            .css_classes(["title-2", "numeric", if n > 0 { "accent" } else { "dimmed" }])
            .build();
        let caption = gtk4::Label::builder().label(label).css_classes(["caption", "dimmed"]).build();
        let body = GtkBox::builder()
            .orientation(Orientation::Vertical)
            .spacing(2)
            .margin_top(8)
            .margin_bottom(8)
            .build();
        body.append(&number);
        body.append(&caption);
        let frame = card_frame();
        frame.set_child(Some(&body));
        frame.set_tooltip_text(Some(tip));
        row.append(&frame);
    }
    row
}

/// Ključne činjenice o fajlu (ključ prigušen levo, vrednost desno).
fn source_card(path: &str, state: &AppState, source: &[&Stream], size: Option<u64>) -> gtk4::Frame {
    let mut rows: Vec<(&str, String)> = vec![("Container", container_label(path, &state.input_format))];
    if let Some(d) = state.video_duration {
        rows.push(("Duration", format_duration(d)));
    }
    if let Some(s) = size {
        let br = state
            .video_duration
            .filter(|d| *d > 0.0)
            .map(|d| format!(" · {}", format_bitrate(s as f64 * 8.0 / d)))
            .unwrap_or_default();
        rows.push(("Size", format!("{}{br}", format_size(s))));
    }
    if let Some(v) = source.iter().find(|s| s.stream_type == "video") {
        let res = match (v.width, v.height) {
            (Some(w), Some(h)) => format!(" · {w}×{h}"),
            _ => String::new(),
        };
        rows.push(("Video", format!("{}{res}", codec_label(&v.codec))));
        if let Some(f) = v.frame_rate.as_deref().and_then(format_fps) {
            rows.push(("Frame rate", f));
        }
        if let Some(b) = v.bitrate.as_deref().and_then(kbps).map(|k| format_bitrate(k * 1000.0)) {
            rows.push(("Video bitrate", b));
        }
    }
    if let Some(n) = source
        .iter()
        .find(|s| s.stream_type == "chapters")
        .and_then(|s| s.title.as_deref())
        .and_then(|t| t.split_whitespace().next())
        .and_then(|n| n.parse::<u32>().ok())
    {
        rows.push(("Chapters", n.to_string()));
    }

    let (frame, body) = card("document-properties-symbolic", "Source", None);
    let grid = gtk4::Grid::builder().column_spacing(12).row_spacing(4).build();
    for (i, (key, value)) in rows.into_iter().enumerate() {
        let k = gtk4::Label::builder()
            .label(key)
            .xalign(0.0)
            .valign(gtk4::Align::Start)
            .css_classes(["dimmed"])
            .build();
        let v = wrap_label(&value);
        v.set_hexpand(true);
        grid.attach(&k, 0, i as i32, 1, 1);
        grid.attach(&v, 1, i as i32, 1, 1);
    }
    body.append(&grid);
    frame
}

/// Audio / titlovi: lista traka u kartici (broj traka desno u zaglavlju).
fn tracks_card(icon: &str, title: &str, rows: Vec<adw::ActionRow>) -> gtk4::Frame {
    let frame = card_frame();
    let outer = GtkBox::new(Orientation::Vertical, 0);
    outer.append(&header_box(icon, title, Some(&rows.len().to_string())));
    outer.append(&gtk4::Separator::new(Orientation::Horizontal));
    let list = gtk4::ListBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .show_separators(true)
        .build();
    list.add_css_class("card-list");
    for r in &rows {
        list.append(r);
    }
    outer.append(&list);
    frame.set_child(Some(&outer));
    frame
}

/// „AC-3 · 5.1“ / „English · default · 448 kb/s · naslov“.
fn audio_row(s: &Stream) -> adw::ActionRow {
    let mut title = codec_label(&s.codec);
    if let Some(ch) = s.channels.as_deref() {
        title.push_str(&format!(" · {}", channels_label(ch)));
    }
    let mut sub = vec![language(s)];
    if s.is_default {
        sub.push("default".into());
    }
    if let Some(b) = s.bitrate.as_deref().and_then(kbps).map(|k| format_bitrate(k * 1000.0)) {
        sub.push(b);
    }
    if let Some(t) = track_title(s) {
        sub.push(t.to_string());
    }
    track_row(&title, &sub.join(" · "))
}

/// „SRT · text“ / „English · forced · default · naslov“.
fn subtitle_row(s: &Stream) -> adw::ActionRow {
    let kind = if is_image_subtitle(&s.codec) { "image" } else { "text" };
    let mut sub = vec![language(s)];
    if s.is_forced {
        sub.push("forced".into());
    }
    if s.is_default {
        sub.push("default".into());
    }
    if let Some(t) = track_title(s) {
        sub.push(t.to_string());
    }
    track_row(&format!("{} · {kind}", codec_label(&s.codec)), &sub.join(" · "))
}

fn track_row(title: &str, subtitle: &str) -> adw::ActionRow {
    // use-markup se isključuje PRE teksta (naslovi traka mogu imati `&`, `<`).
    let row = adw::ActionRow::builder().use_markup(false).activatable(false).subtitle_lines(2).build();
    row.set_title(title);
    row.set_subtitle(subtitle);
    row
}

// ------------------------------------------------------------ gradivni blokovi

/// Kartica (`view card`, kao u Files tabu).
fn card_frame() -> gtk4::Frame {
    let frame = gtk4::Frame::new(None);
    frame.add_css_class("view");
    frame.add_css_class("card");
    frame
}

/// Zaglavlje kartice kao u Files tabu: ikonica, naslov, stanje desno.
fn header_box(icon: &str, title: &str, right: Option<&str>) -> GtkBox {
    let header = GtkBox::builder()
        .spacing(8)
        .margin_top(6)
        .margin_bottom(6)
        .margin_start(10)
        .margin_end(8)
        .height_request(34)
        .build();
    let image = gtk4::Image::from_icon_name(icon);
    image.add_css_class("accent");
    let label = gtk4::Label::builder().label(title).xalign(0.0).hexpand(true).css_classes(["heading"]).build();
    header.append(&image);
    header.append(&label);
    if let Some(r) = right {
        let l = gtk4::Label::builder().label(r).css_classes(["dimmed", "caption", "numeric"]).build();
        header.append(&l);
    }
    header
}

/// Kartica sa zaglavljem i linijom; vraća i telo (margine 12) za sadržaj.
fn card(icon: &str, title: &str, right: Option<&str>) -> (gtk4::Frame, GtkBox) {
    let frame = card_frame();
    let outer = GtkBox::new(Orientation::Vertical, 0);
    outer.append(&header_box(icon, title, right));
    outer.append(&gtk4::Separator::new(Orientation::Horizontal));
    let body = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(6)
        .margin_top(10)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    outer.append(&body);
    frame.set_child(Some(&outer));
    (frame, body)
}

/// Vrednost koja se prelama (bez `width_chars` minimalna visina preraste prozor).
fn wrap_label(text: &str) -> gtk4::Label {
    let l = gtk4::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(pango::WrapMode::WordChar)
        .width_chars(10)
        .selectable(true)
        .build();
    l.set_text(text);
    l
}

// ------------------------------------------------------------ formatiranje

/// Naslov trake; parser prazan naslov popunjava sa „No title“ — to se ne prikazuje.
fn track_title(s: &Stream) -> Option<String> {
    s.title.as_deref().map(str::trim).filter(|t| !t.is_empty() && *t != "No title").map(String::from)
}

fn language(s: &Stream) -> String {
    format_language(s.language.as_deref().unwrap_or("und"))
}

fn container_label(path: &str, format: &str) -> String {
    let ext = std::path::Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_else(|| format.to_lowercase());
    match ext.as_str() {
        "mkv" | "mka" | "mks" => "Matroska".into(),
        "webm" => "WebM".into(),
        "mp4" | "m4v" => "MP4".into(),
        "mov" => "QuickTime".into(),
        "ts" | "m2ts" | "mts" => "MPEG-TS".into(),
        "avi" => "AVI".into(),
        other => other.to_uppercase(),
    }
}

fn codec_label(codec: &str) -> String {
    match codec {
        "h264" => "H.264",
        "hevc" | "h265" => "HEVC",
        "av1" => "AV1",
        "vp9" => "VP9",
        "vp8" => "VP8",
        "mpeg2video" => "MPEG-2",
        "mpeg4" => "MPEG-4",
        "vc1" => "VC-1",
        "ac3" => "AC-3",
        "eac3" => "E-AC-3",
        "truehd" => "TrueHD",
        "dts" => "DTS",
        "aac" => "AAC",
        "flac" => "FLAC",
        "opus" => "Opus",
        "vorbis" => "Vorbis",
        "mp3" => "MP3",
        "mp2" => "MP2",
        "alac" => "ALAC",
        "subrip" | "srt" => "SRT",
        "ass" => "ASS",
        "ssa" => "SSA",
        "webvtt" => "WebVTT",
        "mov_text" => "TX3G",
        "hdmv_pgs_subtitle" => "PGS",
        "dvd_subtitle" => "VobSub",
        "dvb_subtitle" => "DVB",
        c if c.starts_with("pcm_") => "PCM",
        c => return c.to_uppercase(),
    }
    .to_string()
}

fn is_image_subtitle(codec: &str) -> bool {
    matches!(codec, "hdmv_pgs_subtitle" | "dvd_subtitle" | "dvb_subtitle" | "xsub")
}

fn channels_label(ch: &str) -> String {
    match ch.trim().trim_end_matches(" ch").trim() {
        "1" => "mono".into(),
        "2" => "stereo".into(),
        "3" => "2.1".into(),
        "6" => "5.1".into(),
        "7" => "6.1".into(),
        "8" => "7.1".into(),
        n => format!("{n} ch"),
    }
}

/// „448 kb/s“ → 448.0
fn kbps(s: &str) -> Option<f64> {
    s.split_whitespace().next()?.parse::<f64>().ok().filter(|v| *v > 0.0)
}

/// bit/s → „448 kb/s“ / „4.82 Mb/s“
fn format_bitrate(bps: f64) -> String {
    if bps >= 1_000_000.0 {
        format!("{:.2} Mb/s", bps / 1_000_000.0)
    } else {
        format!("{:.0} kb/s", bps / 1000.0)
    }
}

/// „23.976 fps“ / „24.000 fps“ → „23.976 fps“ / „24 fps“
fn format_fps(s: &str) -> Option<String> {
    let v: f64 = s.split_whitespace().next()?.parse().ok()?;
    let t = format!("{v:.3}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    Some(format!("{t} fps"))
}

/// Decimalne jedinice (GB = 10⁹), jedna decimala — kao Files tab.
fn format_size(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1e9 {
        format!("{:.1} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.1} MB", b / 1e6)
    } else if b >= 1e3 {
        format!("{:.1} kB", b / 1e3)
    } else {
        format!("{bytes} B")
    }
}

fn format_duration(seconds: f64) -> String {
    let s = seconds.round() as u64;
    let (h, m, s) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting() {
        assert_eq!(format_fps("24.000 fps").as_deref(), Some("24 fps"));
        assert_eq!(format_fps("23.976 fps").as_deref(), Some("23.976 fps"));
        assert_eq!(channels_label("6"), "5.1");
        assert_eq!(format_bitrate(448_000.0), "448 kb/s");
        assert_eq!(format_bitrate(4_820_000.0), "4.82 Mb/s");
        assert_eq!(format_duration(734.2), "12:14");
        assert_eq!(format_duration(3725.0), "1:02:05");
        assert_eq!(container_label("/a/b.mkv", "mkv"), "Matroska");
        assert_eq!(codec_label("eac3"), "E-AC-3");
    }
}
