//! Changes a part of a picture: another color, lifted out of it, or erased by hand.

use super::bands::in_bands;
use super::{fits, sane};
use openctrl_core::editor::{Area, Color, Point};
use tiny_skia::{Mask, Pixmap, PremultipliedColorU8};

/// `see_through` goes from 0 to 1.
pub fn filled(picture: &Pixmap, part: &Mask, color: Color, see_through: f32) -> Pixmap {
    let mut new = picture.clone();
    let strength = 1.0 - sane(see_through, 0.0, 1.0);
    if !fits(picture, part) || strength == 0.0 {
        return new;
    }
    let width = picture.width() as usize;
    let (old, covered) = (picture.pixels(), part.data());
    in_bands(new.pixels_mut(), width, |first, rows| {
        for (number, pixel) in rows.iter_mut().enumerate() {
            let place = first * width + number;
            let part = f32::from(covered[place]) / 255.0 * strength;
            if part > 0.0 {
                let soft = covered[place] < u8::MAX;
                let mixed = soft
                    .then(|| old_color(old, covered, width, place))
                    .flatten();
                *pixel = colored(*pixel, mixed, color, part);
            }
        }
    });
    new
}

/// The color of what is changed right beside a pixel at its soft edge. Such a pixel already holds a part of it, and that part is
/// what has to change. Otherwise a rim of the old color would stay.
fn old_color(
    pixels: &[PremultipliedColorU8],
    covered: &[u8],
    width: usize,
    place: usize,
) -> Option<[f32; 4]> {
    let (x, y) = (place % width, place / width);
    let (mut sum, mut count) = ([0.0; 4], 0.0);
    for row in y.saturating_sub(1)..=(y + 1).min(pixels.len() / width - 1) {
        for column in x.saturating_sub(1)..=(x + 1).min(width - 1) {
            let near = row * width + column;
            if covered[near] == u8::MAX {
                let cells = channels(pixels[near]);
                sum.iter_mut()
                    .zip(cells)
                    .for_each(|(sum, cell)| *sum += cell);
                count += 1.0;
            }
        }
    }
    (count > 0.0).then(|| sum.map(|sum| sum / count))
}

fn channels(pixel: PremultipliedColorU8) -> [f32; 4] {
    [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()].map(f32::from)
}

/// `part` of the pixel gets the new color, in place of the old one if that is known.
fn colored(
    pixel: PremultipliedColorU8,
    old: Option<[f32; 4]>,
    color: Color,
    part: f32,
) -> PremultipliedColorU8 {
    let is = channels(pixel);
    let old = old.unwrap_or(is);
    let to = [color.0, color.1, color.2, u8::MAX].map(f32::from);
    let mix = |channel: usize| is[channel] + (to[channel] - old[channel]) * part;
    let [red, green, blue, alpha] = super::size::bytes([mix(0), mix(1), mix(2), mix(3)]);
    PremultipliedColorU8::from_rgba(red, green, blue, alpha).unwrap_or(pixel)
}

/// The smallest box around everything that is covered, as the first and the last pixel of each direction.
pub(crate) fn bounds(part: &Mask) -> Option<(usize, usize, usize, usize)> {
    let width = part.width() as usize;
    let (mut left, mut right, mut top, mut bottom) = (usize::MAX, 0, None, 0);
    for (y, row) in part.data().chunks_exact(width).enumerate() {
        let Some(first) = row.iter().position(|covered| *covered > 0) else {
            continue;
        };
        let last = row
            .iter()
            .rposition(|covered| *covered > 0)
            .unwrap_or(first);
        (left, right) = (left.min(first), right.max(last));
        top.get_or_insert(y);
        bottom = y;
    }
    top.map(|top| (left, top, right, bottom))
}

/// Only this part, and where it was. Nothing if it is empty.
pub fn lifted(picture: &Pixmap, part: &Mask) -> Option<(Pixmap, Area)> {
    if !fits(picture, part) {
        return None;
    }
    let (left, top, right, bottom) = bounds(part)?;
    let area = Area {
        x: left as f32,
        y: top as f32,
        width: (right - left + 1) as f32,
        height: (bottom - top + 1) as f32,
    };
    let mut piece = super::crop(picture, area)?;
    let (width, wide) = (picture.width() as usize, piece.width() as usize);
    for (y, row) in piece.pixels_mut().chunks_exact_mut(wide).enumerate() {
        let covered = &part.data()[(top + y) * width + left..][..wide];
        for (pixel, covered) in row.iter_mut().zip(covered) {
            *pixel = super::cut::less(*pixel, f32::from(*covered) / 255.0);
        }
    }
    Some((piece, area))
}

