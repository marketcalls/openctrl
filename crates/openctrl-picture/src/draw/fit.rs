//! Makes pictures bigger and smaller. Each new pixel is the mean of what it covers, so a smaller picture keeps its thin lines, and
//! one of the same size keeps every pixel exactly.

use super::layer::{self, Layer, Region, Way};
use openctrl_core::editor::Area;
use tiny_skia::Pixmap;

/// Which old pixels a new one takes its color from, and how much of each.
struct Taking {
    first: usize,
    shares: Vec<f32>,
}

/// The picture drawn into `area`, which does not have to begin and end at whole pixels. Only what is within `limit`.
pub fn into_area(picture: &Pixmap, area: Area, limit: Region) -> Option<Layer> {
    let region = Region::around(area).shared(&limit);
    let pixels = part(picture, area, region)?;
    Some(Layer::new(region, pixels, Way::Over))
}

/// The pixels of `region` when the picture is drawn into `area`.
pub fn part(picture: &Pixmap, area: Area, region: Region) -> Option<Pixmap> {
    let sound = [area.x, area.y, area.width, area.height]
        .iter()
        .all(|value| value.is_finite());
    if !sound || area.width <= 0.0 || area.height <= 0.0 {
        return None;
    }
    let mut new = layer::empty(region)?;
    if let Some(at) = unchanged(picture, area) {
        layer::copy(picture, at, &mut new, region, region);
        return Some(new);
    }
    let across = takings(
        (area.x, area.width),
        picture.width(),
        region.left..region.right,
    );
    let down = takings(
        (area.y, area.height),
        picture.height(),
        region.top..region.bottom,
    );
    fill_rows(picture, &across, &down, &mut new);
    Some(new)
}

/// So many pixels around a place can look another way when something changes there and the picture is drawn in this size. A bigger
/// picture has bigger pixels, and they flow into each other.
pub fn around(zoom: f32) -> i32 {
    2 + (2.0 * zoom).ceil() as i32
}

/// Where it is, if no pixel has to change. What is a hair beside a whole pixel comes from counting back and forth.
fn unchanged(picture: &Pixmap, area: Area) -> Option<Region> {
    let same = |one: f32, other: f32| (one - other).abs() < 0.01;
    let whole = same(area.x, area.x.round()) && same(area.y, area.y.round());
    let (width, height) = (picture.width() as f32, picture.height() as f32);
    let here = Region::new(picture.width(), picture.height());
    (whole && same(width, area.width) && same(height, area.height))
        .then(|| here.moved(area.x.round() as i32, area.y.round() as i32))
}

fn fill_rows(picture: &Pixmap, across: &[Taking], down: &[Taking], new: &mut Pixmap) {
    let old = picture.width() as usize * 4;
    // Columns that no new pixel needs are left out.
    let from = across.iter().map(|taking| taking.first).min();
    let to = across
        .iter()
        .map(|taking| taking.first + taking.shares.len());
    let (from, to) = (from.unwrap_or(0) * 4, to.max().unwrap_or(0) * 4);
    let mut mixed = vec![0.0f32; old];
    let count = new.width() as usize * 4;
    for (row, taking) in new.data_mut().chunks_exact_mut(count).zip(down) {
        mixed[from..to].fill(0.0);
        for (y, share) in (taking.first..).zip(&taking.shares) {
            let source = &picture.data()[y * old + from..y * old + to];
            let pairs = mixed[from..to].iter_mut().zip(source);
            pairs.for_each(|(sum, byte)| *sum += f32::from(*byte) * share);
        }
        for (pixel, taking) in row.as_chunks_mut::<4>().0.iter_mut().zip(across) {
            let mut sums = [0.5f32; 4];
            let sources = mixed[taking.first * 4..].as_chunks::<4>().0.iter();
            for (source, share) in sources.zip(&taking.shares) {
                for (sum, value) in sums.iter_mut().zip(source) {
                    *sum += value * share;
                }
            }
            for (byte, sum) in pixel.iter_mut().zip(sums) {
                *byte = sum as u8;
            }
        }
    }
}

