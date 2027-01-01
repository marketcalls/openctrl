//! The chosen part of the picture itself: an outline that was drawn, or all pixels of one color.

use super::shape::{box_of, turned};
use openctrl_core::editor::{Area, Form, Point};
use std::sync::Arc;
use tiny_skia::{FillRule, Mask, PathBuilder, Transform};

/// More of them come from single pixels here and there, which nobody can see.
const MOST_OUTLINES: usize = 2_000;
/// Of a mask, from which on a pixel belongs to the part.
const COUNTS: u8 = 128;

#[derive(Clone, Debug)]
pub struct Part {
    /// Each is a closed line.
    pub outlines: Vec<Vec<Point>>,
    /// If it was made from pixels. An outline becomes one only when it is needed.
    mask: Option<Arc<Mask>>,
}

impl Part {
    pub fn of(form: Form, area: Area) -> Part {
        Part::along(outline(form, &area))
    }

    /// The last point leads back to the first one.
    pub fn along(points: Vec<Point>) -> Part {
        Part {
            outlines: vec![points],
            mask: None,
        }
    }

    /// Nothing if no pixel belongs to it.
    pub fn of_pixels(mask: Mask) -> Option<Part> {
        let outlines = outlines(&mask);
        (!outlines.is_empty()).then(|| Part {
            outlines,
            mask: Some(Arc::new(mask)),
        })
    }

    pub fn bounds(&self) -> Area {
        box_of(&self.outlines.concat())
    }

    /// As big as the picture. Nothing if there is no room for it in the memory, or nothing in it.
    pub fn mask(&self, width: u32, height: u32) -> Option<Arc<Mask>> {
        if let Some(mask) = &self.mask {
            return Some(mask.clone());
        }
        let mut mask = Mask::new(width, height)?;
        for outline in &self.outlines {
            let mut path = PathBuilder::new();
            let (first, rest) = outline.split_first()?;
            path.move_to(first.x, first.y);
            rest.iter().for_each(|point| path.line_to(point.x, point.y));
            path.close();
            mask.fill_path(
                &path.finish()?,
                FillRule::Winding,
                true,
                Transform::identity(),
            );
        }
        mask.data().iter().any(|it| *it > 0).then(|| Arc::new(mask))
    }

    /// Which mask it keeps, and how many bytes that has.
    pub fn in_memory(&self) -> Option<(*const (), usize)> {
        let mask = self.mask.as_ref()?;
        Some((Arc::as_ptr(mask).cast(), mask.data().len()))
    }

    /// Both together.
    pub fn with(&self, other: &Part, width: u32, height: u32) -> Option<Part> {
        let (one, other) = (self.mask(width, height)?, other.mask(width, height)?);
        let mut both = Mask::clone(&one);
        let pairs = both.data_mut().iter_mut().zip(other.data());
        pairs.for_each(|(one, other)| *one = (*one).max(*other));
        Part::of_pixels(both)
    }
}

/// Only what of a mask lies in this area.
pub fn only_in(mut mask: Mask, area: &Area) -> Mask {
    let width = mask.width() as usize;
    let side = |place: f32, most: usize| (place.round().max(0.0) as usize).min(most);
    let (left, right) = (side(area.x, width), side(area.right(), width));
    let (top, bottom) = (area.y.round() as i64, area.bottom().round() as i64);
    for (y, row) in mask.data_mut().chunks_exact_mut(width.max(1)).enumerate() {
        if (top..bottom).contains(&(y as i64)) {
            row[..left].fill(0);
            row[right.max(left)..].fill(0);
        } else {
            row.fill(0);
        }
    }
    mask
}

/// The line around a shape in this area.
pub fn outline(form: Form, area: &Area) -> Vec<Point> {
    let at = |x: f32, y: f32| Point {
        x: area.x + x * area.width,
        y: area.y + y * area.height,
    };
    let around = |count: usize, radius: &dyn Fn(usize) -> f32| -> Vec<Point> {
        let center = Point { x: 0.5, y: 0.5 };
        let corner = |step: usize| {
            let top = Point {
                x: 0.5,
                y: 0.5 - radius(step),
            };
            let point = turned(top, center, 360.0 * step as f32 / count as f32);
            at(point.x, point.y)
        };
        (0..count).map(corner).collect()
    };
    match form {
        Form::Box => vec![at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)],
        Form::Circle => around(72, &|_| 0.5),
        Form::RoundedBox => rounded(area),
        Form::Triangle => vec![at(0.5, 0.0), at(1.0, 1.0), at(0.0, 1.0)],
        Form::Star => around(10, &|step| if step % 2 == 0 { 0.5 } else { 0.2 }),
        Form::Hexagon => vec![
            at(0.25, 0.0),
            at(0.75, 0.0),
            at(1.0, 0.5),
            at(0.75, 1.0),
            at(0.25, 1.0),
            at(0.0, 0.5),
        ],
        Form::Diamond => around(4, &|_| 0.5),
        Form::Drop => drop(area),
    }
}

