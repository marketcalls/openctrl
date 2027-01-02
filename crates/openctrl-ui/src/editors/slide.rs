//! A slider, and how it is drawn. Its value has a name, and the same name sets it by voice.

use super::{INSIDE, labeled, panel::GAP, panel::LABEL};
use crate::parts::reachable;
use crate::theme::Theme;
use gpui::{
    App, BoxShadow, Div, FontWeight, HitboxBehavior, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, ParentElement, Pixels, Rgba, Role, StatefulInteractiveElement,
    Styled, Window, canvas, div, px, rgb, rgba,
};
#[cfg(any(test, feature = "test-support"))]
use gpui::{Bounds, Point, point};
use std::fmt;
use std::rc::Rc;

const KNOB: f32 = 16.0;
/// For the value behind the line.
const VALUE: f32 = 40.0;

/// `P` is what the window does with a new value, such as an order.
pub struct Slide<P> {
    pub label: &'static str,
    pub value: f32,
    pub from: f32,
    pub to: f32,
    /// The knob stops only at these.
    pub step: f32,
    /// The value in words.
    pub shown: fn(f32) -> String,
    pub gives: Rc<dyn Fn(f32) -> P>,
    /// Only when the knob is let go, for what cannot be tried in between.
    pub at_the_end: bool,
}

impl<P> Clone for Slide<P> {
    fn clone(&self) -> Slide<P> {
        Slide {
            gives: self.gives.clone(),
            ..*self
        }
    }
}

impl<P> PartialEq for Slide<P> {
    fn eq(&self, other: &Slide<P>) -> bool {
        self.label == other.label && self.value == other.value && self.to == other.to
    }
}

impl<P> fmt::Debug for Slide<P> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "Slide({} {})", self.label, (self.shown)(self.value))
    }
}

impl<P> Slide<P> {
    /// `ends` are the values at both ends of the line.
    pub fn new(
        label: &'static str,
        value: f32,
        ends: (f32, f32),
        gives: impl Fn(f32) -> P + 'static,
    ) -> Slide<P> {
        Slide {
            label,
            value,
            from: ends.0,
            to: ends.1,
            step: 1.0,
            shown: plainly,
            gives: Rc::new(gives),
            at_the_end: false,
        }
    }

    pub fn step(mut self, step: f32) -> Slide<P> {
        self.step = step;
        self
    }

    pub fn shown(mut self, shown: fn(f32) -> String) -> Slide<P> {
        self.shown = shown;
        self
    }

    pub fn at_the_end(mut self) -> Slide<P> {
        self.at_the_end = true;
        self
    }