/// `width` in pixels, `soft` and `see_through` from 0 to 1.
pub fn erased(
    picture: &Pixmap,
    stroke: &[Point],
    width: f32,
    soft: f32,
    see_through: f32,
) -> Pixmap {
    let mut new = picture.clone();
    let stroke = without_needless(stroke, width);
    let strength = 1.0 - sane(see_through, 0.0, 1.0);
    let brush = Brush {
        radius: width / 2.0,
        soft: sane(soft, 0.0, 1.0),
    };
    if stroke.is_empty() || width.is_nan() || width <= 0.0 {
        return new;
    }
    let row = new.width() as usize;
    in_bands(new.pixels_mut(), row, |first, rows| {
        let mut nearest = vec![f32::INFINITY; row];
        for (number, pixels) in rows.chunks_exact_mut(row).enumerate() {
            nearest.fill(f32::INFINITY);
            let y = (first + number) as f32 + 0.5;
            let Some((from, to)) = brush.distances(&stroke, y, &mut nearest) else {
                continue;
            };
            for (pixel, away) in pixels[from..to].iter_mut().zip(&nearest[from..to]) {
                let gone = brush.at(away.sqrt()) * strength;
                if gone > 0.0 {
                    *pixel = super::cut::less(*pixel, 1.0 - gone);
                }
            }
        }
    });
    new
}

/// Places that are no numbers, and those that lie so close to the one before that nobody sees a difference.
fn without_needless(stroke: &[Point], width: f32) -> Vec<Point> {
    let near = (width * 0.05).max(0.5);
    let mut kept: Vec<Point> = Vec::with_capacity(stroke.len());
    let places = stroke
        .iter()
        .filter(|place| place.x.is_finite() && place.y.is_finite());
    let end = places.clone().next_back();
    for place in places {
        let far = |last: &Point| (last.x - place.x).hypot(last.y - place.y) >= near;
        if kept.last().is_none_or(far) {
            kept.push(*place);
        }
    }
    if let Some(end) = end.filter(|end| kept.last() != Some(end)) {
        kept.push(*end);
    }
    kept
}

struct Brush {
    radius: f32,
    /// How much of it is the soft edge.
    soft: f32,
}

impl Brush {
    /// The square of how far each pixel of a row is from the stroke. Gives back which of them it can reach.
    fn distances(&self, stroke: &[Point], y: f32, nearest: &mut [f32]) -> Option<(usize, usize)> {
        let reach = self.radius + 1.0;
        let all = nearest.len() as f32;
        let (mut left, mut right) = (usize::MAX, 0);
        for (number, from) in stroke.iter().enumerate() {
            let to = match stroke.get(number + 1) {
                Some(to) => to,
                None if number == 0 => from,
                None => break,
            };
            if y < from.y.min(to.y) - reach || y > from.y.max(to.y) + reach {
                continue;
            }
            let begin = (from.x.min(to.x) - reach).clamp(0.0, all) as usize;
            let end = (from.x.max(to.x) + reach).clamp(0.0, all).ceil() as usize;
            let (across, down) = (to.x - from.x, to.y - from.y);
            let length = across * across + down * down;
            for (number, nearest) in nearest[begin..end].iter_mut().enumerate() {
                let (x, y) = ((begin + number) as f32 + 0.5 - from.x, y - from.y);
                let along = (x * across + y * down) / length.max(f32::MIN_POSITIVE);
                let along = along.clamp(0.0, 1.0);
                let (x, y) = (x - along * across, y - along * down);
                *nearest = nearest.min(x * x + y * y);
            }
            (left, right) = (left.min(begin), right.max(end));
        }
        (left < right).then_some((left, right))
    }

    /// How much of it reaches this far, from 0 to 1. Also a hard edge is smooth over one pixel.
    fn at(&self, away: f32) -> f32 {
        let wide = (self.radius * self.soft).max(1.0);
        super::edge::smooth((self.radius + 0.5 - away) / wide)
    }
}
