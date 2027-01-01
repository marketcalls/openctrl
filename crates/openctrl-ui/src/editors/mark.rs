//! What both windows draw over a picture or a list of its parts: a dashed line around something, and its number.

use super::Sign;
use crate::parts::{SEMIBOLD, pressable, reachable};
use crate::theme::Theme;
use gpui::{
    Div, FontWeight, InteractiveElement, ParentElement, PathBuilder, Pixels, Point, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

/// In the colour of the pointer. `closed` goes back to where it began.
pub fn dashed(line: &[Point<Pixels>], closed: bool, theme: &Theme, window: &mut Window) {
    let [first, rest @ ..] = line else {
        return;
    };
    let mut path = PathBuilder::stroke(px(1.5)).dash_array(&[px(5.0), px(4.0)]);
    path.move_to(*first);
    for place in rest {
        path.line_to(*place);
    }
    if closed {
        path.line_to(*first);
    }
    // Without any length there is nothing to draw.
    if let Ok(path) = path.build() {
        window.paint_path(path, theme.pointer);
    }
}

/// A number on the picture, with its middle at this place. `base` is what a press on it needs.
pub fn badge(
    number: usize,
    (x, y): (f32, f32),
    theme: &Theme,
    base: Stateful<Div>,
) -> Stateful<Div> {
    base.absolute()
        .left(px(x - 9.0))
        .top(px(y - 9.0))
        .h(px(18.0))
        .min_w(px(18.0))
        .flex()
        .items_center()
        .justify_center()
        .px(px(4.0))
        .rounded(px(5.0))
        .border_1()
        .border_color(theme.pointer)
        .bg(theme.surface)
        .text_size(px(12.0))
        .line_height(px(16.0))
        .font_weight(SEMIBOLD)
        .text_color(theme.text)
        .child(number.to_string())
}

/// One of the numbered rows in the settings that list what is on the picture.
pub fn numbered(
    id: impl Into<SharedString>,
    number: usize,
    sign: Sign,
    name: String,
    chosen: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let weight = if chosen { SEMIBOLD } else { FontWeight::NORMAL };
    let selector = format!("{number}, {name}");
    let label: SharedString = selector.clone().into();
    let number = div()
        .w(px(16.0))
        .flex_none()
        .text_size(px(13.0))
        .line_height(px(18.0))
        .font_weight(SEMIBOLD)
        .text_color(theme.muted)
        .child(number.to_string());
    let theme = *theme;
    reachable(pressable(id, label), &theme)
        .debug_selector(move || selector)
        .aria_selected(chosen)
        .h(px(34.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.0))
        .px(px(10.0))
        .rounded(px(6.0))
        .when(chosen, |row| row.bg(theme.chosen))
        .when(!chosen, |row| row.hover(|row| row.bg(theme.quiet)))
        .child(number)
        .child(sign.draw(px(16.0), theme.text))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(14.0))
                .line_height(px(20.0))
                .font_weight(weight)
                .child(name),
        )
}
