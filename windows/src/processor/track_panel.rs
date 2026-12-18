//! Panel izabrane trake ispod tabele (Linux: ui/track_panel.rs za ugrađene
//! trake, create_srt_section za dodat titl).
//!
//! - Ugrađena traka (video / audio / titl): Language, Title i — za tekstualni
//!   titl — Fix Encoding. Vrednost jednaka izvoru = bez izmene (`None`), inače
//!   ručna; ↶ vraća vrednost iz izvora. Primenjuje se tek pri obradi.
//! - Dodat SRT: Language, Title (prati jezik dok se ne promeni ručno),
//!   Encoding i provera preklapanja.
//! - Dodat audio: Language, Title, Delay; Conversion (Volume / Quality /
//!   Format) je sklopljen jer se retko koristi.

use super::ProcessorView;
use crate::fluent::{Fluent, glyph, glyph_sized, icon, s};
use crate::widgets::{Tip as _, card, menu_item};
use gpui_kit::component::{
    Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{Input, NumberInput},
    menu::DropdownMenu as _,
    switch::Switch,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use mkv_core::catalog;
use mkv_core::models::{Stream, format_language, format_stream_type};

/// Visina reda u Adwaita boxed-list (ComboRow / EntryRow)
const ROW_HEIGHT: f32 = 55.;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Catalog {
    Language,
    Encoding,
}

impl Catalog {
    /// Lista iz Preferences; trenutna vrednost se dodaje na kraj ako je nema
    /// (kao catalog_combo::select_id u GTK verziji — bez snimanja)
    fn items(self, current: &str) -> Vec<String> {
        let st = mkv_core::settings::get();
        let mut ids = match self {
            Catalog::Language => st.languages,
            Catalog::Encoding => st.subtitle_encodings,
        };
        if !current.is_empty() && !ids.iter().any(|id| id.eq_ignore_ascii_case(current)) {
            ids.push(current.to_string());
        }
        ids
    }

    fn label(self, id: &str) -> String {
        match self {
            Catalog::Language => catalog::language_label(id),
            Catalog::Encoding => catalog::encoding_label(id),
        }
    }

    /// (id, tekst) za meni
    fn options(self, current: &str) -> Vec<(String, String)> {
        self.items(current).into_iter().map(|id| { let label = self.label(&id); (id, label) }).collect()
    }
}

/// Eksterni audio, Conversion (Linux: create_audio_section): (vrednost, tekst)
const VOLUMES: [(f32, &str); 5] = [
    (1.0, "No change (100%)"),
    (0.5, "Quiet (50%)"),
    (0.75, "Lower (75%)"),
    (1.25, "Louder (125%)"),
    (1.5, "Much louder (150%)"),
];
const QUALITIES: [(&str, &str); 4] = [
    ("copy", "Copy original (recomm.)"),
    ("320k", "High quality (320k)"),
    ("256k", "Good quality (256k)"),
    ("192k", "Standard quality (192k)"),
];
const FORMATS: [(&str, &str); 4] = [
    ("copy", "Keep original format"),
    ("aac", "Convert to AAC"),
    ("ac3", "Convert to AC3"),
    ("mp3", "Convert to MP3"),
];
/// SpinRow na Linuxu: -60 000 … 60 000 ms (korak 10 je u InputState)
const DELAY_LIMIT: i32 = 60_000;

fn fixed_options(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items.iter().map(|(id, label)| (id.to_string(), label.to_string())).collect()
}

fn volume_id(v: f32) -> String {
    VOLUMES.iter().find(|(x, _)| (x - v).abs() < 0.01).map(|(x, _)| *x).unwrap_or(1.0).to_string()
}

impl ProcessorView {
    // ── Stanje ───────────────────────────────────────────────────────────────

    fn stream(&self, ix: usize) -> Option<&Stream> {
        self.state.streams.iter().find(|s| s.index == ix)
    }

    fn stream_mut(&mut self, ix: usize) -> Option<&mut Stream> {
        self.state.streams.iter_mut().find(|s| s.index == ix)
    }

    /// Naslov „iz izvora“ u panelu: naslov videa se pri obradi briše
    /// (Preferences › Processing), pa je tada izvor prazan
    fn panel_source_title(&self, s: &Stream) -> String {
        if s.stream_type == "video" && mkv_core::settings::get().clear_video_track_name {
            String::new()
        } else {
            s.source_title()
        }
    }

    /// Polje „Title“ prikazuje naslov izabrane trake (bez Change događaja)
    pub(super) fn sync_track_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self
            .selected_stream
            .and_then(|ix| self.stream(ix))
            .map(|s| s.user_title.clone().unwrap_or_else(|| self.panel_source_title(s)))
            .unwrap_or_default();
        self.track_title.update(cx, |input, cx| {
            if input.value() != text {
                input.set_value(text, window, cx);
            }
        });
    }

    /// Kucanje u polju „Title“: jednako izvoru = bez izmene
    pub(super) fn on_track_title_changed(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(ix) = self.selected_stream else { return };
        let Some(source) = self.stream(ix).map(|s| self.panel_source_title(s)) else { return };
        if let Some(s) = self.stream_mut(ix) {
            s.user_title = (text != source).then_some(text);
        }
        cx.notify();
    }

    fn reset_track_title(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(s) = self.stream_mut(ix) {
            s.user_title = None;
        }
        self.sync_track_title(window, cx);
        cx.notify();
    }

    fn set_track_language(&mut self, ix: usize, tag: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = self.stream(ix).map(|s| s.stream_type.clone()) else { return };
        if kind == "srt_external" || kind == "audio_external" {
            // Sledeća dodata traka iste vrste dobija isti jezik; naslov prati
            // jezik dok nije ručno menjan
            let name = catalog::language_name(&tag);
            if kind == "srt_external" {
                self.state.srt_language = tag.clone();
                self.state.srt_language_title = name.clone();
            } else {
                self.state.external_audio_language = tag.clone();
                self.state.external_audio_language_title = name.clone();
            }
            self.state
                .update_external_stream_settings(ix, Some(&tag), Some(&name), None, None, None, None, None);
            self.sync_track_title(window, cx);
        } else if let Some(s) = self.stream_mut(ix) {
            let source = s.source_language_tag();
            s.user_language = (!tag.eq_ignore_ascii_case(&source)).then_some(tag);
        }
        cx.notify();
    }

    fn reset_track_language(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(s) = self.stream_mut(ix) {
            s.user_language = None;
        }
        cx.notify();
    }

    // ── Eksterni audio ───────────────────────────────────────────────────────

    /// Polje Delay prikazuje kašnjenje izabranog eksternog audija
    pub(super) fn sync_audio_delay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let delay = self
            .selected_stream
            .and_then(|ix| self.stream(ix))
            .filter(|s| s.stream_type == "audio_external")
            .map(|s| s.external_delay.unwrap_or(0));
        if let Some(delay) = delay {
            self.audio_delay.update(cx, |input, cx| input.set_value(delay.to_string(), window, cx));
        }
    }

    fn selected_audio(&self) -> Option<usize> {
        self.selected_stream.filter(|&ix| self.stream(ix).is_some_and(|s| s.stream_type == "audio_external"))
    }

    fn set_audio_delay(&mut self, delay: i32, cx: &mut Context<Self>) {
        let Some(ix) = self.selected_audio() else { return };
        let delay = delay.clamp(-DELAY_LIMIT, DELAY_LIMIT);
        self.state.external_audio_delay = delay;
        self.state
            .update_external_stream_settings(ix, None, None, None, None, None, None, Some(delay));
        cx.notify();
    }

    /// Kucanje: prazno ili samo "-" = 0; nevažeći tekst ne menja vrednost
    pub(super) fn on_audio_delay_changed(&mut self, text: &str, cx: &mut Context<Self>) {
        let text = text.trim();
        let value = if text.is_empty() || text == "-" { Some(0) } else { text.parse::<i32>().ok() };
        if let Some(v) = value {
            self.set_audio_delay(v, cx);
        }
    }

    fn set_audio_volume(&mut self, ix: usize, id: String, cx: &mut Context<Self>) {
        let v = id.parse::<f32>().unwrap_or(1.0);
        self.state.external_audio_volume = v;
        self.state
            .update_external_stream_settings(ix, None, None, None, Some(v), None, None, None);
        cx.notify();
    }

    fn set_audio_quality(&mut self, ix: usize, id: String, cx: &mut Context<Self>) {
        self.state.external_audio_quality = id.clone();
        self.state
            .update_external_stream_settings(ix, None, None, None, None, Some(&id), None, None);
        cx.notify();
    }

    fn set_audio_format(&mut self, ix: usize, id: String, cx: &mut Context<Self>) {
        self.state.external_audio_format = id.clone();
        self.state
            .update_external_stream_settings(ix, None, None, None, None, None, Some(&id), None);
        cx.notify();
    }

    fn set_srt_encoding(&mut self, ix: usize, id: String, cx: &mut Context<Self>) {
        self.state.srt_encoding = id.clone();
        self.state
            .update_external_stream_settings(ix, None, None, Some(&id), None, None, None, None);
        cx.notify();
    }

    /// Fix Encoding uključen = titl se pri obradi pretvara iz izabrane kodne
    /// strane u UTF-8; podrazumevana je prva iz Preferences (kao ComboRow)
    fn set_fix_encoding(&mut self, ix: usize, on: bool, cx: &mut Context<Self>) {
        let first = Catalog::Encoding.items("").into_iter().next();
        if let Some(s) = self.stream_mut(ix) {
            s.user_charset = if on { s.user_charset.clone().or(first) } else { None };
        }
        cx.notify();
    }

    fn set_charset(&mut self, ix: usize, id: String, cx: &mut Context<Self>) {
        if let Some(s) = self.stream_mut(ix) {
            s.user_charset = Some(id);
        }
        cx.notify();
    }

    // ── Prikaz ───────────────────────────────────────────────────────────────

    /// Panel za izabranu traku; None kad za nju nema podešavanja
    pub(super) fn render_track_panel(&self, f: &Fluent, cx: &mut Context<Self>) -> Option<AnyElement> {
        let s = self.selected_stream.and_then(|ix| self.stream(ix))?;
        let locked = self.job.is_some();
        match s.stream_type.as_str() {
            "srt_external" => Some(self.render_srt_panel(s, f, locked, cx)),
            "audio_external" => Some(self.render_audio_panel(s, f, locked, cx)),
            _ if s.is_editable_track() => Some(self.render_embedded_panel(s, f, locked, cx)),
            _ => None,
        }
    }

    fn render_embedded_panel(&self, s: &Stream, f: &Fluent, locked: bool, cx: &mut Context<Self>) -> AnyElement {
        let ix = s.index;
        let glyph_char = match s.stream_type.as_str() {
            "video" => icon::VIDEO,
            "audio" => icon::AUDIO,
            _ => icon::SUBTITLE,
        };
        let mut parts = vec![format_stream_type(&s.stream_type).to_string(), s.codec.to_uppercase()];
        match s.stream_type.as_str() {
            "video" => {
                if let (Some(w), Some(h)) = (s.width, s.height) {
                    parts.push(format!("{}×{}", w, h));
                }
            }
            "audio" => parts.extend(s.channels.as_deref().map(|c| match c {
                "1" => "mono".to_string(),
                "2" => "stereo".to_string(),
                "6" => "5.1".to_string(),
                "8" => "7.1".to_string(),
                c => format!("{} ch", c),
            })),
            _ => {}
        }
        parts.push(format!("#{}", ix));
        let note = (!s.selected).then_some("not in the output — check it in the list");

        // Language (izvor u podnaslovu, ↶ kad je menjan)
        let source = s.source_language_tag();
        let current = s.user_language.clone().unwrap_or_else(|| source.clone());
        let language = row(f)
            .child(row_title(f, "Language", Some(format!("Source: {}", format_language(&source))), s.user_language.is_some()))
            .when(s.user_language.is_some() && !locked, |d| {
                d.child(reset_button(("lang-reset", ix), "Back to the language from the file").on_click(cx.listener(
                    move |this, _, _, cx| this.reset_track_language(ix, cx),
                )))
            })
            .child(self.choice(("lang", ix), Catalog::Language.options(&current), &current, locked, cx, move |this, id, window, cx| {
                this.set_track_language(ix, id, window, cx)
            }));

        let video_note = (s.stream_type == "video" && mkv_core::settings::get().clear_video_track_name)
            .then_some("Video track titles are removed (Preferences › Processing) — a title typed here is kept");
        let mut rows = vec![language.into_any_element(), self.title_row(s, video_note, f, locked, cx)];

        // Fix Encoding: samo ugrađen tekstualni titl
        if s.is_text_subtitle() {
            let on = s.user_charset.is_some();
            let description = match &s.user_charset {
                Some(cs) => format!("Converted from {} to UTF-8", catalog::encoding_label(cs)),
                None => "Off — the text is copied as is (use when letters show wrong, e.g. \u{201c}Ä\u{201d} instead of \u{201c}č\u{201d})".to_string(),
            };
            rows.push(
                row(f)
                    .child(row_title(f, "Fix Encoding", Some(description), false))
                    .child(
                        Switch::new(("fix-enc", ix))
                            .checked(on)
                            .disabled(locked)
                            .on_click(cx.listener(move |this, on: &bool, _, cx| this.set_fix_encoding(ix, *on, cx))),
                    )
                    .into_any_element(),
            );
            if let Some(cs) = s.user_charset.clone() {
                rows.push(
                    row(f)
                        .pl(crate::fluent::s(32.))
                        .child(row_title(f, "Written In", None, false))
                        .child(self.choice(("charset", ix), Catalog::Encoding.options(&cs), &cs, locked, cx, move |this, id, _, cx| {
                            this.set_charset(ix, id, cx)
                        }))
                        .into_any_element(),
                );
            }
        }

        panel(f, glyph_char, parts.join(" · "), None, note, rows).into_any_element()
    }

    fn render_srt_panel(&self, s: &Stream, f: &Fluent, locked: bool, cx: &mut Context<Self>) -> AnyElement {
        let ix = s.index;
        let file = s.external_file.clone().unwrap_or_default();
        let heading = format!("Subtitle · {}", mkv_core::utils::get_filename_from_path(&file));
        let language = s.external_language.clone().unwrap_or_else(|| self.state.srt_language.clone());
        let encoding = s.external_encoding.clone().unwrap_or_else(|| self.state.srt_encoding.clone());
        let overlaps = self
            .srt_checks
            .get(&file)
            .map(|c| c.describe())
            .unwrap_or_else(|| "Could not read file".to_string());
        let encoding_tip = self.encoding_tips.get(&file).cloned().unwrap_or_else(|| "Choose subtitle encoding".to_string());

        let rows = vec![
            row(f)
                .child(row_title(f, "Language", None, false))
                .child(self.choice(("srt-lang", ix), Catalog::Language.options(&language), &language, locked, cx, move |this, id, window, cx| {
                    this.set_track_language(ix, id, window, cx)
                }))
                .into_any_element(),
            self.title_row(s, None, f, locked, cx),
            row(f)
                .child(row_title(f, "Encoding", None, false))
                .child(
                    // Kako je kodna strana prepoznata (Linux: tooltip encoding_combo-a)
                    div()
                        .id(("srt-enc-tip", ix))
                        .tip(encoding_tip)
                        .child(self.choice(("srt-enc", ix), Catalog::Encoding.options(&encoding), &encoding, locked, cx, move |this, id, _, cx| {
                            this.set_srt_encoding(ix, id, cx)
                        })),
                )
                .into_any_element(),
            row(f)
                .child(row_title(f, "Overlaps", None, false))
                .child(div().text_sm().text_color(f.text2).child(overlaps))
                .into_any_element(),
        ];
        panel(f, icon::SUBTITLE, heading, Some(file), None, rows).into_any_element()
    }

    fn render_audio_panel(&self, s: &Stream, f: &Fluent, locked: bool, cx: &mut Context<Self>) -> AnyElement {
        let ix = s.index;
        let file = s.external_file.clone().unwrap_or_default();
        let heading = format!("Audio · {}", mkv_core::utils::get_filename_from_path(&file));
        let language = s.external_language.clone().unwrap_or_else(|| self.state.external_audio_language.clone());
        let volume = volume_id(s.external_volume.unwrap_or(1.0));
        let quality = s.external_quality.clone().unwrap_or_else(|| "copy".into());
        let format = s.external_format.clone().unwrap_or_else(|| "copy".into());
        let converted = volume != volume_id(1.0) || quality != "copy" || format != "copy";
        let open = self.conversion_open;
        // MKVMerge ne konvertuje audio (Preferences › Processing › Engine)
        let mkvmerge = self.state.processing_engine == "mkvmerge";
        let conversion_note = if mkvmerge {
            "Not available with MKVMerge"
        } else if converted {
            "Audio will be re-encoded"
        } else {
            "Keep original"
        };

        let mut rows = vec![
            row(f)
                .child(row_title(f, "Language", None, false))
                .child(self.choice(
                    ("audio-lang", ix),
                    Catalog::Language.options(&language),
                    &language,
                    locked,
                    cx,
                    move |this, id, window, cx| this.set_track_language(ix, id, window, cx),
                ))
                .into_any_element(),
            self.title_row(s, None, f, locked, cx),
            row(f)
                .child(row_title(f, "Delay (ms)", Some("Positive = later, negative = earlier".into()), false))
                .child(div().w(crate::fluent::s(150.)).child(NumberInput::new(&self.audio_delay).disabled(locked)))
                .into_any_element(),
            // Retko korišćeno — sklopljeno; podnaslov kaže da li je nešto promenjeno
            row(f)
                .id(("conversion", ix))
                .cursor_pointer()
                .child(row_title(
                    f,
                    "Conversion",
                    Some(conversion_note.into()),
                    false,
                ))
                .child(
                    div()
                        .px_2()
                        .child(glyph_sized(if open { icon::CHEVRON_UP } else { icon::CHEVRON_DOWN }, 12.).text_color(f.text2)),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.conversion_open = !this.conversion_open;
                    cx.notify();
                }))
                .into_any_element(),
        ];
        if open {
            let nested = |title: &str| {
                row(f)
                    .id(SharedString::from(format!("conv-{title}")))
                    .pl(crate::fluent::s(32.))
                    .child(row_title(f, title, None, false))
                    .when(mkvmerge, |d| {
                        d.tooltip(|window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(mkv_core::prefs::CONVERSION_NEEDS_FFMPEG).build(window, cx)
                        })
                    })
            };
            rows.push(
                nested("Volume")
                    .child(self.choice(
                        ("audio-volume", ix),
                        VOLUMES.iter().map(|(v, l)| (v.to_string(), l.to_string())).collect(),
                        &volume,
                        locked || mkvmerge,
                        cx,
                        move |this, id, _, cx| this.set_audio_volume(ix, id, cx),
                    ))
                    .into_any_element(),
            );
            rows.push(
                nested("Quality")
                    .child(self.choice(
                        ("audio-quality", ix),
                        fixed_options(&QUALITIES),
                        &quality,
                        locked || mkvmerge,
                        cx,
                        move |this, id, _, cx| this.set_audio_quality(ix, id, cx),
                    ))
                    .into_any_element(),
            );
            rows.push(
                nested("Format")
                    .child(self.choice(
                        ("audio-format", ix),
                        fixed_options(&FORMATS),
                        &format,
                        locked || mkvmerge,
                        cx,
                        move |this, id, _, cx| this.set_audio_format(ix, id, cx),
                    ))
                    .into_any_element(),
            );
        }
        panel(f, icon::AUDIO, heading, Some(file), None, rows).into_any_element()
    }

    /// Red „Title“ (Adwaita EntryRow): mali naslov iznad polja, ↶ ili olovka desno
    fn title_row(&self, s: &Stream, tooltip: Option<&'static str>, f: &Fluent, locked: bool, cx: &mut Context<Self>) -> AnyElement {
        let ix = s.index;
        let changed = s.user_title.is_some();
        let reset_tip = if s.is_external() { "Back to the language name" } else { "Back to the title from the file" };
        row(f)
            .id(("title-row", ix))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().text_xs().text_color(if changed { f.accent } else { f.text2 }).child("Title"))
                    .child(Input::new(&self.track_title).appearance(false).px_0().text_base().disabled(locked)),
            )
            .when(changed && !locked, |d| {
                d.child(
                    reset_button(("title-reset", ix), reset_tip)
                        .on_click(cx.listener(move |this, _, window, cx| this.reset_track_title(ix, window, cx))),
                )
            })
            .when(!changed, |d| d.child(div().px_2().child(glyph(icon::EDIT).text_color(f.text2))))
            .when_some(tooltip, |d, tip| {
                d.tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip).build(window, cx))
            })
            .into_any_element()
    }

    /// Izbor iz kataloga (Adwaita ComboRow): vrednost + strelica, meni sa listom iz Preferences
    fn choice(
        &self,
        id: impl Into<ElementId>,
        options: Vec<(String, String)>,
        current: &str,
        locked: bool,
        cx: &mut Context<Self>,
        on_pick: impl Fn(&mut Self, String, &mut Window, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        let view = cx.weak_entity();
        let on_pick = std::rc::Rc::new(on_pick);
        let current = current.to_string();
        let label = options
            .iter()
            .find(|(id, _)| id.eq_ignore_ascii_case(&current))
            .map(|(_, l)| l.clone())
            .unwrap_or_else(|| current.clone());
        Button::new(id)
            .ghost()
            .disabled(locked)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(s(8.))
                    .text_base()
                    .font_weight(FontWeight::NORMAL)
                    .child(label)
                    .child(glyph_sized(icon::CHEVRON_DOWN, 10.)),
            )
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let mut menu = menu.min_w(px(240.)).max_h(px(420.)).scrollable(true);
                for (id, label) in &options {
                    let (v, on_pick, picked) = (view.clone(), on_pick.clone(), id.clone());
                    menu = menu.item(
                        menu_item(label.clone()).checked(id.eq_ignore_ascii_case(&current)).on_click(
                            move |_, window, cx| {
                                let picked = picked.clone();
                                v.update(cx, |this, cx| on_pick(this, picked, window, cx)).ok();
                            },
                        ),
                    );
                }
                menu
            })
    }
}

