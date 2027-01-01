//! Turns the picture away to one side, as a sheet of paper that somebody turns in front of our eyes.

use super::sane;
use crate::pixels::bands::in_bands;
use crate::pixels::new_picture;
use crate::pixels::size::{bytes, weight};
use crate::sheet::Slant;
use openctrl_core::editor::{Point, Side};
use tiny_skia::Pixmap;

/// How far it is turned at most, in degrees. With more of it nobody could read anything.
const MOST: f32 = 55.0;
/// From how far away one looks at it, in lengths of the picture.
const DISTANCE: f32 = 1.2;
/// As many places between two pixels are told apart.
const PARTS: usize = 64;

/// How the picture lies in the room. The side that is near stays as big as it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Perspective {
    /// The side that is far away.
    to: Side,
    /// From the near side to the far one, and across to it.
    long: f32,
    wide: f32,
    /// How much smaller everything gets with each pixel of the way, and how much shorter the way looks at its beginning.
    smaller: f32,
    shorter: f32,
}

impl Perspective {
    /// Nothing if it would lie flat.
    pub(super) fn new(slant: &Slant, (width, height): (f32, f32)) -> Option<Perspective> {
        let much = sane(slant.much, 0.0, 1.0);
        if much == 0.0 {
            return None;
        }
        let (long, wide) = match slant.to {
            Side::Left | Side::Right => (width, height),
            Side::Above | Side::Below => (height, width),
        };
        let (sin, cos) = (much * MOST).to_radians().sin_cos();
        let smaller = sin / (DISTANCE * long);
        // One looks at the middle of the picture.
        Some(Perspective {
            to: slant.to,
            long,
            wide,
            smaller,
            shorter: cos + long / 2.0 * smaller,
        })
    }

    fn far(&self, way: f32) -> f32 {
        self.shorter * way / self.size_at(way)
    }

    /// Everything is so many times smaller there.
    fn size_at(&self, way: f32) -> f32 {
        // Behind the eye there is nothing to see. Nobody points there, but a number has to come out.
        (1.0 + self.smaller * way).max(0.05)
    }

    fn way(&self, far: f32) -> f32 {
        far / (self.shorter - self.smaller * far).max(0.05 * self.shorter)
    }

    /// How long it looks.
    fn short(&self) -> f32 {
        self.far(self.long).ceil()
    }

    pub(super) fn size(&self) -> (f32, f32) {
        match self.to {
            Side::Left | Side::Right => (self.short(), self.wide),
            Side::Above | Side::Below => (self.wide, self.short()),
        }
    }

    /// Where a place of the flat picture is seen.
    pub(super) fn seen_at(&self, place: Point) -> Point {
        let (way, across) = self.turned(place, self.long);
        let far = self.far(way);
        let across = (across - self.wide / 2.0) / self.size_at(way) + self.wide / 2.0;
        self.turned_back(far, across, self.short())
    }

    /// Which place of the flat picture is seen there.
    pub(super) fn flat_at(&self, place: Point) -> Point {
        let (far, across) = self.turned(place, self.short());
        let way = self.way(far);
        let across = (across - self.wide / 2.0) * self.size_at(way) + self.wide / 2.0;
        self.turned_back(way, across, self.long)
    }

    /// How far a place is from the near side, and where across to that.
    fn turned(&self, place: Point, long: f32) -> (f32, f32) {
        match self.to {
            Side::Right => (place.x, place.y),
            Side::Left => (long - place.x, place.y),
            Side::Below => (place.y, place.x),
            Side::Above => (long - place.y, place.x),
        }
    }

    fn turned_back(&self, way: f32, across: f32, long: f32) -> Point {
        match self.to {
            Side::Right => Point { x: way, y: across },
            Side::Left => Point {
                x: long - way,
                y: across,
            },
            Side::Below => Point { x: across, y: way },
            Side::Above => Point {
                x: across,
                y: long - way,
            },
        }
    }

    /// The same for a picture that is drawn in another size.
    fn for_size(&self, long: f32, wide: f32) -> Perspective {
        Perspective {
            long,
            wide,
            smaller: self.smaller * self.long / long,
            ..*self
        }
    }

    pub(super) fn drawn(&self, picture: Pixmap) -> Pixmap {
        let (width, height) = (picture.width() as f32, picture.height() as f32);
        match self.to {
            Side::Above | Side::Below => {
                let slanted = self.for_size(height, width).drawn_by_rows(&picture);
                slanted.unwrap_or(picture)
            }
            // Row by row is much quicker than column by column, so it is turned over and back.
            Side::Left | Side::Right => {
                let over = turned_over(&picture);
                let slanted =
                    over.and_then(|over| self.for_size(width, height).drawn_by_rows(&over));
                slanted
                    .and_then(|slanted| turned_over(&slanted))
                    .unwrap_or(picture)
            }
        }
    }

