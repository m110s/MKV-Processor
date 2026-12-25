//! Small Fluent-style building blocks shared by the tabs.

use crate::fluent::{Fluent, glyph, s};
use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;

/// Tooltip na elementu sa id-jem (kao GTK `set_tooltip_text`)
pub trait Tip: Sized {
    fn tip(self, text: impl Into<SharedString>) -> Self;

    /// `None` → bez tooltipa
    fn tip_opt(self, text: Option<impl Into<SharedString>>) -> Self {
        match text {
            Some(t) => self.tip(t),
            None => self,
        }
    }
}

impl<E: StatefulInteractiveElement> Tip for E {
    fn tip(self, text: impl Into<SharedString>) -> Self {
        let text: SharedString = text.into();
        self.tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(text.clone()).build(window, cx))
    }
}

/// Sva obaveštenja idu ovuda: tanak okvir u boji naglaska (crven za greške) i zaobljeni
/// uglovi. Mesto ostaje podrazumevano (gore desno), da ne pokriva dugmad dole.
pub fn notify(note: Notification, error: bool, window: &mut Window, cx: &mut App) {
    let f = crate::fluent::fluent(cx);
    let edge = if error { f.critical } else { f.accent };
    let note = note.border_color(edge).rounded(px(8.));
    // Odloženo: pri pokretanju (fajl iz komandne linije) prozor još nema Root
    window.defer(cx, move |window, cx| window.push_notification(note, cx));
}

/// Button content in WinUI order: icon, then label.
pub fn icon_label(icon: Div, label: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(icon)
        .child(label.into())
}

/// Stavka menija sa tekstom od 14 px i višim redom, kao meniji u Windows 11.
///
/// gpui-component crta natpis stavke sa `text_sm` (0,875 rem = 12,25 px uz rem 14) i to
/// ne može da se podesi spolja; zato je natpis sopstveni element (`ElementItem`).
/// Ponaša se kao `PopupMenuItem::new`: `.action()` (prečica se vidi desno),
/// `.on_click()`, `.disabled()`, `.checked()`.
pub fn menu_item(label: impl Into<SharedString>) -> PopupMenuItem {
    let label: SharedString = label.into();
    let text = label.clone();
    PopupMenuItem::element(move |_, _| {
        div().text_size(s(14.)).py(s(4.)).whitespace_nowrap().child(text.clone())
    })
    .accessibility_label(label)
}

