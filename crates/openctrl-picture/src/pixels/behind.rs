//! Takes a part out of a picture, and guesses what would be behind it. On a plain or softly changing ground nobody sees that
//! something was there.

mod ground;
mod spread;

use super::bands::in_bands;
use super::fits;
use super::size::bytes;
use ground::Ground;
use openctrl_core::editor::Behind;
use tiny_skia::{Mask, Pixmap, PremultipliedColorU8};

/// So many pixels around a hole tell what the ground is.
const RING: usize = 3;

/// The picture without this part.
pub fn taken_out(picture: &Pixmap, part: &Mask, behind: Behind) -> Pixmap {
    let mut new = picture.clone();
    if !fits(picture, part) {
        return new;
    }
    let width = picture.width() as usize;
    let covered = part.data();
    if behind == Behind::FilledIn
        && let Some(window) = Window::around(part)
    {
        fill_in(&mut new, part, &window);
        return new;
    }
    in_bands(new.pixels_mut(), width, |first, rows| {
        for (pixel, covered) in rows.iter_mut().zip(&covered[first * width..]) {
            if *covered > 0 {
                *pixel = super::cut::less(*pixel, 1.0 - f32::from(*covered) / 255.0);
            }
        }
    });
    new
}

/// The part of the picture that is looked at: the hole with its ring.
struct Window {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

impl Window {
    fn around(part: &Mask) -> Option<Window> {
        let (left, top, right, bottom) = super::fill::bounds(part)?;
        let (left, top) = (left.saturating_sub(RING), top.saturating_sub(RING));
        let right = (right + RING).min(part.width() as usize - 1);
        let bottom = (bottom + RING).min(part.height() as usize - 1);
        Some(Window {
            left,
            top,
            width: right - left + 1,
            height: bottom - top + 1,
        })
    }

    /// The same row of the picture, as far as the window goes.
    fn row<'a, T>(&self, cells: &'a [T], width: usize, row: usize) -> &'a [T] {
        &cells[(self.top + row) * width + self.left..][..self.width]
    }
}

fn fill_in(picture: &mut Pixmap, part: &Mask, window: &Window) {
    let width = picture.width() as usize;
    let mut away = vec![0; window.width * window.height];
    for (row, cells) in away.chunks_exact_mut(window.width).enumerate() {
        let covered = window.row(part.data(), width, row);
        let cells = cells.iter_mut().zip(covered);
        // A pixel at a soft edge holds a part of what is taken out, so it goes as a whole.
        cells.for_each(|(cell, covered)| *cell = if *covered > 0 { 0 } else { u8::MAX });
    }
    count_steps(&mut away, window.width);
    let pixels = picture.pixels();
    let color = |place: usize| {
        let pixel = window.row(pixels, width, place / window.width)[place % window.width];
        [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()].map(f32::from)
    };
    let ground = Ground::of(&away, window.width, color);
    let Some(ground) = ground else {
        // Nothing around it says what could be there.
        return empty(picture, &away, window);
    };
    let filled = spread::spread(&ground, window.width, window.height);
    in_bands(picture.pixels_mut(), width, |first, rows| {
        for (number, row) in rows.chunks_exact_mut(width).enumerate() {
            let Some(inside) = (first + number).checked_sub(window.top) else {
                continue;
            };
            if inside >= window.height {
                break;
            }
            let places = inside * window.width..(inside + 1) * window.width;
            for (pixel, place) in row[window.left..].iter_mut().zip(places) {
                if away[place] > 0 {
                    continue;
                }
                let plain = ground.plain(place % window.width, inside);
                let mut sum = filled[place];
                sum.iter_mut()
                    .zip(plain)
                    .for_each(|(sum, plain)| *sum += plain);
                let [red, green, blue, alpha] = bytes(sum);
                let new = PremultipliedColorU8::from_rgba(red, green, blue, alpha);
                *pixel = new.unwrap_or(*pixel);
            }
        }
    });
}

fn empty(picture: &mut Pixmap, away: &[u8], window: &Window) {
    let width = picture.width() as usize;
    let rows = picture
        .pixels_mut()
        .chunks_exact_mut(width)
        .skip(window.top);
    for (row, away) in rows.zip(away.chunks_exact(window.width)) {
        for (pixel, away) in row[window.left..].iter_mut().zip(away) {
            if *away == 0 {
                *pixel = PremultipliedColorU8::TRANSPARENT;
            }
        }
    }
}

/// Writes for every pixel beside the hole how many steps it is away, up to the width of the ring.
fn count_steps(away: &mut [u8], width: usize) {
    for step in 1..=RING as u8 {
        let before = away.to_vec();
        in_bands(away, width, |first, rows| {
            for (number, cell) in rows.iter_mut().enumerate() {
                if *cell != u8::MAX {
                    continue;
                }
                let place = first * width + number;
                let column = place % width;
                let near = |place: Option<usize>| {
                    place
                        .and_then(|place| before.get(place))
                        .is_some_and(|away| *away < step)
                };
                if near(place.checked_sub(width))
                    || near(Some(place + width))
                    || (column > 0 && near(place.checked_sub(1)))
                    || (column + 1 < width && near(Some(place + 1)))
                {
                    *cell = step;
                }
            }
        });
    }
}
