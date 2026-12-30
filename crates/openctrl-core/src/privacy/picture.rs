//! Paints over parts of a picture. The result is a new file with nothing but the pixels, because a picture file can carry texts
//! and a small copy of itself.

use super::{MaskedPicture, PictureKind};
use crate::pixels::{Pixels, part};
use crate::screen::Place;
use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageEncoder, ImageFormat};
use png::{BitDepth, ColorType, Compression, Encoder};
use std::borrow::Cow;

/// `shows` is the part of the screen in the picture. Nothing if anything about it is not certain.
pub fn cover(png: &[u8], shows: Place, places: &[Place]) -> Option<MaskedPicture> {
    let Pixels {
        width,
        height,
        color,
        line,
        mut bytes,
    } = Pixels::read(png)?;
    let black: &[u8] = match color {
        ColorType::Grayscale => &[0],
        ColorType::GrayscaleAlpha => &[0, 255],
        ColorType::Rgb => &[0, 0, 0],
        ColorType::Rgba => &[0, 0, 0, 255],
        ColorType::Indexed => return None,
    };
    for place in places {
        let (left, right) = part(place.x, place.width, shows.x, shows.width, width)?;
        let (top, bottom) = part(place.y, place.height, shows.y, shows.height, height)?;
        for line in bytes.chunks_exact_mut(line).take(bottom).skip(top) {
            for pixel in line.chunks_exact_mut(black.len()).take(right).skip(left) {
                pixel.copy_from_slice(black);
            }
        }
    }
    let mut covered = Vec::new();
    let mut encoder = Encoder::new(&mut covered, width, height);
    encoder.set_color(color);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_compression(Compression::Fast);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&bytes).ok()?;
    writer.finish().ok()?;
    let size = (width, height);
    let photo = (covered.len() > LARGE).then(|| photo(&bytes, color, size));
    let photo = photo.flatten().filter(|it| it.len() < covered.len() / 2);
    let (file, kind) = match photo {
        Some(photo) => (photo, PictureKind::Jpeg),
        None => (covered, PictureKind::Png),
    };
    Some(MaskedPicture { file, kind, size })
}

/// See `MaskedPicture::part`.
pub fn cut_out(picture: &MaskedPicture, from: (f32, f32), to: (f32, f32)) -> Option<Vec<u8>> {
    let (width, height) = picture.size;
    let (samples, bytes) = match picture.kind {
        PictureKind::Png => {
            let read = Pixels::read(&picture.file)?;
            (read.color.samples(), read.bytes)
        }
        PictureKind::Jpeg => {
            let photo =
                image::load_from_memory_with_format(&picture.file, ImageFormat::Jpeg).ok()?;
            (3, photo.into_rgb8().into_raw())
        }
    };
    let color = match samples {
        1 => ColorType::Grayscale,
        2 => ColorType::GrayscaleAlpha,
        3 => ColorType::Rgb,
        _ => ColorType::Rgba,
    };
    let across = |one: f32, other: f32, most: u32| {
        let is_known = one.is_finite() && other.is_finite();
        let pixel = |it: f32| it.clamp(0.0, most as f32) as usize;
        let (begin, end) = (pixel(one.min(other).floor()), pixel(one.max(other).ceil()));
        (is_known && begin < end).then_some(begin..end)
    };
    let columns = across(from.0, to.0, width)?;
    let rows = across(from.1, to.1, height)?;
    let (wide, high) = (columns.len(), rows.len());
    let lines = bytes.chunks_exact(width as usize * samples);
    let part = lines.take(rows.end).skip(rows.start);
    let part = part.flat_map(|line| &line[columns.start * samples..columns.end * samples]);
    let part: Vec<u8> = part.copied().collect();
    let mut file = Vec::new();
    let mut encoder = Encoder::new(&mut file, wide.try_into().ok()?, high.try_into().ok()?);
    encoder.set_color(color);
    encoder.set_depth(BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&part).ok()?;
    writer.finish().ok()?;
    Some(file)
}

/// Bytes of a file. Smaller ones are on their way in a moment, and most windows with text are.
const LARGE: usize = 500_000;

