//! What an AI wants to draw. It writes the path of an SVG picture, because AI models know that form well and it has curves.

mod fill;
mod letters;

pub use letters::Words;

use kurbo::{BezPath, ParamCurve, PathEl, PathSeg, Point, flatten};

/// In points, from the top left corner of the area.
pub type Spot = (f32, f32);

/// How far a corner of what is drawn may be away from the real curve, in points. Nobody sees less than that.
const EXACT: f64 = 0.25;
/// No screen is larger. It also keeps a curve from getting endless.
const FARTHEST: f64 = 20_000.0;
const MOST_LINES: usize = 500;
const MOST_CORNERS: usize = 50_000;
/// With the words and the lines that fill something. That takes the mouse about a minute.
const MOST_IN_ALL: usize = 2_000;
/// Of a pen, in points.
const PENS: std::ops::RangeInclusive<f32> = 1.0..=200.0;
/// How high a letter can be, in points.
const SIZES: std::ops::RangeInclusive<f32> = 6.0..=400.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Drawing(Vec<Vec<Spot>>);

impl Drawing {
    /// Nothing if it cannot be understood to the end, or if there is nothing to draw in it.
    pub fn read(path: &str) -> Option<Drawing> {
        let path = BezPath::from_svg(path).ok()?;
        let is_near = |it: Point| it.x.abs() <= FARTHEST && it.y.abs() <= FARTHEST;
        let all_near = path.segments().all(|part| {
            let ends = is_near(part.start()) && is_near(part.end());
            ends && match part {
                PathSeg::Line(_) => true,
                PathSeg::Quad(it) => is_near(it.p1),
                PathSeg::Cubic(it) => is_near(it.p1) && is_near(it.p2),
            }
        });
        if !all_near {
            return None;
        }
        let mut lines: Vec<Vec<Spot>> = Vec::new();
        flatten(&path, EXACT, |part| match part {
            PathEl::MoveTo(to) => lines.push(vec![spot(to)]),
            PathEl::LineTo(to) => {
                if let Some(line) = lines.last_mut() {
                    line.push(spot(to));
                }
            }
            PathEl::ClosePath => {
                if let Some(line) = lines.last_mut() {
                    let first = line[0];
                    if line.last() != Some(&first) {
                        line.push(first);
                    }
                }
            }
            // Made into lines before they come here.
            PathEl::QuadTo(..) | PathEl::CurveTo(..) => {}
        });
        // The pen was only put somewhere.
        lines.retain(|line| line.len() > 1);
        let corners: usize = lines.iter().map(Vec::len).sum();
        let fits = !lines.is_empty() && lines.len() <= MOST_LINES && corners <= MOST_CORNERS;
        fits.then_some(Drawing(lines))
    }

    /// The same with every closed line filled by a pen of this thickness, and with these words on it. Nothing if there is nothing
    /// to draw then, or something in it that nobody can draw.
    pub fn with(lines: Option<Drawing>, pen: Option<f32>, words: &[Words]) -> Option<Drawing> {
        let lines = lines.map_or(vec![], |it| it.0);
        let is_closed = |line: &&Vec<Spot>| line.len() > 3 && line.first() == line.last();
        let mut all = match pen {
            Some(pen) if !PENS.contains(&pen) || !lines.iter().any(|it| is_closed(&it)) => {
                return None;
            }
            Some(pen) => lines
                .iter()
                .flat_map(|line| fill::fill(line, pen))
                .collect(),
            None => vec![],
        };
        all.extend(lines);
        for some in words {
            let is_near = |it: f32| it.abs() <= FARTHEST as f32;
            let (x, y) = some.middle;
            let has_room = some
                .width
                .is_none_or(|width| width >= 1.0 && is_near(width));
            if !SIZES.contains(&some.size) || !is_near(x) || !is_near(y) || !has_room {
                return None;
            }
            let written = some.lines()?;
            if written.is_empty() {
                return None;
            }
            all.extend(written);
        }
        let corners: usize = all.iter().map(Vec::len).sum();
        let fits = !all.is_empty() && all.len() <= MOST_IN_ALL && corners <= MOST_CORNERS;
        fits.then_some(Drawing(all))
    }