/// The upper half of an oval, and from its ends down to one point.
fn drop(area: &Area) -> Vec<Point> {
    const STEPS: usize = 36;
    const ROUND: f32 = 0.43;
    let at = |x: f32, y: f32| Point {
        x: area.x + x * area.width,
        y: area.y + y * area.height,
    };
    let above = (0..=STEPS).map(|step| {
        let turn = std::f32::consts::PI * (1.0 - step as f32 / STEPS as f32);
        at(0.5 + 0.5 * turn.cos(), ROUND * (1.0 - turn.sin()))
    });
    // From the right end to the point, and from there back up.
    let side = |x: f32, step: usize| {
        let (part, rest) = (step as f32 / STEPS as f32, 1.0 - step as f32 / STEPS as f32);
        let curve = |from: f32, one: f32, two: f32, to: f32| {
            from * rest.powi(3)
                + 3.0 * one * part * rest.powi(2)
                + 3.0 * two * part.powi(2) * rest
                + to * part.powi(3)
        };
        at(
            0.5 + x * curve(0.5, 0.5, 0.14, 0.0),
            curve(ROUND, 0.71, 0.82, 1.0),
        )
    };
    let right = (1..=STEPS).map(|step| side(1.0, step));
    let left = (1..STEPS).rev().map(|step| side(-1.0, step));
    above.chain(right).chain(left).collect()
}

fn rounded(area: &Area) -> Vec<Point> {
    const STEPS: usize = 8;
    let radius = area.width.min(area.height) * 0.2;
    let (left, right) = (area.x + radius, area.right() - radius);
    let (top, bottom) = (area.y + radius, area.bottom() - radius);
    let centers = [(right, top), (right, bottom), (left, bottom), (left, top)];
    let corner = |(at, (x, y)): (usize, (f32, f32))| {
        (0..=STEPS).map(move |step| {
            let degrees = 90.0 * (at as f32 + step as f32 / STEPS as f32);
            turned(Point { x, y: y - radius }, Point { x, y }, degrees)
        })
    };
    centers.into_iter().enumerate().flat_map(corner).collect()
}

/// Walks around everything that belongs to the mask, with the part always on the right. A hole in it has a line of its own.
fn outlines(mask: &Mask) -> Vec<Vec<Point>> {
    let (width, height) = (mask.width() as i64, mask.height() as i64);
    let belongs = |x: i64, y: i64| {
        let is_there = (0..width).contains(&x) && (0..height).contains(&y);
        is_there && mask.data()[(y * width + x) as usize] >= COUNTS
    };
    let mut seen = vec![false; (width * height) as usize];
    let mut all = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let is_top = belongs(x, y) && !belongs(x, y - 1);
            if is_top && !seen[(y * width + x) as usize] {
                let see = |x: i64, y: i64| seen[(y * width + x) as usize] = true;
                all.push(walk((x, y), &belongs, see));
            }
        }
    }
    if all.len() > MOST_OUTLINES {
        let size = |line: &Vec<Point>| {
            let area = box_of(line);
            area.width * area.height
        };
        all.sort_by(|one, other| size(other).total_cmp(&size(one)));
        all.truncate(MOST_OUTLINES);
    }
    all
}

