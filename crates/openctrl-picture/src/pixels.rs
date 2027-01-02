//! What changes the pixels themselves. Each makes a new picture, and the old one is kept for taking it back.

pub(crate) mod bands;
mod behind;
pub(crate) mod blur;
mod cut;
pub(crate) mod edge;
mod fill;
mod same;
pub(crate) mod screen;
pub(crate) mod size;
mod turn;

use bands::in_bands;
use openctrl_core::editor::{Color, Point};
use tiny_skia::{Mask, Pixmap, PremultipliedColorU8};

pub use behind::taken_out;
pub(crate) use cut::less;
pub use cut::{crop, cut_out, on_canvas, without_empty_edges};
pub use fill::{erased, filled, lifted};
pub use same::same_color;
pub use size::resized;
pub use turn::turned;

/// As long as a file of a JPEG can be at most.
const LONGEST_SIDE: u32 = 65_500;
/// More than three of the largest displays. Each pixel takes four bytes, so more could fill the memory of a small computer.
const MOST_PIXELS: u64 = 120_000_000;

/// An empty one. Nothing if it would be larger than any picture that somebody needs.
pub(crate) fn new_picture(width: u32, height: u32) -> Option<Pixmap> {
    let pixels = u64::from(width) * u64::from(height);
    let fits = width.max(height) <= LONGEST_SIDE && pixels <= MOST_PIXELS;
    fits.then(|| Pixmap::new(width, height)).flatten()
}

/// Nothing outside of the picture, and where one sees through.
pub fn color_at(picture: &Pixmap, at: Point) -> Option<Color> {
    let pixel = picture.pixels()[index_of(picture, at)?];
    let color = pixel.demultiply();
    (pixel.alpha() > 0).then(|| Color(color.red(), color.green(), color.blue()))
}

/// The number of the pixel at a place, counted in rows.
fn index_of(picture: &Pixmap, at: Point) -> Option<usize> {
    let inside = |place: f32, all: u32| (0.0..all as f32).contains(&place);
    let inside = inside(at.x, picture.width()) && inside(at.y, picture.height());
    inside.then(|| at.y as usize * picture.width() as usize + at.x as usize)
}

/// Whether a part belongs to a picture of this size.
fn fits(picture: &Pixmap, part: &Mask) -> bool {
    (picture.width(), picture.height()) == (part.width(), part.height())
}

/// Within these limits, and the lower one for what is no number at all.
pub(crate) fn sane(value: f32, low: f32, high: f32) -> f32 {
    if value.is_nan() {
        low
    } else {
        value.clamp(low, high)
    }
}

/// Lays a picture over another one: from this place of it on, at this place of the other one. `strength` goes from 0 to 1.
pub(crate) fn put_over(
    over: &Pixmap,
    (from_x, from_y): (usize, usize),
    under: &mut Pixmap,
    (to_x, to_y): (usize, usize),
    strength: f32,
) {
    let (wide, high) = (over.width() as usize, over.height() as usize);
    let width = under.width() as usize;
    let count = wide.saturating_sub(from_x).min(width.saturating_sub(to_x));
    if count == 0 {
        return;
    }
    let pixels = over.pixels();
    in_bands(under.pixels_mut(), width, |first, rows| {
        for (number, row) in rows.chunks_exact_mut(width).enumerate() {
            let Some(from) = (first + number).checked_sub(to_y).map(|row| row + from_y) else {
                continue;
            };
            if from >= high {
                break;
            }
            let over = &pixels[from * wide + from_x..][..count];
            for (under, over) in row[to_x..][..count].iter_mut().zip(over) {
                *under = laid_over(cut::less(*over, strength), *under);
            }
        }
    });
}

/// What one sees if one pixel lies over another one.
pub(crate) fn laid_over(
    over: PremultipliedColorU8,
    under: PremultipliedColorU8,
) -> PremultipliedColorU8 {
    if over.is_opaque() || under.alpha() == 0 {
        return over;
    }
    if over.alpha() == 0 {
        return under;
    }
    let rest = 255 - u32::from(over.alpha());
    let add = |over: u8, under: u8| {
        let below = u32::from(under) * rest + 127;
        (u32::from(over) + below / 255).min(255) as u8
    };
    let alpha = add(over.alpha(), under.alpha());
    let red = add(over.red(), under.red()).min(alpha);
    let green = add(over.green(), under.green()).min(alpha);
    let blue = add(over.blue(), under.blue()).min(alpha);
    PremultipliedColorU8::from_rgba(red, green, blue, alpha).unwrap_or(over)
}

#[cfg(test)]
mod tests;
