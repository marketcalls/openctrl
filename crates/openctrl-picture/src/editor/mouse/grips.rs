//! What can be pulled at a mark, and what becomes of it then.

use super::{middle_of, steps_of_45};
use crate::editor::look::{self, LEAST_BIGGER};
use crate::editor::shape::{
    between, box_of, corner, corners, curve, full_turns_off, moved, sized, turned,
};
use crate::editor::{Editor, Grip};
use crate::mark::{Kind, Mark};
use openctrl_core::editor::{Amount, Area, Point, Setting, Tool};

/// In points: how far above a mark it is turned.
const ABOVE: f32 = 22.0;
/// In points. On a shorter side only the corners have room.
const SHORT: f32 = 26.0;
/// In points.
const SMALLEST: f32 = 4.0;
/// In points.
const BESIDE_WORDS: f32 = 6.0;

const CORNERS: [Grip; 4] = [
    Grip::TopLeft,
    Grip::TopRight,
    Grip::BottomRight,
    Grip::BottomLeft,
];

/// How much broader than the mark its frame is, to each side and above and below. A marker is a broad band with straight ends, so
/// around its way alone the frame of a line would have no height. And grips at the sides of words would lie on their letters.
fn room(mark: &Mark, area: &Area, scale: f32) -> (f32, f32) {
    let half = mark.style.width * scale / 2.0;
    match &mark.kind {
        Kind::Marker(_) if area.width >= area.height => (0.0, half),
        Kind::Marker(_) => (half, 0.0),
        Kind::Text { .. } => (BESIDE_WORDS * scale, 0.0),
        _ => (0.0, 0.0),
    }
}

/// What is shown around a mark that is chosen.
pub fn frame(mark: &Mark, area: &Area, scale: f32) -> Area {
    let (across, down) = room(mark, area, scale);
    Area {
        x: area.x - across,
        y: area.y - down,
        width: area.width + 2.0 * across,
        height: area.height + 2.0 * down,
    }
}

/// Everything that can be pulled at this mark, and where it is in the picture. `area` is its frame.
pub fn of(mark: &Mark, area: &Area, scale: f32, picture: &Area) -> Vec<(Grip, Point)> {
    let (at_corners, at_sides, can_turn) = match &mark.kind {
        Kind::Arrow { from, to, bend } | Kind::Line { from, to, bend } => {
            return vec![
                (Grip::Start, *from),
                (Grip::End, *to),
                (Grip::Bend, middle_of(*from, *to, *bend)),
            ];
        }
        Kind::Simplify { .. } => return Vec::new(),
        Kind::Pen(_) | Kind::Marker(_) | Kind::Step(_) => (true, false, false),
        // Turning it would show a corner of what it hides.
        Kind::Hide(_) | Kind::Magnify { .. } => (true, true, false),
        Kind::Symbol(_) => (true, false, true),
        Kind::Shape(_) | Kind::Text { .. } | Kind::Bubble { .. } | Kind::Piece { .. } => {
            (true, true, true)
        }
    };
    let mut grips = Vec::new();
    let center = area.center();
    let place = |x: f32, y: f32| turned(Point { x, y }, center, mark.turned);
    if at_corners {
        grips.extend(CORNERS.into_iter().zip(corners(area, mark.turned)));
    }
    if at_sides {
        if area.height >= SHORT * scale {
            grips.push((Grip::Left, place(area.x, center.y)));
            grips.push((Grip::Right, place(area.right(), center.y)));
        }
        let is_text = matches!(mark.kind, Kind::Text { .. });
        if area.width >= SHORT * scale && !is_text && !matches!(mark.kind, Kind::Magnify { .. }) {
            grips.push((Grip::Top, place(center.x, area.y)));
            grips.push((Grip::Bottom, place(center.x, area.bottom())));
        }
    }
    match &mark.kind {
        Kind::Bubble { tip, .. } => grips.push((Grip::Aim, *tip)),
        Kind::Magnify { from, .. } => grips.push((Grip::Aim, from.center())),
        _ => {}
    }
    if can_turn {
        let away = ABOVE * scale;
        let around = [
            place(center.x, area.y - away),
            place(center.x, area.bottom() + away),
            place(area.right() + away, center.y),
            place(area.x - away, center.y),
        ];
        // Where a bubble points to can be pulled, too, and two grips at one place are one too many.
        let is_free = |it: &Point| match &mark.kind {
            Kind::Bubble { tip, .. } => between(*tip, *it) > ABOVE * scale,
            _ => true,
        };
        let inside = place(center.x, area.y + away.min(area.height / 4.0));
        let fitting = around
            .into_iter()
            .find(|it| picture.has(*it) && is_free(it));
        grips.push((Grip::Rotate, fitting.unwrap_or(inside)));
    }
    grips
}