/// The same with colors that are only nearly right, which nobody sees in a photo. It is made of the pixels that are covered
/// already, so nothing private is left in it.
fn photo(bytes: &[u8], color: ColorType, (width, height): (u32, u32)) -> Option<Vec<u8>> {
    const QUALITY: u8 = 90;
    let samples = color.samples();
    let has_alpha = samples.is_multiple_of(2);
    let kind = match samples {
        1 | 2 => ExtendedColorType::L8,
        _ => ExtendedColorType::Rgb8,
    };
    // Such a file knows nothing that one can see through.
    let on_white = |pixel: &[u8]| {
        let (colors, alpha) = pixel.split_at(samples - 1);
        let alpha = u32::from(alpha[0]);
        let mix = |it: &u8| ((u32::from(*it) * alpha + 255 * (255 - alpha)) / 255) as u8;
        colors.iter().map(mix).collect::<Vec<_>>()
    };
    let bytes = match has_alpha {
        true => Cow::Owned(bytes.chunks_exact(samples).flat_map(on_white).collect()),
        false => Cow::Borrowed(bytes),
    };
    let mut file = Vec::new();
    let encoder = JpegEncoder::new_with_quality(&mut file, QUALITY);
    encoder.write_image(&bytes, width, height, kind).ok()?;
    Some(file)
}

#[cfg(test)]
mod tests {
    use crate::privacy::{MaskedPicture, PictureKind};
    use crate::screen::{Picture, Place};
    use png::{BitDepth, ColorType, Decoder, Encoder, Transformations};
    use std::io::Cursor;

    const GREY: u8 = 200;

    fn place(x: f32, y: f32, width: f32, height: f32) -> Place {
        Place {
            x,
            y,
            width,
            height,
        }
    }

    fn file(width: u32, height: u32, color: ColorType, depth: BitDepth, data: &[u8]) -> Vec<u8> {
        let mut png = Vec::new();
        let mut encoder = Encoder::new(&mut png, width, height);
        encoder.set_color(color);
        encoder.set_depth(depth);
        if color == ColorType::Indexed {
            encoder.set_palette(vec![GREY; 6]);
            encoder.set_trns(vec![0, 0]);
        }
        encoder
            .add_text_chunk("Title".into(), "typed by Sam".into())
            .unwrap();
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(data).unwrap();
        writer.finish().unwrap();
        png
    }

    /// 8 by 6 pixels that show 4 by 3 points, at the top left of the screen.
    fn picture() -> Picture {
        Picture {
            png: file(8, 6, ColorType::Rgb, BitDepth::Eight, &[GREY; 8 * 6 * 3]).into(),
            place: place(0.0, 0.0, 4.0, 3.0),
        }
    }

    /// One line of text for every line of pixels: # is opaque black, . is as before.
    fn seen(masked: &MaskedPicture) -> Vec<String> {
        let mut decoder = Decoder::new(Cursor::new(masked.file()));
        decoder.set_transformations(Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut pixels).unwrap();
        let samples = frame.color_type.samples();
        let has_alpha = samples % 2 == 0;
        let lines = pixels.chunks(frame.line_size).map(|line| {
            let pixels = line.chunks(samples).map(|pixel| {
                let (color, alpha) = pixel.split_at(samples - usize::from(has_alpha));
                match (color.iter().all(|c| *c == 0), alpha) {
                    (true, [] | [255]) => '#',
                    _ if color.iter().all(|c| *c == GREY) => '.',
                    _ => '?',
                }
            });
            pixels.collect()
        });
        lines.collect()
    }

    #[test]
    fn a_place_is_opaque_and_the_rest_is_unchanged_with_two_pixels_per_point() {
        let masked = MaskedPicture::cover(&picture(), &[place(1.0, 1.0, 2.0, 1.0)]).unwrap();
        assert_eq!(
            seen(&masked),
            [
                "........", "........", "..####..", "..####..", "........", "........"
            ]
        );
    }

    #[test]
    fn half_a_pixel_is_covered_as_a_whole_one() {
        let masked = MaskedPicture::cover(&picture(), &[place(1.2, 1.2, 0.4, 0.4)]).unwrap();
        assert_eq!(
            seen(&masked),
            [
                "........", "........", "..##....", "..##....", "........", "........"
            ]
        );
    }

    #[test]
    fn a_place_may_lie_partly_or_completely_outside() {
        let places = [
            place(-5.0, -5.0, 6.0, 5.5),
            place(3.5, 2.5, 100.0, 1e30),
            place(50.0, 0.0, 5.0, 5.0),
        ];
        let masked = MaskedPicture::cover(&picture(), &places).unwrap();
        assert_eq!(
            seen(&masked),
            [
                "##......", "........", "........", "........", "........", ".......#"
            ]
        );
    }

    #[test]
    fn a_window_on_a_second_display_has_its_own_corner() {
        let mut picture = picture();
        picture.place = place(-100.0, 50.0, 4.0, 3.0);
        let masked = MaskedPicture::cover(&picture, &[place(-99.0, 52.0, 1.0, 1.0)]).unwrap();
        assert_eq!(
            seen(&masked),
            [
                "........", "........", "........", "........", "..##....", "..##...."
            ]
        );
    }