    /// From 0 to 1. A value that was said may lie behind the end.
    pub fn place(&self) -> f32 {
        let range = self.to - self.from;
        if range > 0.0 && self.value.is_finite() {
            ((self.value - self.from) / range).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The value at this part of the line.
    pub fn at(&self, place: f32) -> f32 {
        self.near(self.from + place.clamp(0.0, 1.0) * (self.to - self.from))
    }

    /// So many steps further.
    pub fn moved(&self, steps: f32) -> f32 {
        self.near(self.value + steps * self.step)
    }

    fn near(&self, value: f32) -> f32 {
        let step = self.step.max(0.001);
        ((value / step).round() * step).clamp(self.from.min(self.to), self.to)
    }

    /// Steps with the arrow keys, ends with Home and End, and with Shift ten steps.
    fn by_key(&self, event: &KeyDownEvent) -> Option<f32> {
        let keys = event.keystroke.modifiers;
        if keys.control || keys.platform || keys.alt {
            return None;
        }
        let steps = if keys.shift { 10.0 } else { 1.0 };
        Some(match event.keystroke.key.as_str() {
            "left" | "down" => self.moved(-steps),
            "right" | "up" => self.moved(steps),
            "home" => self.at(0.0),
            "end" => self.at(1.0),
            _ => return None,
        })
    }
}

impl<P: 'static> Slide<P> {
    /// `pressed` gets where the mouse went down. The window follows it from then on, with [`Line::along`]. `stepped` gets a new value
    /// from the keyboard.
    pub fn draw(
        self,
        theme: &Theme,
        pressed: impl Fn(Line, Pixels, &mut Window, &mut App) + 'static,
        stepped: impl Fn(f32, &mut Window, &mut App) + 'static,
    ) -> Div {
        let place = self.place();
        let long = INSIDE - LABEL - 2.0 * GAP - VALUE;
        let line = |width: f32, color: Rgba| {
            div()
                .absolute()
                .left_0()
                .top(px(6.0))
                .w(px(width))
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(color)
        };
        let edge = if theme.is_dark() { 0xffffff } else { 0xb8afbd };
        let shadow = BoxShadow::new(px(0.0), px(1.0), rgba(0x1f112633).into()).blur_radius(px(3.0));
        let knob = div()
            .absolute()
            .left(px(place * (long - KNOB)))
            .top_0()
            .size(px(KNOB))
            .rounded(px(KNOB / 2.0))
            .border_1()
            .border_color(rgb(edge))
            .bg(rgb(0xffffff))
            .shadow(vec![shadow]);
        let shown = (self.shown)(self.value);
        let label = self.label;
        let track = reachable(div().id(label), theme)
            .role(Role::Slider)
            .aria_label(label)
            .aria_value(shown.clone())
            .aria_numeric_value(f64::from(self.value))
            .aria_min_numeric_value(f64::from(self.from))
            .aria_max_numeric_value(f64::from(self.to))
            .debug_selector(move || label.into())
            .relative()
            .w(px(long))
            .h(px(KNOB))
            .flex_none()
            .rounded(px(KNOB / 2.0))
            .child(line(long, theme.track))
            .child(line(long * place, theme.action))
            .child(knob)
            .child(hears_the_mouse(pressed))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if let Some(value) = self.by_key(event) {
                    stepped(value, window, cx);
                    cx.stop_propagation();
                }
            });
        labeled(label, theme).h(px(30.0)).child(track).child(
            div()
                .w(px(VALUE))
                .flex_none()
                .flex()
                .justify_end()
                .text_size(px(13.0))
                .line_height(px(18.0))
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap()
                .child(shown),
        )
    }
}

/// Where the line of a slider is in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub left: f32,
    pub width: f32,
}

impl Line {
    /// From 0 to 1. The middle of the knob stays on the line, so its ends are half a knob away from both sides.
    pub fn along(&self, at: Pixels) -> f32 {
        let (way, most) = (
            f32::from(at) - self.left - KNOB / 2.0,
            (self.width - KNOB).max(1.0),
        );
        (way / most).clamp(0.0, 1.0)
    }
}

/// Where a test presses a slider that lies there, for a part of its line from 0 to 1.
#[cfg(any(test, feature = "test-support"))]
pub fn on_slide(line: Bounds<Pixels>, part: f32) -> Point<Pixels> {
    let inside = f32::from(line.size.width) - KNOB;
    point(
        line.left() + px(KNOB / 2.0 + inside * part),
        line.center().y,
    )
}

/// Lies over the line of a slider. Only what is drawn knows where it is, so the press begins here and the window does the rest.
fn hears_the_mouse(
    pressed: impl Fn(Line, Pixels, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| {
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                let is_pressed = event.button == MouseButton::Left && hitbox.is_hovered(window);
                if phase.bubble() && is_pressed {
                    let line = Line {
                        left: f32::from(bounds.left()),
                        width: f32::from(bounds.size.width),
                    };
                    window.prevent_default();
                    pressed(line, event.position.x, window, cx);
                }
            });
        },
    )
    .absolute()
    .size_full()
}

pub fn plainly(value: f32) -> String {
    let short = (value * 10.0).round() / 10.0;
    // Nobody wants to read "-0".
    format!("{}", if short == 0.0 { 0.0 } else { short })
}

pub fn percent(value: f32) -> String {
    format!("{}%", plainly(value.round()))
}

/// For what goes both ways.
pub fn signed(value: f32) -> String {
    match value.round() {
        value if value > 0.0 => format!("+{value}"),
        value => plainly(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slider_reaches_both_ends() {
        let along = |at: f32, left: f32, width: f32| Line { left, width }.along(px(at));
        assert_eq!(along(0.0, 100.0, 113.0), 0.0);
        assert_eq!(along(108.0, 100.0, 113.0), 0.0);
        assert_eq!(along(205.0, 100.0, 113.0), 1.0);
        assert_eq!(along(900.0, 100.0, 113.0), 1.0);
        assert_eq!(along(5.0, 0.0, 0.0), 0.0);
    }
}
