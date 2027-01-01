//! The edges of the picture, its round corners and the border around it.

use super::{Places, Size, sane};
use crate::pixels::bands::in_bands;
use crate::pixels::edge::{EdgeLine, Notch, smooth, tear_off};
use crate::pixels::{new_picture, put_over};
use crate::sheet::{Edges, Whole};
use openctrl_core::editor::{Color, EdgeForm, Sides};
use tiny_skia::{
    BlendMode, FillRule, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

/// The depth of an edge in points.
const DEPTHS: std::ops::RangeInclusive<f32> = 1.0..=120.0;
/// A fading edge is soft at both ends, so it has to be longer to look as deep as the other forms.
const FADES: f32 = 2.0;

pub(super) fn shape(picture: Pixmap, whole: &Whole, places: &Places, size: Size) -> Pixmap {
    let mut picture = picture;
    let border = size.pixels(places.border);
    let corners = whole
        .background
        .map_or(0.0, |background| background.corners);
    let corners = size.points(sane(corners, 0.0, super::places::MOST_ROOM));
    // Inside of the border the corners are less round, so that it is equally wide everywhere.
    let inner = (corners - border as f32).max(0.0);
    let torn = whole.edges.map(|edges| Torn::new(&edges, &picture, size));
    if let Some(torn) = &torn {
        torn.cut(&mut picture);
    }
    round_corners(&mut picture, inner);
    let Some(color) = whole
        .border
        .map(|border| border.color)
        .filter(|_| border > 0)
    else {
        return picture;
    };
    let (width, height) = (
        picture.width() + 2 * border as u32,
        picture.height() + 2 * border as u32,
    );
    let Some(mut framed) = new_picture(width, height) else {
        return picture;
    };
    match torn.filter(|torn| torn.edges.form != EdgeForm::Fade) {
        Some(torn) => torn.draw_border(&mut framed, border as f32, color),
        None => draw_border(&mut framed, border as f32, corners, color),
    }
    put_over(&picture, (0, 0), &mut framed, (border, border), 1.0);
    framed
}

/// How far the edges reach into the picture at most, in points. The caption keeps its words out of there.
pub(super) fn depth(edges: &Edges, side: Side) -> f32 {
    let depth = sane(edges.size, *DEPTHS.start(), *DEPTHS.end());
    let depth = if edges.form == EdgeForm::Fade {
        depth * FADES
    } else {
        depth
    };
    if side.is_one_of(edges.sides) {
        depth
    } else {
        0.0
    }
}

fn paint(color: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(color.0, color.1, color.2, 255);
    paint
}

fn draw_border(framed: &mut Pixmap, border: f32, corners: f32, color: Color) {
    let (width, height) = (framed.width() as f32, framed.height() as f32);
    let mut path = PathBuilder::new();
    add_box(&mut path, 0.0, (width, height), corners);
    // It goes one pixel below the picture, or a hair of light would show between both at the round corners.
    add_box(
        &mut path,
        border + 1.0,
        (width, height),
        (corners - border - 1.0).max(0.0),
    );
    if let Some(path) = path.finish() {
        framed.fill_path(
            &path,
            &paint(color),
            FillRule::EvenOdd,
            Transform::identity(),
            None,
        );
    }
}

/// A box that lies so far inside on every side.
fn add_box(path: &mut PathBuilder, inside: f32, (width, height): (f32, f32), round: f32) {
    let (left, top) = (inside, inside);
    let (right, bottom) = (width - inside, height - inside);
    if right <= left || bottom <= top {
        return;
    }
    if round <= 0.0 {
        if let Some(area) = Rect::from_ltrb(left, top, right, bottom) {
            path.push_rect(area);
        }
        return;
    }
    let round = round.min((right - left) / 2.0).min((bottom - top) / 2.0);
    // So far the handles of a curve are from the corner to make a quarter of a circle.
    let handle = round * 0.447_715_25;
    path.move_to(left + round, top);
    path.line_to(right - round, top);
    path.cubic_to(right - handle, top, right, top + handle, right, top + round);
    path.line_to(right, bottom - round);
    path.cubic_to(
        right,
        bottom - handle,
        right - handle,
        bottom,
        right - round,
        bottom,
    );
    path.line_to(left + round, bottom);
    path.cubic_to(
        left + handle,
        bottom,
        left,
        bottom - handle,
        left,
        bottom - round,
    );
    path.line_to(left, top + round);
    path.cubic_to(left, top + handle, left + handle, top, left + round, top);
    path.close();
}

fn round_corners(picture: &mut Pixmap, round: f32) {
    if round <= 0.0 {
        return;
    }
    let size = (picture.width() as f32, picture.height() as f32);
    let mut path = PathBuilder::new();
    add_box(&mut path, 0.0, size, 0.0);
    add_box(&mut path, 0.0, size, round);
    let nothing = Paint {
        blend_mode: BlendMode::DestinationOut,
        ..Paint::default()
    };
    if let Some(path) = path.finish() {
        picture.fill_path(
            &path,
            &nothing,
            FillRule::EvenOdd,
            Transform::identity(),
            None,
        );
    }
}

/// One side of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

impl Side {
    /// Around the picture, as a clock goes.
    const ALL: [Side; 4] = [Side::Top, Side::Right, Side::Bottom, Side::Left];

    fn is_one_of(self, sides: Sides) -> bool {
        match sides {
            Sides::All => true,
            Sides::Top => self == Side::Top,
            Sides::Bottom => self == Side::Bottom,
        }
    }
}

/// The edges with their lines, for a picture of one size.
struct Torn {
    edges: Edges,
    width: f32,
    height: f32,
    size: Size,
    /// In points. Empty for a straight side.
    lines: [Vec<Notch>; 4],
}

impl Torn {
    fn new(edges: &Edges, picture: &Pixmap, size: Size) -> Torn {
        let (width, height) = (picture.width() as f32, picture.height() as f32);
        let point = size.points(1.0);
        // Two edges may not meet in the middle of a small picture.
        let most = width.min(height) / point / 3.0;
        let deep = sane(edges.size, *DEPTHS.start(), *DEPTHS.end()).min(most);
        let edges = Edges {
            size: deep,
            ..*edges
        };
        let lines = Side::ALL.map(|side| {
            if !side.is_one_of(edges.sides) {
                return Vec::new();
            }
            let length = match side {
                Side::Top | Side::Bottom => width,
                Side::Left | Side::Right => height,
            };
            let line = EdgeLine {
                form: edges.form,
                size: deep,
                seed: side as u32 + 1,
            };
            line.notches(length / point)
        });
        Torn {
            edges,
            width,
            height,
            size,
            lines,
        }
    }

    /// Where a place along a side lies, in pixels.
    fn place(&self, side: Side, along: f32, inside: f32) -> (f32, f32) {
        let (along, inside) = (self.size.points(along), self.size.points(inside));
        match side {
            Side::Top => (along, inside),
            Side::Right => (self.width - inside, along),
            Side::Bottom => (along, self.height - inside),
            Side::Left => (inside, along),
        }
    }

    fn cut(&self, picture: &mut Pixmap) {
        if self.edges.form == EdgeForm::Fade {
            return self.fade(picture);
        }
        for (side, line) in Side::ALL.into_iter().zip(&self.lines) {
            tear_off(picture, line, |along, inside| {
                self.place(side, along, inside)
            });
        }
    }

    fn fade(&self, picture: &mut Pixmap) {
        let depth = self.size.points(self.edges.size * FADES).max(1.0);
        let has = |side: Side| side.is_one_of(self.edges.sides);
        let seen = |place: usize, all: usize, first: bool, last: bool| {
            let before = if first {
                smooth((place as f32 + 0.5) / depth)
            } else {
                1.0
            };
            let after = if last {
                smooth(((all - place) as f32 - 0.5) / depth)
            } else {
                1.0
            };
            before * after
        };
        let (width, height) = (picture.width() as usize, picture.height() as usize);
        let columns = (0..width).map(|x| seen(x, width, has(Side::Left), has(Side::Right)));
        let columns: Vec<f32> = columns.collect();
        in_bands(picture.pixels_mut(), width, |first, rows| {
            for (number, row) in rows.chunks_exact_mut(width).enumerate() {
                let line = seen(first + number, height, has(Side::Top), has(Side::Bottom));
                for (pixel, column) in row.iter_mut().zip(&columns) {
                    *pixel = crate::pixels::less(*pixel, line * column);
                }
            }
        });
    }

    /// The border follows the line of the edges.
    fn draw_border(&self, framed: &mut Pixmap, border: f32, color: Color) {
        let paint = paint(color);
        let moved = Transform::from_translate(border, border);
        let stroke = Stroke {
            width: border * 2.0,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        if let Some(path) = self.outline() {
            framed.stroke_path(&path, &paint, &stroke, moved, None);
        }
        // Two straight sides meet in a sharp corner.
        let (right, bottom) = (self.width + border, self.height + border);
        for (corner, (x, y)) in [(right, 0.0), (right, bottom), (0.0, bottom), (0.0, 0.0)]
            .into_iter()
            .enumerate()
        {
            let straight = self.lines[corner].is_empty() && self.lines[(corner + 1) % 4].is_empty();
            let corner = Rect::from_xywh(x, y, border, border).filter(|_| straight);
            if let Some(corner) = corner {
                framed.fill_rect(corner, &paint, Transform::identity(), None);
            }
        }
    }

    fn outline(&self) -> Option<Path> {
        let mut path = PathBuilder::new();
        for (number, side) in Side::ALL.into_iter().enumerate() {
            let along = match side {
                Side::Top | Side::Bottom => self.width,
                Side::Left | Side::Right => self.height,
            };
            let length = along / self.size.points(1.0);
            let flat = |along| Notch {
                along,
                inside: 0.0,
                paper: 0.0,
            };
            let straight = [flat(0.0), flat(length)];
            let line = match self.lines[number].as_slice() {
                [] => &straight,
                line => line,
            };
            // What the sides before and after it have cut off is no part of this one.
            let places = line
                .iter()
                .map(|notch| self.place(side, notch.along, notch.inside));
            let places: Vec<(f32, f32)> = places
                .map(|place| self.inside_of_others(side, place))
                .collect();
            let forward = matches!(side, Side::Top | Side::Right);
            let mut add = |(x, y): (f32, f32)| {
                if path.is_empty() {
                    path.move_to(x, y);
                } else {
                    path.line_to(x, y);
                }
            };
            if forward {
                places.into_iter().for_each(&mut add);
            } else {
                places.into_iter().rev().for_each(&mut add);
            }
        }
        path.close();
        path.finish()
    }

    /// Moves a place that lies outside of another side to the line of that side.
    fn inside_of_others(&self, side: Side, (x, y): (f32, f32)) -> (f32, f32) {
        let inside = |other: Side, along: f32| {
            let along = along / self.size.points(1.0);
            self.size
                .points(inside_at(&self.lines[other as usize], along))
        };
        match side {
            Side::Top | Side::Bottom => {
                let right = self.width - inside(Side::Right, y);
                (x.max(inside(Side::Left, y)).min(right), y)
            }
            Side::Left | Side::Right => {
                let bottom = self.height - inside(Side::Bottom, x);
                (x, y.max(inside(Side::Top, x)).min(bottom))
            }
        }
    }
}

/// How far inside a line is at this place along it.
fn inside_at(line: &[Notch], along: f32) -> f32 {
    let after = line.partition_point(|notch| notch.along < along);
    let (Some(before), Some(after)) = (line.get(after.saturating_sub(1)), line.get(after)) else {
        return line.last().map_or(0.0, |notch| notch.inside);
    };
    let wide = after.along - before.along;
    let part = if wide > 0.0 {
        (along - before.along) / wide
    } else {
        0.0
    };
    before.inside + (after.inside - before.inside) * part
}
