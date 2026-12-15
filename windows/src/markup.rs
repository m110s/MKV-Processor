//! Mali Pango podskup → gpui tekst. Tekstovi provera (Queue Quality Check)
//! nastaju u mkv-core kao Pango markup za GTK; ovde se crtaju isto, bez
//! posebne verzije teksta za Windows.
//!
//! Podržano: `<span foreground="#rrggbb" weight="bold" alpha="60%" size="large">`,
//! `<b>`, `<tt>`, entiteti `&amp; &lt; &gt; &quot; &apos;`, `\n` = novi red.

use crate::fluent::{Fluent, mono_font, s, ui_font};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Attr {
    color: Option<u32>,
    bold: bool,
    /// 0–1; množi boju
    alpha: Option<f32>,
    mono: bool,
    large: bool,
}

#[derive(Debug, PartialEq)]
struct Span {
    len: usize,
    attr: Attr,
}

#[derive(Default, Debug)]
struct Line {
    text: String,
    spans: Vec<Span>,
}

impl Line {
    fn push(&mut self, text: &str, attr: Attr) {
        if text.is_empty() {
            return;
        }
        self.text.push_str(text);
        match self.spans.last_mut() {
            Some(last) if last.attr == attr => last.len += text.len(),
            _ => self.spans.push(Span { len: text.len(), attr }),
        }
    }

    fn large(&self) -> bool {
        !self.spans.is_empty() && self.spans.iter().all(|s| s.attr.large)
    }
}

fn parse(markup: &str) -> Vec<Line> {
    let mut lines = vec![Line::default()];
    let mut stack: Vec<Attr> = vec![Attr::default()];
    let mut rest = markup;
    while !rest.is_empty() {
        let attr = *stack.last().unwrap();
        if let Some(tag) = rest.strip_prefix('<') {
            let end = tag.find('>').unwrap_or(tag.len());
            let body = &tag[..end];
            rest = tag.get(end + 1..).unwrap_or("");
            if body.starts_with('/') {
                if stack.len() > 1 {
                    stack.pop();
                }
            } else {
                stack.push(open_tag(body, attr));
            }
        } else if let Some(ent) = rest.strip_prefix('&') {
            let end = ent.find(';').unwrap_or(0);
            let ch = match &ent[..end] {
                "amp" => "&",
                "lt" => "<",
                "gt" => ">",
                "quot" => "\"",
                "apos" => "'",
                _ => "&",
            };
            lines.last_mut().unwrap().push(ch, attr);
            rest = if end > 0 { &ent[end + 1..] } else { ent };
        } else {
            let end = rest.find(['<', '&', '\n']).unwrap_or(rest.len());
            let end = if end == 0 { 1 } else { end };
            let (chunk, tail) = rest.split_at(end);
            if chunk == "\n" {
                lines.push(Line::default());
            } else {
                lines.last_mut().unwrap().push(chunk, attr);
            }
            rest = tail;
        }
    }
    lines
}

fn open_tag(body: &str, mut attr: Attr) -> Attr {
    let name = body.split_whitespace().next().unwrap_or("");
    match name {
        "b" => attr.bold = true,
        "tt" => attr.mono = true,
        "span" => {
            for (key, value) in attributes(body) {
                match key {
                    "foreground" => attr.color = u32::from_str_radix(value.trim_start_matches('#'), 16).ok(),
                    "weight" => attr.bold = value == "bold",
                    "alpha" => attr.alpha = value.trim_end_matches('%').parse::<f32>().ok().map(|p| p / 100.),
                    "size" => attr.large = matches!(value, "large" | "x-large" | "xx-large"),
                    _ => {}
                }
            }
        }
        _ => {}
    }
    attr
}

/// `key="value"` parovi iz taga
fn attributes(body: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let mut rest = body.split_once(char::is_whitespace).map(|(_, r)| r).unwrap_or("");
    while let Some((key, after)) = rest.split_once("=\"") {
        let Some((value, tail)) = after.split_once('"') else { break };
        out.push((key.trim(), value));
        rest = tail;
    }
    out
}

/// Tekst po sredini (kao Linux labela u dijalogu provere)
pub fn render(markup: &str, f: &Fluent) -> Div {
    div().w_full().flex().flex_col().children(parse(markup).into_iter().map(|line| {
        if line.text.is_empty() {
            return div().h(s(10.)).into_any_element();
        }
        let large = line.large();
        let runs = line
            .spans
            .iter()
            .map(|span| {
                let a = span.attr;
                let mut font = font(if a.mono { mono_font() } else { ui_font() });
                if a.bold {
                    font.weight = FontWeight::BOLD;
                }
                let color: Hsla = a.color.map(|c| rgb(c).into()).unwrap_or(f.text1);
                TextRun {
                    len: span.len,
                    font,
                    color: color.opacity(a.alpha.unwrap_or(1.)),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                }
            })
            .collect();
        div()
            .w_full()
            .text_center()
            .when(large, |d| d.text_size(s(17.)).pt(s(2.)).pb(s(2.)))
            .child(StyledText::new(line.text).with_runs(runs))
            .into_any_element()
    }))
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn parses_qc_markup() {
        let lines = parse(
            "<span size=\"large\" weight=\"bold\">Name match check</span>\n<span foreground=\"#c01c28\" weight=\"bold\">✗</span> 1 &amp; 2:\n  • <tt>a&lt;b</tt>",
        );
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].text, "Name match check");
        assert!(lines[0].large());
        assert_eq!(lines[1].text, "✗ 1 & 2:");
        assert_eq!(lines[1].spans[0].attr.color, Some(0xc01c28));
        assert!(lines[1].spans[0].attr.bold);
        assert!(!lines[1].spans[1].attr.bold);
        assert_eq!(lines[2].text, "  • a<b");
        assert!(lines[2].spans.last().unwrap().attr.mono);
    }

    #[test]
    fn alpha_and_empty_lines() {
        let lines = parse("a\n\n<span alpha=\"60%\">dim</span>");
        assert_eq!(lines.len(), 3);
        assert!(lines[1].text.is_empty());
        assert_eq!(lines[2].spans[0].attr.alpha, Some(0.6));
    }
}
