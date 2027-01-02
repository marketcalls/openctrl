//! Outlines: how they are put together, how long they are, and lines along them.

use super::part::{Part, round_stroke};
use openctrl_core::editor::{Area, Color, Dashes, Point};
use tiny_skia::{LineCap, LineJoin, Path, PathBuilder, PathSegment, StrokeDash};

/// More dashes than this in one line are not seen as such any more, but would take long.
const MOST_DASHES: f32 = 5_000.0;

/// Draws an outline point by point.
#[derive(Default)]
pub struct Trace(PathBuilder);

impl Trace {
    pub fn from(start: Point) -> Trace {
        let mut trace = Trace::default();
        trace.0.move_to(start.x, start.y);
        trace
    }

    pub fn to(mut self, point: Point) -> Trace {
        self.0.line_to(point.x, point.y);
        self
    }

    /// Bent towards one point.
    pub fn bow(mut self, by: Point, to: Point) -> Trace {
        self.0.quad_to(by.x, by.y, to.x, to.y);
        self
    }

    pub fn curve(mut self, one: Point, two: Point, to: Point) -> Trace {
        self.0.cubic_to(one.x, one.y, two.x, two.y, to.x, to.y);
        self
    }

    /// Along an oval, with the angles in parts of a whole turn from the right over the bottom. Begins where the outline is, which
    /// has to be at `from` already.
    pub fn arc(mut self, oval: Area, from: f32, to: f32) -> Trace {
        let steps = ((to - from).abs() * 8.0).ceil().max(1.0);
        let step = (to - from) / steps * std::f32::consts::TAU;
        // How far the handles of a curve have to be so that it is round.
        let handle = 4.0 / 3.0 * (step / 4.0).tan();
        let (radius_x, radius_y) = (oval.width / 2.0, oval.height / 2.0);
        let middle = oval.center();
        let place = |x: f32, y: f32| point(middle.x + x * radius_x, middle.y + y * radius_y);
        for at in 0..steps as usize {
            let begin = from * std::f32::consts::TAU + step * at as f32;
            let (sin, cos) = begin.sin_cos();
            let (next_sin, next_cos) = (begin + step).sin_cos();
            self = self.curve(
                place(cos - handle * sin, sin + handle * cos),
                place(next_cos + handle * next_sin, next_sin - handle * next_cos),
                place(next_cos, next_sin),
            );
        }
        self
    }

    pub fn close(mut self) -> Trace {
        self.0.close();
        self
    }

    /// Nothing if it has no length at all.
    pub fn done(self) -> Option<Path> {
        self.0.finish()
    }
}

pub fn point(x: f32, y: f32) -> Point {
    Point { x, y }
}

/// Where an oval is at this part of a whole turn from the right over the bottom.
pub fn on_oval(oval: Area, turn: f32) -> Point {
    let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
    let middle = oval.center();
    point(
        middle.x + cos * oval.width / 2.0,
        middle.y + sin * oval.height / 2.0,
    )
}

pub fn oval(area: Area) -> Option<Path> {
    Trace::from(on_oval(area, 0.0))
        .arc(area, 0.0, 1.0)
        .close()
        .done()
}

pub fn circle(middle: Point, radius: f32) -> Option<Path> {
    oval(around(middle, radius))
}

pub fn around(middle: Point, radius: f32) -> Area {
    Area {
        x: middle.x - radius,
        y: middle.y - radius,
        width: 2.0 * radius,
        height: 2.0 * radius,
    }
}

pub fn round_box(area: Area, radius: f32) -> Option<Path> {
    round_box_with(area, radius, |trace, _| trace)
}

/// `more` can put something into a side before the outline goes on to its end: 0 is the upper one, then right, below and left.
pub fn round_box_with(
    area: Area,
    radius: f32,
    more: impl Fn(Trace, usize) -> Trace,
) -> Option<Path> {
    let radius = radius.min(area.width / 2.0).min(area.height / 2.0).max(0.0);
    let (left, top, right, bottom) = (area.x, area.y, area.right(), area.bottom());
    let corner = |x: f32, y: f32| Area {
        x,
        y,
        width: 2.0 * radius,
        height: 2.0 * radius,
    };
    let far = 2.0 * radius;
    let sides = [
        (point(right - radius, top), corner(right - far, top), 0.75),
        (
            point(right, bottom - radius),
            corner(right - far, bottom - far),
            0.0,
        ),
        (
            point(left + radius, bottom),
            corner(left, bottom - far),
            0.25,
        ),
        (point(left, top + radius), corner(left, top), 0.5),
    ];
    let mut trace = Trace::from(point(left + radius, top));
    for (side, (end, corner, turn)) in sides.into_iter().enumerate() {
        trace = more(trace, side).to(end);
        if radius > 0.0 {
            trace = trace.arc(corner, turn, turn + 0.25);
        }
    }
    trace.close().done()
}