    #[test]
    fn a_place_that_makes_no_sense_gives_no_picture() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for number in 0..4 {
                let mut numbers = [1.0; 4];
                numbers[number] = bad;
                let [x, y, width, height] = numbers;
                assert_eq!(
                    MaskedPicture::cover(&picture(), &[place(x, y, width, height)]),
                    None
                );
            }
        }
        let mut picture = picture();
        picture.place.width = 0.0;
        assert_eq!(
            MaskedPicture::cover(&picture, &[place(1.0, 1.0, 1.0, 1.0)]),
            None
        );
    }

    #[test]
    fn a_picture_that_cannot_be_read_is_never_passed_on() {
        let whole = picture();
        let mut broken: Vec<Vec<u8>> = vec![Vec::new(), b"no picture".to_vec()];
        let data = whole
            .png
            .windows(4)
            .position(|name| name == b"IDAT")
            .unwrap();
        broken.push(whole.png[..data + 8].to_vec());
        let mut changed = whole.png.to_vec();
        changed[data + 8] ^= 0xff;
        broken.push(changed);
        // It claims to be a million pixels wide and high.
        let mut huge = whole.png.to_vec();
        huge[16..24].copy_from_slice(&[0, 15, 66, 64, 0, 15, 66, 64]);
        broken.push(huge);
        for png in broken {
            let picture = Picture {
                png: png.into(),
                place: whole.place,
            };
            assert_eq!(MaskedPicture::cover(&picture, &[]), None);
        }
    }

    #[test]
    fn every_kind_of_picture_is_covered_and_loses_its_texts() {
        use {BitDepth as Bits, ColorType as Color};
        for (color, depth, data) in [
            (Color::Grayscale, Bits::Eight, vec![GREY; 4]),
            (Color::GrayscaleAlpha, Bits::Eight, vec![GREY; 8]),
            (Color::Rgba, Bits::Eight, vec![GREY; 16]),
            (Color::Rgba, Bits::Sixteen, vec![GREY; 32]),
            (Color::Rgb, Bits::Sixteen, vec![GREY; 24]),
            (Color::Indexed, Bits::One, vec![0b0100_0000; 2]),
        ] {
            let picture = Picture {
                png: file(2, 2, color, depth, &data).into(),
                place: place(0.0, 0.0, 2.0, 2.0),
            };
            assert!(picture.png.windows(3).any(|part| part == b"Sam"));
            let masked = MaskedPicture::cover(&picture, &[place(0.0, 0.0, 1.0, 1.0)]).unwrap();
            assert_eq!(seen(&masked), ["#.", ".."], "{color:?} {depth:?}");
            assert!(!masked.file().windows(3).any(|part| part == b"Sam"));
        }
    }

    /// `cargo test --release -p openctrl-core covering_speed -- --ignored --nocapture`
    /// Colors that change a little from one pixel to the next, as in a photo.
    fn photo(side: u32, color: ColorType) -> Picture {
        let mut number = 1_u32;
        let mut data = Vec::new();
        for index in 0..side * side {
            number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let (x, y, grain) = (index % side, index / side, number >> 28);
            let colors = [90 + x * 90 / side, 80 + y * 90 / side, 120].map(|it| (it + grain) as u8);
            data.extend(&colors[..if color.samples() < 3 { 1 } else { 3 }]);
            if color.samples() % 2 == 0 {
                data.push(if x < side / 2 { 0 } else { 255 });
            }
        }
        Picture {
            png: file(side, side, color, BitDepth::Eight, &data).into(),
            place: place(0.0, 0.0, 100.0, 100.0),
        }
    }

    fn opened(masked: &MaskedPicture) -> image::RgbImage {
        assert_eq!(masked.kind(), PictureKind::Jpeg);
        let format = image::ImageFormat::Jpeg;
        let picture = image::load_from_memory_with_format(masked.file(), format).unwrap();
        picture.to_rgb8()
    }

    #[test]
    fn a_large_photo_becomes_a_small_file_and_what_is_covered_stays_black() {
        for color in [ColorType::Rgb, ColorType::Grayscale] {
            let side = if color == ColorType::Rgb { 640 } else { 1400 };
            let picture = photo(side, color);
            let masked = MaskedPicture::cover(&picture, &[place(50.0, 50.0, 25.0, 25.0)]).unwrap();
            assert!(masked.file().len() < picture.png.len() / 2, "{color:?}");
            assert_eq!(masked.size(), (side, side));
            let after = opened(&masked);
            assert_eq!(after.dimensions(), (side, side));
            let (from, to) = (side / 2, side * 3 / 4);
            // Right at the edge, a little of what is beside it may shine through, and that is not private.
            for (x, y) in [
                (from + 8, from + 8),
                (to - 9, to - 9),
                (from + 80, from + 40),
            ] {
                assert!(after.get_pixel(x, y).0.iter().all(|it| *it < 8), "{x} {y}");
            }
            let green = after.get_pixel(side / 4, side / 4).0[1];
            assert!((90..125).contains(&green), "{color:?} {green}");
        }
    }

    /// Such a file knows nothing that one can see through. What is under it may be anything, so it must not come out.
    #[test]
    fn a_part_of_a_large_photo_is_cut_out_without_what_is_covered() {
        let photo = photo(800, ColorType::Rgb);
        let shows = photo.place;
        let half = place(shows.x, shows.y, shows.width / 2.0, shows.height);
        let masked = MaskedPicture::cover(&photo, &[half]).unwrap();
        assert_eq!(masked.kind(), PictureKind::Jpeg);
        let part = |from, to| crate::pixels::Pixels::read(&masked.part(from, to)?);
        let covered = part((0.0, 0.0), (300.0, 20.0)).unwrap();
        assert_eq!((covered.width, covered.height), (300, 20));
        assert!(covered.bytes.iter().all(|it| *it < 30));
        let rest = part((500.0, 0.0), (800.0, 20.0)).unwrap();
        assert!(rest.bytes.iter().any(|it| *it > 100));
        // What goes over the edge ends there, and between nothing there is nothing.
        let edge = part((790.0, 790.0), (900.0, 900.0)).unwrap();
        assert_eq!((edge.width, edge.height), (10, 10));
        assert!(part((900.0, 0.0), (950.0, 20.0)).is_none());
        assert!(part((5.0, 5.0), (5.0, 9.0)).is_none());
        assert!(part((f32::NAN, 0.0), (20.0, 20.0)).is_none());
    }

    #[test]
    fn what_could_be_seen_through_becomes_white() {
        let masked = MaskedPicture::cover(&photo(640, ColorType::Rgba), &[]).unwrap();
        let after = opened(&masked);
        assert!(after.get_pixel(100, 300).0.iter().all(|it| *it > 247));
        assert!(after.get_pixel(500, 300).0[2] < 145);
    }

    #[test]
    fn only_a_large_picture_that_gets_much_smaller_loses_its_exact_pixels() {
        // Small enough as it is.
        let small = MaskedPicture::cover(&photo(300, ColorType::Rgb), &[]).unwrap();
        assert_eq!((small.kind(), small.size()), (PictureKind::Png, (300, 300)));
        // Sharp letters all over it. They would get a shadow and save little.
        let (width, height) = (1200, 1000);
        let mut number = 1_u32;
        let pixels = (0..width * height).map(|_| {
            number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (number >> 24) as u8
        });
        let pixels: Vec<u8> = pixels.collect();
        let sharp = Picture {
            png: file(
                width,
                height,
                ColorType::Grayscale,
                BitDepth::Eight,
                &pixels,
            )
            .into(),
            place: place(0.0, 0.0, 100.0, 100.0),
        };
        let masked = MaskedPicture::cover(&sharp, &[]).unwrap();
        assert!(masked.file().len() > 500_000);
        assert_eq!(
            (masked.kind(), masked.size()),
            (PictureKind::Png, (width, height))
        );
    }

    #[test]
    #[ignore = "prints the speed, useful only in a release build"]
    fn covering_speed() {
        let (width, height) = (2880_u32, 1800_u32);
        // Lines of letters on a plain background, about as hard to compress as a page of text.
        let mut data = vec![250_u8; (width * height * 4) as usize];
        let mut number = 1_u32;
        for (index, pixel) in data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if index / width as usize % 32 < 18 && number >> 30 == 0 {
                pixel.copy_from_slice(&[(number >> 20) as u8, 40, 40, 255]);
            }
        }
        let picture = Picture {
            png: file(width, height, ColorType::Rgba, BitDepth::Eight, &data).into(),
            place: place(0.0, 0.0, 1440.0, 900.0),
        };
        let places: Vec<_> = (0..50)
            .map(|line| place(100.0, line as f32 * 16.0, 300.0, 12.0))
            .collect();
        let begin = std::time::Instant::now();
        let masked = MaskedPicture::cover(&picture, &places).unwrap();
        let (before, after) = (picture.png.len() / 1000, masked.file().len() / 1000);
        println!(
            "{width}x{height}, 50 places: {:?}, {before} KB became {after} KB",
            begin.elapsed()
        );
    }
}
