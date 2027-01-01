//! Where a mark is, and the same mark at another place.

use crate::draw::Letters;
use crate::mark::{Kind, Mark};
use openctrl_core::editor::{Area, Form, Point};

/// How many straight pieces stand for a curve.
const PIECES: usize = 24;

/// What it takes to know how big a mark is.
#[derive(Clone, Copy)]
pub struct Ruler<'a> {
    /// Pixels for each point.
    pub scale: f32,
    pub letters: &'a Letters,
}

impl Mark {
    /// The box of it in the picture, before it is turned by `turned` around the center of this box. The tip of a bubble and what a
    /// magnifier shows are not in it, and they are not turned with it. Without the width of lines.
    pub fn area(&self, scale: f32, letters: &Letters) -> Area {
        match &self.kind {
            Kind::Arrow { from, to, bend } | Kind::Line { from, to, bend } => {
                box_of(&curve(*from, *to, *bend))
            }
            Kind::Pen(points) => box_of(points),
            Kind::Marker(strokes) => box_of(&strokes.concat()),
            Kind::Shape(area) | Kind::Symbol(area) | Kind::Piece { area, .. } => *area,
            Kind::Text { at, width } => {
                let (wide, high) = letters.size(&self.style, scale, *width);
                Area {
                    x: at.x,
                    y: at.y,
                    width: width.unwrap_or(0.0).max(wide),
                    height: high,
                }
            }
            Kind::Bubble { area, .. } | Kind::Magnify { at: area, .. } => *area,
            Kind::Step(center) => square(*center, self.style.size * scale),
            Kind::Hide(areas) => around_all(areas),
            Kind::Simplify { words, pictures } => around_all(&[&words[..], pictures].concat()),
        }
    }
}

impl Ruler<'_> {
    pub fn area(&self, mark: &Mark) -> Area {
        mark.area(self.scale, self.letters)
    }

    /// What it takes up in the picture once it is turned.
    pub fn bounds(&self, mark: &Mark) -> Area {
        turned_box(&self.area(mark), mark.turned)
    }

    /// The same mark somewhere else. `map` moves, stretches or mirrors all of it, but does not turn.
    pub fn mapped(&self, mark: &Mark, map: &dyn Fn(Point) -> Point) -> Mark {
        let area = |area: &Area| map_area(area, map);
        let all = |areas: &[Area]| -> Vec<Area> { areas.iter().map(area).collect() };
        let line = |points: &[Point]| -> Vec<Point> { points.iter().map(|it| map(*it)).collect() };
        let kind = match &mark.kind {
            Kind::Arrow { from, to, bend } => Kind::Arrow {
                from: map(*from),
                to: map(*to),
                bend: bend.map(map),
            },
            Kind::Line { from, to, bend } => Kind::Line {
                from: map(*from),
                to: map(*to),
                bend: bend.map(map),
            },
            Kind::Pen(points) => Kind::Pen(line(points)),
            Kind::Marker(strokes) => Kind::Marker(strokes.iter().map(|it| line(it)).collect()),
            Kind::Shape(it) => Kind::Shape(area(it)),
            Kind::Symbol(it) => Kind::Symbol(area(it)),
            Kind::Text { at, width } => {
                let end = |width: f32| map(moved(*at, width, 0.0)).x - map(*at).x;
                Kind::Text {
                    at: corner(&area(&self.area(mark))),
                    width: width.map(|width| end(width).abs()),
                }
            }
            Kind::Bubble { area: it, tip } => Kind::Bubble {
                area: area(it),
                tip: map(*tip),
            },
            Kind::Step(center) => Kind::Step(map(*center)),
            Kind::Magnify { from, at } => Kind::Magnify {
                from: area(from),
                at: area(at),
            },
            Kind::Hide(areas) => Kind::Hide(all(areas)),
            Kind::Simplify { words, pictures } => Kind::Simplify {
                words: all(words),
                pictures: all(pictures),
            },
            Kind::Piece { pixels, area: it } => Kind::Piece {
                pixels: pixels.clone(),
                area: area(it),
            },
        };
        Mark {
            kind,
            ..mark.clone()
        }
    }

    /// So much to the right and down. A bubble still points to the same place, and a magnifier still shows the same.
    pub fn shifted(&self, mark: &Mark, right: f32, down: f32) -> Mark {
        let mut new = self.mapped(mark, &|point| moved(point, right, down));
        match (&mut new.kind, &mark.kind) {
            (Kind::Bubble { tip, .. }, Kind::Bubble { tip: old, .. }) => *tip = *old,
            (Kind::Magnify { from, .. }, Kind::Magnify { from: old, .. }) => *from = *old,
            _ => {}
        }
        new
    }

    /// Turned to the right around a place. Lines turn point by point, because their ends can be pulled. All others keep their box
    /// and remember how far they are turned.
    pub fn turned(&self, mark: &Mark, around: Point, degrees: f32) -> Mark {
        let map = |point: Point| turned(point, around, degrees);
        let mut new = mark.clone();
        match &mut new.kind {
            Kind::Arrow { from, to, bend } | Kind::Line { from, to, bend } => {
                (*from, *to, *bend) = (map(*from), map(*to), bend.map(map));
            }
            Kind::Pen(points) => points.iter_mut().for_each(|it| *it = map(*it)),
            Kind::Marker(strokes) => {
                let points = strokes.iter_mut().flatten();
                points.for_each(|it| *it = map(*it));
            }
            _ => {
                let center = self.area(mark).center();
                let to = map(center);
                new = self.shifted(mark, to.x - center.x, to.y - center.y);
                // A number in its circle and what a magnifier shows stay upright.
                if !matches!(mark.kind, Kind::Step(_) | Kind::Magnify { .. }) {
                    new.turned = full_turns_off(mark.turned + degrees);
                }
            }
        }
        new
    }

    /// How far a place is from what can be seen of a mark. Zero on it. `inside` counts the empty middle of a shape as well.
    pub fn distance(&self, mark: &Mark, to: Point, inside: bool) -> f32 {
        let half = mark.style.width * self.scale / 2.0;
        let area = self.area(mark);
        let local = turned(to, area.center(), -mark.turned);
        match &mark.kind {
            Kind::Arrow {
                from,
                to: end,
                bend,
            }
            | Kind::Line {
                from,
                to: end,
                bend,
            } => (to_line(&curve(*from, *end, *bend), to) - half).max(0.0),
            Kind::Pen(points) => (to_line(points, to) - half).max(0.0),
            Kind::Marker(strokes) => {
                let nearest = strokes.iter().map(|stroke| to_line(stroke, to));
                (nearest.fold(f32::INFINITY, f32::min) - half).max(0.0)
            }
            Kind::Shape(_) if mark.style.inside.is_none() && !inside => {
                let half = mark.style.edge_width * self.scale / 2.0;
                let edge = match mark.style.form {
                    Form::Box | Form::RoundedBox => to_edge(&area, local),
                    Form::Circle => to_oval(&area, local),
                    _ => to_area(&area, local),
                };
                (edge - half).max(0.0)
            }
            Kind::Hide(areas) => nearest(areas, local),
            Kind::Simplify { words, pictures } => {
                nearest(words, local).min(nearest(pictures, local))
            }
            _ => to_area(&area, local),
        }
    }
}

