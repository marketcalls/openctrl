//! The bar at the top: where things come from, what this one is, and what to do with it. It is the title bar of the window, too.

use super::{MAC, TITLE};
use crate::day::{self, Named};
use crate::parts::SEMIBOLD;
use crate::theme::Theme;
use crate::window_bar::{BESIDE_THE_BUTTONS, has_buttons_before, moves_the_window, window_buttons};
use gpui::{
    AnyElement, Context, Div, InteractiveElement, ParentElement, Styled, Task, Window, div,
    prelude::FluentBuilder, px,
};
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

impl State {
    /// `now` is what the clock of the person shows.
    pub fn changed<V: 'static>(now: [i32; 6], cx: &mut Context<V>) -> State {
        State::Changed {
            at: now,
            _later: look_later(cx),
        }
    }

    pub fn saved<V: 'static>(now: [i32; 6], cx: &mut Context<V>) -> State {
        State::Saved {
            at: now,
            _later: look_later(cx),
        }
    }

    /// Such as "taken today at 10:42". Nothing if nobody knows when it was.
    pub fn in_words(&self, taken: &[i32; 6], now: &[i32; 6]) -> Option<String> {
        let (what, at) = match self {
            State::AsItWas => ("taken", taken),
            State::Changed { at, .. } => ("changed", at),
            State::Saved { at, .. } => ("saved", at),
        };
        when(at, now).map(|when| format!("{what} {when}"))
    }
}

/// `before` stands at the left, such as "Library", and `after` at the right, from "Undo" to "Save".
pub fn title_bar(
    before: Vec<AnyElement>,
    name: &str,
    detail: String,
    after: Vec<AnyElement>,
    window: &Window,
    theme: &Theme,
) -> Div {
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
                .child(name.to_string()),
        )
        .child(
            // In a narrow window the name stays longer than this.
            div()
                .min_w_0()
                .truncate()
                .flex_shrink(50.0)
                .pt(px(1.0))
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_color(theme.muted)
                .child(detail),
        );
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
        .children(before)
        .child(words)
        .children(after)
        .children((!MAC).then(|| window_buttons(window, theme)))
}

/// Once more when "just now" is over.
fn look_later<V: 'static>(cx: &mut Context<V>) -> Task<()> {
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