/// For each new pixel of `range`, when `count` old ones lie in `place`, which is a beginning and a length.
fn takings((begin, length): (f32, f32), count: u32, range: std::ops::Range<i32>) -> Vec<Taking> {
    let old_in_new = count as f32 / length;
    // Less than one old pixel would show them as squares.
    let window = old_in_new.max(1.0);
    range
        .map(|at| {
            let middle = (at as f32 + 0.5 - begin) * old_in_new;
            let (from, to) = (middle - window / 2.0, middle + window / 2.0);
            let last = count.saturating_sub(1) as f32;
            let first = from.floor().clamp(0.0, last) as usize;
            let end = ((to.ceil() - 1.0).clamp(0.0, last) as usize).max(first);
            let share = |old: usize| {
                let old = old as f32;
                (to.min(old + 1.0) - from.max(old)).max(0.0)
            };
            let mut shares: Vec<f32> = (first..=end).map(share).collect();
            let sum: f32 = shares.iter().sum();
            // At the border of the picture, a pixel can be covered only in part.
            let covered = ((at + 1) as f32).min(begin + length) - (at as f32).max(begin);
            let covered = covered.clamp(0.0, 1.0);
            if sum > 0.0 {
                shares.iter_mut().for_each(|share| *share *= covered / sum);
            } else if let Some(share) = shares.first_mut() {
                *share = covered;
            }
            Taking { first, shares }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::ColorU8;

    /// Every pixel another one.
    fn colorful(width: u32, height: u32) -> Pixmap {
        let mut picture = Pixmap::new(width, height).expect("a picture with pixels");
        for (at, pixel) in (0u32..).zip(picture.pixels_mut()) {
            let part = |by: u32| (at.wrapping_mul(by) >> 3) as u8;
            *pixel = ColorU8::from_rgba(part(37), part(91), part(53), 255).premultiply();
        }
        picture
    }

    fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn the_same_size_keeps_every_pixel() {
        let picture = colorful(31, 17);
        let same = part(&picture, area(0.0, 0.0, 31.0, 17.0), Region::new(31, 17));
        assert_eq!(same.map(Pixmap::take), Some(picture.clone().take()));
    }

    #[test]
    fn a_part_is_the_same_as_in_the_whole() {
        let picture = colorful(64, 48);
        for zoom in [0.3, 0.794, 1.5, 2.0] {
            let all = area(0.0, 0.0, 64.0 * zoom, 48.0 * zoom);
            let whole = Region::around(all);
            let every = part(&picture, all, whole).expect("pixels");
            let some = Region::new(9, 7).moved(5, 4);
            let cut = layer::copied(&every, whole, some).map(Pixmap::take);
            let alone = part(&picture, all, some).map(Pixmap::take);
            assert_eq!(cut, alone, "{zoom}");
        }
    }

    #[test]
    fn a_thin_line_does_not_get_lost_in_a_smaller_picture() {
        let mut picture = Pixmap::new(100, 10).expect("a picture with pixels");
        picture.fill(tiny_skia::Color::WHITE);
        for (at, pixel) in picture.pixels_mut().iter_mut().enumerate() {
            if at % 100 == 51 {
                *pixel = ColorU8::from_rgba(0, 0, 0, 255).premultiply();
            }
        }
        let small = part(&picture, area(0.0, 0.0, 25.0, 2.5), Region::new(25, 2));
        let small = small.expect("pixels");
        let dark = small.pixels()[..25].iter().filter(|one| one.red() < 200);
        assert_eq!(dark.count(), 1);
    }

    #[test]
    fn sizes_that_make_no_sense_give_nothing() {
        let picture = colorful(4, 4);
        let limit = Region::new(8, 8);
        for bad in [0.0, -3.0, f32::NAN, f32::INFINITY] {
            assert!(into_area(&picture, area(0.0, 0.0, bad, 4.0), limit).is_none());
            assert!(into_area(&picture, area(0.0, 0.0, 4.0, bad), limit).is_none());
        }
        assert!(into_area(&picture, area(900.0, 0.0, 4.0, 4.0), limit).is_none());
    }
}
