//! Bubbles with words in them, and how they point to what they are about.

mod outline;

use crate::draw::letters::{Letters, Words};
use crate::draw::part::{self, Part};
use crate::draw::trace::{Pencil, circle, distance, point, polygon, polyline, round_box};
use crate::mark::Style;
use openctrl_core::editor::{Area, BubbleForm, Color, Dashes, Point};
use outline::Side;
use std::sync::Arc;
use tiny_skia::{Path, Transform};

/// Nobody reads a longer line in a small bubble with pleasure. In sizes of the letters.
const LONGEST_LINE: f32 = 14.0;
/// Letters that do not fit are made smaller, but not below this.
const SMALLEST: f32 = 6.0;

/// A bubble with its words, when it is clear how large it is.
pub struct Talk {
    pub body: Area,
    words: Arc<Words>,
    style: Style,
}

impl Talk {
    /// `scale` is the size of a point in the picture. A bubble that grows with its words gets larger on the sides away from `tip`, so
    /// that it never covers what it is about.
    pub fn new(area: Area, tip: Point, style: &Style, scale: f32, letters: &Letters) -> Talk {
        // The edge is around the bubble, and not around each letter.
        let mut style = Style {
            edge: None,
            size: part::size(style.size, 1.0, 1000.0),
            ..style.clone()
        };
        let form = style.bubble;
        let free = room(form, area, scale);
        // A hair more, because a width that was counted there and back would break a line that just fits.
        let wide = (free.width / scale + 0.01).max(1.0);
        if !style.grows {
            let mut words = letters.set(&style.words, &style, Some(wide));
            // Only the height can be too much, because the lines break.
            while words.height * scale > free.height && style.size > SMALLEST {
                style.size = (style.size * 0.9).max(SMALLEST);
                words = letters.set(&style.words, &style, Some(wide));
            }
            return Talk {
                body: area,
                words,
                style,
            };
        }
        let natural = letters.set(&style.words, &style, None);
        let longest = (style.size * LONGEST_LINE).max(wide);
        let words = if natural.width <= longest {
            natural
        } else {
            letters.set(&style.words, &style, Some(longest))
        };
        let size = (words.width * scale, words.height * scale);
        let (width, height) = needed(form, size, scale);
        Talk {
            body: grown(area, width, height, tip),
            words,
            style,
        }
    }

    pub fn parts(&self, tip: Point, scale: f32, edge: Option<Color>) -> Vec<Part> {
        let mut parts = Bubble {
            body: self.body,
            tip: (!self.body.grown(2.0 * scale).has(tip)).then_some(tip),
            inside: self.style.inside,
            edge,
            width: part::size(self.style.edge_width, 0.0, 100.0) * scale,
            scale,
        }
        .parts(self.style.bubble);
        let free = room(self.style.bubble, self.body, scale);
        let words = Area {
            width: self.words.width * scale,
            height: self.words.height * scale,
            ..free
        };
        let left = match self.style.align {
            openctrl_core::editor::Align::Left => free.x,
            openctrl_core::editor::Align::Center => free.center().x - words.width / 2.0,
            openctrl_core::editor::Align::Right => free.right() - words.width,
        };
        let top = free.center().y - words.height / 2.0;
        let place = Transform::from_row(scale, 0.0, 0.0, scale, left, top);
        parts.extend(self.words.parts(&self.style, place, scale));
        parts
    }
}

/// How much of the width and of the height the words can have, and then the room at each side in points. What is round has less room
/// in its corners.
fn share(form: BubbleForm) -> (f32, f32, f32, f32) {
    match form {
        BubbleForm::Rounded | BubbleForm::Whisper => (1.0, 1.0, 14.0, 9.0),
        BubbleForm::Box | BubbleForm::Callout | BubbleForm::ArrowBox => (1.0, 1.0, 13.0, 9.0),
        BubbleForm::Note => (1.0, 1.0, 14.0, 13.0),
        BubbleForm::Oval => (0.76, 0.72, 4.0, 2.0),
        BubbleForm::Thought | BubbleForm::Cloud => (0.76, 0.7, 6.0, 5.0),
        BubbleForm::Shout => (0.62, 0.56, 3.0, 2.0),
        BubbleForm::Underline => (1.0, 1.0, 3.0, 4.0),
        BubbleForm::Banner => (1.0, 1.0, 28.0, 8.0),
    }
}

