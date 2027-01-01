//! The twenty tools on the left, two beside each other, in the four groups of the design.

use crate::parts::{SEMIBOLD, pressable, reachable};
use crate::photo::icon::Sign;
use crate::photo::{PhotoWindow, TOOLS};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Toggled, div, prelude::FluentBuilder, px,
};
use openctrl_core::editor::{Order, Tool};

/// How many of `Tool::ALL` belong together: changing the picture, drawing, writing, covering.
const GROUPS: [usize; 4] = [6, 6, 4, 4];

impl PhotoWindow {
    pub fn tools(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let mut tools = Tool::ALL.iter().copied();
        let groups: Vec<_> = GROUPS
            .iter()
            .enumerate()
            .map(|(place, count)| {
                let group: Vec<_> = tools
                    .by_ref()
                    .take(*count)
                    .map(|tool| self.tool_button(tool, cx))
                    .collect();
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(2.0))
                    .pb(px(9.0))
                    .when(place + 1 < GROUPS.len(), |group| {
                        group.border_b_1().border_color(theme.line)
                    })
                    .children(group)
            })
            .collect();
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
            .children(groups)
    }

    fn tool_button(&self, tool: Tool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let chosen = tool == self.shown_tool();
        let weight = if chosen { SEMIBOLD } else { FontWeight::NORMAL };
        let toggled = if chosen {
            Toggled::True
        } else {
            Toggled::False
        };
        reachable(pressable(tool.name(), tool.name()), &theme)
            .debug_selector(move || tool.name().into())
            .aria_toggled(toggled)
            .w(px(64.0))
            .h(px(54.0))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(4.0))
            .rounded(px(6.0))
            .when(chosen, |button| button.bg(theme.chosen))
            .when(!chosen, |button| {
                button.hover(|button| button.bg(theme.quiet_hover))
            })
            .text_size(px(12.0))
            .line_height(px(15.0))
            .font_weight(weight)
            .whitespace_nowrap()
            .child(Sign::Tool(tool).draw(px(20.0), theme.text))
            .child(tool.name())
            .on_click(cx.listener(move |this, _, window, cx| {
                this.end_typing(window, cx);
                this.give(Order::Take(tool), window, cx);
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_its_place() {
        assert_eq!(GROUPS.iter().sum::<usize>(), Tool::ALL.len());
    }
}
