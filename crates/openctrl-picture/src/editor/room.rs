//! Where there is room for something new. It never covers what it is about, and never leaves the picture.

use super::shape::{between, box_of, curve, middle, moved, sized, square};
use openctrl_core::editor::{Area, Point, Side, Spot};

/// All in points.
const MARGIN: f32 = 12.0;
/// Between something and what stands beside it.
const GAP: f32 = 8.0;
/// Those of an arrow, the best one first.
const LENGTHS: [f32; 4] = [90.0, 64.0, 42.0, 26.0];

/// The picture with what is in it already. All areas are in its pixels.
pub struct Room {
    pub picture: Area,
    pub scale: f32,
    /// Of other marks. Nothing should lie over them.
    pub marks: Vec<Area>,
    /// What can be seen in the picture. It is better not to cover it, but often there is no other place.
    pub things: Vec<Area>,
}

impl Room {
    /// So many pixels are these points.
    pub fn px(&self, points: f32) -> f32 {
        points * self.scale
    }

    /// The same area, moved as little as possible so that it lies in the picture. A larger one is cut.
    pub fn inside(&self, area: Area) -> Area {
        let (width, height) = (
            area.width.min(self.picture.width),
            area.height.min(self.picture.height),
        );
        Area {
            x: area.x.clamp(0.0, self.picture.width - width),
            y: area.y.clamp(0.0, self.picture.height - height),
            width,
            height,
        }
    }

    pub fn nearest_in(&self, point: Point) -> Point {
        Point {
            x: point.x.clamp(0.0, self.picture.width),
            y: point.y.clamp(0.0, self.picture.height),
        }
    }

    /// Where a line can be pulled to so that none of its curve leaves the picture: `to`, or as close to it as possible.
    pub fn bend(&self, from: Point, end: Point, to: Point) -> Point {
        const STEPS: u8 = 50;
        let center = middle(from, end);
        let pulled = (0..=STEPS).rev().map(|step| {
            let part = f32::from(step) / f32::from(STEPS);
            moved(center, part * (to.x - center.x), part * (to.y - center.y))
        });
        let mut fitting =
            pulled.filter(|bend| is_in(&self.picture, &box_of(&curve(from, end, Some(*bend)))));
        fitting.next().unwrap_or(center)
    }

    /// In the middle of one of the nine parts, or close to the edge of the picture. If something is there already, towards the
    /// middle of the picture.
    pub fn at_spot(&self, spot: Spot, (width, height): (f32, f32)) -> Area {
        let margin = self.px(MARGIN);
        let (across, down) = parts_of(spot);
        let place = |part: f32, whole: f32, size: f32| match part {
            0.0 => margin,
            1.0 => whole - size - margin,
            _ => (whole - size) / 2.0,
        };
        let first = self.inside(Area {
            x: place(across, self.picture.width, width),
            y: place(down, self.picture.height, height),
            width,
            height,
        });
        let step = height + self.px(GAP);
        let way = if down == 1.0 { -step } else { step };
        let all = (0..8).map(|at| Area {
            y: first.y + at as f32 * way,
            ..first
        });
        let in_picture = all.filter(|area| is_in(&self.picture, area));
        self.best(in_picture, |area| self.covered(area).0)
            .unwrap_or(first)
    }

    /// A good place if nobody said one: where the least is covered, as near to the middle as possible.
    pub fn free(&self, size: (f32, f32)) -> Area {
        const STEPS: u8 = 12;
        let center = self.picture.center();
        let places = (0..=STEPS).flat_map(|row| (0..=STEPS).map(move |column| (column, row)));
        let places = places.map(|(column, row)| {
            let part = |at: u8| f32::from(at) / f32::from(STEPS);
            self.inside(Area {
                x: part(column) * (self.picture.width - size.0),
                y: part(row) * (self.picture.height - size.1),
                width: size.0,
                height: size.1,
            })
        });
        let far = self.picture.width.hypot(self.picture.height).max(1.0);
        let cost = |area: &Area| {
            let (marks, things) = self.covered(area);
            4.0 * marks + 2.0 * things + between(area.center(), center) / far
        };
        self.best(places, cost)
            .unwrap_or_else(|| self.inside(sized(center, size)))
    }

