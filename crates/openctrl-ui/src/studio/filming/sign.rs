//! The sign itself: what stands in the design as `RecordBar`, with a second line below or above it if the person has to know something.
//! It only draws. `standing.rs` tells it what to show, and holds it on the screen.

use super::seen::{LINES, Mark, Seen, Told};
use crate::home::Preferences;
use crate::icon::{self, Icon};
use crate::panel;
use crate::parts::{Button, Kind, SEMIBOLD};
use crate::spoken::spoken;
use crate::studio::RunningFilm;
use crate::theme::Theme;
use gpui::{
    Context, Div, Entity, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Pixels, Render, Rgba, Size, Styled, Svg, Window, div, prelude::FluentBuilder,
    px, rgb, size, svg,
};
use std::sync::Arc;

/// Without a second line.
pub const SMALLEST: Size<Pixels> = size(px(560.0), px(54.0));
/// The same in light and dark, because it means that something records, on every system.
const RED: u32 = 0xe0362c;
const LOUDNESS: Size<Pixels> = size(px(44.0), px(20.0));
const KEYS: &str = "esc esc";

pub struct Sign {
    film: Arc<dyn RunningFilm>,
    preferences: Entity<Preferences>,
    seen: Seen,
    stops_with_escape: bool,
    /// What is really drawn, so that the window becomes as large as that.
    size: Size<Pixels>,
    /// Near the lower edge of the screen it grows to the top, so that the buttons stay where they are.
    pub(super) grows_up: bool,
    #[cfg(test)]
    pub drawn: usize,
}

impl Sign {
    pub fn new(film: Arc<dyn RunningFilm>, preferences: Entity<Preferences>, seen: Seen) -> Sign {
        Sign {
            stops_with_escape: film.stops_with_escape(),
            film,
            preferences,
            seen,
            size: SMALLEST,
            grows_up: false,
            #[cfg(test)]
            drawn: 0,
        }
    }

    /// Draws only if it is something new.
    pub fn sees(&mut self, seen: Seen, cx: &mut Context<Self>) {
        let stops_with_escape = self.film.stops_with_escape();
        if seen != self.seen || stops_with_escape != self.stops_with_escape {
            (self.seen, self.stops_with_escape) = (seen, stops_with_escape);
            cx.notify();
        }
    }

    pub fn stands(&mut self, grows_up: bool, cx: &mut Context<Self>) {
        if grows_up != self.grows_up {
            self.grows_up = grows_up;
            cx.notify();
        }
    }

    pub fn size(&self) -> Size<Pixels> {
        self.size
    }

    #[cfg(test)]
    pub fn seen(&self) -> &Seen {
        &self.seen
    }

    fn drag(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !window.default_prevented() {
            panel::drag(window, event.position, cx);
        }
    }

