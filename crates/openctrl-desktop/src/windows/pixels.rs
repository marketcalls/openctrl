//! Pictures as numbers: smaller, as a file, and whether a part of the screen still looks as it did.

use super::points::Area;
use openctrl_core::screen::Place;
use png::{BitDepth, ColorType, Compression, Decoder, Encoder, Limits, Transformations, Unit};
use std::io::Cursor;
use std::ops::Range;

/// More than several large displays together. A file of a few bytes can claim any size.
const MOST: usize = 200_000_000;

/// Four bytes for each: blue, green, red and one that is not used. Line after line, without anything in between.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub width: usize,
    pub height: usize,
    pub bytes: Vec<u8>,
}

/// Whether the area around this pixel is the same in both, except for small things such as a blinking caret.
pub fn same_around(before: &Pixels, now: &Pixels, x: usize, y: usize, reach: usize) -> bool {
    let size = (before.width, before.height);
    if size != (now.width, now.height) || x >= size.0 || y >= size.1 {
        return false;
    }
    let (mut all, mut changed) = (0, 0);
    for row in y.saturating_sub(reach)..(y + reach + 1).min(size.1) {
        for column in x.saturating_sub(reach)..(x + reach + 1).min(size.0) {
            let (Some(a), Some(b)) = (before.at(column, row), now.at(column, row)) else {
                return false;
            };
            all += 1;
            changed += usize::from((0..3).any(|it| a[it].abs_diff(b[it]) > 24));
        }
    }
    changed * 50 <= all
}

impl Pixels {
    pub fn new(width: usize, height: usize, bytes: Vec<u8>) -> Option<Pixels> {
        let fits = width
            .checked_mul(height)
            .filter(|it| (1..=MOST).contains(it))?
            * 4;
        (bytes.len() == fits).then_some(Pixels {
            width,
            height,
            bytes,
        })
    }

    fn at(&self, x: usize, y: usize) -> Option<&[u8]> {
        let start = (y * self.width + x) * 4;
        self.bytes.get(start..start + 4)
    }

    /// All of it has one color. Some apps leave their window empty when somebody takes a picture of it.
    pub fn is_blank(&self) -> bool {
        let (all, _) = self.bytes.as_chunks::<4>();
        all.iter().all(|it| it[..3] == all[0][..3])
    }

    /// Puts another picture on top of this one. `left` and `top` can lie outside.
    pub fn cover_with(&mut self, other: &Pixels, left: i32, top: i32) {
        let start = |side: i32| usize::try_from(side.max(0)).unwrap_or(0);
        let skipped = |side: i32| usize::try_from(side.min(0).unsigned_abs()).unwrap_or(0);
        let (x, skip) = (start(left), skipped(left));
        let shown = other.width.saturating_sub(skip);
        let count = shown.min(self.width.saturating_sub(x));
        if count == 0 {
            return;
        }
        let rows = (skipped(top)..other.height).zip(start(top)..self.height);
        for (from, to) in rows {
            let from = (from * other.width + skip) * 4;
            let to = (to * self.width + x) * 4;
            self.bytes[to..to + count * 4].copy_from_slice(&other.bytes[from..from + count * 4]);
        }
    }

    /// The bytes of each line of this part, which can lie outside.
    fn lines(&self, part: Area) -> impl Iterator<Item = Range<usize>> + use<> {
        let side = |it: i32, most: usize| usize::try_from(it).unwrap_or(0).min(most);
        let width = self.width;
        let (left, right) = (side(part.left, width), side(part.right, width));
        let rows = side(part.top, self.height)..side(part.bottom, self.height);
        rows.map(move |row| (row * width + left) * 4..(row * width + right.max(left)) * 4)
    }

    /// One color on this part, which can lie outside.
    pub fn paint(&mut self, part: Area, color: [u8; 4]) {
        for line in self.lines(part) {
            self.bytes[line].as_chunks_mut::<4>().0.fill(color);
        }
    }

    /// Red, green, blue, and how much it covers: all in these parts, and nothing where there is no display and no window.
    pub fn to_rgba(&self, parts: &[Area]) -> Vec<u8> {
        let mut rgba = vec![0; self.bytes.len()];
        for line in parts.iter().flat_map(|it| self.lines(*it)) {
            let from = self.bytes[line.clone()].as_chunks::<4>().0;
            let to = rgba[line].as_chunks_mut::<4>().0;
            for ([blue, green, red, _], to) in from.iter().zip(to) {
                *to = [*red, *green, *blue, 255];
            }
        }
        rgba
    }