    /// Beside something, on this side if that is possible, and else on the side with the most room.
    pub fn beside(&self, target: &Area, size: (f32, f32), side: Option<Side>, gap: f32) -> Area {
        let gap = self.px(gap);
        let (width, height) = size;
        let order = [Side::Right, Side::Below, Side::Above, Side::Left];
        // In the middle of that side, or else from its beginning or up to its end.
        let along = |from: f32, to: f32, size: f32, shift: u8| match shift {
            0 => (from + to - size) / 2.0,
            1 => from,
            _ => to - size,
        };
        let place = |side: Side, shift: u8| {
            let across = along(target.x, target.right(), width, shift);
            let down = along(target.y, target.bottom(), height, shift);
            let (x, y) = match side {
                Side::Right => (target.right() + gap, down),
                Side::Left => (target.x - gap - width, down),
                Side::Below => (across, target.bottom() + gap),
                Side::Above => (across, target.y - gap - height),
            };
            let area = Area {
                x,
                y,
                width,
                height,
            };
            (side, shift, self.inside(area))
        };
        let places = order
            .iter()
            .flat_map(|side| [0, 1, 2].map(|shift| place(*side, shift)));
        let cost = |(at, shift, area): &(Side, u8, Area)| {
            let (marks, things) = self.covered(area);
            let over = part_covered(area, target);
            let wish = side.is_some_and(|side| side != *at);
            let order = order.iter().position(|it| it == at).unwrap_or(0) as f32;
            1000.0 * over
                + 100.0 * f32::from(u8::from(wish))
                + 40.0 * marks
                + 10.0 * things
                + 0.2 * order
                + 0.1 * f32::from((*shift).min(1))
        };
        let places: Vec<_> = places.collect();
        let best = places
            .iter()
            .min_by(|one, other| cost(one).total_cmp(&cost(other)));
        best.map_or(*target, |(_, _, area)| *area)
    }

    /// From where an arrow comes, and where at the edge of something it ends. `side` is where it has to come from.
    pub fn arrow(&self, target: &Area, side: Option<Side>) -> (Point, Point) {
        let ways: &[(f32, f32)] = match side {
            Some(Side::Left) => &[(-1.0, 0.0)],
            Some(Side::Right) => &[(1.0, 0.0)],
            Some(Side::Above) => &[(0.0, -1.0)],
            Some(Side::Below) => &[(0.0, 1.0)],
            None => &[
                (-0.7, 0.7),
                (0.7, 0.7),
                (-0.7, -0.7),
                (0.7, -0.7),
                (0.0, 1.0),
                (0.0, -1.0),
                (-1.0, 0.0),
                (1.0, 0.0),
            ],
        };
        let margin = self
            .px(4.0)
            .min(self.picture.width / 8.0)
            .min(self.picture.height / 8.0);
        let field = self.picture.grown(-margin);
        let all = ways.iter().enumerate().flat_map(|(order, way)| {
            let tip = edge(target, *way);
            LENGTHS.iter().enumerate().map(move |(short, length)| {
                let length = self.px(*length);
                let from = moved(tip, way.0 * length, way.1 * length);
                (order as f32 * 0.05 + short as f32 * 0.8, from, tip)
            })
        });
        let fitting = all.filter(|(_, from, _)| field.has(*from));
        let cost = |(cost, from, tip): &(f32, Point, Point)| {
            let (marks, things) = self.crossed(*from, *tip);
            cost + 3.0 * marks + things
        };
        let best = fitting.min_by(|one, other| cost(one).total_cmp(&cost(other)));
        match (best, side) {
            (Some((_, from, tip)), _) => (from, tip),
            (None, Some(_)) => self.arrow(target, None),
            (None, None) => self.short_arrow(target),
        }
    }

