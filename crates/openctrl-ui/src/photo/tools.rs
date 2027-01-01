//! The twenty tools on the left, two beside each other, in the four groups of the design.

use crate::editors::{self, Sign};
use crate::photo::PhotoWindow;
use gpui::{Context, IntoElement, ParentElement, StatefulInteractiveElement};
use openctrl_core::editor::{Order, Tool};

/// How many of `Tool::ALL` belong together: changing the picture, drawing, writing, covering.
const GROUPS: [usize; 4] = [6, 6, 4, 4];

impl PhotoWindow {
    pub fn tools(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut tools = Tool::ALL.iter().copied();
        let groups = GROUPS.iter().enumerate().map(|(place, count)| {
            let group: Vec<_> = tools
                .by_ref()
                .take(*count)
                .map(|tool| self.tool_button(tool, cx))
                .collect();
            let is_last = place + 1 == GROUPS.len();
            editors::group(is_last, &self.theme).children(group)
        });
        let groups: Vec<_> = groups.collect();
        editors::column(&self.theme).children(groups)
    }

    fn tool_button(&self, tool: Tool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let is_chosen = tool == self.shown_tool();
        editors::tool(tool.name(), Sign::Tool(tool), is_chosen, &self.theme).on_click(cx.listener(
            move |this, _, window, cx| {
                this.end_typing(window, cx);
                this.give(Order::Take(tool), window, cx);
            },
        ))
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
