//! The tools on the left, two beside each other, in groups.

use super::{Sign, TOOLS, toggled};
use crate::parts::{SEMIBOLD, pressable, reachable};
use crate::theme::Theme;
use gpui::{
    Div, FontWeight, InteractiveElement, ParentElement, Stateful, StatefulInteractiveElement,
    Styled, div, prelude::FluentBuilder, px,
};

/// For some [`group`]s.
pub fn column(theme: &Theme) -> Stateful<Div> {
    div()
        .id("tools")
        .w(px(TOOLS))
        .flex_none()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(9.0))
        .pl(px(8.0))
        .pr(px(7.0)) // the line takes the rest
        .py(px(10.0))
        .border_r_1()
        .border_color(theme.line)
        .bg(theme.side)
}

/// For some [`tool`]s. Below each but the last one is a line.
pub fn group(is_last: bool, theme: &Theme) -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap(px(2.0))
        .pb(px(9.0))
        .when(!is_last, |group| {
            group.border_b_1().border_color(theme.line)
        })
}

/// Its name is the word to say.
pub fn tool(name: &'static str, sign: Sign, is_chosen: bool, theme: &Theme) -> Stateful<Div> {
    let theme = *theme;
    let weight = if is_chosen {
        SEMIBOLD
    } else {
        FontWeight::NORMAL
    };
    reachable(pressable(name, name), &theme)
        .debug_selector(move || name.into())
        .aria_toggled(toggled(is_chosen))
        .w(px(64.0))
        .h(px(54.0))
        .flex_none()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .rounded(px(6.0))
        .when(is_chosen, |button| button.bg(theme.chosen))
        .when(!is_chosen, |button| {
            button.hover(|button| button.bg(theme.quiet_hover))
        })
        .text_size(px(12.0))
        .line_height(px(15.0))
        .font_weight(weight)
        .whitespace_nowrap()
        .child(sign.draw(px(20.0), theme.text))
        .child(name)
}