/// A turn of 370 degrees is one of 10. From 0 up to 360.
pub fn full_turns_off(degrees: f32) -> f32 {
    let rest = degrees.rem_euclid(360.0);
    // Rounding can make a whole turn of a tiny step to the left.
    if rest < 360.0 { rest } else { 0.0 }
}

pub fn moved(point: Point, right: f32, down: f32) -> Point {
    Point {
        x: point.x + right,
        y: point.y + down,
    }
}

pub fn middle(one: Point, other: Point) -> Point {
    Point {
        x: (one.x + other.x) / 2.0,
        y: (one.y + other.y) / 2.0,
    }
}

pub fn between(one: Point, other: Point) -> f32 {
    (one.x - other.x).hypot(one.y - other.y)
}

pub fn corner(area: &Area) -> Point {
    Point {
        x: area.x,
        y: area.y,
    }
}

pub fn square(center: Point, side: f32) -> Area {
    sized(center, (side, side))
}

pub fn sized(center: Point, (width, height): (f32, f32)) -> Area {
    Area {
        x: center.x - width / 2.0,
        y: center.y - height / 2.0,
        width,
        height,
    }
}

pub fn map_area(area: &Area, map: &dyn Fn(Point) -> Point) -> Area {
    let end = Point {
        x: area.right(),
        y: area.bottom(),
    };
    Area::between(map(corner(area)), map(end))
}

/// To the right, as a person sees it. `y` goes down.
pub fn turned(point: Point, around: Point, degrees: f32) -> Point {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (x, y) = (point.x - around.x, point.y - around.y);
    Point {
        x: around.x + x * cos - y * sin,
        y: around.y + x * sin + y * cos,
    }
}

/// Its four corners once it is turned, one after the other.
pub fn corners(area: &Area, degrees: f32) -> [Point; 4] {
    let (right, bottom) = (area.right(), area.bottom());
    let all = [
        (area.x, area.y),
        (right, area.y),
        (right, bottom),
        (area.x, bottom),
    ];
    all.map(|(x, y)| turned(Point { x, y }, area.center(), degrees))
}

pub fn turned_box(area: &Area, degrees: f32) -> Area {
    if degrees == 0.0 {
        *area
    } else {
        box_of(&corners(area, degrees))
    }
}

