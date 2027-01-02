//! Arrows and lines.

use crate::draw::part::{self, Part};
use crate::draw::trace::{Pencil, Trace, between, circle, distance, length, point, polygon};
use crate::mark::Style;
use openctrl_core::editor::{Dashes, Point, Tip};
use tiny_skia::Path;

/// A straight line, or one that is pulled aside. Both are the same curve.
#[derive(Clone, Copy, Debug)]
pub struct Course {
    from: Point,
    pull: Point,
    to: Point,
}

/// How long a head of size 1 is, in widths of its line.
const LONG_HEAD: f32 = 1.15;

/// A tip at one end, in pixels of the picture.
struct End {
    tip: Tip,
    /// How much of the line a head covers, and how wide a dot is.
    size: f32,
}

impl Course {
    /// The curve goes through `bend`. Without one, a curved line is pulled aside by itself. Nothing for places that are none.
    pub fn new(from: Point, to: Point, bend: Option<Point>, curved: bool) -> Option<Course> {
        let (from, to) = (part::sound_point(from)?, part::sound_point(to)?);
        let middle = between(from, to, 0.5);
        let bend = match bend.and_then(part::sound_point) {
            Some(bend) => bend,
            None if curved => {
                let aside = (to.y - from.y, from.x - to.x);
                point(middle.x + aside.0 * 0.2, middle.y + aside.1 * 0.2)
            }
            None => middle,
        };
        // In its middle, such a curve has come half the way to the point that pulls it.
        let pull = between(middle, bend, 2.0);
        Some(Course { from, pull, to })
    }

    fn at(&self, share: f32) -> Point {
        between(
            between(self.from, self.pull, share),
            between(self.pull, self.to, share),
            share,
        )
    }

    pub fn points(&self) -> Vec<Point> {
        const STEPS: u16 = 64;
        let share = |step| f32::from(step) / f32::from(STEPS);
        (0..=STEPS).map(|step| self.at(share(step))).collect()
    }

    /// The share of the curve where the line has come so far.
    fn share_at(&self, points: &[Point], far: f32) -> f32 {
        let steps = (points.len() - 1) as f32;
        let mut passed = 0.0;
        for (at, pair) in points.windows(2).enumerate() {
            let piece = distance(pair[0], pair[1]);
            if passed + piece >= far && piece > 0.0 {
                return (at as f32 + (far - passed) / piece) / steps;
            }
            passed += piece;
        }
        1.0
    }

    /// Only from one share to the other.
    fn cut(&self, begin: f32, end: f32) -> Option<Path> {
        let (from, to) = (self.at(begin), self.at(end));
        let pull = between(
            between(self.from, self.pull, begin),
            between(self.pull, self.to, begin),
            end,
        );
        Trace::from(from).bow(pull, to).done()
    }
}

/// `scale` is the size of a point in the picture.
pub fn parts(course: &Course, style: &Style, scale: f32) -> Vec<Part> {
    let width = part::size(style.width, 0.5, 500.0) * scale;
    let points = course.points();
    let all = length(&points);
    if all < width / 100.0 {
        // Nobody can say where it goes, but the person still sees that something is there.
        let dot = circle(course.from, width / 2.0);
        return dot
            .map(|path| Part::fill(path, style.color))
            .into_iter()
            .collect();
    }
    let mut start = End::new(style.start, style.start_size, width);
    let mut end = End::new(style.end, style.end_size, width);
    let heads = start.covers() + end.covers();
    if heads > all {
        start.size *= all / heads;
        end.size *= all / heads;
    }
    // The line ends inside of the head. At its point it would look out on both sides.
    let begin = course.share_at(&points, start.covers() * 0.7);
    let finish = course.share_at(&points, all - end.covers() * 0.7);
    let mut parts = course.cut(begin, finish).map_or_else(Vec::new, |path| {
        let tips = [(start.tip, course.from), (end.tip, course.to)];
        between_tips(&path, tips, style, width)
    });
    let back = |far: f32| course.at(course.share_at(&points, far));
    parts.extend(start.parts(course.from, back(start.size), style));
    parts.extend(end.parts(course.to, back(all - end.size), style));
    parts
}

fn between_tips(path: &Path, tips: [(Tip, Point); 2], style: &Style, width: f32) -> Vec<Part> {
    let full = style.line == Dashes::Full;
    let pencil = Pencil {
        color: style.color,
        width,
        dashes: style.line,
        sharp: full || tips.iter().any(|(tip, _)| *tip == Tip::Flat),
    };
    let mut parts = pencil.open(path);
    if full {
        // One end can be round and the other one not.
        let round = tips.into_iter().filter(|(tip, _)| *tip == Tip::Plain);
        let round = round.filter_map(|(_, place)| circle(place, width / 2.0));
        parts.extend(round.map(|path| Part::fill(path, style.color)));
    }
    parts
}

impl End {
    fn new(tip: Tip, size: f32, width: f32) -> End {
        // A tip that is as thin as its line is none.
        let size = match tip {
            Tip::Head => part::size(size, 1.8, 50.0) * LONG_HEAD,
            Tip::Dot => part::size(size, 1.8, 50.0) * 0.8,
            Tip::Plain | Tip::Flat => 0.0,
        };
        End {
            tip,
            size: size * width,
        }
    }

    fn covers(&self) -> f32 {
        if self.tip == Tip::Head {
            self.size
        } else {
            0.0
        }
    }

    /// `at` is the end of the line, and `back` is where the line meets the back of the head. On a curve, a head looks along the
    /// piece of the line that it covers, or it would seem to be broken off.
    fn parts(&self, at: Point, back: Point, style: &Style) -> Vec<Part> {
        match self.tip {
            Tip::Plain | Tip::Flat => Vec::new(),
            Tip::Dot => {
                let dot = circle(at, self.size / 2.0);
                dot.map(|path| Part::fill(path, style.color))
                    .into_iter()
                    .collect()
            }
            Tip::Head => head(at, back, style),
        }
    }
}

/// A plain triangle, a little broader than long.
fn head(at: Point, back: Point, style: &Style) -> Vec<Part> {
    let long = distance(at, back);
    if long <= 0.0 {
        return Vec::new();
    }
    let along = point((at.x - back.x) / long, (at.y - back.y) / long);
    let place = |far: f32, aside: f32| {
        point(
            back.x + along.x * far - along.y * aside,
            back.y + along.y * far + along.x * aside,
        )
    };
    // Corners that are cut off sharply look frayed when the picture is made smaller.
    let round = long * 0.02;
    let half = long * 0.54 - round;
    let corners = [
        place(long - 2.0 * round, 0.0),
        place(round, half),
        place(round, -half),
    ];
    let Some(path) = polygon(&corners) else {
        return Vec::new();
    };
    vec![
        Part::line(path.clone(), style.color, 2.0 * round),
        Part::fill(path, style.color),
    ]
}
