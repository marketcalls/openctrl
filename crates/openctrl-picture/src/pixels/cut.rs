//! Smaller and larger: what is cut off, cut out or put around a picture.

use super::bands::in_bands;
use super::edge::{self, EdgeLine, Notch, smooth};
use super::new_picture;
use openctrl_core::editor::{Across, Area, Color, EdgeForm, Point};
use tiny_skia::{Pixmap, PremultipliedColorU8};

/// How far the two sides of a cut go into the picture: this part of its shorter side. So it looks the same in a picture of a fine
/// and of a coarse display.
const DEPTH: f32 = 1.0 / 80.0;
const DEPTHS: std::ops::RangeInclusive<f32> = 4.0..=24.0;
/// A photo is never of one color alone.
const NOISE: u8 = 6;

/// The pixels from the first number up to the second one, without it. Nothing if none of them is in the picture.
fn pixels_between(from: f32, to: f32, all: u32) -> Option<(usize, usize)> {
    if !from.is_finite() || !to.is_finite() {
        return None;
    }
    let pixel = |place: f32| place.round().clamp(0.0, all as f32) as usize;
    let (from, to) = (pixel(from.min(to)), pixel(from.max(to)));
    (from < to).then_some((from, to))
}

/// The same picture with only this part of it. Nothing if nothing of it is left.
pub fn crop(picture: &Pixmap, area: Area) -> Option<Pixmap> {
    if area.width < 0.0 || area.height < 0.0 {
        return None;
    }
    let (left, right) = pixels_between(area.x, area.right(), picture.width())?;
    let (top, bottom) = pixels_between(area.y, area.bottom(), picture.height())?;
    let mut new = new_picture((right - left) as u32, (bottom - top) as u32)?;
    copy(picture, (left, top), &mut new, (0, 0));
    Some(new)
}

/// Puts a picture from this place of it on, at another place of the new one. What does not fit is left out.
fn copy(
    old: &Pixmap,
    (from_x, from_y): (usize, usize),
    new: &mut Pixmap,
    (to_x, to_y): (usize, usize),
) {
    let (old_width, new_width) = (old.width() as usize, new.width() as usize);
    let wide = old_width
        .saturating_sub(from_x)
        .min(new_width.saturating_sub(to_x));
    let old_rows = old.pixels().chunks_exact(old_width).skip(from_y);
    let new_rows = new.pixels_mut().chunks_exact_mut(new_width).skip(to_y);
    for (new, old) in new_rows.zip(old_rows) {
        new[to_x..][..wide].copy_from_slice(&old[from_x..][..wide]);
    }
}

/// Without the strip from `from` to `to`, and with this gap. All in pixels. What lies behind the strip moves by exactly the strip
/// without the gap, whatever the edge looks like. Nothing if nothing is left.
pub fn cut_out(
    picture: &Pixmap,
    (from, to): (f32, f32),
    across: Across,
    edge: Option<EdgeForm>,
    gap: f32,
) -> Option<Pixmap> {
    if !from.is_finite() || !to.is_finite() {
        return None;
    }
    let down = across == Across::LeftToRight;
    let (width, height) = (picture.width(), picture.height());
    let all = if down { height } else { width };
    let Some((from, to)) = pixels_between(from, to, all) else {
        return Some(picture.clone());
    };
    let (before, after) = (from, all as usize - to);
    if before == 0 && after == 0 {
        return None;
    }
    // At the edge of the picture there is no second side, so it is a crop.
    let inside = before > 0 && after > 0;
    let gap = if inside && gap > 0.0 {
        gap.round() as usize
    } else {
        0
    };
    let along = u32::try_from(before + gap + after).ok()?;
    let mut new = if down {
        new_picture(width, along)?
    } else {
        new_picture(along, height)?
    };
    let place = |along: usize| if down { (0, along) } else { (along, 0) };
    copy(picture, (0, 0), &mut new, (0, 0));
    clear_from(&mut new, before, down);
    copy(picture, place(to), &mut new, place(before + gap));
    if let Some(form) = edge.filter(|_| inside) {
        let depth = width.min(height) as f32 * DEPTH;
        let depth = depth.clamp(*DEPTHS.start(), *DEPTHS.end());
        let sides = Sides {
            before,
            after: before + gap,
            down,
            depth,
        };
        sides.shape(&mut new, form);
    }
    Some(new)
}

/// What the first copy left beyond the cut. Nothing of the strip may stay, also not below the gap.
fn clear_from(picture: &mut Pixmap, from: usize, down: bool) {
    let width = picture.width() as usize;
    for (number, row) in picture.pixels_mut().chunks_exact_mut(width).enumerate() {
        let keep = match (down, number < from) {
            (true, true) => width,
            (true, false) => 0,
            (false, _) => from,
        };
        row[keep..].fill(PremultipliedColorU8::TRANSPARENT);
    }
}

/// The two sides of a cut.
struct Sides {
    /// Where the first part ends, and where the second one begins.
    before: usize,
    after: usize,
    /// One lies above the other.
    down: bool,
    depth: f32,
}

