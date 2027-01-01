//! Which part of the recording the timeline shows, and where each moment stands in it. Only numbers, so a test needs no window.

use openctrl_core::film::{Millis, Part};

/// Nobody has to come closer than this: one picture of the video is fifteen points wide then. In thousandths of a second.
const LEAST: f64 = 2_000.0;
/// One small picture, in points.
const PICTURE: f32 = 91.0;
/// From one line of the loudness to the next.
const LINE: f32 = 5.0;
/// Something so near is meant, in points. It counts for the mouse and for what an edge snaps to.
pub const NEAR: f32 = 6.0;
/// What people count in, in thousandths of a second.
const STEPS: [u64; 23] = [
    100, 200, 500, 1_000, 2_000, 4_000, 5_000, 8_000, 10_000, 15_000, 20_000, 30_000, 60_000,
    120_000, 180_000, 240_000, 300_000, 600_000, 900_000, 1_200_000, 1_800_000, 3_600_000,
    7_200_000,
];
/// So many parts the times cut the timeline into, if there is room.
const PARTS: f32 = 6.0;
/// The times need so much room, in points.
const TIME: f32 = 74.0;

/// How close the person went: where it begins and how much is seen, in thousandths of a second. Nothing shows all of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Close(Option<(f64, f64)>);

impl Close {
    pub fn is_all(&self) -> bool {
        self.0.is_none()
    }
}

/// What is seen now, on a timeline of this width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scope {
    length: f64,
    width: f32,
    from: f64,
    span: f64,
}

/// A place for one of the small pictures. Only as much of it as is in view has to be drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    /// Which of the small pictures.
    pub index: usize,
    pub left: f32,
    pub right: f32,
}

impl Scope {
    pub fn new(length: Millis, width: f32, close: Close) -> Scope {
        let length = (length.0 as f64).max(1.0);
        let (from, span) = close.0.unwrap_or((0.0, length));
        let span = span.clamp(LEAST.min(length), length);
        Scope {
            length,
            width: width.max(1.0),
            from: from.clamp(0.0, length - span),
            span,
        }
    }

    /// Where a moment stands, in points from the left. It can lie outside.
    pub fn x(&self, time: Millis) -> f32 {
        self.x_of(time.0 as f64)
    }

    fn x_of(&self, time: f64) -> f32 {
        ((time - self.from) / self.span * f64::from(self.width)) as f32
    }

    /// The moment at this place, never before the beginning or after the end.
    pub fn time(&self, x: f32) -> Millis {
        Millis(self.time_of(x).clamp(0.0, self.length).round() as u64)
    }

    fn time_of(&self, x: f32) -> f64 {
        self.from + f64::from(x) / f64::from(self.width) * self.span
    }

    /// So much time lies between two places so far from each other.
    pub fn long(&self, points: f32) -> f64 {
        f64::from(points) / f64::from(self.width) * self.span
    }

    /// Where something begins and ends, if any of it is in view.
    pub fn part(&self, part: Part) -> Option<(f32, f32)> {
        let (left, right) = (self.x(part.from), self.x(part.to));
        (right >= 0.0 && left <= self.width).then_some((left, right))
    }

    /// Closer with more than 1. What stands at `x` stays there.
    pub fn closer(&self, factor: f32, x: f32) -> Close {
        if !factor.is_finite() || factor <= 0.0 {
            return self.close(self.from, self.span);
        }
        let span = (self.span / f64::from(factor)).clamp(LEAST.min(self.length), self.length);
        let share = f64::from(x / self.width).clamp(0.0, 1.0);
        let below = self.from + share * self.span;
        self.close(below - share * span, span)
    }

    /// What is in view goes to the left by so many points.
    pub fn moved(&self, points: f32) -> Close {
        self.close(self.from + self.long(points), self.span)
    }

    /// So that this moment is in view, with a little of what came before.
    pub fn with(&self, time: Millis) -> Close {
        let time = time.0 as f64;
        let is_seen = (self.from..=self.from + self.span).contains(&time);
        match is_seen {
            true => self.close(self.from, self.span),
            false => self.close(time - self.span / 10.0, self.span),
        }
    }

    fn close(&self, from: f64, span: f64) -> Close {
        // A hair is still all of it.
        if span >= self.length * 0.999 {
            return Close::default();
        }
        Close(Some((from.clamp(0.0, self.length - span), span)))
    }