impl Editor {
    /// The mark as it is when one of its grips was pulled from one place to another.
    pub(super) fn pulled(
        &self,
        mark: &Mark,
        grip: Grip,
        (start, to): (Point, Point),
        straight: bool,
        reach: f32,
    ) -> Mark {
        let mut new = mark.clone();
        match (grip, &mut new.kind) {
            (Grip::Start, Kind::Arrow { from, to: end, .. } | Kind::Line { from, to: end, .. }) => {
                *from = if straight { steps_of_45(*end, to) } else { to };
            }
            (Grip::End, Kind::Arrow { from, to: end, .. } | Kind::Line { from, to: end, .. }) => {
                *end = if straight { steps_of_45(*from, to) } else { to };
            }
            (
                Grip::Bend,
                Kind::Arrow {
                    from,
                    to: end,
                    bend,
                }
                | Kind::Line {
                    from,
                    to: end,
                    bend,
                },
            ) => {
                // Close to the straight line it becomes one again.
                let straight_line = curve(*from, *end, None);
                let is_near = between(box_of(&straight_line).center(), to) <= reach;
                *bend = (!is_near).then_some(to);
                new.style.curved = !is_near;
            }
            (Grip::Aim, Kind::Bubble { tip, .. }) => *tip = to,
            (Grip::Aim, Kind::Magnify { from, .. }) => {
                *from = self
                    .empty_room()
                    .inside(sized(to, (from.width, from.height)));
            }
            (Grip::Rotate, _) => {
                let center = self.ruler().area(mark).center();
                let angle = |it: Point| (it.y - center.y).atan2(it.x - center.x).to_degrees();
                let turned = mark.turned + angle(to) - angle(start);
                new.turned = full_turns_off(if straight {
                    (turned / 45.0).round() * 45.0
                } else {
                    turned
                });
                return self.brought_in(new, mark);
            }
            (Grip::Start | Grip::End | Grip::Bend | Grip::Aim, _) => {}
            _ => return self.brought_in(self.pulled_size(mark, grip, to, straight), mark),
        }
        if let Kind::Arrow { from, to, bend } | Kind::Line { from, to, bend } = &mut new.kind {
            *bend = bend.map(|bend| self.empty_room().bend(*from, *to, bend));
        }
        new
    }

    fn pulled_size(&self, mark: &Mark, grip: Grip, to: Point, straight: bool) -> Mark {
        let scale = self.now.sheet.scale;
        let old = self.ruler().area(mark);
        let (across, down) = room(mark, &old, scale);
        let to = turned(to, old.center(), -mark.turned);
        let to = Point {
            x: to.x + if is_left(grip) { across } else { -across },
            y: to.y + if is_top(grip) { down } else { -down },
        };
        let least = SMALLEST * scale;
        let keeps_shape = straight
            || matches!(
                mark.kind,
                Kind::Symbol(_) | Kind::Step(_) | Kind::Text { .. } | Kind::Magnify { .. }
            );
        let is_side = matches!(grip, Grip::Left | Grip::Right | Grip::Top | Grip::Bottom);
        let area = new_area(
            &old,
            mark.turned,
            grip,
            to,
            (keeps_shape && !is_side, least),
        );
        let by = area.width / old.width.max(0.001);
        let mut new = mark.clone();
        match &mut new.kind {
            Kind::Text { at, width } if is_side => {
                let most = (self.picture().width, self.picture().height);
                let wide = area.width.max(mark.style.size * scale);
                let (broken, _) = self.fit(&mut new.style, Some(wide), most);
                (*at, *width) = (corner(&area), broken);
            }
            Kind::Text { .. } | Kind::Symbol(_) | Kind::Step(_) => {
                let size = Amount::To(mark.style.size * by);
                look::apply(&mut new.style, mark.kind.tool(), &[Setting::Size(size)]);
                return self.anchored(mark, new, &old, grip);
            }
            Kind::Magnify { from, at } => {
                let bigger = Amount::To(area.width / from.width.max(1.0));
                look::apply(&mut new.style, Tool::Magnify, &[Setting::Bigger(bigger)]);
                let bigger = new.style.bigger.max(LEAST_BIGGER);
                let size = (from.width * bigger, from.height * bigger);
                *at = held(&area, size, grip);
            }
            Kind::Bubble { area: it, .. } => {
                *it = area;
                // The person has said how big it is, so it does not change with its words.
                new.style.grows = false;
            }
            Kind::Shape(it) | Kind::Piece { area: it, .. } => *it = area,
            _ => {
                // A straight stroke of the marker only gets longer, because its band stays as broad as it is.
                let area = match mark.kind {
                    Kind::Marker(_) if old.height < 1.0 => Area {
                        y: old.y,
                        height: old.height,
                        ..area
                    },
                    Kind::Marker(_) if old.width < 1.0 => Area {
                        x: old.x,
                        width: old.width,
                        ..area
                    },
                    _ => area,
                };
                let map = |point: Point| Point {
                    x: stretched(point.x, (old.x, old.width), (area.x, area.width)),
                    y: stretched(point.y, (old.y, old.height), (area.y, area.height)),
                };
                new = self.ruler().mapped(mark, &map);
            }
        }
        new
    }

