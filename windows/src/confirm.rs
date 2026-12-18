//! Confirmation dialog with Windows-style keyboard handling.
//!
//! The stock alert dialog runs OK on Enter whatever button looks selected.
//! Here the buttons have one selection, shown with the Windows focus ring:
//! Left/Right/Tab move it, Enter/Space press the selected button, Esc cancels.

use crate::fluent::{fluent, glyph_sized, icon, s};
use gpui_kit::component::{
    WindowExt as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::cell::Cell;
use std::rc::Rc;

actions!(confirm_dialog, [PrevButton, NextButton, PressButton]);

const CONTEXT: &str = "ConfirmButtons";

pub fn bind_keys(cx: &mut App) {
    let ctx = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("left", PrevButton, ctx),
        KeyBinding::new("shift-tab", PrevButton, ctx),
        KeyBinding::new("right", NextButton, ctx),
        KeyBinding::new("tab", NextButton, ctx),
        KeyBinding::new("enter", PressButton, ctx),
        KeyBinding::new("space", PressButton, ctx),
    ]);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Default {
    /// Safe choice for destructive actions.
    Cancel,
    Ok,
}

pub struct Confirm {
    pub title: SharedString,
    pub description: SharedString,
    pub ok_text: SharedString,
    pub danger: bool,
    pub default: Default,
}

/// Provera pre obrade — isti raspored kao Linux dijalog (Queue Quality Check /
/// Check Before Processing): naslov po sredini, tekst, dva jednaka dugmeta.
pub struct Check {
    pub title: SharedString,
    pub content: CheckContent,
    pub ok_text: SharedString,
    /// Ima upozorenja: crveno dugme i izabran Cancel (Enter ne potvrđuje slučajno)
    pub danger: bool,
}

pub enum CheckContent {
    /// (naslov, objašnjenje) po upozorenju
    Warnings(Vec<(SharedString, SharedString)>),
    /// Pango markup iz mkv-core (Queue Quality Check)
    Markup(SharedString),
}

const CANCEL: usize = 0;
const OK: usize = 1;

/// Linux #e66100 (⚠ u Pango tekstu provere)
const WARN_COLOR: u32 = 0xe66100;

enum Body {
    Alert { title: SharedString, description: SharedString },
    Check { title: SharedString, content: CheckContent },
}

pub fn open(
    window: &mut Window,
    cx: &mut App,
    spec: Confirm,
    on_ok: impl Fn(&mut Window, &mut App) + 'static,
) {
    let body = Body::Alert { title: spec.title, description: spec.description };
    open_with(window, cx, body, spec.ok_text, spec.danger, spec.default, on_ok);
}

pub fn open_check(
    window: &mut Window,
    cx: &mut App,
    spec: Check,
    on_ok: impl Fn(&mut Window, &mut App) + 'static,
) {
    let default = if spec.danger { Default::Cancel } else { Default::Ok };
    let body = Body::Check { title: spec.title, content: spec.content };
    open_with(window, cx, body, spec.ok_text, spec.danger, default, on_ok);
}