    /// The times above the small pictures, from left to right. At most seven, so that they stay readable.
    pub fn times(&self) -> Vec<(String, f32)> {
        let parts = (self.width / TIME).floor().clamp(1.0, PARTS);
        let least = self.span / f64::from(parts);
        let mut steps = STEPS.into_iter();
        let step = steps.find(|step| *step as f64 >= least - 1.0);
        let step = step.unwrap_or(STEPS[STEPS.len() - 1]);
        let first = (self.from / step as f64).ceil() as u64;
        let last = ((self.from + self.span) / step as f64).floor() as u64;
        let times = (first..=last).map(|it| Millis(it * step));
        times
            .map(|time| {
                let words = match step < 1_000 {
                    true => format!("{time}.{}", time.0 % 1_000 / 100),
                    false => time.to_string(),
                };
                // The last one ends where the timeline does.
                let wide = words.len() as f32 * 7.0;
                (words, self.x(time).min(self.width - wide).max(0.0))
            })
            .collect()
    }

    /// Where the small pictures stand, of which there are so many. They keep their places in the recording, so they go along when the
    /// view moves.
    pub fn cells(&self, pictures: usize) -> Vec<Cell> {
        if pictures == 0 {
            return Vec::new();
        }
        let count = (self.width / PICTURE).round().max(1.0);
        let each = self.span / f64::from(count);
        let first = (self.from / each + 1e-6).floor().max(0.0) as u64;
        let end = self.from + self.span;
        let cells = (first..).map(|it| (it as f64 * each, (it + 1) as f64 * each));
        cells
            .take_while(|(from, _)| *from < end - each * 1e-6)
            .map(|(from, to)| {
                let middle = f64::midpoint(from, to) / self.length;
                Cell {
                    index: ((middle * pictures as f64) as usize).min(pictures - 1),
                    left: self.x_of(from),
                    right: self.x_of(to),
                }
            })
            .collect()
    }

    /// The loudness as lines beside each other: where each stands, and which of the numbers it shows, from one up to another. Each
    /// number stands for `each`.
    pub fn lines(&self, each: Millis) -> Vec<(f32, usize, usize)> {
        let each = each.0.max(1) as f64;
        let step = self.long(LINE);
        let first = (self.from / step).ceil().max(0.0) as u64;
        let end = self.from + self.span;
        let lines = (first..).map(|it| it as f64 * step);
        lines
            .take_while(|from| from + step <= end + step * 1e-6)
            .map(|from| {
                let (begins, ends) = (from / each, (from + step) / each);
                let begins = begins.floor() as usize;
                (
                    self.x_of(from) + 2.0,
                    begins,
                    (ends.ceil() as usize).max(begins + 1),
                )
            })
            .collect()
    }