    /// There is next to no room around it. So it comes from as far as possible, and into it only if it fills the picture.
    fn short_arrow(&self, target: &Area) -> (Point, Point) {
        let (picture, center) = (self.picture, target.center());
        let rooms = [
            (target.x, (-1.0, 0.0)),
            (picture.width - target.right(), (1.0, 0.0)),
            (target.y, (0.0, -1.0)),
            (picture.height - target.bottom(), (0.0, 1.0)),
        ];
        let most = rooms.iter().max_by(|one, other| one.0.total_cmp(&other.0));
        match most {
            Some((room, way)) if *room >= self.px(10.0) => {
                let tip = edge(target, *way);
                (moved(tip, way.0 * room, way.1 * room), tip)
            }
            _ => {
                let length = self
                    .px(LENGTHS[0])
                    .min(picture.width.min(picture.height) / 2.0);
                let from = moved(center, -0.7 * length, 0.7 * length);
                (self.nearest_in(from), self.nearest_in(center))
            }
        }
    }

    /// The middle of the circle of a step: at a corner, without covering anything of what it belongs to.
    pub fn at_corner(&self, target: &Area, size: f32) -> Point {
        let all = corners(target, size).map(|center| square(center, size));
        let places = all.into_iter().enumerate();
        let places = places.filter(|(_, area)| is_in(&self.picture, area));
        let cost = |(order, area): &(usize, Area)| {
            let (marks, things) = self.covered(area);
            5.0 * marks + 0.3 * things + *order as f32 * 0.1
        };
        let best = places.min_by(|one, other| cost(one).total_cmp(&cost(other)));
        let area = best.map(|(_, area)| area);
        let area = area.unwrap_or_else(|| self.inside(square(corners(target, size)[0], size)));
        area.center()
    }

    /// How much of it lies over marks and over what can be seen, each from 0 to about 1.
    fn covered(&self, area: &Area) -> (f32, f32) {
        let sum = |all: &[Area]| all.iter().map(|it| part_covered(area, it)).sum();
        (sum(&self.marks), sum(&self.things))
    }

    /// The same for the way of an arrow.
    fn crossed(&self, from: Point, to: Point) -> (f32, f32) {
        const STEPS: u8 = 10;
        // Not its tip, because what it points to can lie in something larger.
        let points = (0..STEPS).map(|step| {
            let part = f32::from(step) / f32::from(STEPS);
            moved(from, part * (to.x - from.x), part * (to.y - from.y))
        });
        let points: Vec<Point> = points.collect();
        let sum = |all: &[Area]| {
            let inside = |point: &&Point| all.iter().any(|area| area.has(**point));
            points.iter().filter(inside).count() as f32 / f32::from(STEPS)
        };
        (sum(&self.marks), sum(&self.things))
    }

    fn best(
        &self,
        places: impl Iterator<Item = Area>,
        cost: impl Fn(&Area) -> f32,
    ) -> Option<Area> {
        let costs = places.map(|area| (cost(&area), area));
        let best = costs.min_by(|one, other| one.0.total_cmp(&other.0));
        best.map(|(_, area)| area)
    }
}

/// Where a step can stand that belongs to this, the best place first. Also how somebody finds out what a step is about, so that the
/// two cannot differ.
pub fn corners(target: &Area, size: f32) -> [Point; 8] {
    let half = size / 2.0;
    let away = half * std::f32::consts::FRAC_1_SQRT_2;
    let (left, right) = (target.x - away, target.right() + away);
    let (top, bottom) = (target.y - away, target.bottom() + away);
    let center = target.center();
    [
        (left, top),
        (right, top),
        (left, bottom),
        (right, bottom),
        (target.x - half, center.y),
        (target.right() + half, center.y),
        (center.x, target.y - half),
        (center.x, target.bottom() + half),
    ]
    .map(|(x, y)| Point { x, y })
}

