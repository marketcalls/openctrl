//! The pointer, as large as it was on the screen, with a ring around each click. It is drawn here and not copied from the system, so
//! it can be left out later and is sharp in every size.

use super::Canvas;
use crate::draw::{round_box, round_stroke};
use openctrl_core::editor::{Area, Color};
use openctrl_core::film::{Event, Millis, Pointed, Shape, Trail};
use std::sync::Arc;
use tiny_skia::{FillRule, Paint, Path, PathBuilder, PixmapMut, Transform};

/// The pointer goes straight from one known place to the next. One that stood still does not creep there for seconds, but goes in
/// the last thousandths before it arrives.
const GLIDES: u64 = 50;
/// How long a ring fades after the button was let go.
const FADES: u64 = 500;
/// So often something that moves or fades needs a new picture.
pub(super) const STEP: u64 = 16;
/// Nobody clicks more often while one ring fades.
const MOST_RINGS: usize = 8;

/// In points of the screen.
const RING: f32 = 15.0;
/// How much it grows while it fades.
const GROWS: f32 = 6.0;
const RING_LINE: f32 = 2.5;
/// The white around the black.
const EDGE: f32 = 1.3;

/// From pressing to letting go, and where that was.
struct Click {
    from: Millis,
    to: Millis,
    x: f32,
    y: f32,
}

pub(super) struct Pointer {
    trail: Arc<Trail>,
    /// In the order of time.
    clicks: Vec<Click>,
}

impl Pointer {
    pub(super) fn new(trail: Arc<Trail>) -> Pointer {
        let clicks = clicks(trail.events());
        Pointer { trail, clicks }
    }

    /// `across` and `down` are pixels of this picture for one of the recording, and `point` are those for one point of the screen.
    pub(super) fn draw(&self, at: Millis, across: f32, down: f32, point: f32, screen: &mut Canvas) {
        let Some(mut pixels) = screen.as_pixels() else {
            return;
        };
        let here = self.place(at);
        for click in self.rings(at) {
            // Whoever holds the button and draws takes the ring along.
            let (x, y) = match here {
                Some((x, y, _)) if at < click.to => (x, y),
                _ => (click.x, click.y),
            };
            let gone = at.0.saturating_sub(click.to.0) as f32 / FADES as f32;
            ring(&mut pixels, (x * across, y * down), point, gone);
        }
        if let Some((x, y, shape)) = here {
            let place = Transform::from_scale(point, point).post_translate(x * across, y * down);
            figure(shape, &mut pixels, place);
        }
    }

    /// Where it is, also on the way between two known places. Nothing if it is not in the picture.
    pub(super) fn place(&self, at: Millis) -> Option<(f32, f32, Shape)> {
        let (x, y, shape) = self.trail.at(at)?;
        let Some((begins, next)) = self.glide(at).filter(|it| at > it.0) else {
            return Some((x, y, shape));
        };
        let part = (at.0 - begins.0) as f32 / (next.at.0 - begins.0) as f32;
        Some((x + (next.x - x) * part, y + (next.y - y) * part, shape))
    }

    /// When it leaves for its next place, and what it does there. Nothing if it stays, or if it leaves the picture.
    fn glide(&self, at: Millis) -> Option<(Millis, &Event)> {
        let events = self.trail.events();
        let after = events.partition_point(|it| it.at <= at);
        let (last, next) = (events[..after].last()?, events.get(after)?);
        let moves = (last.x, last.y) != (next.x, next.y);
        let is_seen = last.what != Pointed::Away && next.what != Pointed::Away;
        let begins = last.at.0.max(next.at.0.saturating_sub(GLIDES));
        (moves && is_seen).then_some((Millis(begins), next))
    }

    /// Those that can be seen now, the newest one first.
    fn rings(&self, at: Millis) -> impl Iterator<Item = &Click> {
        let until = self.clicks.partition_point(|it| it.from <= at);
        let last = self.clicks[..until].iter().rev().take(MOST_RINGS);
        last.filter(move |it| at.0 < it.to.0 + FADES)
    }

    /// When it looks different from now the next time.
    pub(super) fn next_change(&self, after: Millis) -> Option<Millis> {
        let soon = Millis(after.0 + STEP);
        let glide = self
            .glide(after)
            .map(|(begins, next)| match begins > after {
                true => begins,
                false => soon.min(next.at),
            });
        let rings = self.rings(after).map(|it| match it.to > after {
            true => it.to,
            false => soon.min(Millis(it.to.0 + FADES)),
        });
        let event = self.trail.next(after);
        rings.chain(glide).chain(event).min()
    }
}

/// A button that was never let go was held until the pointer left, or only for a moment, because nobody knows better.
fn clicks(events: &[Event]) -> Vec<Click> {
    let mut all: Vec<Click> = Vec::new();
    let mut is_held = false;
    for event in events {
        match event.what {
            Pointed::Pressed(_) => {
                all.push(Click {
                    from: event.at,
                    to: event.at,
                    x: event.x,
                    y: event.y,
                });
                is_held = true;
            }
            Pointed::Released(_) | Pointed::Away => {
                if let Some(click) = all.last_mut().filter(|_| is_held) {
                    click.to = event.at;
                    if event.what != Pointed::Away {
                        (click.x, click.y) = (event.x, event.y);
                    }
                }
                is_held = false;
            }
            Pointed::Moved(_) => {}
        }
    }
    all
}

