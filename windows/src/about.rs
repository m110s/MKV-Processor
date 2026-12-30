//! About MKV Processor (Linux: dialogs.rs, AdwAboutDialog): ikonica, ime,
//! verzija, opis, autori, licenca. Windows instalacija nosi i FFmpeg i
//! MKVToolNix (bin\), pa su navedeni sa svojim licencama (licenses\).

use crate::fluent::{Fluent, glyph, icon};
use crate::settings_ui::{Card, Section, about_card, links};
use gpui_kit::*;
use std::sync::Arc;

const NAME: &str = "MKV Processor";
const COMMENTS: &str = "Remux, embed subtitles and add external audio to MKV and MP4 files with FFmpeg or MKVToolNix";
const DEVELOPERS: &str = "Milos, Claude.ai";
const COPYRIGHT: &str = "© 2024–2026";
const WEBSITE: &[(&str, &str)] = &[("github.com/m110s/MKV-Processor", "https://github.com/m110s/MKV-Processor")];
const LICENSE: &[(&str, &str)] = &[("GNU GPL v3.0", "https://www.gnu.org/licenses/gpl-3.0.html")];
/// Uz Windows verziju (installer: bin\ i licenses\)
const FFMPEG: &[(&str, &str)] = &[("ffmpeg.org (GPL v3)", "https://ffmpeg.org")];
const MKVTOOLNIX: &[(&str, &str)] = &[("mkvtoolnix.download (GPL v2)", "https://mkvtoolnix.download")];

fn app_icon() -> Arc<Image> {
    static ICON: std::sync::OnceLock<Arc<Image>> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Svg,
            include_bytes!("../../io.github.m110s.MkvProcessor.svg").to_vec(),
        ))
    })
    .clone()
}

/// Settings › About
pub fn sections(f: &Fluent) -> Vec<Section> {
    vec![
        Section::new(
            "",
            vec![
                about_card(app_icon(), NAME, env!("CARGO_PKG_VERSION"), COMMENTS, f),
                Card::new(glyph(icon::GLOBE), "Website").about("Source code, new versions, reporting problems").control(links("website", WEBSITE)),
                Card::new(glyph(icon::CONTACT), "Developers").about(DEVELOPERS),
                Card::new(glyph(icon::DOCUMENT), "License").about(COPYRIGHT).control(links("license", LICENSE)),
            ],
        ),
        Section::new(
            "Thanks to",
            vec![
                Card::new(glyph(icon::VIDEO), "FFmpeg").about("Reads and writes the files; comes with MKV Processor").control(links("ffmpeg", FFMPEG)),
                Card::new(glyph(icon::VIDEO), "MKVToolNix").about("The other engine; comes with MKV Processor").control(links("mkvtoolnix", MKVTOOLNIX)),
            ],
        ),
    ]
}
