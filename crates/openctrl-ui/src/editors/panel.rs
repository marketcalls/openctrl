//! The settings on the right: their frame, and the rows that both windows have.

use super::{PANEL, Sign};
use crate::controls::small;
use crate::parts::{SEMIBOLD, pressable, reachable};
use crate::theme::Theme;
use gpui::{
    AnyElement, BoxShadow, Div, FontWeight, InteractiveElement, ParentElement, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Toggled, div, prelude::FluentBuilder, px, rgba,
};

/// Of the words before a control.
pub const LABEL: f32 = 78.0;
pub const GAP: f32 = 12.0;
/// Between the sides of the panel.
pub const INSIDE: f32 = PANEL - 1.0 - 2.0 * 18.0;

/// The frame. First a [`heading`], and then the rows.
pub fn settings(theme: &Theme) -> Stateful<Div> {
    div()
        .id("settings")
        .w(px(PANEL))
        .flex_none()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .px(px(18.0))
        .pt(px(16.0))
        .pb(px(16.0))
        .border_l_1()
        .border_color(theme.line)
}

pub fn heading(title: impl Into<SharedString>, theme: &Theme) -> Div {
    between()
        .h(px(28.0))
        .text_size(px(14.0))
        .line_height(px(20.0))
        .font_weight(SEMIBOLD)
        .text_color(theme.text)
        .child(title.into())
}

/// Quiet words at the right end that can be pressed.
pub fn action(name: &'static str, theme: &Theme) -> Stateful<Div> {
    let theme = *theme;
    reachable(pressable(name, name), &theme)
        .debug_selector(move || name.into())
        .flex_none()
        .rounded(px(4.0))
        .text_size(px(13.0))
        .line_height(px(18.0))
        .font_weight(FontWeight::NORMAL)
        .text_color(theme.muted)
        .hover(move |action| action.text_color(theme.text))
        .child(name)
}

pub fn between() -> Div {
    div().flex_none().flex().items_center().justify_between()
}

pub fn labeled(label: &'static str, theme: &Theme) -> Div {
    let label = small(label, theme)
        .w(px(LABEL))
        .flex_none()
        .whitespace_nowrap();
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(GAP))
        .child(label)
}

pub fn toggled(on: bool) -> Toggled {
    if on { Toggled::True } else { Toggled::False }
}

/// One of a few that stand beside each other in [`choices`]. Without a label before the row, its own name is enough.
pub fn choice(label: &'static str, name: &'static str, on: bool, theme: &Theme) -> Stateful<Div> {
    let theme = *theme;
    let shadow = BoxShadow::new(px(0.0), px(1.0), rgba(0x1f112626).into()).blur_radius(px(2.0));
    let id = match label {
        "" => name.to_string(),
        label => format!("{label}: {name}"),
    };
    let selector = id.clone();
    reachable(pressable(id.clone(), id), &theme)
        .debug_selector(move || selector)
        .aria_toggled(toggled(on))
        .flex_grow(1.0)
        .h(px(26.0))
        .flex()
        .items_center()
        .justify_center()
        .px(px(6.0))
        .rounded(px(5.0))
        .when(on, |cell| cell.bg(theme.raised).shadow(vec![shadow]))
        .when(!on, |cell| cell.hover(|cell| cell.bg(theme.quiet_hover)))
        .text_size(px(12.0))
        .line_height(px(16.0))
        .font_weight(if on { SEMIBOLD } else { FontWeight::NORMAL })
        .whitespace_nowrap()
        .child(name)
}

pub fn choices(label: &'static str, cells: Vec<Stateful<Div>>, theme: &Theme) -> Div {
    let strip = div()
        .flex_1()
        .h(px(30.0))
        .flex()
        .items_center()
        .gap(px(2.0))
        .px(px(2.0))
        .rounded(px(6.0))
        .bg(theme.quiet)
        .children(cells);
    let row = match label {
        "" => div().flex().items_center(),
        label => labeled(label, theme),
    };
    row.h(px(34.0)).flex_none().child(strip)
}

/// One switch over the whole width, or two beside each other. Each has its words before it.
pub fn switches(all: Vec<(AnyElement, AnyElement)>) -> Div {
    let several = all.len() > 1;
    let switches = all.into_iter().map(|(label, switch)| {
        between()
            .min_h(px(28.0))
            .gap(px(8.0))
            .when(several, |one| one.w(px(112.0)))
            // Wide letters take a second line, and the switch stays where it is.
            .child(div().min_w_0().child(label))
            .child(switch)
    });
    let switches: Vec<_> = switches.collect();
    match several {
        true => between().children(switches),
        false => div().flex_none().children(switches),
    }
}

/// A row that does something at once, such as "This moment as a picture".
pub fn act(
    sign: Sign,
    label: &'static str,
    detail: impl Into<SharedString>,
    theme: &Theme,
) -> Stateful<Div> {
    let theme = *theme;
    reachable(pressable(label, label), &theme)
        .debug_selector(move || label.into())
        .h(px(36.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(11.0))
        .px(px(10.0))
        .rounded(px(6.0))
        .hover(|row| row.bg(theme.quiet))
        .child(sign.draw(px(18.0), theme.text))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(14.0))
                .line_height(px(20.0))
                .child(label),
        )
        .child(small(detail, &theme).flex_none())
}
