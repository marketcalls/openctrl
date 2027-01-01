//! The bar at the top: where pictures come from, what this one is, and what to do with it. It is the title bar of the window, too.

use crate::parts::{Button, Kind, SEMIBOLD, pressable, reachable};
use crate::photo::icon::Sign;
use crate::photo::{MAC, PhotoWindow, TITLE};
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, Role, StatefulInteractiveElement, Styled, Task, Window,
    WindowControlArea, div, prelude::FluentBuilder, px, svg,
};
use openctrl_core::editor::{Order, Use};
use std::time::Duration;

/// The three buttons of a Mac stand before the first one of the editor.
const BESIDE_THE_BUTTONS: f32 = 78.0;
/// Each of the three buttons of Windows, so that they stand as the design shows them.
const WINDOW_BUTTON: f32 = 38.0;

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
        let begins = if MAC && !window.is_fullscreen() {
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
                self.quiet("Library", Sign::Library, true)
                    .on_click(cx.listener(|this, _, _, _| this.host.show_library())),
            )
            .child(
                self.quiet("Take", Sign::Camera, true)
                    .on_click(cx.listener(|this, _, _, _| this.host.take_another())),
            )
            .child(words)
            .child(
                self.quiet("Undo", Sign::Undo, self.work.can_undo())
                    .on_click(order(Order::Undo(1))),
            )
            .child(
                self.quiet("Redo", Sign::Redo, self.work.can_redo())
                    .on_click(order(Order::Redo(1))),
            )
            .child(actions)
            .children((!MAC).then(|| self.window_buttons(window)))
    }

    /// A button without a ground of its own. It stays readable when there is nothing to take back.
    fn quiet(&self, name: &'static str, sign: Sign, works: bool) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        reachable(pressable(name, name), &theme)
            .debug_selector(move || name.into())
            .h(px(34.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(7.0))
            .pl(px(10.0))
            .pr(px(11.0))
            .rounded(px(6.0))
            .when(works, |button| {
                button
                    .hover(|button| button.bg(theme.quiet))
                    .active(|button| button.opacity(0.85))
            })
            .when(!works, |button| button.opacity(0.5))
            .text_size(px(14.0))
            .line_height(px(20.0))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .child(sign.draw(px(17.0), theme.text))
            .child(name)
    }

    /// Windows itself does what they say, and shows its menu for snapping at the middle one.
    fn window_buttons(&self, window: &Window) -> AnyElement {
        let theme = self.theme;
        let button = |name: &'static str, path: &str, area: WindowControlArea| {
            let source = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="{path}" fill="none" stroke="black" stroke-width="1.3"/></svg>"#
            );
            let hover = match area {
                WindowControlArea::Close => theme.danger,
                _ => theme.quiet_hover,
            };
            div()
                .id(name)
                .role(Role::Button)
                .aria_label(name)
                .debug_selector(move || name.into())
                .window_control_area(area)
                .w(px(WINDOW_BUTTON))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .hover(move |button| button.bg(hover))
                .child(
                    svg()
                        .data(source.as_bytes())
                        .size(px(16.0))
                        .text_color(theme.text),
                )
        };
        let larger = match window.is_maximized() {
            true => "M3.5 5.5H10.5V12.5H3.5ZM5.5 5.5V3.5H12.5V10.5H10.5",
            false => "M3 3H13V13H3Z",
        };
        div()
            .h_full()
            .flex_none()
            .flex()
            .pl(px(15.0))
            .child(button("Minimize", "M3 8H13", WindowControlArea::Min))
            .child(button("Maximize", larger, WindowControlArea::Max))
            .child(button(
                "Close",
                "M3 3L13 13M13 3L3 13",
                WindowControlArea::Close,
            ))
            .into_any_element()
    }
}

/// On Windows the system moves it. On a Mac the window has to ask for it.
fn moves_the_window(bar: gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div> {
    if !MAC {
        return bar.window_control_area(WindowControlArea::Drag);
    }
    bar.on_mouse_down(
        MouseButton::Left,
        |event: &MouseDownEvent, window, _| match event.click_count {
            2 => window.titlebar_double_click(),
            _ => window.start_window_move(),
        },
    )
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

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// As a person says it. Nothing if nobody knows when it was.
fn when(at: &[i32; 6], now: &[i32; 6]) -> Option<String> {
    let [year, month, day, hour, minute, _] = *at;
    let name = MONTHS.get(usize::try_from(month - 1).ok()?)?;
    let days = day_number(now) - day_number(at);
    let minutes = days * 1440 + i64::from((now[3] - hour) * 60 + now[4] - minute);
    Some(match days {
        0 if (0..1).contains(&minutes) => "just now".into(),
        0 => format!("today at {hour:02}:{minute:02}"),
        1 => format!("yesterday at {hour:02}:{minute:02}"),
        2..7 => {
            // The first day that is counted was a Thursday.
            let weekday = (day_number(at) + 3).rem_euclid(7) as usize;
            format!("on {} at {hour:02}:{minute:02}", DAYS[weekday])
        }
        _ if year == now[0] => format!("on {day} {name}"),
        _ => format!("on {day} {name} {year}"),
    })
}

/// The same where it stands alone, such as "Today, 10:42".
pub fn day_and_time(at: &[i32; 6], now: &[i32; 6]) -> String {
    let when = when(at, now).unwrap_or_default().replace(" at ", ", ");
    let when = when.strip_prefix("on ").unwrap_or(&when);
    let mut letters = when.chars();
    let first = letters.next().map(|first| first.to_uppercase());
    first.into_iter().flatten().chain(letters).collect()
}

/// Counted from the first day of 1970. A year begins in March here, so that the day that some years have more is its last one.
fn day_number([year, month, day, ..]: &[i32; 6]) -> i64 {
    let (year, month, day) = (i64::from(*year), i64::from(*month), i64::from(*day));
    let year = if month <= 2 { year - 1 } else { year };
    let month = (month + 9).rem_euclid(12);
    let era = year.div_euclid(400);
    let in_era = year.rem_euclid(400);
    let in_year = (153 * month + 2) / 5 + day - 1;
    era * 146_097 + in_era * 365 + in_era / 4 - in_era / 100 + in_year - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn below_a_picture_it_begins_with_a_capital() {
        let now = [2027, 1, 20, 11, 0, 0];
        for (at, expected) in [
            ([2027, 1, 20, 11, 0, 0], "Just now"),
            ([2027, 1, 20, 10, 42, 0], "Today, 10:42"),
            ([2027, 1, 19, 9, 5, 0], "Yesterday, 09:05"),
            ([2027, 1, 18, 9, 5, 0], "Monday, 09:05"),
            ([2027, 1, 3, 9, 5, 0], "3 January"),
            ([2026, 1, 3, 9, 5, 0], "3 January 2026"),
            ([0, 0, 0, 0, 0, 0], ""),
        ] {
            assert_eq!(day_and_time(&at, &now), expected);
        }
    }

    #[test]
    fn days_are_counted_as_a_calendar_does() {
        let day = |year, month, day| day_number(&[year, month, day, 0, 0, 0]);
        assert_eq!(day(1970, 1, 1), 0);
        assert_eq!(day(2024, 3, 1) - day(2024, 2, 28), 2);
        assert_eq!(day(2025, 3, 1) - day(2025, 2, 28), 1);
        assert_eq!(day(2027, 1, 1) - day(2026, 12, 31), 1);
        assert_eq!(day(2000, 3, 1) - day(2000, 2, 28), 2);
    }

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