pub fn polygon(corners: &[Point]) -> Option<Path> {
    let (first, rest) = corners.split_first()?;
    let trace = Trace::from(*first);
    rest.iter()
        .fold(trace, |trace, next| trace.to(*next))
        .close()
        .done()
}

/// A line from point to point.
pub fn polyline(points: &[Point]) -> Option<Path> {
    let (first, rest) = points.split_first()?;
    let trace = Trace::from(*first);
    rest.iter()
        .fold(trace, |trace, next| trace.to(*next))
        .done()
}

/// The outline as many short straight pieces, one list for each part that hangs together.
pub fn pieces(path: &Path) -> Vec<Vec<Point>> {
    const STEPS: usize = 24;
    let point_of = |from: tiny_skia::Point| point(from.x, from.y);
    let mut parts: Vec<Vec<Point>> = Vec::new();
    for segment in path.segments() {
        if let PathSegment::MoveTo(start) = segment {
            parts.push(vec![point_of(start)]);
            continue;
        }
        let Some(part) = parts.last_mut() else {
            continue;
        };
        let begin = part[part.len() - 1];
        let steps = (1..=STEPS).map(|step| step as f32 / STEPS as f32);
        match segment {
            PathSegment::MoveTo(_) => {}
            PathSegment::LineTo(to) => part.push(point_of(to)),
            PathSegment::QuadTo(by, to) => {
                let (by, to) = (point_of(by), point_of(to));
                part.extend(steps.map(|t| between(between(begin, by, t), between(by, to, t), t)));
            }
            PathSegment::CubicTo(one, two, to) => {
                let (one, two, to) = (point_of(one), point_of(two), point_of(to));
                part.extend(steps.map(|t| {
                    let middle = between(one, two, t);
                    let first = between(between(begin, one, t), middle, t);
                    between(first, between(middle, between(two, to, t), t), t)
                }));
            }
            PathSegment::Close => part.push(part[0]),
        }
    }
    parts
}

/// From 0 at the first to 1 at the other.
pub fn between(one: Point, other: Point, share: f32) -> Point {
    point(
        one.x + (other.x - one.x) * share,
        one.y + (other.y - one.y) * share,
    )
}

pub fn distance(one: Point, other: Point) -> f32 {
    (one.x - other.x).hypot(one.y - other.y)
}

pub fn length(points: &[Point]) -> f32 {
    points
        .windows(2)
        .map(|pair| distance(pair[0], pair[1]))
        .sum()
}

/// So many points along the line with the same distance between them, from its beginning to its end.
fn spread(points: &[Point], count: usize) -> Vec<Point> {
    let step = length(points) / count.max(1) as f32;
    let mut found = Vec::with_capacity(count + 1);
    let mut passed = 0.0;
    for pair in points.windows(2) {
        let piece = distance(pair[0], pair[1]);
        while piece > 0.0 && found.len() <= count && step * found.len() as f32 <= passed + piece {
            let share = (step * found.len() as f32 - passed) / piece;
            found.push(between(pair[0], pair[1], share.clamp(0.0, 1.0)));
        }
        passed += piece;
    }
    // The last one can get lost in the rounding.
    if found.len() == count
        && let Some(last) = points.last()
    {
        found.push(*last);
    }
    found
}

/// How a line looks that goes along an outline.
#[derive(Clone, Copy, Debug)]
pub struct Pencil {
    pub color: Color,
    pub width: f32,
    pub dashes: Dashes,
    /// Ends and corners as if they were cut, and not round.
    pub sharp: bool,
}

impl Pencil {
    /// From one end to the other. With dashes and dots, both ends get a whole one.
    pub fn open(&self, path: &Path) -> Vec<Part> {
        let lengths = pieces(path);
        let all: f32 = lengths.iter().map(|part| length(part)).sum();
        match self.dashes {
            Dashes::Full => vec![self.full(path)],
            Dashes::Dashes => {
                let (dash, gap) = self.dash();
                let count = ((all + gap) / (dash + gap)).round();
                if count < 2.0 {
                    return vec![self.full(path)];
                }
                let count = count.min(MOST_DASHES);
                let fit = all / (count * (dash + gap) - gap);
                vec![self.dashed(path, dash * fit, gap * fit, 0.0)]
            }
            Dashes::Dots => self.dots(&lengths, false),
        }
    }