/// Small areas along a line, so that what stands beside an arrow does not count as covered by it.
pub fn along(from: Point, to: Point, bend: Option<Point>, width: f32) -> Vec<Area> {
    const STEPS: usize = 12;
    let line = curve(from, to, bend);
    let pieces = line.windows(2).flat_map(|ends| {
        let (from, to) = (ends[0], ends[1]);
        let steps = if bend.is_some() { 1 } else { STEPS };
        (0..=steps).map(move |step| {
            let part = step as f32 / steps as f32;
            moved(from, part * (to.x - from.x), part * (to.y - from.y))
        })
    });
    pieces.map(|point| square(point, width.max(1.0))).collect()
}

/// Where the line from the center of an area in this direction leaves it.
pub fn edge(area: &Area, (right, down): (f32, f32)) -> Point {
    let reach = |way: f32, size: f32| match way.abs() {
        0.0 => f32::INFINITY,
        way => size / 2.0 / way,
    };
    let part = reach(right, area.width).min(reach(down, area.height));
    let part = if part.is_finite() { part } else { 0.0 };
    moved(area.center(), right * part, down * part)
}

/// How much of the first area lies under the second one, from 0 to 1.
fn part_covered(area: &Area, by: &Area) -> f32 {
    let size = (area.width * area.height).max(1.0);
    let shared = by.shared_with(area);
    shared.map_or(0.0, |both| both.width * both.height / size)
}

pub fn is_in(picture: &Area, area: &Area) -> bool {
    /// Less than that is rounding.
    const NEAR: f32 = 0.01;
    area.x >= picture.x - NEAR
        && area.y >= picture.y - NEAR
        && area.right() <= picture.right() + NEAR
        && area.bottom() <= picture.bottom() + NEAR
}

/// 0 is left or the top, 1 is right or the bottom.
fn parts_of(spot: Spot) -> (f32, f32) {
    match spot {
        Spot::TopLeft => (0.0, 0.0),
        Spot::Top => (0.5, 0.0),
        Spot::TopRight => (1.0, 0.0),
        Spot::Left => (0.0, 0.5),
        Spot::Middle => (0.5, 0.5),
        Spot::Right => (1.0, 0.5),
        Spot::BottomLeft => (0.0, 1.0),
        Spot::Bottom => (0.5, 1.0),
        Spot::BottomRight => (1.0, 1.0),
    }
}