    /// The far side is above or below. Everything in one row is equally far away, so each row has one size.
    fn drawn_by_rows(&self, picture: &Pixmap) -> Option<Pixmap> {
        let (width, height) = (picture.width() as usize, picture.height() as usize);
        let mut new = new_picture(picture.width(), self.short() as u32)?;
        let rows_new = new.height() as usize;
        let turned = matches!(self.to, Side::Left | Side::Above);
        in_bands(new.data_mut(), width * 4, |first, rows| {
            let mut sum = vec![0.0; width * 4];
            for (number, row) in rows.chunks_exact_mut(width * 4).enumerate() {
                let number = first + number;
                let from_near = if turned {
                    rows_new - 1 - number
                } else {
                    number
                };
                let way = self.way(from_near as f32 + 0.5);
                let step = self.way(from_near as f32 + 1.0) - self.way(from_near as f32);
                let line = if turned { height as f32 - way } else { way };
                if !add_rows(picture, line - 0.5, step, &mut sum) {
                    continue;
                }
                let size = self.size_at(way);
                let first = (0.5 - self.wide / 2.0) * size + self.wide / 2.0 - 0.5;
                squeeze(&sum, first, size, row);
            }
        });
        Some(new)
    }
}

/// Mixes the rows around this line, with `step` rows for each new one. Says whether there is any.
fn add_rows(picture: &Pixmap, line: f32, step: f32, sum: &mut [f32]) -> bool {
    let wide = step.max(1.0);
    let first = (line - 2.0 * wide).ceil() as i64;
    let last = (line + 2.0 * wide).floor() as i64;
    let weights = (first..=last).map(|row| (row, weight((row as f32 - line) / wide)));
    let all: f32 = weights.clone().map(|(_, weight)| weight).sum();
    sum.fill(0.0);
    let mut any = false;
    for (row, weight) in weights {
        if !(0..i64::from(picture.height())).contains(&row) {
            continue;
        }
        any = true;
        let cells = &picture.data()[row as usize * sum.len()..][..sum.len()];
        let weight = weight / all;
        for (sum, cell) in sum.iter_mut().zip(cells) {
            *sum += weight * f32::from(*cell);
        }
    }
    any
}

/// Writes a row in another size. The first new pixel lies at `first` of the old ones, and each next one `step` further.
fn squeeze(old: &[f32], first: f32, step: f32, new: &mut [u8]) {
    let old = old.as_chunks::<4>().0;
    let wide = step.max(1.0);
    let taps = (4.0 * wide).ceil() as usize + 1;
    // The weights are the same for the whole row, so they are made only once.
    let mut weights = vec![0.0; (PARTS + 1) * taps];
    for (part, weights) in weights.chunks_exact_mut(taps).enumerate() {
        let part = part as f32 / PARTS as f32;
        for (tap, cell) in weights.iter_mut().enumerate() {
            *cell = weight((tap as f32 - 2.0 * wide.ceil() - part) / wide);
        }
        let sum: f32 = weights.iter().sum();
        weights.iter_mut().for_each(|weight| *weight /= sum);
    }
    let before = (2.0 * wide.ceil()) as i64;
    for (number, pixel) in new.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let place = first + number as f32 * step;
        let left = place.floor();
        let part = ((place - left) * PARTS as f32 + 0.5) as usize;
        let begin = left as i64 - before;
        let end = begin + taps as i64;
        if end <= 0 || begin >= old.len() as i64 {
            continue;
        }
        let weights = &weights[part * taps..][..taps];
        let skipped = (-begin).max(0) as usize;
        let pixels = &old[begin.max(0) as usize..(end.min(old.len() as i64)) as usize];
        let mut sum = [0.0; 4];
        for (weight, cells) in weights[skipped..].iter().zip(pixels) {
            for (sum, cell) in sum.iter_mut().zip(cells) {
                *sum += weight * cell;
            }
        }
        *pixel = bytes(sum);
    }
}

/// Rows become columns.
fn turned_over(picture: &Pixmap) -> Option<Pixmap> {
    const TILE: usize = 16;
    let mut new = new_picture(picture.height(), picture.width())?;
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    let old = picture.pixels();
    in_bands(new.pixels_mut(), height, |first, rows| {
        for (number, tile) in rows.chunks_mut(TILE * height).enumerate() {
            let left = first + number * TILE;
            for (y, old) in old.chunks_exact(width).enumerate() {
                for (line, pixel) in tile.chunks_exact_mut(height).zip(&old[left..]) {
                    line[y] = *pixel;
                }
            }
        }
    });
    Some(new)
}