/// Zaglavlje (ikonica, naslov, napomena desno) + boxed-list kartica
/// (Linux: margine 8, gore 4; zaglavlje 12 / 12, dole 6)
fn panel(f: &Fluent, ch: char, heading: String, tooltip: Option<String>, note: Option<&str>, rows: Vec<AnyElement>) -> Div {
    let count = rows.len();
    div()
        .flex_none()
        .mx(s(8.))
        .mt(s(4.))
        .flex()
        .flex_col()
        .child(
            div()
                .id("track-panel-header")
                .mx(s(12.))
                .mb(s(6.))
                .flex()
                .items_center()
                .gap(s(8.))
                .child(glyph(ch).text_color(f.accent))
                .child(div().min_w_0().truncate().font_weight(FontWeight::BOLD).child(heading))
                .child(div().flex_1())
                .when_some(note, |d, n| d.child(div().text_xs().text_color(f.text2).child(n.to_string())))
                .when_some(tooltip, |d, tip| {
                    d.tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
                }),
        )
        .child(card(f).flex().flex_col().children(rows.into_iter().enumerate().map(|(i, r)| {
            div().when(i + 1 < count, |d| d.border_b_1().border_color(f.divider)).child(r)
        })))
}

fn row(f: &Fluent) -> Div {
    let _ = f;
    div().min_h(s(ROW_HEIGHT)).pl(s(12.)).pr(s(8.)).flex().items_center().gap(s(8.))
}

/// Naslov reda; izmenjena vrednost = naslov u accent boji (kao "changed-row" na Linuxu)
fn row_title(f: &Fluent, title: &str, subtitle: Option<String>, changed: bool) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .py(s(6.))
        .flex()
        .flex_col()
        .child(div().text_color(if changed { f.accent } else { f.text1 }).child(title.to_string()))
        .when_some(subtitle, |d, sub| {
            d.child(div().text_xs().text_color(if changed { f.accent } else { f.text2 }).child(sub))
        })
}

fn reset_button(id: impl Into<ElementId>, tooltip: &'static str) -> Button {
    Button::new(id).ghost().small().tooltip(tooltip).child(glyph(icon::UNDO))
}
