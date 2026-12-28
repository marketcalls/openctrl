//! Paints over parts of a picture. The result is a new file with nothing but the pixels, because a picture file can carry texts
//! and a small copy of itself.

use crate::screen::Place;
use png::{BitDepth, ColorType, Compression, Decoder, Encoder, Limits, Transformations};
use std::io::Cursor;

/// More than several large displays together. A file of a few bytes can claim any size.
const MOST_PIXELS: u64 = 200_000_000;

/// `shows` is the part of the screen in the picture. Nothing if anything about it is not certain.
pub fn cover(png: &[u8], shows: Place, places: &[Place]) -> Option<Vec<u8>> {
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
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut pixels).ok()?;
    if (frame.width, frame.height, frame.bit_depth) != (width, height, BitDepth::Eight) {
        return None;
    }
    let black: &[u8] = match frame.color_type {
        ColorType::Grayscale => &[0],
        ColorType::GrayscaleAlpha => &[0, 255],
        ColorType::Rgb => &[0, 0, 0],
        ColorType::Rgba => &[0, 0, 0, 255],
        ColorType::Indexed => return None,
    };
    for place in places {
        let (left, right) = part(place.x, place.width, shows.x, shows.width, width)?;
        let (top, bottom) = part(place.y, place.height, shows.y, shows.height, height)?;
        for line in pixels
            .chunks_exact_mut(frame.line_size)
            .take(bottom)
            .skip(top)
        {
            for pixel in line.chunks_exact_mut(black.len()).take(right).skip(left) {
                pixel.copy_from_slice(black);
            }
        }
    }
    let mut covered = Vec::new();
    let mut encoder = Encoder::new(&mut covered, width, height);
    encoder.set_color(frame.color_type);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_compression(Compression::Fast);
    let mut writer = encoder.write_header().ok()?;
    writer
        .write_image_data(&pixels[..frame.buffer_size()])
        .ok()?;
    writer.finish().ok()?;
    Some(covered)
}

/// From points on the screen to whole pixels, always outwards. Nothing if one of the numbers makes no sense.
fn part(from: f32, length: f32, begin: f32, shown: f32, pixels: u32) -> Option<(usize, usize)> {
    let [from, length, begin, shown] = [from, length, begin, shown].map(f64::from);
    let scale = f64::from(pixels) / shown;
    let (one, other) = ((from - begin) * scale, (from + length - begin) * scale);
    let makes_sense = shown > 0.0 && scale.is_finite() && one.is_finite() && other.is_finite();
    // The conversion itself stops at zero and at the edge.
    let pixel = |place: f64| place.clamp(0.0, f64::from(pixels)) as usize;
    makes_sense.then(|| (pixel(one.min(other).floor()), pixel(one.max(other).ceil())))
}

#[cfg(test)]
mod tests {
    use crate::privacy::MaskedPicture;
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
        let mut decoder = Decoder::new(Cursor::new(masked.png()));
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
            assert!(!masked.png().windows(3).any(|part| part == b"Sam"));
        }
    }

    /// `cargo test --release -p openctrl-core covering_speed -- --ignored --nocapture`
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
        let (before, after) = (picture.png.len() / 1000, masked.png().len() / 1000);
        println!(
            "{width}x{height}, 50 places: {:?}, {before} KB became {after} KB",
            begin.elapsed()
        );
    }
}