/// Where the words of a bubble go.
pub fn room(form: BubbleForm, body: Area, scale: f32) -> Area {
    let (across, down, side, above) = share(form);
    let width = (body.width * across - 2.0 * side * scale).max(0.0);
    let height = (body.height * down - 2.0 * above * scale).max(0.0);
    let middle = body.center();
    Area {
        x: middle.x - width / 2.0,
        y: middle.y - height / 2.0,
        width,
        height,
    }
}

/// How large a bubble has to be for words of this size.
pub fn needed(form: BubbleForm, (width, height): (f32, f32), scale: f32) -> (f32, f32) {
    let (across, down, side, above) = share(form);
    (
        (width + 2.0 * side * scale) / across,
        (height + 2.0 * above * scale) / down,
    )
}

fn grown(area: Area, width: f32, height: f32, tip: Point) -> Area {
    let (width, height) = (area.width.max(width), area.height.max(height));
    let side = Side::towards(area, tip);
    let middle = area.center();
    Area {
        x: match side {
            Side::Left => area.x,
            Side::Right => area.right() - width,
            Side::Above | Side::Below => middle.x - width / 2.0,
        },
        y: match side {
            Side::Above => area.y,
            Side::Below => area.bottom() - height,
            Side::Left | Side::Right => middle.y - height / 2.0,
        },
        width,
        height,
    }
}

/// What is around the words.
struct Bubble {
    body: Area,
    /// Nothing if it would point to itself.
    tip: Option<Point>,
    inside: Option<Color>,
    edge: Option<Color>,
    width: f32,
    scale: f32,
}

impl Bubble {
    fn parts(&self, form: BubbleForm) -> Vec<Part> {
        let points = |points: f32| points * self.scale;
        let (body, tip) = (self.body, self.tip);
        match form {
            BubbleForm::Rounded => self.filled(
                outline::boxed(body, points(14.0), tip, points(1.0)),
                Dashes::Full,
            ),
            BubbleForm::Box => self.filled(
                outline::boxed(body, points(2.0), tip, points(1.0)),
                Dashes::Full,
            ),
            BubbleForm::Oval => self.filled(outline::oval(body, tip, points(1.0)), Dashes::Full),
            BubbleForm::Cloud => self.filled(outline::cloud(body, tip, points(1.0)), Dashes::Full),
            BubbleForm::Thought => {
                let mut parts = self.filled(outline::cloud(body, None, points(1.0)), Dashes::Full);
                parts.extend(self.thoughts());
                parts
            }
            BubbleForm::Shout => self.filled(outline::shout(body, tip), Dashes::Full),
            BubbleForm::Whisper => {
                let path = outline::boxed(body, points(14.0), tip, points(1.0));
                self.filled(path, Dashes::Dashes)
            }
            BubbleForm::Callout => self.callout(),
            BubbleForm::Underline => self.underline(),
            BubbleForm::Banner => self.banner(),
            BubbleForm::ArrowBox => {
                self.filled(outline::arrow_box(body, tip, points(1.0)), Dashes::Full)
            }
            BubbleForm::Note => self.note(),
        }
    }

    fn filled(&self, path: Option<Path>, dashes: Dashes) -> Vec<Part> {
        let Some(path) = path else {
            return Vec::new();
        };
        let inside = self.inside.map(|color| Part::fill(path.clone(), color));
        let edge = self.edge.filter(|_| self.width > 0.0).map(|color| {
            let pencil = Pencil {
                color,
                width: self.width,
                dashes,
                sharp: false,
            };
            pencil.closed(&path, false)
        });
        inside
            .into_iter()
            .chain(edge.into_iter().flatten())
            .collect()
    }

    /// For lines without which the form is none, also if there is no edge.
    fn line_color(&self) -> Color {
        self.edge.or(self.inside).unwrap_or(Color::INK)
    }

    fn line(&self, points: &[Point]) -> Option<Part> {
        let width = self.width.max(1.5 * self.scale);
        polyline(points).map(|path| Part::line(path, self.line_color(), width))
    }