/// Kartica (kao Adwaita .card u Linux verziji: radius 12 px, 1 px ivica).
pub fn card(f: &Fluent) -> Div {
    div()
        .rounded(px(12.))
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

/// WinUI: how long the pill of the selected item stretches (ComboBoxItemScaleAnimationDuration)
const PILL_DURATION: std::time::Duration = std::time::Duration::from_millis(167);

/// Accent pill under the selected item (WinUI SelectorBarItemPill): 3 px tall,
/// stretches from 4 to 16 px when selected (ScaleX 1 → 4, KeySpline 0,0,0,1).
/// `key` differs for every choice → the animation starts again when the choice changes.
fn selection_pill(f: &Fluent, key: String) -> impl IntoElement {
    div()
        .absolute()
        .bottom(px(2.))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(
            div().h(px(3.)).rounded_full().bg(f.accent).with_animation(
                ElementId::Name(key.into()),
                Animation::new(PILL_DURATION).with_easing(ease_out_quint()),
                |d, delta| d.w(s(4. + 12. * delta)),
            ),
        )
}

/// Top of a dialog with pages (Preferences): the title and the tabs as folders on one
/// surface that slowly darkens from the dialog's own color at the top to the line under
/// the tabs, so the strip has no upper edge. The selected tab has the dialog's color, a
/// border on top and the sides and no line below, so it opens into the page; accent pill
/// under its label. For dialogs on `chrome_solid` with `.pt(px(0.))` and no `.title()`,
/// edge to edge (the dialog adds only its ✕).
pub fn dialog_tabs(
    id: impl Into<SharedString>,
    f: &Fluent,
    title: &str,
    items: &[(char, &str)],
    selected: usize,
    on_select: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Div {
    let id: SharedString = id.into();
    let on_select = Rc::new(on_select);
    let strip = f.chrome_solid.blend(black().opacity(if f.dark { 0.25 } else { 0.055 }));
    // Dark theme: `stroke` is darker than the background and can't be seen
    let line = if f.dark { white().opacity(0.12) } else { black().opacity(0.12) };
    let hover = f.subtle_hover;
    let tabs = div()
        .relative()
        .w_full()
        .h(s(46.))
        .pt(s(6.))
        .px(s(12.))
        .flex()
        // The line under the strip; the selected tab is drawn over it
        .child(div().absolute().left_0().right_0().bottom_0().h(px(1.)).bg(line))
        .children(items.iter().enumerate().map(|(ix, (ch, label))| {
            let on_select = on_select.clone();
            let is_sel = ix == selected;
            div()
                .id(SharedString::from(format!("{id}-{ix}")))
                .relative()
                .flex_1()
                .h_full()
                .px(s(12.))
                .flex()
                .items_center()
                .justify_center()
                .gap(s(8.))
                .rounded_t(px(8.))
                .cursor_pointer()
                .map(|d| {
                    if is_sel {
                        d.bg(f.chrome_solid)
                            .border_t_1()
                            .border_l_1()
                            .border_r_1()
                            .border_color(line)
                            .text_color(f.text1)
                            .font_weight(FontWeight::SEMIBOLD)
                    } else {
                        d.text_color(f.text2).hover(move |st| st.bg(hover).text_color(f.text1))
                    }
                })
                .child(glyph(*ch))
                .child(label.to_string())
                .when(is_sel, |d| d.child(selection_pill(f, format!("{id}-pill-{ix}"))))
                .on_click(move |_, window, cx| on_select(ix, window, cx))
        }));
    div()
        .w_full()
        .flex_none()
        // The dialog's inner corners (radius 8, border 1)
        .rounded_t(px(7.))
        .bg(linear_gradient(180., linear_color_stop(f.chrome_solid, 0.1), linear_color_stop(strip, 1.)))
        .child(dialog_title(title))
        .child(tabs)
}

/// The title of a dialog without `.title()` (see `dialog_tabs`), same place and size as
/// the component's own; edge to edge
pub fn dialog_title(title: &str) -> Div {
    div()
        .px(px(16.))
        .pt(px(16.))
        .pb(px(8.))
        .text_base()
        .line_height(relative(1.25))
        .font_weight(FontWeight::SEMIBOLD)
        .truncate()
        .child(title.to_string())
}

/// Darkening of the sidebar's top (title + tabs) between two heights, 0 = top of the
/// title, 1 = line under the tabs. A layer over `chrome`, which is transparent on Mica.
pub fn sidebar_shade(f: &Fluent, from: f32, to: f32) -> Background {
    let full = if f.dark { 0.25 } else { 0.055 };
    linear_gradient(
        180.,
        linear_color_stop(black().opacity(full * from), 0.),
        linear_color_stop(black().opacity(full * to), 1.),
    )
}

/// The title part of the sidebar in the title bar: the darkening starts here and
/// continues in `sidebar_tabs`
pub fn sidebar_title_shade(f: &Fluent) -> Div {
    div().absolute().inset_0().bg(sidebar_shade(f, 0., 0.5))
}

/// Main tabs of the sidebar as folders, the same as `dialog_tabs`: the title above and
/// the strip are one surface that slowly darkens down to the line, the selected tab has
/// a border on top and the sides, no line below and no darkening, so it opens into the
/// content. It has no background of its own (Mica shows through), so the darkening and
/// the line are drawn around it and not under it.
pub fn sidebar_tabs(
    id: impl Into<SharedString>,
    f: &Fluent,
    items: &[(char, &str)],
    selected: usize,
    on_select: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Div {
    const HEIGHT: f32 = 46.;
    const TOP: f32 = 6.;
    let id: SharedString = id.into();
    let on_select = Rc::new(on_select);
    // Dark theme: `stroke` is darker than the background and can't be seen
    let line = if f.dark { white().opacity(0.12) } else { black().opacity(0.12) };
    let hover = f.subtle_hover;
    let shaded = |d: Div| d.bg(sidebar_shade(f, 0.5, 1.)).border_b_1().border_color(line);
    let edge = || shaded(div().w(s(12.)).flex_none().h_full());
    div()
        .w_full()
        .h(s(HEIGHT))
        .flex_none()
        .flex()
        .child(edge())
        .children(items.iter().enumerate().map(|(ix, (ch, label))| {
            let on_select = on_select.clone();
            let is_sel = ix == selected;
            let tab = div()
                .id(SharedString::from(format!("{id}-{ix}")))
                .relative()
                .w_full()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .gap(s(8.))
                .rounded_t(px(8.))
                .cursor_pointer()
                .map(|d| {
                    if is_sel {
                        d.border_t_1()
                            .border_l_1()
                            .border_r_1()
                            .border_color(line)
                            .text_color(f.text1)
                            .font_weight(FontWeight::SEMIBOLD)
                    } else {
                        d.text_color(f.text2).hover(move |st| st.bg(hover).text_color(f.text1))
                    }
                })
                .child(glyph(*ch).text_color(f.accent))
                .child(label.to_string())
                .when(is_sel, |d| d.child(selection_pill(f, format!("{id}-pill-{ix}"))))
                .on_click(move |_, window, cx| on_select(ix, window, cx));
            let above = div().w_full().h(s(TOP)).flex_none();
            let column = div().flex_1().h_full().flex().flex_col();
            if is_sel {
                column.child(above.bg(sidebar_shade(f, 0.5, 0.5 + 0.5 * TOP / HEIGHT))).child(tab)
            } else {
                shaded(column).child(above).child(tab)
            }
        }))
        .child(edge())
}

/// AdwToggleGroup bez ikonica (Preferences › Appearance: Light / Auto / Dark):
/// puna širina, 40 px
pub fn toggle_group(
    id: impl Into<SharedString>,
    f: &Fluent,
    labels: &[&str],
    selected: usize,
    on_select: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Div {
    let id: SharedString = id.into();
    let on_select = Rc::new(on_select);
    div()
        .w_full()
        .flex()
        .h(s(40.))
        .p(px(3.))
        .gap(px(3.))
        .rounded(px(9.))
        .bg(f.text1.opacity(0.07))
        .children(labels.iter().enumerate().map(|(ix, label)| {
            let on_select = on_select.clone();
            let is_sel = ix == selected;
            div()
                .id(SharedString::from(format!("{id}-{ix}")))
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .cursor_pointer()
                .font_weight(FontWeight::BOLD)
                .when(is_sel, |d| d.bg(f.card).shadow_xs())
                .when(!is_sel, |d| d.hover(|s| s.bg(f.subtle_hover)))
                .child(label.to_string())
                .on_click(move |_, window, cx| on_select(ix, window, cx))
        }))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    /// Adwaita "suggested-action": puna accent boja
    Suggested,
    /// Adwaita "destructive-action": crvena
    Destructive,
}

/// Veliko dugme na dnu glavnog panela (Remove file / Process file): 250×40
pub fn action_button(
    id: impl Into<ElementId>,
    f: &Fluent,
    kind: ActionKind,
    label: impl Into<SharedString>,
    disabled: bool,
) -> Stateful<Div> {
    let (bg, fg, hover) = match kind {
        ActionKind::Suggested => (f.accent, f.on_accent, f.accent.opacity(0.88)),
        ActionKind::Destructive => (f.critical.opacity(0.16), f.critical, f.critical.opacity(0.24)),
    };
    div()
        .id(id.into())
        .w(s(250.))
        .h(s(40.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .bg(bg)
        .text_color(fg)
        .font_weight(FontWeight::BOLD)
        .child(label.into())
        .when(disabled, |d| d.opacity(0.45))
        .when(!disabled, |d| d.cursor_pointer().hover(move |s| s.bg(hover)))
}
