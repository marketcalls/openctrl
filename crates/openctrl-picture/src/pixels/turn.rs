//! Turned and mirrored.

use super::bands::in_bands;
use super::new_picture;
use super::size::{bytes, weight};
use openctrl_core::editor::Turn;
use tiny_skia::Pixmap;

/// How many rows are written at once in a quarter turn. Otherwise each new row goes through all old ones, which is slow.
const TILE: usize = 16;

/// Turned to the right or to the left, or mirrored. By degrees it goes to the right, and takes the room that it needs.
pub fn turned(picture: &Pixmap, turn: Turn) -> Option<Pixmap> {
    match turn {
        Turn::Right => Some(quarter(picture, true)),
        Turn::Left => Some(quarter(picture, false)),
        Turn::MirrorAcross => Some(mirrored_across(picture)),
        Turn::MirrorDown => Some(mirrored_down(picture)),
        Turn::Degrees(degrees) => by_degrees(picture, degrees),
    }
}

/// To the right or to the left. The same pixels in another order.
fn quarter(picture: &Pixmap, right: bool) -> Pixmap {
    let Some(mut new) = new_picture(picture.height(), picture.width()) else {
        return picture.clone();
    };
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    let old = picture.pixels();
    in_bands(new.pixels_mut(), height, |first, rows| {
        for (number, tile) in rows.chunks_mut(TILE * height).enumerate() {
            let top = first + number * TILE;
            for x in 0..height {
                let from = if right { height - 1 - x } else { x };
                let from = &old[from * width..][..width];
                for (y, line) in tile.chunks_exact_mut(height).enumerate() {
                    let along = top + y;
                    line[x] = from[if right { along } else { width - 1 - along }];
                }
            }
        }
    });
    new
}

fn mirrored_across(picture: &Pixmap) -> Pixmap {
    let mut new = picture.clone();
    let width = new.width() as usize;
    in_bands(new.pixels_mut(), width, |_, rows| {
        rows.chunks_exact_mut(width).for_each(<[_]>::reverse);
    });
    new
}

fn mirrored_down(picture: &Pixmap) -> Pixmap {
    let mut new = picture.clone();
    let row = new.width() as usize * 4;
    let rows = picture.data().chunks_exact(row).rev();
    for (new, old) in new.data_mut().chunks_exact_mut(row).zip(rows) {
        new.copy_from_slice(old);
    }
    new
}

fn by_degrees(picture: &Pixmap, degrees: f32) -> Option<Pixmap> {
    if !degrees.is_finite() {
        return None;
    }
    let degrees = degrees.rem_euclid(360.0);
    // Less than this moves no pixel of any picture.
    let near = |quarter: f32| (degrees - quarter).abs() < 0.001;
    if near(0.0) || near(360.0) {
        return Some(picture.clone());
    } else if near(90.0) {
        return Some(quarter(picture, true));
    } else if near(180.0) {
        return Some(mirrored_down(&mirrored_across(picture)));
    } else if near(270.0) {
        return Some(quarter(picture, false));
    }
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (width, height) = (picture.width() as f32, picture.height() as f32);
    // A hair less, so that a rounding error does not add an empty row.
    let room = |one: f32, other: f32| (one.abs() + other.abs() - 0.01).ceil() as u32;
    let across = room(width * cos, height * sin);
    let mut new = new_picture(across, room(width * sin, height * cos))?;
    let middle = (across as f32 / 2.0, new.height() as f32 / 2.0);
    in_bands(new.data_mut(), across as usize * 4, |first, rows| {
        for (number, row) in rows.chunks_exact_mut(across as usize * 4).enumerate() {
            let down = (first + number) as f32 + 0.5 - middle.1;
            for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let right = x as f32 + 0.5 - middle.0;
                let from_x = right * cos + down * sin + width / 2.0;
                let from_y = down * cos - right * sin + height / 2.0;
                if let Some(color) = between_pixels(picture, from_x, from_y) {
                    *pixel = color;
                }
            }
        }
    });
    Some(new)
}

/// The color at a place that lies between the middles of pixels. Nothing if it is outside. Beyond the picture is nothing, so its
/// edge becomes smooth.
fn between_pixels(picture: &Pixmap, x: f32, y: f32) -> Option<[u8; 4]> {
    let (width, height) = (picture.width() as i64, picture.height() as i64);
    let (x, y) = (x - 0.5, y - 0.5);
    let (left, top) = (x.floor(), y.floor());
    let (begin_x, begin_y) = (left as i64 - 1, top as i64 - 1);
    if begin_x <= -4 || begin_y <= -4 || begin_x >= width || begin_y >= height {
        return None;
    }
    let weights = |part: f32| [0, 1, 2, 3].map(|tap| weight(tap as f32 - 1.0 - part));
    let (across, down) = (weights(x - left), weights(y - top));
    let pixels = picture.data().as_chunks::<4>().0;
    let inside = begin_x >= 0 && begin_x + 4 <= width;
    let mut sum = [0.0; 4];
    for (row, down) in (begin_y..).zip(down) {
        if !(0..height).contains(&row) {
            continue;
        }
        let row = &pixels[(row * width) as usize..][..width as usize];
        let mut add = |pixel: &[u8; 4], weight: f32| {
            for (sum, cell) in sum.iter_mut().zip(pixel) {
                *sum += weight * f32::from(*cell);
            }
        };
        if inside {
            let taps = &row[begin_x as usize..][..4];
            taps.iter()
                .zip(across)
                .for_each(|(pixel, across)| add(pixel, across * down));
        } else {
            for (column, across) in (begin_x..).zip(across) {
                if (0..width).contains(&column) {
                    add(&row[column as usize], across * down);
                }
            }
        }
    }
    Some(bytes(sum))
}