    /// Around an outline. `corners` says that it is made of straight sides. Then each corner gets a dash or a dot, as a person would
    /// draw it.
    pub fn closed(&self, path: &Path, corners: bool) -> Vec<Part> {
        if self.dashes == Dashes::Full {
            return vec![self.full(path)];
        }
        let lengths = pieces(path);
        let (dash, gap) = self.dash();
        if self.dashes == Dashes::Dots {
            return self.dots(&lengths, corners);
        }
        let fitted = |path: &Path, all: f32| {
            let count = (all / (dash + gap)).round().clamp(1.0, MOST_DASHES);
            let fit = all / (count * (dash + gap));
            self.dashed(path, dash * fit, gap * fit, dash * fit / 2.0)
        };
        if !corners {
            let all = lengths.iter().map(|part| length(part)).sum();
            return vec![fitted(path, all)];
        }
        let sides = lengths.iter().flat_map(|part| part.windows(2));
        sides
            .filter_map(|side| Some(fitted(&polyline(side)?, length(side))))
            .collect()
    }

    /// How long a dash and a gap are. Round ends add to one and take from the other.
    fn dash(&self) -> (f32, f32) {
        let (dash, gap) = if self.sharp { (3.0, 1.8) } else { (2.0, 2.6) };
        (self.width * dash, self.width * gap)
    }

    fn full(&self, path: &Path) -> Part {
        let mut stroke = round_stroke(self.width);
        if self.sharp {
            stroke.line_cap = LineCap::Butt;
            stroke.line_join = LineJoin::Miter;
        }
        Part::Line {
            path: path.clone(),
            color: self.color,
            cover: 1.0,
            stroke,
        }
    }

    fn dashed(&self, path: &Path, dash: f32, gap: f32, from: f32) -> Part {
        let mut stroke = round_stroke(self.width);
        if self.sharp {
            stroke.line_cap = LineCap::Butt;
        }
        stroke.dash = StrokeDash::new(vec![dash, gap], from);
        Part::Line {
            path: path.clone(),
            color: self.color,
            cover: 1.0,
            stroke,
        }
    }

    fn dots(&self, lines: &[Vec<Point>], corners: bool) -> Vec<Part> {
        let apart = self.width * 2.1;
        let count = |line: &[Point]| (length(line) / apart).round().clamp(1.0, MOST_DASHES);
        let places: Vec<Point> = if corners {
            let sides = lines.iter().flat_map(|line| line.windows(2));
            sides
                .flat_map(|side| spread(side, count(side) as usize))
                .collect()
        } else {
            let all = lines.iter();
            all.flat_map(|line| spread(line, count(line) as usize))
                .collect()
        };
        let mut dots = PathBuilder::new();
        for place in places {
            if let Some(dot) = circle(place, self.width / 2.0) {
                dots.push_path(&dot);
            }
        }
        let dots = dots.finish().map(|path| Part::fill(path, self.color));
        dots.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_circle_is_round_and_as_long_as_it_should_be() {
        let path = circle(point(10.0, 20.0), 50.0).expect("a circle");
        let parts = pieces(&path);
        for place in &parts[0] {
            let radius = distance(*place, point(10.0, 20.0));
            assert!((radius - 50.0).abs() < 0.05, "{radius}");
        }
        let around = length(&parts[0]);
        assert!(
            (around - 100.0 * std::f32::consts::PI).abs() < 0.3,
            "{around}"
        );
    }

    #[test]
    fn dots_begin_and_end_with_the_line() {
        let line = [point(0.0, 0.0), point(30.0, 0.0), point(30.0, 70.0)];
        let places = spread(&line, 10);
        assert_eq!(places.len(), 11);
        assert_eq!(
            (places[0], places[3], places[10]),
            (line[0], line[1], line[2])
        );
        assert!(spread(&[line[0], line[0]], 3).len() <= 4);
    }

    #[test]
    fn a_line_without_end_does_not_take_without_end() {
        let pencil = |dashes| Pencil {
            color: Color::RED,
            width: 0.01,
            dashes,
            sharp: false,
        };
        let path = polyline(&[point(-1e5, 0.0), point(1e5, 3.0)]).expect("a line");
        for dashes in [Dashes::Dashes, Dashes::Dots] {
            assert_eq!(pencil(dashes).open(&path).len(), 1);
            assert!(!pencil(dashes).closed(&path, true).is_empty());
        }
    }
}