    /// With letters, a sign or a circle of another size, and the corner that was not pulled at its old place.
    fn anchored(&self, mark: &Mark, mut new: Mark, old: &Area, grip: Grip) -> Mark {
        let by = new.style.size / mark.style.size;
        if let Kind::Text { width, .. } = &mut new.kind {
            *width = width.map(|width| width * by);
        }
        let size = match &new.kind {
            Kind::Text { .. } => {
                let area = self.ruler().area(&new);
                (area.width, area.height)
            }
            _ => (old.width * by, old.height * by),
        };
        let area = held(old, size, grip);
        // The same corner also if it is turned.
        let shift = |area: &Area| {
            let opposite = held(area, (0.0, 0.0), grip).center();
            turned(opposite, area.center(), mark.turned)
        };
        let (was, is) = (shift(old), shift(&area));
        let area = Area {
            x: area.x + was.x - is.x,
            y: area.y + was.y - is.y,
            ..area
        };
        match &mut new.kind {
            Kind::Text { at, .. } => *at = corner(&area),
            Kind::Symbol(it) => *it = area,
            Kind::Step(center) => *center = area.center(),
            _ => {}
        }
        new
    }
}

fn is_left(grip: Grip) -> bool {
    matches!(grip, Grip::TopLeft | Grip::Left | Grip::BottomLeft)
}

fn is_top(grip: Grip) -> bool {
    matches!(grip, Grip::TopLeft | Grip::Top | Grip::TopRight)
}

/// A box of another size whose corner opposite of the grip stays where it is.
fn held(area: &Area, (width, height): (f32, f32), grip: Grip) -> Area {
    Area {
        x: if is_left(grip) {
            area.right() - width
        } else {
            area.x
        },
        y: if is_top(grip) {
            area.bottom() - height
        } else {
            area.y
        },
        width,
        height,
    }
}

/// The box after one of its grips was pulled to a place, which is given as if the box was not turned. The opposite side does not
/// move, also if it is.
fn new_area(
    old: &Area,
    degrees: f32,
    grip: Grip,
    to: Point,
    (keeps_shape, least): (bool, f32),
) -> Area {
    let across = match grip {
        Grip::Top | Grip::Bottom => old.width,
        _ if is_left(grip) => old.right() - to.x,
        _ => to.x - old.x,
    };
    let down = match grip {
        Grip::Left | Grip::Right => old.height,
        _ if is_top(grip) => old.bottom() - to.y,
        _ => to.y - old.y,
    };
    let (mut width, mut height) = (across.max(least), down.max(least));
    if keeps_shape && old.width > 0.0 && old.height > 0.0 {
        // The smaller one, so that it never reaches further than the mouse.
        let by = (width / old.width).min(height / old.height);
        (width, height) = (old.width * by, old.height * by);
    }
    let local = held(old, (width, height), grip);
    let center = turned(local.center(), old.center(), degrees);
    let corner = moved(center, -width / 2.0, -height / 2.0);
    Area {
        x: corner.x,
        y: corner.y,
        width,
        height,
    }
}

fn stretched(place: f32, (from, size): (f32, f32), (new, new_size): (f32, f32)) -> f32 {
    if size == 0.0 {
        return new + new_size / 2.0;
    }
    new + (place - from) / size * new_size
}