/// One of the nine parts of the picture.
pub fn ninth(spot: Spot, picture: &Area) -> Area {
    let (across, down) = parts_of(spot);
    let (width, height) = (picture.width / 3.0, picture.height / 3.0);
    Area {
        x: across * 2.0 * width,
        y: down * 2.0 * height,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    fn room(width: f32, height: f32, scale: f32) -> Room {
        Room {
            picture: area(0.0, 0.0, width, height),
            scale,
            marks: Vec::new(),
            things: Vec::new(),
        }
    }

    const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];

    fn is_at_edge(area: &Area, point: Point) -> bool {
        area.grown(0.01).has(point) && !area.grown(-0.01).has(point)
    }

    #[test]
    fn an_arrow_ends_at_the_edge_and_never_lies_over_its_target() {
        for scale in SCALES {
            let room = room(600.0 * scale, 400.0 * scale, scale);
            let places = [
                (0.0, 0.0),
                (520.0, 0.0),
                (0.0, 376.0),
                (520.0, 376.0),
                (260.0, 180.0),
            ];
            for (x, y) in places {
                let target = area(x * scale, y * scale, 80.0 * scale, 24.0 * scale);
                for side in [None, Some(Side::Left), Some(Side::Below)] {
                    let (from, to) = room.arrow(&target, side);
                    assert!(is_at_edge(&target, to), "{x} {y} {side:?}: {to:?}");
                    assert!(room.picture.has(from), "{x} {y} {side:?}: {from:?}");
                    assert!(!target.has(from) && !target.has(middle(from, to)));
                    assert!(between(from, to) >= 20.0 * scale);
                }
            }
        }
    }

    #[test]
    fn an_arrow_on_everything_stays_in_the_picture() {
        for (width, height) in [(600.0, 400.0), (30.0, 20.0), (1.0, 1.0)] {
            let room = room(width, height, 2.0);
            let (from, to) = room.arrow(&room.picture.clone(), None);
            assert!(room.picture.has(from) && room.picture.has(to));
        }
    }

    #[test]
    fn an_arrow_goes_around_what_is_there_already() {
        let mut room = room(600.0, 400.0, 1.0);
        let target = area(260.0, 190.0, 80.0, 20.0);
        let (first, _) = room.arrow(&target, None);
        room.marks = vec![square(first, 60.0)];
        let (second, _) = room.arrow(&target, None);
        assert!(!room.marks[0].has(second));
    }

    #[test]
    fn beside_something_is_never_over_it() {
        for scale in SCALES {
            let room = room(600.0, 400.0, scale);
            for (x, y) in [
                (0.0, 0.0),
                (500.0, 0.0),
                (0.0, 370.0),
                (500.0, 370.0),
                (250.0, 200.0),
            ] {
                let target = area(x, y, 100.0, 30.0);
                for side in [None, Some(Side::Right), Some(Side::Above)] {
                    let new = room.beside(&target, (90.0, 40.0), side, 8.0);
                    assert!(
                        new.shared_with(&target).is_none(),
                        "{x} {y} {side:?}: {new:?}"
                    );
                    assert!(is_in(&room.picture, &new));
                }
            }
        }
    }

    #[test]
    fn the_side_that_was_said_counts_if_there_is_room() {
        let room = room(600.0, 400.0, 1.0);
        let target = area(250.0, 200.0, 100.0, 30.0);
        for (side, is_there) in [
            (
                Side::Left,
                (|it: &Area| it.right() <= 250.0) as fn(&Area) -> bool,
            ),
            (Side::Right, |it| it.x >= 350.0),
            (Side::Above, |it| it.bottom() <= 200.0),
            (Side::Below, |it| it.y >= 230.0),
        ] {
            assert!(is_there(&room.beside(
                &target,
                (90.0, 40.0),
                Some(side),
                8.0
            )));
        }
    }

    #[test]
    fn the_circle_of_a_step_covers_nothing_of_its_target() {
        let room = room(600.0, 400.0, 1.0);
        for (x, y) in [
            (0.0, 0.0),
            (500.0, 0.0),
            (0.0, 370.0),
            (500.0, 370.0),
            (250.0, 200.0),
        ] {
            let target = area(x, y, 100.0, 30.0);
            let center = room.at_corner(&target, 30.0);
            let apart = super::super::shape::to_area(&target, center);
            assert!(apart >= 14.9, "{x} {y}: {apart}");
            assert!(is_in(&room.picture, &square(center, 30.0)));
        }
    }

    #[test]
    fn a_second_one_at_the_same_spot_covers_nothing() {
        let mut room = room(600.0, 400.0, 1.0);
        for spot in [Spot::TopLeft, Spot::BottomRight, Spot::Middle] {
            room.marks.clear();
            let first = room.at_spot(spot, (100.0, 30.0));
            room.marks.push(first);
            let second = room.at_spot(spot, (100.0, 30.0));
            assert!(first.shared_with(&second).is_none(), "{spot:?}");
            assert!(is_in(&room.picture, &second));
        }
    }

    #[test]
    fn a_free_place_is_free() {
        let mut room = room(600.0, 400.0, 1.0);
        room.things = vec![area(0.0, 100.0, 600.0, 300.0)];
        let place = room.free((100.0, 30.0));
        assert!(place.bottom() <= 101.0, "{place:?}");
    }

    #[test]
    fn what_is_larger_than_the_picture_is_cut() {
        let room = room(100.0, 50.0, 2.0);
        let huge = area(-500.0, 20.0, 5000.0, 5000.0);
        assert_eq!(room.inside(huge), room.picture);
        assert!(is_in(
            &room.picture,
            &room.at_spot(Spot::Bottom, (900.0, 900.0))
        ));
    }
}