    fn buttons(&self, theme: &Theme) -> Vec<Button> {
        let button = |label: &'static str, press: fn(&dyn RunningFilm)| {
            let film = self.film.clone();
            Button::new(label, Kind::Quiet, theme, move |_, _, _| press(&*film))
        };
        let stop = |label| {
            let stop = button(label, |film| film.stop());
            match self.stops_with_escape {
                true => stop.shortcut(KEYS),
                false => stop,
            }
        };
        match self.seen.mark {
            Mark::GetsReady => vec![stop("Cancel")],
            Mark::Records => vec![button("Pause", |film| film.pause()), stop("Stop")],
            Mark::Paused => vec![button("Go on", |film| film.go_on()), stop("Stop")],
            Mark::Ends => Vec::new(),
        }
    }

    fn row(&self, theme: &Theme) -> Div {
        let seen = &self.seen;
        let mark = match seen.mark {
            Mark::GetsReady => circle(rgb(RED), false),
            Mark::Records => circle(rgb(RED), true),
            Mark::Paused => Icon::Pause.draw(icon::SIZE, theme.text),
            Mark::Ends => circle(theme.muted, false),
        };
        let color = match seen.mark {
            Mark::Records => theme.text,
            _ => theme.muted,
        };
        let border = border(seen.mark);
        div()
            .h(SMALLEST.height - border * 2.0)
            .flex()
            .items_center()
            .gap(px(12.0))
            .pl(px(17.0))
            .pr(px(10.0))
            .child(mark)
            .child(
                div()
                    .flex_none()
                    .text_size(px(18.0))
                    .line_height(px(24.0))
                    .font_weight(SEMIBOLD)
                    .child(seen.time.clone()),
            )
            .child(loudness(seen.loudness, color))
            .child(
                // Everything that is recorded has to be readable, so a long line takes a second row.
                div()
                    .flex_1()
                    .min_w_0()
                    .line_clamp(2)
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .text_color(theme.muted)
                    .child(seen.line.clone()),
            )
            .children(self.buttons(theme))
    }

    fn told(&self, told: &Told, theme: &Theme) -> Div {
        let (icon, color, words) = match told.is_warning {
            true => (Icon::Warning, theme.warning, theme.text),
            false => (Icon::Info, theme.muted, theme.muted),
        };
        div()
            .debug_selector(|| "note".into())
            .flex()
            .items_start()
            .gap(px(12.0))
            .px(px(17.0))
            .map(|row| match self.grows_up {
                true => row.pt(px(11.0)),
                false => row.pb(px(11.0)),
            })
            .child(
                div()
                    .h(px(18.0))
                    .flex()
                    .items_center()
                    .child(icon.draw(icon::SIZE, color)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .text_color(words)
                    .child(told.words.clone()),
            )
    }
}

impl Render for Sign {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.drawn += 1;
        }
        let theme = self.preferences.read(cx).theme(window);
        let edge = match self.seen.mark {
            Mark::Records => rgb(RED),
            _ => theme.line,
        };
        let row = self.row(&theme).into_any_element();
        let told = self.seen.told.as_ref();
        let told = told.map(|told| self.told(told, &theme).into_any_element());
        let rows = match self.grows_up {
            true => [told, Some(row)],
            false => [Some(row), told],
        };
        let sign = div()
            .id("sign")
            .debug_selector(|| "sign".into())
            .w(SMALLEST.width)
            .flex_none()
            .flex()
            .flex_col()
            .rounded(px(10.0))
            .border(border(self.seen.mark))
            .border_color(edge)
            .bg(theme.surface)
            .text_color(theme.text)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::drag))
            .children(rows.into_iter().flatten())
            .child(spoken("what happens", self.seen.spoken.clone()));
        let this = cx.weak_entity();
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .font_family(".SystemUIFont")
            .when(self.grows_up, |all| all.justify_end())
            .on_children_prepainted(move |children, _, cx| {
                let size = children.first().map(|bounds| bounds.size);
                let _ = this.update(cx, |this, _| this.size = size.unwrap_or(this.size));
            })
            .child(sign)
    }
}

fn border(mark: Mark) -> Pixels {
    match mark {
        Mark::Records => px(2.0),
        _ => px(1.0),
    }
}

fn circle(color: Rgba, is_filled: bool) -> Svg {
    let fill = if is_filled { "black" } else { "none" };
    let source = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="M2 8a6 6 0 1 0 12 0a6 6 0 1 0 -12 0" fill="{fill}" stroke="black" stroke-width="2"/></svg>"#
    );
    let circle = svg().data(source.as_bytes()).size(icon::SIZE);
    circle.flex_none().text_color(color)
}

/// Ten upright lines with round ends. No drawing of their own for each pattern, because GPUI keeps every drawing that it has seen, and
/// an hour has thousands of them.
fn loudness(heights: [u8; LINES], color: Rgba) -> Div {
    const THICK: f32 = 2.0;
    const APART: f32 = 4.4;
    let lines = heights.iter().enumerate().map(|(place, height)| {
        let height = f32::from(*height) + THICK; // with its round ends
        div()
            .absolute()
            .left(px(place as f32 * APART + THICK / 2.0))
            .top((LOUDNESS.height - px(height)) / 2.0)
            .w(px(THICK))
            .h(px(height))
            .rounded(px(THICK / 2.0))
            .bg(color)
    });
    div()
        .relative()
        .w(LOUDNESS.width)
        .h(LOUDNESS.height)
        .flex_none()
        .children(lines)
}