pub fn box_of(points: &[Point]) -> Area {
    let Some(first) = points.first() else {
        return Area::default();
    };
    let (mut from, mut to) = (*first, *first);
    for point in points {
        from = Point {
            x: from.x.min(point.x),
            y: from.y.min(point.y),
        };
        to = Point {
            x: to.x.max(point.x),
            y: to.y.max(point.y),
        };
    }
    Area::between(from, to)
}

pub fn around_all(areas: &[Area]) -> Area {
    let all = areas.iter().copied().reduce(|one, other| one.with(&other));
    all.unwrap_or_default()
}

/// The line between two places. A curved one goes through `bend` in its middle.
pub fn curve(from: Point, to: Point, bend: Option<Point>) -> Vec<Point> {
    let Some(bend) = bend else {
        return vec![from, to];
    };
    let pull = Point {
        x: 2.0 * bend.x - (from.x + to.x) / 2.0,
        y: 2.0 * bend.y - (from.y + to.y) / 2.0,
    };
    let at = |piece: usize| {
        let part = piece as f32 / PIECES as f32;
        let (one, two, three) = (
            (1.0 - part) * (1.0 - part),
            2.0 * part * (1.0 - part),
            part * part,
        );
        Point {
            x: one * from.x + two * pull.x + three * to.x,
            y: one * from.y + two * pull.y + three * to.y,
        }
    };
    (0..=PIECES).map(at).collect()
}

/// Zero inside of it.
pub fn to_area(area: &Area, point: Point) -> f32 {
    let right = (area.x - point.x).max(point.x - area.right()).max(0.0);
    let down = (area.y - point.y).max(point.y - area.bottom()).max(0.0);
    right.hypot(down)
}

/// From the line around it, also for a place inside.
fn to_edge(area: &Area, point: Point) -> f32 {
    if !area.has(point) {
        return to_area(area, point);
    }
    let across = (point.x - area.x).min(area.right() - point.x);
    across.min(point.y - area.y).min(area.bottom() - point.y)
}

/// About how far it is from the line of a circle or an oval.
fn to_oval(area: &Area, point: Point) -> f32 {
    let (wide, high) = (area.width / 2.0, area.height / 2.0);
    if wide <= 0.0 || high <= 0.0 {
        return to_area(area, point);
    }
    let center = area.center();
    let out = ((point.x - center.x) / wide).hypot((point.y - center.y) / high);
    (out - 1.0).abs() * wide.min(high)
}

fn nearest(areas: &[Area], point: Point) -> f32 {
    let all = areas.iter().map(|area| to_area(area, point));
    all.fold(f32::INFINITY, f32::min)
}

fn to_line(points: &[Point], point: Point) -> f32 {
    let only = points
        .first()
        .map_or(f32::INFINITY, |it| between(*it, point));
    let pieces = points.windows(2).map(|ends| {
        let (from, to) = (ends[0], ends[1]);
        let (x, y) = (to.x - from.x, to.y - from.y);
        let length = x * x + y * y;
        if length == 0.0 {
            return between(from, point);
        }
        let part = ((point.x - from.x) * x + (point.y - from.y) * y) / length;
        let part = part.clamp(0.0, 1.0);
        between(moved(from, part * x, part * y), point)
    });
    pieces.fold(only, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32) -> Point {
        Point { x, y }
    }

    #[test]
    fn a_quarter_to_the_right_goes_from_the_top_to_the_right() {
        let new = turned(at(10.0, 0.0), at(10.0, 10.0), 90.0);
        assert!(between(new, at(20.0, 10.0)) < 0.001, "{new:?}");
        assert_eq!(full_turns_off(-90.0), 270.0);
        assert_eq!(full_turns_off(720.0), 0.0);
        assert!(full_turns_off(-1e-9) < 360.0);
    }

    #[test]
    fn a_curve_goes_through_where_it_is_pulled_to() {
        let points = curve(at(0.0, 0.0), at(100.0, 0.0), Some(at(50.0, 30.0)));
        assert!(to_line(&points, at(50.0, 30.0)) < 0.001);
        assert_eq!(points[0], at(0.0, 0.0));
        assert!(box_of(&points).height <= 30.001);
    }

    #[test]
    fn distances_are_zero_on_a_thing() {
        let area = Area {
            x: 10.0,
            y: 10.0,
            width: 20.0,
            height: 10.0,
        };
        assert_eq!(to_area(&area, at(15.0, 15.0)), 0.0);
        assert_eq!(to_area(&area, at(33.0, 24.0)), 5.0);
        assert_eq!(to_edge(&area, at(12.0, 15.0)), 2.0);
        let line = [at(0.0, 0.0), at(10.0, 0.0)];
        assert_eq!(to_line(&line, at(5.0, 3.0)), 3.0);
        assert_eq!(to_line(&line[..1], at(0.0, 2.0)), 2.0);
        assert_eq!(to_line(&[], at(0.0, 2.0)), f32::INFINITY);
    }
}