    /// The nearest of these moments if it is so near that it is meant, or the same.
    pub fn snapped(&self, time: Millis, to: impl Iterator<Item = Millis>) -> Millis {
        let near = self.long(NEAR);
        let far = |it: &Millis| it.0.abs_diff(time.0);
        let nearest = to.min_by_key(far);
        nearest.filter(|it| far(it) as f64 <= near).unwrap_or(time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: Millis = Millis(3_600_000);
    /// In the window of the design.
    const WIDTH: f32 = 910.0;

    fn all(length: Millis) -> Scope {
        Scope::new(length, WIDTH, Close::default())
    }

    fn words(scope: &Scope) -> Vec<String> {
        scope.times().into_iter().map(|(words, _)| words).collect()
    }

    #[test]
    fn everything_stands_where_the_design_shows_it() {
        let scope = all(Millis(48_000));
        let times = scope.times();
        let expected = ["0:00", "0:08", "0:16", "0:24", "0:32", "0:40", "0:48"];
        assert_eq!(words(&scope), expected);
        assert_eq!(times[1].1.round(), 152.0);
        assert_eq!(
            times[6].1,
            WIDTH - 28.0,
            "the last one ends where the timeline does"
        );
        assert_eq!(scope.x(Millis(12_000)), 227.5);
        assert_eq!(scope.time(227.5), Millis(12_000));
        let cells = scope.cells(64);
        assert_eq!(cells.len(), 10);
        assert!(
            cells
                .iter()
                .all(|it| (it.right - it.left - 91.0).abs() < 0.01)
        );
        assert_eq!((cells[0].index, cells[9].index), (3, 60));
        let lines = scope.lines(Millis(50));
        assert_eq!(lines.len(), 182);
        assert_eq!(lines[0], (2.0, 0, 6));
    }

    #[test]
    fn the_times_are_those_that_people_count_in() {
        assert_eq!(words(&all(HOUR))[1..3], ["10:00", "20:00"]);
        assert_eq!(words(&all(HOUR))[6], "1:00:00");
        let narrow = Scope::new(Millis(48_000), 370.0, Close::default());
        assert_eq!(words(&narrow), ["0:00", "0:10", "0:20", "0:30", "0:40"]);
        let near = Scope::new(Millis(48_000), WIDTH, Close(Some((12_000.0, 2_000.0))));
        assert_eq!(words(&near)[..3], ["0:12.0", "0:12.5", "0:13.0"]);
        for length in [0, 1, 40, 900, 5_000, 61_000, 599_000, 3_600_000, 90_000_000] {
            let count = all(Millis(length)).times().len();
            assert!((1..=26).contains(&count), "{length}: {count}");
        }
    }

    #[test]
    fn one_can_go_closer_and_back_and_what_is_below_the_mouse_stays() {
        let scope = all(HOUR);
        let closer = Scope::new(HOUR, WIDTH, scope.closer(10.0, 455.0));
        assert!((closer.x(Millis(1_800_000)) - 455.0).abs() < 0.1);
        assert_eq!(closer.time(WIDTH).0 - closer.time(0.0).0, 360_000);
        let back = closer.closer(0.01, 20.0);
        assert!(back.is_all());
        // Never closer than is of use, and nothing that is no number.
        let closest = Scope::new(HOUR, WIDTH, scope.closer(1e9, 0.0));
        assert_eq!(closest.time(WIDTH), Millis(2_000));
        assert_eq!(closest.closer(f32::NAN, 0.0), closest.closer(1.0, 0.0));
        // A video shorter than that is always seen as a whole.
        assert!(all(Millis(900)).closer(8.0, 10.0).is_all());
    }

    #[test]
    fn it_moves_no_further_than_the_video_goes() {
        let scope = Scope::new(HOUR, WIDTH, all(HOUR).closer(60.0, 0.0));
        assert_eq!(Scope::new(HOUR, WIDTH, scope.moved(-500.0)), scope);
        let end = Scope::new(HOUR, WIDTH, scope.moved(1e9));
        assert_eq!(end.time(WIDTH), HOUR);
        // The line for now stays in view.
        let there = Scope::new(HOUR, WIDTH, scope.with(Millis(1_800_000)));
        assert!((there.x(Millis(1_800_000)) - 91.0).abs() < 0.1);
        assert_eq!(
            scope.with(Millis(10_000)),
            scope.moved(0.0),
            "it is in view already"
        );
    }

    #[test]
    fn only_what_is_in_view_is_drawn() {
        for factor in [1.0, 3.7, 60.0, 1_800.0] {
            let scope = Scope::new(HOUR, WIDTH, all(HOUR).closer(factor, 300.0));
            let cells = scope.cells(64);
            assert!(
                (10..=11).contains(&cells.len()),
                "{factor}: {}",
                cells.len()
            );
            assert!(cells[0].left <= 0.01 && cells[cells.len() - 1].right >= WIDTH - 0.01);
            assert!(scope.lines(Millis(50)).len() <= 182);
        }
        let scope = Scope::new(HOUR, WIDTH, all(HOUR).closer(60.0, 0.0));
        let part = |from, to| scope.part(Part::between(Millis(from), Millis(to)));
        assert_eq!(part(70_000, 90_000), None);
        assert!(part(50_000, 90_000).is_some());
    }

    #[test]
    fn an_edge_snaps_to_what_is_near() {
        let scope = all(Millis(48_000));
        let to = [Millis(12_000), Millis(18_000)];
        let snapped = |time| scope.snapped(Millis(time), to.into_iter()).0;
        assert_eq!((snapped(12_300), snapped(17_700)), (12_000, 18_000));
        assert_eq!(snapped(14_000), 14_000);
        assert_eq!(scope.snapped(Millis(5), std::iter::empty()), Millis(5));
    }
}