    /// Circles that get smaller on the way from the bubble to the place.
    fn thoughts(&self) -> Vec<Part> {
        let Some(tip) = self.tip else {
            return Vec::new();
        };
        let start = Side::towards(self.body, tip).nearest(self.body, tip, 0.25);
        let way = distance(start, tip);
        let largest = (way * 0.17).min(9.0 * self.scale);
        // The smallest one touches the place.
        let last = 1.0 - largest * 0.4 / way.max(0.01);
        let circles = [
            (0.24, 1.0),
            (0.24 + (last - 0.24) * 0.55, 0.66),
            (last, 0.4),
        ];
        let circles = circles.into_iter().filter_map(|(far, size)| {
            circle(crate::draw::trace::between(start, tip, far), largest * size)
        });
        circles
            .flat_map(|path| self.filled(Some(path), Dashes::Full))
            .collect()
    }

    fn callout(&self) -> Vec<Part> {
        let mut parts = Vec::new();
        if let Some(tip) = self.tip {
            let start = Side::towards(self.body, tip).nearest(self.body, tip, 0.1);
            parts.extend(self.line(&[start, tip]));
            let dot = circle(tip, self.width.max(1.5 * self.scale) * 1.7);
            parts.extend(dot.map(|path| Part::fill(path, self.line_color())));
        }
        parts.extend(self.filled(round_box(self.body, 4.0 * self.scale), Dashes::Full));
        parts
    }

    fn underline(&self) -> Vec<Part> {
        let Area { x, .. } = self.body;
        let (right, bottom) = (self.body.right(), self.body.bottom());
        let mut parts: Vec<Part> = Vec::new();
        let paper = round_box(self.body, 2.0 * self.scale);
        let paper = paper.zip(self.inside);
        parts.extend(paper.map(|(path, color)| Part::fill(path, color)));
        let mut line = vec![point(x, bottom), point(right, bottom)];
        if let Some(tip) = self.tip {
            // It goes on from the end that is closer, as if the pen had not been lifted.
            if (tip.x - x).abs() < (tip.x - right).abs() {
                line.insert(0, tip);
            } else {
                line.push(tip);
            }
        }
        parts.extend(self.line(&line));
        parts
    }

    /// A ribbon, whose ends are folded to the back.
    fn banner(&self) -> Vec<Part> {
        let (body, scale) = (self.body, self.scale);
        let fold = (14.0 * scale).min(body.width / 6.0);
        let drop = (6.0 * scale).min(body.height / 4.0);
        let front = Area {
            x: body.x + fold,
            width: body.width - 2.0 * fold,
            height: body.height - drop,
            ..body
        };
        let darker = |color: Color| part::mixed(color, Color::INK, 0.22);
        let back = Bubble {
            inside: self.inside.map(darker),
            ..*self
        };
        let mut parts = Vec::new();
        for (out, inner) in [(body.x, front.x), (body.right(), front.right())] {
            let inner = inner + (inner - out) * 0.9;
            let (top, bottom) = (body.y + drop, body.bottom());
            let notch = point(out + (inner - out) * 0.28, (top + bottom) / 2.0);
            let end = polygon(&[
                point(inner, top),
                point(out, top),
                notch,
                point(out, bottom),
                point(inner, bottom),
            ]);
            parts.extend(back.filled(end, Dashes::Full));
        }
        let front = outline::boxed(front, 1.5 * scale, self.tip, scale);
        parts.extend(self.filled(front, Dashes::Full));
        parts
    }

    /// A sheet of paper with one corner turned up.
    fn note(&self) -> Vec<Part> {
        let body = self.body;
        let fold = (13.0 * self.scale)
            .min(body.width / 3.0)
            .min(body.height / 3.0);
        let mut parts = self.filled(
            outline::sheet(body, fold, self.tip, self.scale),
            Dashes::Full,
        );
        let (right, bottom) = (body.right(), body.bottom());
        let corner = polygon(&[
            point(right, bottom - fold),
            point(right - fold, bottom - fold),
            point(right - fold, bottom),
        ]);
        let flap = Bubble {
            inside: self
                .inside
                .map(|color| part::mixed(color, Color::INK, 0.16)),
            ..*self
        };
        parts.extend(flap.filled(corner, Dashes::Full));
        parts
    }
}
