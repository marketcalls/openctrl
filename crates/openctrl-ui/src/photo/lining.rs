//! The small bar below several chosen marks: lining them up, what lies in front, and keeping them together.

use crate::parts::{pressable, reachable};
use crate::photo::PhotoWindow;
use crate::photo::icon::Sign;
use crate::photo::view::Placed;
use gpui::{
    BoxShadow, Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, div, px, rgba,
};
use openctrl_core::editor::{Layer, LineUp, Order, Which};

/// Ten signs of 18, two lines, eleven gaps of 15, and the two sides.
const WIDTH: f32 = 10.0 * 18.0 + 2.0 + 11.0 * 15.0 + 2.0 * 14.0 + 2.0;
const HEIGHT: f32 = 40.0;
/// Below the frame around the marks, and from its right end.
const BELOW: f32 = 21.0;
const FROM_THE_END: f32 = 19.0;
/// To the sides of the desk, and to the buttons at its bottom.
const MARGIN: f32 = 12.0;
const BOTTOM: f32 = 84.0;

impl PhotoWindow {
    pub fn lining(
        &self,
        placed: &Placed,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let chosen = self.work.chosen();
        if chosen.len() < 2 || self.typing.is_some() {
            return None;
        }
        let all = placed.area_on_desk(&self.around_all(placed)?);
        let (width, height) = placed.desk();
        let most = (width - WIDTH - MARGIN).max(MARGIN);
        let left = (all.right() - FROM_THE_END - WIDTH).clamp(MARGIN, most);
        let lowest = (height - BOTTOM - HEIGHT).max(MARGIN);
        let top = (all.bottom() + BELOW).clamp(MARGIN, lowest);

        let line_up = |line| Order::LineUp(Which::Chosen, line);
        let layer = |layer| Order::Layer(Which::Chosen, layer);
        let together = self.is_one_group();
        let group = match together {
            true => (Sign::Ungroup, "Take the group apart"),
            false => (Sign::Group, "Group"),
        };
        let buttons = [
            Some((Sign::Left, "Line up on the left", line_up(LineUp::Left))),
            Some((
                Sign::Center,
                "Center above each other",
                line_up(LineUp::Center),
            )),
            Some((Sign::Right, "Line up on the right", line_up(LineUp::Right))),
            Some((Sign::Top, "Line up at the top", line_up(LineUp::Top))),
            Some((
                Sign::Middle,
                "Center beside each other",
                line_up(LineUp::Middle),
            )),
            Some((
                Sign::Bottom,
                "Line up at the bottom",
                line_up(LineUp::Bottom),
            )),
            None,
            Some((Sign::Front, "To the front", layer(Layer::Front))),
            Some((Sign::Back, "To the back", layer(Layer::Back))),
            None,
            Some((group.0, group.1, Order::Group(Which::Chosen, !together))),
            Some((
                Sign::Flatten,
                "Fix it to the picture",
                Order::Fix(Which::Chosen, true),
            )),
        ];
        let theme = self.theme;
        let buttons = buttons.map(|button| match button {
            None => div()
                .w(px(1.0))
                .h(px(20.0))
                .flex_none()
                .bg(theme.line)
                .into_any_element(),
            Some((sign, name, order)) => reachable(pressable(name, name), &theme)
                .debug_selector(move || name.into())
                .rounded(px(4.0))
                .hover(|button| button.opacity(0.7))
                .child(sign.draw(px(18.0), theme.text))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.give(order.clone(), window, cx);
                }))
                .into_any_element(),
        });
        let shadow = if self.is_dark() {
            0x00000070
        } else {
            0x1f112629
        };
        let shadow = BoxShadow::new(px(0.0), px(8.0), rgba(shadow).into()).blur_radius(px(24.0));
        Some(
            div()
                .id("lining")
                .debug_selector(|| "lining".into())
                .occlude()
                .absolute()
                .left(px(left))
                .top(px(top))
                .h(px(HEIGHT))
                .flex()
                .items_center()
                .gap(px(15.0))
                .px(px(14.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(theme.line)
                .bg(theme.surface)
                .shadow(vec![shadow])
                .children(buttons),
        )
    }

    /// Everything that is chosen belongs together already.
    fn is_one_group(&self) -> bool {
        let chosen = self.work.chosen();
        let marks = self.work.sheet().marks.iter();
        let mut groups = marks
            .filter(|mark| chosen.contains(&mark.id))
            .map(|mark| mark.group);
        let first = groups.next().flatten();
        first.is_some() && groups.all(|group| group == first)
    }
}
