//! Outlines that go far beyond the picture. Whoever fills an outline counts with numbers that have room for a few ten thousand pixels,
//! so what is further away is cut off before.

use super::layer::Region;
use super::part;
use super::trace::{between, pieces, point};
use openctrl_core::editor::Point;
use tiny_skia::{FillRule, Mask, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

/// So many pixels outside of the picture are still no problem.
const FREE: i32 = 4_000;
/// And there it is cut, so that nobody sees the edge that comes from cutting.
const EDGE: f32 = 100.0;

pub fn fill(pixels: &mut Pixmap, path: &Path, paint: &Paint, place: Transform) {
    if is_near(path, place, pixels.width(), pixels.height()) {
        pixels.fill_path(path, paint, FillRule::Winding, place, None);
    } else if let Some(path) = cut(path, place, pixels.width(), pixels.height()) {
        pixels.fill_path(&path, paint, FillRule::Winding, Transform::identity(), None);
    }
}

pub fn fill_mask(mask: &mut Mask, path: &Path, place: Transform) {
    if is_near(path, place, mask.width(), mask.height()) {
        mask.fill_path(path, FillRule::Winding, true, place);
    } else if let Some(path) = cut(path, place, mask.width(), mask.height()) {
        mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
    }
}

pub fn line(pixels: &mut Pixmap, path: &Path, paint: &Paint, stroke: &Stroke, place: Transform) {
    if is_near(path, place, pixels.width(), pixels.height()) {
        pixels.stroke_path(path, paint, stroke, place, None);
        return;
    }
    let (x, y) = place.get_scale();
    let finer = x.max(y);
    let dashed = stroke.dash.as_ref().and_then(|dash| path.dash(dash, finer));
    if let Some(outline) = dashed.as_ref().unwrap_or(path).stroke(stroke, finer) {
        fill(pixels, &outline, paint, place);
    }
}

fn is_near(path: &Path, place: Transform, width: u32, height: u32) -> bool {
    let all = Region::around(part::moved(part::area_of(path), place));
    let free = Region::new(width, height).grown(FREE);
    all.shared(&free) == all
}

/// In pixels of the output, and not much larger than that.
fn cut(path: &Path, place: Transform, width: u32, height: u32) -> Option<Path> {
    let path = path.clone().transform(place)?;
    let (right, bottom) = (width as f32 + EDGE, height as f32 + EDGE);
    let mut builder = PathBuilder::new();
    for piece in pieces(&path) {
        // One side after the other.
        let piece = one_side(piece, |at| at.x + EDGE);
        let piece = one_side(piece, |at| right - at.x);
        let piece = one_side(piece, |at| at.y + EDGE);
        let piece = one_side(piece, |at| bottom - at.y);
        let Some((first, rest)) = piece.split_first() else {
            continue;
        };
        builder.move_to(first.x, first.y);
        rest.iter().for_each(|at| builder.line_to(at.x, at.y));
        builder.close();
    }
    builder.finish()
}

/// Keeps what is inside, where `inside` is above zero, and goes along the edge in between.
fn one_side(outline: Vec<Point>, inside: impl Fn(Point) -> f32) -> Vec<Point> {
    let mut kept = Vec::with_capacity(outline.len() + 4);
    let Some(last) = outline.last() else {
        return kept;
    };
    let mut before = *last;
    for at in outline {
        let (old, new) = (inside(before), inside(at));
        if (old >= 0.0) != (new >= 0.0) {
            let crossing = between(before, at, old / (old - new));
            kept.push(point(crossing.x, crossing.y));
        }
        if new >= 0.0 {
            kept.push(at);
        }
        before = at;
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::trace::polygon;

    #[test]
    fn a_triangle_as_large_as_a_country_covers_only_its_side() {
        let far = 3_000_000.0;
        let path = polygon(&[point(0.0, 0.0), point(far, far), point(-far, far)]);
        let path = path.expect("a triangle");
        let mut pixels = Pixmap::new(40, 40).expect("a picture with pixels");
        let place = Transform::from_translate(20.0, 10.0);
        fill(&mut pixels, &path, &Paint::default(), place);
        let covered = |x, y| pixels.pixel(x, y).expect("a place in it").alpha() == 255;
        assert!(covered(20, 15) && covered(30, 39) && covered(10, 39));
        assert!(!covered(20, 5) && !covered(38, 12) && !covered(2, 12));
    }
}
