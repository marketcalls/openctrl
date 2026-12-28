//! What an AI wants to draw. It writes the path of an SVG picture, because AI models know that form well and it has curves.

use kurbo::{BezPath, ParamCurve, PathEl, PathSeg, Point, flatten};

/// In points, from the top left corner of the area.
pub type Spot = (f32, f32);

/// How far a corner of what is drawn may be away from the real curve, in points. Nobody sees less than that.
const EXACT: f64 = 0.25;
/// No screen is larger. It also keeps a curve from getting endless.
const FARTHEST: f64 = 20_000.0;
const MOST_LINES: usize = 500;
const MOST_CORNERS: usize = 50_000;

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

    #[test]
    fn it_fits_only_if_all_of_it_does() {
        let line = Drawing::read("M 0 0 L 100 50").unwrap();
        assert!(line.fits(100.0, 50.0));
        assert!(!line.fits(99.0, 50.0));
        assert!(!line.fits(100.0, 49.0));
        assert!(!Drawing::read("M -1 0 L 10 0").unwrap().fits(100.0, 50.0));
    }
}
