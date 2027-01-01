//! The bar at the top: where pictures come from, what this one is, and what to do with it. It is the title bar of the window, too.

use crate::day::{self, Named};
use crate::parts::{Button, Kind, SEMIBOLD};
use crate::photo::icon::Sign;
use crate::photo::{MAC, PhotoWindow, TITLE};
use crate::window_bar::{
    BESIDE_THE_BUTTONS, has_buttons_before, moves_the_window, quiet, window_buttons,
};
use gpui::{
    ClickEvent, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Task, Window, div, prelude::FluentBuilder, px,
};
use openctrl_core::editor::{Order, Use};
use std::time::Duration;

/// Whether the person has changed it since it was opened.
#[derive(Default)]
pub enum State {
    #[default]
    AsItWas,
    Changed {
        at: [i32; 6],
        /// "Just now" is not true for long.
        _later: Task<()>,
    },
    Saved {
        at: [i32; 6],
        _later: Task<()>,
    },
}

impl PhotoWindow {
    pub fn was_changed(&mut self, cx: &mut Context<Self>) {
        self.state = State::Changed {
            at: self.host.now(),
            _later: look_later(cx),
        };
    }

    pub fn was_saved(&mut self, cx: &mut Context<Self>) {
        self.state = State::Saved {
            at: self.host.now(),
            _later: look_later(cx),
        };
        cx.notify();
    }

    /// Such as "780 x 520, taken today at 10:42".
    pub fn detail(&self) -> String {
        let layout = self.layout();
        let (width, height) = (layout.width.round(), layout.height.round());
        let now = self.host.now();
        let (what, at) = match &self.state {
            State::AsItWas => ("taken", &self.work.sheet().about.taken),
            State::Changed { at, .. } => ("changed", at),
            State::Saved { at, .. } => ("saved", at),
        };
        match when(at, &now) {
            Some(when) => format!("{width} x {height}, {what} {when}"),
            None => format!("{width} x {height}"),
        }
    }

    pub fn title_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let about = &self.work.sheet().about;
        let names = [about.title.trim(), about.app.trim(), "Picture"];
        let name = names.into_iter().find(|name| !name.is_empty());
        let words = div()
            .id("title")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(9.0))
            .pl(px(20.0))
            .map(moves_the_window)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(15.0))
                    .line_height(px(20.0))
                    .font_weight(SEMIBOLD)
                    .child(name.unwrap_or_default().to_string()),
            )
            .child(
                // In a narrow window the name of the picture stays longer than this.
                div()
                    .min_w_0()
                    .truncate()
                    .flex_shrink(50.0)
                    .pt(px(1.0))
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .text_color(theme.muted)
                    .child(self.detail()),
            );
        let order = |order: Order| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, window, cx| {
                this.give(order.clone(), window, cx);
            })
        };
        let button = |label: &'static str, kind, what: Use| {
            Button::new(label, kind, &theme, order(Order::Use(what))).in_window()
        };
        let actions = div()
            .flex_none()
            .flex()
            .gap(px(8.0))
            .pl(px(8.0))
            .child(button("Copy", Kind::Quiet, Use::Copy))
            .child(button("Send", Kind::Quiet, Use::Insert))
            .child(button("Save", Kind::Main, Use::Save(None)));
        let begins = if has_buttons_before(window) {
            BESIDE_THE_BUTTONS
        } else {
            8.0
        };
        div()
            .h(px(TITLE))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.0))
            .pl(px(begins))
            .pr(px(if MAC { 18.0 } else { 7.0 }))
            .border_b_1()
            .border_color(theme.line)
            .child(
                quiet("Library", Sign::Library, true, &theme)
                    .on_click(cx.listener(|this, _, _, _| this.host.show_library())),
            )
            .child(
                quiet("Take", Sign::Camera, true, &theme)
                    .on_click(cx.listener(|this, _, _, _| this.host.take_another())),
            )
            .child(words)
            .child(
                quiet("Undo", Sign::Undo, self.work.can_undo(), &theme)
                    .on_click(order(Order::Undo(1))),
            )
            .child(
                quiet("Redo", Sign::Redo, self.work.can_redo(), &theme)
                    .on_click(order(Order::Redo(1))),
            )
            .child(actions)
            .children((!MAC).then(|| window_buttons(window, &theme)))
    }
}

/// Once more when "just now" is over.
fn look_later(cx: &mut Context<PhotoWindow>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        cx.background_executor()
            .timer(Duration::from_secs(61))
            .await;
        let _ = this.update(cx, |_, cx| cx.notify());
    })
}

/// As a person says it. Nothing if nobody knows when it was.
fn when(at: &[i32; 6], now: &[i32; 6]) -> Option<String> {
    let [.., hour, minute, _] = *at;
    let minutes = (now[3] - hour) * 60 + now[4] - minute;
    Some(match day::named(at, now)? {
        Named::Today if minutes == 0 => "just now".into(),
        Named::Today => format!("today at {hour:02}:{minute:02}"),
        Named::Yesterday => format!("yesterday at {hour:02}:{minute:02}"),
        Named::Weekday(name) => format!("on {name} at {hour:02}:{minute:02}"),
        Named::Date(date) => format!("on {date}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_told_as_people_do() {
        let now = [2027, 1, 1, 10, 42, 30];
        let told = |at: [i32; 6]| when(&at, &now).unwrap();
        assert_eq!(told([2027, 1, 1, 10, 42, 1]), "just now");
        assert_eq!(told([2027, 1, 1, 9, 5, 0]), "today at 09:05");
        assert_eq!(told([2026, 12, 31, 23, 59, 0]), "yesterday at 23:59");
        // The first of January 2027 is a Friday.
        assert_eq!(told([2026, 12, 30, 8, 0, 0]), "on Wednesday at 08:00");
        assert_eq!(told([2026, 5, 28, 8, 0, 0]), "on 28 May 2026");
        // A clock that was set back.
        assert_eq!(told([2027, 3, 2, 8, 0, 0]), "on 2 March");
        assert_eq!(when(&[0; 6], &now), None);
        assert_eq!(when(&[2026, 13, 1, 0, 0, 0], &now), None);
    }
}