    /// Smaller, so that its longest side has at most this many pixels. Each new one is the middle of those it stands for.
    pub fn at_most(self, longest: usize) -> Pixels {
        let side = self.width.max(self.height);
        if side <= longest {
            return self;
        }
        let smaller = |it: usize| (it * longest / side).max(1);
        let (width, height) = (smaller(self.width), smaller(self.height));
        let mut bytes = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            let rows = y * self.height / height..(y + 1) * self.height / height;
            for x in 0..width {
                let columns = x * self.width / width..(x + 1) * self.width / width;
                let mut sum = [0_usize; 3];
                for row in rows.clone() {
                    let line = row * self.width;
                    let part = &self.bytes[(line + columns.start) * 4..(line + columns.end) * 4];
                    for pixel in part.as_chunks::<4>().0 {
                        for (sum, color) in sum.iter_mut().zip(pixel) {
                            *sum += usize::from(*color);
                        }
                    }
                }
                let count = rows.len() * columns.len();
                bytes.extend(sum.map(|it| (it / count) as u8));
                bytes.push(255);
            }
        }
        Pixels {
            width,
            height,
            bytes,
        }
    }

    /// Twice as large, with soft edges. Letters of a few pixels are easier to recognize then.
    pub fn doubled(&self) -> Option<Pixels> {
        let (width, height) = (self.width * 2, self.height * 2);
        width.checked_mul(height).filter(|it| *it <= MOST)?;
        // The nearest one, and its neighbor on the side to which the new pixel leans.
        let near = |it: usize, size: usize| {
            let nearest = it / 2;
            let other = if it % 2 == 0 {
                nearest.saturating_sub(1)
            } else {
                (nearest + 1).min(size - 1)
            };
            (nearest, other)
        };
        let mut bytes = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            let (row, other_row) = near(y, self.height);
            for x in 0..width {
                let (column, other_column) = near(x, self.width);
                let (a, b) = (self.at(column, row)?, self.at(other_column, row)?);
                let (c, d) = (
                    self.at(column, other_row)?,
                    self.at(other_column, other_row)?,
                );
                let mix = |it: usize| {
                    let [a, b, c, d] = [a, b, c, d].map(|pixel| u16::from(pixel[it]));
                    ((9 * a + 3 * b + 3 * c + d + 8) / 16) as u8
                };
                bytes.extend([mix(0), mix(1), mix(2), 255]);
            }
        }
        Pixels::new(width, height, bytes)
    }

    /// Where something in this picture is on the screen, if the picture shows this part of it. Left, top, width and height.
    pub fn place(&self, [left, top, width, height]: [f32; 4], shows: Place) -> Place {
        let across = shows.width / self.width as f32;
        let down = shows.height / self.height as f32;
        Place {
            x: shows.x + left * across,
            y: shows.y + top * down,
            width: width * across,
            height: height * down,
        }
    }

    /// Larger, each pixel several times.
    pub fn stretched(&self, width: usize, height: usize) -> Option<Pixels> {
        let count = width.checked_mul(height).filter(|it| *it <= MOST)?;
        let mut bytes = Vec::with_capacity(count * 4);
        for y in 0..height {
            for x in 0..width {
                bytes.extend(self.at(x * self.width / width, y * self.height / height)?);
            }
        }
        Pixels::new(width, height, bytes)
    }

    pub fn to_png(&self) -> Option<Vec<u8>> {
        let pixels = self.bytes.as_chunks::<4>().0.iter();
        let colors: Vec<u8> = pixels.flat_map(|it| [it[2], it[1], it[0]]).collect();
        let (width, height) = (u32::try_from(self.width), u32::try_from(self.height));
        let mut png = Vec::new();
        let mut encoder = Encoder::new(&mut png, width.ok()?, height.ok()?);
        encoder.set_color(ColorType::Rgb);
        encoder.set_depth(BitDepth::Eight);
        // Somebody waits for it, and the way to the AI is short compared with that.
        encoder.set_compression(Compression::Fast);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&colors).ok()?;
        writer.finish().ok()?;
        Some(png)
    }

    /// Nothing if anything about the file is not certain.
    pub fn from_png(png: &[u8]) -> Option<Pixels> {
        let (mut pixels, _) = Pixels::with_opacity(png)?;
        for pixel in pixels.bytes.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
        Some(pixels)
    }

    /// The same, but the fourth byte of each pixel says how much one sees of it. And how many pixels there are for each meter, across
    /// and down. Both are 0 if the file does not say so.
    pub fn with_opacity(png: &[u8]) -> Option<(Pixels, (u32, u32))> {
        let mut decoder = Decoder::new_with_limits(Cursor::new(png), Limits { bytes: 1 << 30 });
        decoder.set_transformations(Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().ok()?;
        let (width, height) = reader.info().size();
        let (width, height) = (width as usize, height as usize);
        if width.checked_mul(height)? > MOST {
            return None;
        }
        let density = reader.info().pixel_dims;
        let density = density.filter(|it| it.unit == Unit::Meter);
        let density = density.map_or((0, 0), |it| (it.xppu, it.yppu));
        let mut read = vec![0; reader.output_buffer_size()?];
        let frame = reader.next_frame(&mut read).ok()?;
        if frame.bit_depth != BitDepth::Eight {
            return None;
        }
        let samples = frame.color_type.samples();
        let mut bytes = Vec::with_capacity(width * height * 4);
        for pixel in read.get(..frame.buffer_size())?.chunks_exact(samples) {
            let [red, green, blue, opacity] = match *pixel {
                [grey] => [grey, grey, grey, 255],
                [grey, opacity] => [grey, grey, grey, opacity],
                [red, green, blue] => [red, green, blue, 255],
                [red, green, blue, opacity] => [red, green, blue, opacity],
                _ => return None,
            };
            bytes.extend([blue, green, red, opacity]);
        }
        Some((Pixels::new(width, height, bytes)?, density))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(width: usize, height: usize) -> Pixels {
        Pixels::new(width, height, vec![128; width * height * 4]).unwrap()
    }

    fn paint(pixels: &mut Pixels, x: usize, y: usize, width: usize, height: usize) {
        for row in y..y + height {
            let start = (row * pixels.width + x) * 4;
            pixels.bytes[start..start + width * 4].fill(0);
        }
    }

    #[test]
    fn a_doubled_picture_shows_the_same_at_the_same_place() {
        let mut small = grey(20, 10);
        paint(&mut small, 5, 2, 4, 4);
        let large = small.doubled().unwrap();
        assert_eq!((large.width, large.height), (40, 20));
        let color = |x, y| large.at(x, y).unwrap()[0];
        assert_eq!((color(14, 8), color(0, 0), color(39, 19)), (0, 128, 128));
        let edge = [9, 10].map(|x| color(x, 8));
        assert_eq!(edge, [96, 32], "soft, and in the middle of the old one");
        let shows = Place {
            x: 100.0,
            y: 50.0,
            width: 20.0,
            height: 10.0,
        };
        let place = large.place([10.0, 4.0, 8.0, 8.0], shows);
        assert_eq!((place.x, place.y, place.width), (105.0, 52.0, 4.0));
    }

    #[test]
    fn a_part_gets_one_color_also_if_it_lies_half_outside() {
        let area = |left, top, right, bottom| Area {
            left,
            top,
            right,
            bottom,
        };
        let mut picture = grey(4, 3);
        picture.paint(area(-5, 1, 2, 2), [1, 2, 3, 0]);
        picture.paint(area(3, 2, 99, i32::MAX), [4, 5, 6, 0]);
        // None of these has a pixel in it.
        for none in [
            area(4, 0, 9, 3),
            area(2, 2, 1, 3),
            area(i32::MIN, -9, 0, 0),
            area(0, 3, 4, 9),
        ] {
            picture.paint(none, [9; 4]);
            assert_eq!(picture.to_rgba(&[none]), vec![0; 4 * 3 * 4]);
        }
        let rgba = picture.to_rgba(&[area(0, 1, 1, 2), area(3, 0, 4, 3)]);
        let colors: Vec<_> = rgba.as_chunks::<4>().0.to_vec();
        let (none, grey) = ([0; 4], [128, 128, 128, 255]);
        assert_eq!(colors[..4], [none, none, none, grey]);
        assert_eq!(colors[4..8], [[3, 2, 1, 255], none, none, grey]);
        assert_eq!(colors[8..], [none, none, none, [6, 5, 4, 255]]);
    }

    #[test]
    fn a_new_button_under_the_point_is_noticed() {
        let before = grey(200, 200);
        let mut now = before.clone();
        assert!(same_around(&before, &now, 100, 100, 30));
        paint(&mut now, 90, 95, 40, 20);
        assert!(!same_around(&before, &now, 100, 100, 30));
        // The same change far away does not matter.
        assert!(same_around(&before, &now, 20, 20, 15));
    }

    #[test]
    fn a_blinking_caret_changes_nothing() {
        let before = grey(200, 200);
        let mut now = before.clone();
        paint(&mut now, 100, 92, 2, 16);
        assert!(same_around(&before, &now, 100, 100, 30));
    }

    #[test]
    fn a_window_of_another_size_or_a_point_outside_is_not_the_same() {
        let before = grey(200, 200);
        assert!(!same_around(&before, &grey(210, 200), 100, 100, 30));
        assert!(!same_around(&before, &before, 200, 100, 30));
        // At the edge there is less to compare, but it works.
        assert!(same_around(&before, &before, 199, 0, 30));
    }

    #[test]
    fn a_picture_comes_out_of_its_file_as_it_went_in() {
        let bytes: Vec<u8> = (0..5 * 3)
            .flat_map(|it| [it * 3, it * 5, it * 7, 255])
            .collect();
        let picture = Pixels::new(5, 3, bytes).unwrap();
        let png = picture.to_png().unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        assert_eq!(Pixels::from_png(&png), Some(picture));
        assert_eq!(Pixels::from_png(&png[..png.len() / 2]), None);
        assert_eq!(Pixels::from_png(b"no picture"), None);
    }

    #[test]
    fn a_smaller_picture_shows_all_of_it() {
        let mut large = grey(400, 100);
        paint(&mut large, 200, 0, 200, 100);
        let small = large.at_most(40);
        assert_eq!((small.width, small.height), (40, 10));
        assert_eq!(small.at(19, 9).unwrap()[..3], [128; 3]);
        assert_eq!(small.at(20, 0).unwrap()[..3], [0; 3]);
        // A long narrow one still has a line, and a small one stays as it is.
        assert_eq!(grey(1000, 2).at_most(10).height, 1);
        assert_eq!(grey(7, 7).at_most(10), grey(7, 7));
    }

    /// Privacy covers these places, so one that is off would leave a secret in the open.
    #[test]
    fn a_word_in_a_smaller_picture_is_found_on_the_screen() {
        let shows = Place {
            x: -100.0,
            y: 50.0,
            width: 800.0,
            height: 400.0,
        };
        let wanted = Place {
            x: 100.0,
            y: 150.0,
            width: 40.0,
            height: 20.0,
        };
        assert_eq!(
            grey(400, 200).place([100.0, 50.0, 20.0, 10.0], shows),
            wanted
        );
        assert_eq!(
            grey(1600, 800).place([400.0, 200.0, 80.0, 40.0], shows),
            wanted
        );
    }

    #[test]
    fn a_stretched_picture_shows_everything_at_the_same_part_of_it() {
        let mut small = grey(20, 10);
        paint(&mut small, 10, 0, 10, 10);
        let large = small.stretched(30, 15).unwrap();
        assert_eq!((large.width, large.height), (30, 15));
        assert_eq!(large.at(14, 14).unwrap()[0], 128);
        assert_eq!(large.at(15, 0).unwrap()[0], 0);
        assert_eq!(small.stretched(0, 5), None);
    }

    #[test]
    fn a_menu_is_put_where_it_belongs_also_when_it_hangs_over_the_edge() {
        let mut window = grey(10, 10);
        let mut menu = grey(4, 4);
        paint(&mut menu, 0, 0, 4, 4);
        window.cover_with(&menu, 8, 8);
        window.cover_with(&menu, -3, -3);
        let is_black = |x, y| window.at(x, y).unwrap()[0] == 0;
        assert!(is_black(0, 0) && is_black(9, 9) && is_black(8, 8));
        assert!(!is_black(1, 1) && !is_black(7, 7) && !is_black(9, 0));
        let before = window.clone();
        window.cover_with(&menu, 100, 100);
        window.cover_with(&menu, -100, 0);
        assert_eq!(window, before);
    }

    #[test]
    fn an_empty_picture_is_noticed() {
        let mut picture = grey(20, 20);
        assert!(picture.is_blank());
        paint(&mut picture, 3, 3, 1, 1);
        assert!(!picture.is_blank());
        assert_eq!(Pixels::new(0, 5, Vec::new()), None);
        assert_eq!(Pixels::new(5, 5, vec![0; 99]), None);
    }
}