impl Sides {
    fn shape(&self, picture: &mut Pixmap, form: EdgeForm) {
        if form == EdgeForm::Fade {
            return self.fade(picture);
        }
        let length = if self.down {
            picture.width()
        } else {
            picture.height()
        };
        let line = EdgeLine {
            form,
            size: self.depth,
            seed: 11,
        };
        let first = line.notches(length as f32);
        // Both sides run side by side, as if they still fitted together.
        let other_side = |notch: &Notch| Notch {
            inside: self.depth - notch.inside,
            ..*notch
        };
        let second: Vec<Notch> = first.iter().map(other_side).collect();
        let place = |along: f32, cut: f32| {
            if self.down {
                (along, cut)
            } else {
                (cut, along)
            }
        };
        let (before, after) = (self.before as f32, self.after as f32);
        edge::tear_off(picture, &first, |along, inside| {
            place(along, before - inside)
        });
        edge::tear_off(picture, &second, |along, inside| {
            place(along, after + inside)
        });
    }

    /// Less and less can be seen towards the cut.
    fn fade(&self, picture: &mut Pixmap) {
        let (before, after, down) = (self.before, self.after, self.down);
        // Soft at both ends, so it has to be longer to look as deep as the other forms.
        let depth = self.depth * 2.0;
        let seen = move |place: usize| {
            let away = if place < before {
                before - place
            } else {
                (place + 1).saturating_sub(after)
            };
            smooth((away as f32 - 0.5) / depth)
        };
        let width = picture.width() as usize;
        let columns: Vec<f32> = (0..width).map(seen).collect();
        in_bands(picture.pixels_mut(), width, |first, rows| {
            for (number, row) in rows.chunks_exact_mut(width).enumerate() {
                if !down {
                    for (pixel, seen) in row.iter_mut().zip(&columns) {
                        *pixel = less(*pixel, *seen);
                    }
                    continue;
                }
                let seen = seen(first + number);
                row.iter_mut().for_each(|pixel| *pixel = less(*pixel, seen));
            }
        });
    }
}

/// The same pixel, and only so much of it can be seen, from 0 to 1.
pub(crate) fn less(pixel: PremultipliedColorU8, seen: f32) -> PremultipliedColorU8 {
    if seen >= 1.0 {
        return pixel;
    }
    let part = (seen.max(0.0) * 256.0) as u32;
    let less = |channel: u8| ((u32::from(channel) * part + 128) >> 8) as u8;
    let (red, green, blue) = (less(pixel.red()), less(pixel.green()), less(pixel.blue()));
    let less = PremultipliedColorU8::from_rgba(red, green, blue, less(pixel.alpha()));
    less.unwrap_or(PremultipliedColorU8::TRANSPARENT)
}

/// With so much room in every direction. The picture is at this place in it.
pub fn on_canvas(
    picture: &Pixmap,
    (width, height): (u32, u32),
    at: Point,
    color: Option<Color>,
) -> Option<Pixmap> {
    let mut new = new_picture(width, height)?;
    if let Some(Color(red, green, blue)) = color {
        new.fill(tiny_skia::Color::from_rgba8(red, green, blue, 255));
    }
    if !at.x.is_finite() || !at.y.is_finite() {
        return Some(new);
    }
    let (x, y) = (at.x.round() as i64, at.y.round() as i64);
    // The part of it that is on the canvas.
    let before = |place: i64| usize::try_from(-place).unwrap_or(0);
    let after = |place: i64| usize::try_from(place).unwrap_or(0);
    super::put_over(
        picture,
        (before(x), before(y)),
        &mut new,
        (after(x), after(y)),
        1.0,
    );
    Some(new)
}

/// The part without the empty edges, which have one color all around: the one that most of the corners have.
pub fn without_empty_edges(picture: &Pixmap) -> Area {
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    let all = Area {
        x: 0.0,
        y: 0.0,
        width: width as f32,
        height: height as f32,
    };
    let pixels = picture.pixels();
    let last = pixels.len() - 1;
    let corners = [0, width - 1, last + 1 - width, last].map(|corner| pixels[corner]);
    let alike = |one: &PremultipliedColorU8, other: &PremultipliedColorU8| {
        let near = |one: u8, other: u8| one.abs_diff(other) <= NOISE;
        near(one.red(), other.red())
            && near(one.green(), other.green())
            && near(one.blue(), other.blue())
            && near(one.alpha(), other.alpha())
    };
    let votes = |corner: &PremultipliedColorU8| corners.iter().filter(|c| alike(c, corner)).count();
    let mut empty = corners[0];
    for corner in &corners[1..] {
        if votes(corner) > votes(&empty) {
            empty = *corner;
        }
    }
    let full = |pixel: &PremultipliedColorU8| !alike(pixel, &empty);
    let (mut left, mut right, mut top, mut bottom) = (width, 0, height, 0);
    for (y, row) in pixels.chunks_exact(width).enumerate() {
        let Some(first) = row.iter().position(full) else {
            continue;
        };
        let last = row.iter().rposition(full).unwrap_or(first);
        (left, right) = (left.min(first), right.max(last + 1));
        (top, bottom) = (top.min(y), y + 1);
    }
    if left >= right {
        return all;
    }
    Area {
        x: left as f32,
        y: top as f32,
        width: (right - left) as f32,
        height: (bottom - top) as f32,
    }
}