/// `gone` is 0 while the button is held and 1 when the ring has faded.
fn ring(pixels: &mut PixmapMut, (x, y): (f32, f32), point: f32, gone: f32) {
    let left = (1.0 - gone).clamp(0.0, 1.0);
    let radius = (RING + GROWS * (1.0 - left)) * point;
    let Some(circle) = PathBuilder::from_circle(x, y, radius) else {
        return;
    };
    let stroke = round_stroke(RING_LINE * point);
    let here = Transform::identity();
    let (inside, edge) = (
        paint(Color::AMBER, 0.28 * left),
        paint(Color::AMBER, 0.9 * left),
    );
    pixels.fill_path(&circle, &inside, FillRule::Winding, here, None);
    pixels.stroke_path(&circle, &edge, &stroke, here, None);
}

/// Red and blue change places, because this is how the pixels of a video lie.
pub(super) fn paint(color: Color, strength: f32) -> Paint<'static> {
    let Color(red, green, blue) = color;
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    let strength = (strength.clamp(0.0, 1.0) * 255.0).round() as u8;
    paint.set_color_rgba8(blue, green, red, strength);
    paint
}

/// Black with a white edge, so that it can be seen on everything. Its point is at 0, 0, and it is drawn in points.
fn figure(shape: Shape, pixels: &mut PixmapMut, place: Transform) {
    let (black, white) = (paint(Color(0, 0, 0), 1.0), paint(Color::WHITE, 1.0));
    if let Some(lines) = lines(shape) {
        pixels.stroke_path(
            &lines,
            &white,
            &round_stroke(THIN + 2.0 * EDGE),
            place,
            None,
        );
        pixels.stroke_path(&lines, &black, &round_stroke(THIN), place, None);
        return;
    }
    let parts = match shape {
        Shape::Hand => hand(),
        _ => arrow().into_iter().collect(),
    };
    for part in &parts {
        pixels.stroke_path(part, &white, &round_stroke(2.0 * EDGE), place, None);
    }
    for part in &parts {
        pixels.fill_path(part, &black, FillRule::Winding, place, None);
    }
    if shape == Shape::Hand
        && let Some(between) = between_fingers()
    {
        pixels.stroke_path(&between, &white, &round_stroke(0.7), place, None);
    }
}

/// How thick the black of a pointer is that has only lines.
const THIN: f32 = 1.5;

/// Those that are around the place they point to. Nothing for the others.
fn lines(shape: Shape) -> Option<Path> {
    let all: &[[f32; 4]] = match shape {
        Shape::Text => &[
            [0.0, -7.5, 0.0, 7.5],
            [-2.8, -9.0, 0.0, -7.5],
            [2.8, -9.0, 0.0, -7.5],
            [-2.8, 9.0, 0.0, 7.5],
            [2.8, 9.0, 0.0, 7.5],
        ],
        Shape::Cross => &[[-8.0, 0.0, 8.0, 0.0], [0.0, -8.0, 0.0, 8.0]],
        Shape::Across => &[
            [-9.0, 0.0, 9.0, 0.0],
            [-9.0, 0.0, -5.5, -3.5],
            [-9.0, 0.0, -5.5, 3.5],
            [9.0, 0.0, 5.5, -3.5],
            [9.0, 0.0, 5.5, 3.5],
        ],
        Shape::Down => &[
            [0.0, -9.0, 0.0, 9.0],
            [0.0, -9.0, -3.5, -5.5],
            [0.0, -9.0, 3.5, -5.5],
            [0.0, 9.0, -3.5, 5.5],
            [0.0, 9.0, 3.5, 5.5],
        ],
        Shape::Arrow | Shape::Hand => return None,
    };
    strokes(all)
}

fn strokes(all: &[[f32; 4]]) -> Option<Path> {
    let mut path = PathBuilder::new();
    for [x, y, to_x, to_y] in all {
        path.move_to(*x, *y);
        path.line_to(*to_x, *to_y);
    }
    path.finish()
}

fn arrow() -> Option<Path> {
    const CORNERS: [(f32, f32); 6] = [
        (0.0, 16.0),
        (3.7, 12.6),
        (6.2, 18.2),
        (8.7, 17.1),
        (6.3, 11.6),
        (11.4, 11.4),
    ];
    let mut path = PathBuilder::new();
    path.move_to(0.0, 0.0);
    for (x, y) in CORNERS {
        path.line_to(x, y);
    }
    path.close();
    path.finish()
}

/// One finger that points up, three that are closed, the thumb and the hand itself.
fn hand() -> Vec<Path> {
    const FINGERS: [[f32; 5]; 5] = [
        [-1.5, 0.0, 3.0, 13.0, 1.5],
        [1.5, 5.6, 2.9, 8.0, 1.4],
        [4.4, 6.2, 2.9, 8.0, 1.4],
        [7.3, 7.2, 2.6, 7.0, 1.3],
        [-1.5, 9.0, 11.4, 9.5, 3.4],
    ];
    let mut all: Vec<Path> = FINGERS
        .iter()
        .filter_map(|&[x, y, width, height, round]| {
            let area = Area {
                x,
                y,
                width,
                height,
            };
            round_box(area, round)
        })
        .collect();
    let mut thumb = PathBuilder::new();
    thumb.move_to(-1.5, 10.2);
    thumb.line_to(-4.4, 8.3);
    thumb.quad_to(-6.4, 8.0, -5.8, 10.0);
    thumb.line_to(-1.2, 15.6);
    thumb.close();
    all.extend(thumb.finish());
    all
}

fn between_fingers() -> Option<Path> {
    strokes(&[
        [1.5, 9.5, 1.5, 12.0],
        [4.4, 9.5, 4.4, 12.0],
        [7.3, 9.8, 7.3, 12.0],
    ])
}