/// Once around, from the top left corner of this pixel. `see` gets every pixel whose top edge lies on the way.
fn walk(
    start: (i64, i64),
    belongs: &dyn Fn(i64, i64) -> bool,
    mut see: impl FnMut(i64, i64),
) -> Vec<Point> {
    let point = |(x, y): (i64, i64)| Point {
        x: x as f32,
        y: y as f32,
    };
    let (mut at, mut way) = (start, (1, 0));
    let mut line = vec![point(start)];
    loop {
        if way == (1, 0) {
            see(at.0, at.1);
        }
        at = (at.0 + way.0, at.1 + way.1);
        // The two pixels ahead, on both sides of the line.
        let (left, right) = match way {
            (1, 0) => ((at.0, at.1 - 1), at),
            (0, 1) => (at, (at.0 - 1, at.1)),
            (-1, 0) => ((at.0 - 1, at.1), (at.0 - 1, at.1 - 1)),
            _ => ((at.0 - 1, at.1 - 1), (at.0, at.1 - 1)),
        };
        let next = if belongs(left.0, left.1) {
            (way.1, -way.0)
        } else if belongs(right.0, right.1) {
            way
        } else {
            (-way.1, way.0)
        };
        if at == start && next == (1, 0) {
            return line;
        }
        if next != way {
            line.push(point(at));
        }
        way = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Area = Area {
        x: 2.0,
        y: 3.0,
        width: 20.0,
        height: 10.0,
    };

    /// A mask from a drawing in which # belongs to it.
    fn mask(rows: &[&str]) -> Mask {
        let mut mask = Mask::new(rows[0].len() as u32, rows.len() as u32).unwrap();
        let drawn = rows.concat();
        for (pixel, sign) in mask.data_mut().iter_mut().zip(drawn.bytes()) {
            *pixel = if sign == b'#' { 255 } else { 0 };
        }
        mask
    }

    fn places(line: &[Point]) -> Vec<(i32, i32)> {
        line.iter().map(|it| (it.x as i32, it.y as i32)).collect()
    }

    #[test]
    fn every_form_fills_its_area_and_stays_in_it() {
        let forms = [
            Form::Box,
            Form::Circle,
            Form::RoundedBox,
            Form::Triangle,
            Form::Star,
            Form::Hexagon,
            Form::Diamond,
            Form::Drop,
        ];
        for form in forms {
            let area = box_of(&outline(form, &ALL));
            let inside = ALL.grown(0.01).with(&area) == ALL.grown(0.01);
            assert!(inside, "{form:?}: {area:?}");
            assert!(area.height > 8.9, "{form:?}: {area:?}");
        }
    }

    #[test]
    fn a_box_covers_its_pixels_and_no_others() {
        let mask = Part::of(Form::Box, ALL).mask(30, 20).unwrap();
        let count = mask.data().iter().filter(|it| **it == 255).count();
        assert_eq!(count, 200);
        assert!(Part::of(Form::Box, Area::default()).mask(30, 20).is_none());
    }

    #[test]
    fn the_line_goes_around_what_belongs_together() {
        let lines = outlines(&mask(&["....", ".##.", ".#..", "...."]));
        assert_eq!(lines.len(), 1);
        assert_eq!(
            places(&lines[0]),
            [(1, 1), (3, 1), (3, 2), (2, 2), (2, 3), (1, 3)]
        );
    }

    #[test]
    fn a_hole_and_what_touches_at_a_corner() {
        let lines = outlines(&mask(&["###", "#.#", "###"]));
        assert_eq!(lines.len(), 2);
        let lines = outlines(&mask(&["#.", ".#"]));
        assert!(!lines.is_empty());
        assert_eq!(box_of(&lines.concat()).width, 2.0);
        assert!(Part::of_pixels(mask(&["..", ".."])).is_none());
    }

    #[test]
    fn two_parts_become_one() {
        let (one, other) = (mask(&["#...", "...."]), mask(&["...#", "...."]));
        let (one, other) = (
            Part::of_pixels(one).unwrap(),
            Part::of_pixels(other).unwrap(),
        );
        let both = one.with(&other, 4, 2).unwrap();
        assert_eq!(both.outlines.len(), 2);
        assert_eq!(both.bounds().width, 4.0);
    }

    #[test]
    fn a_mask_is_cut_to_an_area() {
        let all = mask(&["####", "####", "####"]);
        let area = Area {
            x: 1.0,
            y: -5.0,
            width: 2.0,
            height: 6.0,
        };
        assert_eq!(
            only_in(all.clone(), &area).data(),
            mask(&[".##.", "....", "...."]).data()
        );
        assert!(
            only_in(all, &ALL.grown(-50.0))
                .data()
                .iter()
                .all(|it| *it == 0)
        );
    }
}