    /// Each one is drawn without lifting the pen, and has at least two corners.
    pub fn lines(&self) -> &[Vec<Spot>] {
        &self.0
    }

    /// Whether all of it is inside an area of this size.
    pub fn fits(&self, width: f32, height: f32) -> bool {
        let mut spots = self.0.iter().flatten();
        spots.all(|(x, y)| (0.0..=width).contains(x) && (0.0..=height).contains(y))
    }
}

fn spot(it: Point) -> Spot {
    (it.x as f32, it.y as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(path: &str) -> Vec<Vec<Spot>> {
        Drawing::read(path).unwrap().lines().to_vec()
    }

    #[test]
    fn a_line_goes_from_corner_to_corner() {
        assert_eq!(
            lines("M 10 20 L 30 40 H 50 v 10"),
            [[(10.0, 20.0), (30.0, 40.0), (50.0, 40.0), (50.0, 50.0)]]
        );
    }

    #[test]
    fn each_move_lifts_the_pen_and_a_closed_line_goes_back() {
        assert_eq!(
            lines("M0 0 10 0 10 10z M 20 20 l 5 5"),
            [
                vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 0.0)],
                vec![(20.0, 20.0), (25.0, 25.0)],
            ]
        );
    }

    #[test]
    fn a_circle_of_two_arcs_is_round() {
        let circle = lines("M 50 100 A 50 50 0 1 0 150 100 A 50 50 0 1 0 50 100");
        assert_eq!(circle.len(), 1);
        assert!(circle[0].len() > 20);
        for (x, y) in &circle[0] {
            let away = (x - 100.0).hypot(y - 100.0);
            assert!((away - 50.0).abs() < 0.5, "{x} {y} is {away} away");
        }
    }

    #[test]
    fn a_dot_is_a_line_that_ends_where_it_begins() {
        assert_eq!(lines("M 5 5 h 0"), [[(5.0, 5.0), (5.0, 5.0)]]);
    }

    #[test]
    fn what_nobody_can_draw_is_not_understood() {
        for path in [
            "",
            "a house",
            "M 10 10",
            "L 10 10",
            "M 10 10 L 20",
            "M 10 10 L 20 20 and a tree",
            "M 0 0 L 1e9 0",
            "M 0 0 L 1e999 0",
            "M 0 0 Q 1e9 1e9 10 10",
        ] {
            assert_eq!(Drawing::read(path), None, "{path}");
        }
        let many = "M 0 0 L 1 1 ".repeat(MOST_LINES + 1);
        assert_eq!(Drawing::read(&many), None);
    }

    fn words(text: &str, width: Option<f32>) -> Words {
        Words {
            text: text.into(),
            middle: (200.0, 100.0),
            size: 20.0,
            width,
        }
    }

    /// From the left to the right and from the top to the bottom.
    fn edges(drawing: &Drawing) -> (Spot, Spot) {
        let all = || drawing.lines().iter().flatten();
        let least = |part: fn(&Spot) -> f32| all().map(part).fold(f32::MAX, f32::min);
        let most = |part: fn(&Spot) -> f32| all().map(part).fold(f32::MIN, f32::max);
        (
            (least(|it| it.0), most(|it| it.0)),
            (least(|it| it.1), most(|it| it.1)),
        )
    }

    #[test]
    fn words_stand_around_their_middle_in_the_size_that_was_asked_for() {
        let drawing = Drawing::with(None, None, &[words("Database", None)]).unwrap();
        let ((left, right), (top, bottom)) = edges(&drawing);
        assert!(((left + right) / 2.0 - 200.0).abs() < 1.0, "{left} {right}");
        assert!(
            (top - 90.0).abs() < 1.0 && (bottom - 110.0).abs() < 1.0,
            "{top} {bottom}"
        );
        assert!((80.0..130.0).contains(&(right - left)), "{left} {right}");
    }

    #[test]
    fn words_stay_within_the_width_of_their_box() {
        let whole = |text, width| edges(&Drawing::with(None, None, &[words(text, width)]).unwrap());
        // Two lines, as large as before.
        let ((left, right), (top, bottom)) = whole("Payment service", Some(110.0));
        assert!(right - left <= 110.0, "{left} {right}");
        assert!(bottom - top > 40.0, "{top} {bottom}");
        assert!(((top + bottom) / 2.0 - 100.0).abs() < 3.0, "{top} {bottom}");
        // One word that is too long gets smaller letters.
        let ((left, right), (top, bottom)) = whole("Authentication", Some(60.0));
        assert!((55.0..=60.5).contains(&(right - left)), "{left} {right}");
        assert!(bottom - top < 12.0, "{top} {bottom}");
        // A line break stays one.
        let (_, (top, bottom)) = whole("Web\nShop", None);
        assert!(bottom - top > 50.0, "{top} {bottom}");
    }

    #[test]
    fn every_letter_of_a_keyboard_can_be_written_and_no_two_look_the_same() {
        let mut seen: Vec<(char, Drawing)> = vec![];
        let more = "äöüßéèêñçåÄÖÜÉ€£₹°·×→←";
        for sign in ('!'..='~').filter(|it| *it != '`').chain(more.chars()) {
            let one = Drawing::with(None, None, &[words(&sign.to_string(), None)]);
            let one = one.unwrap_or_else(|| panic!("{sign} is missing"));
            let (_, (top, bottom)) = edges(&one);
            assert!(
                top >= 78.0 && bottom <= 118.0,
                "{sign} from {top} to {bottom}"
            );
            for (other, its) in &seen {
                assert_ne!(its, &one, "{sign} looks like {other}");
            }
            seen.push((sign, one));
        }
        let same = |one: &str, other: &str| {
            let of = |text| Drawing::with(None, None, &[words(text, None)]).unwrap();
            assert_eq!(of(one), of(other));
        };
        same("it’s – “so”…", "it's - \"so\"...");
    }

    #[test]
    fn words_that_cannot_be_written_are_not_left_out_in_silence() {
        for text in ["தரவு", "डेटा", "数据", "Data 数据", "", "  ", "😀"] {
            assert_eq!(
                Drawing::with(None, None, &[words(text, None)]),
                None,
                "{text}"
            );
        }
        for (size, width) in [
            (5.0, None),
            (401.0, None),
            (f32::NAN, None),
            (20.0, Some(0.0)),
        ] {
            let one = Words {
                size,
                width,
                ..words("a", None)
            };
            assert_eq!(Drawing::with(None, None, &[one]), None, "{size} {width:?}");
        }
        let far = Words {
            middle: (1e9, 0.0),
            ..words("a", None)
        };
        assert_eq!(Drawing::with(None, None, &[far]), None);
    }

    #[test]
    fn a_closed_line_is_filled_before_its_edge_is_drawn() {
        let square = Drawing::read("M 0 0 H 100 V 50 H 0 Z M 0 80 H 100").unwrap();
        let filled = Drawing::with(Some(square.clone()), Some(10.0), &[]).unwrap();
        assert_eq!(filled.lines().len(), 3);
        assert_eq!(filled.lines()[1..], *square.lines());
        assert_eq!(
            Drawing::with(Some(square.clone()), None, &[]),
            Some(square.clone())
        );
        // Without a closed line there is nothing to fill, and the AI has to hear it.
        let open = Drawing::read("M 0 80 H 100");
        assert_eq!(Drawing::with(open, Some(10.0), &[]), None);
        for pen in [0.0, 0.5, -3.0, 201.0, f32::NAN] {
            assert_eq!(
                Drawing::with(Some(square.clone()), Some(pen), &[]),
                None,
                "{pen}"
            );
        }
        assert_eq!(Drawing::with(None, None, &[]), None);
        // It would take the mouse many minutes.
        let large = Drawing::read(&"M 0 0 H 9000 V 9000 H 0 Z ".repeat(400));
        assert_eq!(Drawing::with(large, Some(1.0), &[]), None);
    }

    #[test]
    fn it_fits_only_if_all_of_it_does() {
        let line = Drawing::read("M 0 0 L 100 50").unwrap();
        assert!(line.fits(100.0, 50.0));
        assert!(!line.fits(99.0, 50.0));
        assert!(!line.fits(100.0, 49.0));
        assert!(!Drawing::read("M -1 0 L 10 0").unwrap().fits(100.0, 50.0));
    }
}
