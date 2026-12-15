//! Small Fluent-style building blocks shared by the tabs.

use crate::fluent::{Fluent, glyph, s};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;

/// Button content in WinUI order: icon, then label.
pub fn icon_label(icon: Div, label: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(icon)
        .child(label.into())
}

/// Rounded content card (WinUI card: 8 px radius, 1 px stroke).
pub fn card(f: &Fluent) -> Div {
    div()
        .rounded(px(8.))
        .border_1()
        .border_color(f.stroke)
        .bg(f.card)
}

pub fn vsep(f: &Fluent) -> Div {
    div().flex_none().w(px(1.)).h(s(20.)).mx_1().bg(f.stroke)
}

/// Segmented control: one option selected, the selection marked by a filled
/// segment with an accent pill.
pub fn segmented(
    id: impl Into<SharedString>,
    f: &Fluent,
    options: &[&str],
    selected: usize,
    on_select: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Div {
    let id: SharedString = id.into();
    let on_select = Rc::new(on_select);
    div()
        .flex()
        .flex_none()
        .p(px(2.))
        .gap(px(2.))
        .rounded(px(5.))
        .border_1()
        .border_color(f.stroke)
        .bg(f.subtle_pressed)
        .children(options.iter().enumerate().map(|(ix, label)| {
            let on_select = on_select.clone();
            let is_sel = ix == selected;
            div()
                .id(SharedString::from(format!("{id}-{ix}")))
                .relative()
                .h(s(28.))
                .px_3()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .cursor_pointer()
                .text_sm()
                .text_color(if is_sel { f.text1 } else { f.text2 })
                .when(is_sel, |d| d.bg(f.card).border_1().border_color(f.stroke))
                .when(!is_sel, |d| d.hover(|s| s.bg(f.subtle_hover)))
                .child(label.to_string())
                .when(is_sel, |d| {
                    d.child(
                        div()
                            .absolute()
                            .bottom(px(1.))
                            .left_0()
                            .right_0()
                            .flex()
                            .justify_center()
                            .child(div().flex_1().mx(px(4.)).h(px(3.)).rounded_full().bg(f.accent)),
                    )
                })
                .on_click(move |_, window, cx| on_select(ix, window, cx))
        }))
}

/// WinUI settings card: icon, title and description, control on the right.
pub fn setting_row(
    f: &Fluent,
    icon: char,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    control: impl IntoElement,
) -> Div {
    card(f)
        .flex()
        .items_center()
        .gap_4()
        .px_4()
        .py_3()
        .min_h(s(64.))
        .child(glyph(icon).text_color(f.text1))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().text_sm().child(title.into()))
                .child(div().text_xs().text_color(f.text2).child(description.into())),
        )
        .child(control)
}

pub fn section_title(text: impl Into<SharedString>) -> Div {
    div().pt_3().pb_1().text_sm().font_weight(FontWeight::SEMIBOLD).child(text.into())
}