fn open_with(
    window: &mut Window,
    cx: &mut App,
    body: Body,
    ok_text: SharedString,
    danger: bool,
    default: Default,
    on_ok: impl Fn(&mut Window, &mut App) + 'static,
) {
    let selected = Rc::new(Cell::new(if default == Default::Ok { OK } else { CANCEL }));
    let equal = matches!(body, Body::Check { .. });
    let focus = cx.focus_handle();
    let focused = Rc::new(Cell::new(false));
    let on_ok: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(on_ok);

    // Close the dialog first, then run the action (it may open another dialog).
    let press: Rc<dyn Fn(usize, &mut Window, &mut App)> = {
        let on_ok = on_ok.clone();
        Rc::new(move |button, window, cx| {
            window.close_dialog(cx);
            if button == OK {
                on_ok(window, cx);
            }
        })
    };

    window.open_alert_dialog(cx, move |alert, window, cx| {
        // Take keyboard focus once the dialog is on screen.
        if !focused.replace(true) {
            let focus = focus.clone();
            window.defer(cx, move |window, cx| focus.focus(window, cx));
        }
        let f = fluent(cx).clone();
        let sel = selected.get();

        let ring = |ix: usize, button: Button| {
            div()
                .when(equal, |d| d.flex_1())
                .p(px(2.))
                .rounded(px(6.))
                .border_2()
                .border_color(if sel == ix { f.text1 } else { transparent_black() })
                .child(button)
        };
        let (s1, s2, s3) = (selected.clone(), selected.clone(), selected.clone());
        let (p1, p2, p3) = (press.clone(), press.clone(), press.clone());

        let footer = div()
            .track_focus(&focus)
            .key_context(CONTEXT)
            .on_action(move |_: &PrevButton, window, _| {
                s1.set(CANCEL);
                window.refresh();
            })
            .on_action(move |_: &NextButton, window, _| {
                s2.set(OK);
                window.refresh();
            })
            .on_action(move |_: &PressButton, window, cx| p1(s3.get(), window, cx))
            .w_full()
            .flex()
            .justify_end()
            .gap_2()
            .child(ring(
                CANCEL,
                Button::new("confirm-cancel")
                    .label("Cancel")
                    .min_w(px(96.))
                    .when(equal, |b| b.w_full())
                    .on_click(move |_, window, cx| p2(CANCEL, window, cx)),
            ))
            .child(ring(
                OK,
                Button::new("confirm-ok")
                    .label(ok_text.clone())
                    .min_w(px(96.))
                    .when(equal, |b| b.w_full())
                    .with_variant(if danger {
                        ButtonVariant::Danger
                    } else {
                        ButtonVariant::Primary
                    })
                    .on_click(move |_, window, cx| p3(OK, window, cx)),
            ));

        // Enter that reaches the dialog itself (focus outside the buttons)
        // still follows the selection.
        let (sel_ok, on_ok) = (selected.clone(), on_ok.clone());
        let alert = match &body {
            Body::Alert { title, description } => alert.title(title.clone()).description(description.clone()),
            Body::Check { title, content } => alert.width(px(560.)).child(
                div().flex().flex_col()
                    .w_full()
                    .items_center()
                    .gap(s(12.))
                    .pt(s(8.))
                    .child(div().text_size(s(20.)).font_weight(FontWeight::BOLD).text_color(f.text1).child(title.clone()))
                    .when_some(markup_of(content), |d, text| d.child(crate::markup::render(text, &f)))
                    .children(warnings_of(content).iter().map(|(title, detail)| {
                        div().flex().flex_col()
                            .items_center()
                            .gap(s(2.))
                            .child(
                                div().flex().flex_row()
                                    .gap(s(6.))
                                    .items_center()
                                    .child(glyph_sized(icon::WARNING, 14.).text_color(rgb(WARN_COLOR)))
                                    .child(div().font_weight(FontWeight::BOLD).text_color(f.text1).child(title.clone())),
                            )
                            .child(div().text_color(f.text2).child(detail.clone()))
                    })),
            ),
        };
        alert
            // The theme background is clear over Mica; dialogs stay solid.
            .bg(f.card)
            .footer(footer)
            .on_ok(move |_, window, cx| {
                if sel_ok.get() == OK {
                    on_ok(window, cx);
                }
                true
            })
    });
}

fn markup_of(content: &CheckContent) -> Option<&str> {
    match content {
        CheckContent::Markup(text) => Some(text.as_ref()),
        CheckContent::Warnings(_) => None,
    }
}

fn warnings_of(content: &CheckContent) -> &[(SharedString, SharedString)] {
    match content {
        CheckContent::Warnings(w) => w,
        CheckContent::Markup(_) => &[],
    }
}
