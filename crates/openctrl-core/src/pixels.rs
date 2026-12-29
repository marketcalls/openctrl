//! The pixels of a picture of the screen.

use crate::screen::{Picture, Place};
use png::{BitDepth, ColorType, Decoder, Limits, Transformations};
use std::io::Cursor;

/// More than several large displays together. A file of a few bytes can claim any size.
const MOST_PIXELS: u64 = 200_000_000;

pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub color: ColorType,
    /// In bytes.
    pub line: usize,
    /// One byte for each color of a pixel.
    pub bytes: Vec<u8>,
}

impl Pixels {
    pub fn read(png: &[u8]) -> Option<Pixels> {
        let limits = Limits { bytes: 1 << 30 };
        let mut decoder = Decoder::new_with_limits(Cursor::new(png), limits);
        decoder.set_ignore_text_chunk(true);
        decoder.set_ignore_iccp_chunk(true);
        decoder.set_transformations(Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().ok()?;
        let (width, height) = reader.info().size();
        if u64::from(width) * u64::from(height) > MOST_PIXELS {
            return None;
        }
        let mut bytes = vec![0; reader.output_buffer_size()?];
        let frame = reader.next_frame(&mut bytes).ok()?;
        if (frame.width, frame.height, frame.bit_depth) != (width, height, BitDepth::Eight) {
            return None;
        }
        bytes.truncate(frame.buffer_size());
        Some(Pixels {
            width,
            height,
            color: frame.color_type,
            line: frame.line_size,
            bytes,
        })
    }
}

/// From points on the screen to whole pixels, always outwards. Nothing if one of the numbers makes no sense.
pub fn part(from: f32, length: f32, begin: f32, shown: f32, pixels: u32) -> Option<(usize, usize)> {
    let [from, length, begin, shown] = [from, length, begin, shown].map(f64::from);
    let scale = f64::from(pixels) / shown;
    let (one, other) = ((from - begin) * scale, (from + length - begin) * scale);
    let makes_sense = shown > 0.0 && scale.is_finite() && one.is_finite() && other.is_finite();
    // The conversion itself stops at zero and at the edge.
    let pixel = |place: f64| place.clamp(0.0, f64::from(pixels)) as usize;
    makes_sense.then(|| (pixel(one.min(other).floor()), pixel(one.max(other).ceil())))
}

/// In points, on each side of a block. In one of these, a blinking caret is too little to count.
pub const BLOCK: f32 = 48.0;
/// One pixel of so many.
const ENOUGH: usize = 50;
/// Of 255. Less is only the way in which the system smooths edges.
const VISIBLE: u8 = 24;

/// Whether a person would see that something is different in one of these places. If nobody can say, it is.
pub fn differ(one: &Picture, other: &Picture, places: &[Place]) -> bool {
    if one.png == other.png && one.place == other.place {
        return false;
    }
    if one.place != other.place {
        return true;
    }
    let (Some(then), Some(now)) = (Pixels::read(&one.png), Pixels::read(&other.png)) else {
        return true;
    };
    let kind = |it: &Pixels| (it.width, it.height, it.color, it.line);
    if kind(&then) != kind(&now) {
        return true;
    }
    let shown = one.place;
    places.iter().any(|place| {
        let columns = part(place.x, place.width, shown.x, shown.width, then.width);
        let rows = part(place.y, place.height, shown.y, shown.height, then.height);
        let (Some(columns), Some(rows)) = (columns, rows) else {
            return true;
        };
        let block = (BLOCK * then.width as f32 / shown.width).max(1.0) as usize;
        let mut corners = (rows.0..rows.1).step_by(block).flat_map(|top| {
            (columns.0..columns.1)
                .step_by(block)
                .map(move |left| (top, left))
        });
        corners.any(|(top, left)| {
            let bottom = (top + block).min(rows.1);
            let right = (left + block).min(columns.1);
            let size = then.color.samples();
            let mut changed = 0;
            for row in top..bottom {
                let part = row * then.line + left * size..row * then.line + right * size;
                let pixels = then.bytes[part.clone()].chunks_exact(size);
                let pairs = pixels.zip(now.bytes[part].chunks_exact(size));
                let is_other = |(a, b): &(&[u8], &[u8])| {
                    a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > VISIBLE)
                };
                changed += pairs.filter(is_other).count();
            }
            // A small rest at the edge counts like a whole block.
            changed * ENOUGH > block * block
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use png::Encoder;

    fn place(x: f32, y: f32, width: f32, height: f32) -> Place {
        Place {
            x,
            y,
            width,
            height,
        }
    }

    fn picture(black: Place) -> Picture {
        with(black, 0)
    }

    /// 400 by 200 pixels for 200 by 100 points that begin at 10, 20. Nearly white, but for this place.
    fn with(other: Place, shade: u8) -> Picture {
        let shows = place(10.0, 20.0, 200.0, 100.0);
        let pixel = |at: usize| {
            let (x, y) = ((at % 400) as f32 / 2.0, (at / 400) as f32 / 2.0);
            if other.has(shows.x + x, shows.y + y) {
                [255, shade, 255]
            } else {
                [255, 250, 255]
            }
        };
        let mut png = Vec::new();
        let mut encoder = Encoder::new(&mut png, 400, 200);
        encoder.set_color(ColorType::Rgb);
        encoder.set_depth(BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        let pixels: Vec<u8> = (0..400 * 200).flat_map(pixel).collect();
        writer.write_image_data(&pixels).unwrap();
        writer.finish().unwrap();
        Picture {
            png: png.into(),
            place: shows,
        }
    }

    #[test]
    fn only_what_a_person_would_notice_there_counts() {
        let before = picture(Place::default());
        let all = [place(10.0, 20.0, 200.0, 100.0)];
        let left = [place(10.0, 20.0, 50.0, 50.0)];
        let caret = picture(place(30.0, 40.0, 1.0, 16.0));
        let piece = picture(place(30.0, 40.0, 12.0, 12.0));
        let last = picture(place(200.0, 110.0, 10.0, 10.0));
        assert!(!differ(&before, &before, &all));
        assert!(!differ(&before, &caret, &all));
        assert!(differ(&before, &piece, &all) && differ(&before, &piece, &left));
        assert!(differ(&before, &last, &all) && !differ(&before, &last, &left));
        assert!(!differ(&before, &piece, &[]), "nobody looks there");
        let here = place(30.0, 40.0, 12.0, 12.0);
        assert!(!differ(&before, &with(here, 240), &all));
        assert!(differ(&before, &with(here, 200), &all));
    }

    #[test]
    fn if_nobody_can_say_it_is_different() {
        let before = picture(Place::default());
        let here = [place(20.0, 30.0, 10.0, 10.0)];
        let mut moved = before.clone();
        moved.place.x += 1.0;
        assert!(differ(&before, &moved, &here));
        let broken = Picture {
            png: b"no picture"[..].into(),
            ..before.clone()
        };
        assert!(differ(&before, &broken, &here));
        assert!(differ(
            &before,
            &picture(here[0]),
            &[place(f32::NAN, 0.0, 1.0, 1.0)]
        ));
    }
}
