//! How large a video is, and how a picture of another size gets into it.

use super::{Format, Picture, Trouble};

/// So many pixels every encoder takes, in the hardware too. It is the limit of the format at level 5.1.
const MOST_PIXELS: u64 = 4096 * 2304;
const LONGEST_SIDE: u32 = 4096;
/// Nobody needs a smaller video, and no encoder was tried with one.
const SHORTEST_SIDE: u32 = 64;

/// The size that a video of something so large can have: the same shape, not too large, and only even numbers. Whoever takes the
/// pictures asks the system for this size, because making each one smaller takes too long here.
pub fn fitting(width: u32, height: u32) -> (u32, u32) {
    let (wide, high) = (f64::from(width.max(1)), f64::from(height.max(1)));
    let by_side = f64::from(LONGEST_SIDE) / wide.max(high);
    let by_pixels = (MOST_PIXELS as f64 / (wide * high)).sqrt();
    let smaller = by_side.min(by_pixels).min(1.0);
    // Downwards if it had to become smaller, or it would be too large again.
    let side = |pixels: f64| match smaller < 1.0 {
        true => (((pixels * smaller) as u32) / 2 * 2).max(SHORTEST_SIDE),
        false => even(pixels as u32),
    };
    (side(wide), side(high))
}

fn even(pixels: u32) -> u32 {
    pixels.next_multiple_of(2).max(SHORTEST_SIDE)
}

/// The size of the pictures in the file. Two pixels share a color there, so a picture with an odd width gets one column more.
pub(super) fn encoded(format: &Format) -> Result<(u32, u32), Trouble> {
    let (width, height) = (format.width, format.height);
    if width == 0 || height == 0 {
        return Err(Trouble::Empty);
    }
    let most = LONGEST_SIDE;
    if width > most || height > most || u64::from(width) * u64::from(height) > MOST_PIXELS {
        return Err(Trouble::TooLarge);
    }
    Ok((even(width), even(height)))
}

/// Enough that small letters stay sharp. What does not move needs much less, and the encoder knows that.
pub(super) fn bits_a_second(width: u32, height: u32, rate: u32) -> u32 {
    let pixels = u64::from(width) * u64::from(height) * u64::from(rate.clamp(1, 120));
    (pixels / 9).clamp(1_000_000, 40_000_000) as u32
}

impl Picture {
    /// Whether there are as many bytes as the size says.
    pub(super) fn is_whole(&self) -> bool {
        let bytes = u64::from(self.width) * u64::from(self.height) * 4;
        bytes > 0 && self.pixels.len() as u64 == bytes
    }
}

const BLACK: [u8; 4] = [0, 0, 0, 255];

/// Copies a picture into a place with this size, where a row takes `line` bytes. It lies in the top left corner. One missing column
/// or row repeats the last one, and everything else that is missing is black.
pub(super) fn lay(
    picture: &Picture,
    (width, height): (usize, usize),
    line: usize,
    into: &mut [u8],
) {
    let own_width = picture.width as usize;
    let own_line = own_width * 4;
    if own_line == 0 || line < width * 4 {
        return;
    }
    let taken = own_width.min(width) * 4;
    let rows = picture.pixels.chunks_exact(own_line);
    let repeat = match height == picture.height as usize + 1 {
        true => rows.clone().next_back(),
        false => None,
    };
    let mut rows = rows.chain(repeat);
    for target in into.chunks_mut(line).take(height) {
        let Some(target) = target.get_mut(..width * 4) else {
            return; // the last row may be shorter than `line`, but never than the picture
        };
        let Some(row) = rows.next() else {
            target.as_chunks_mut().0.fill(BLACK);
            continue;
        };
        target[..taken].copy_from_slice(&row[..taken]);
        let missing = target[taken..].as_chunks_mut().0;
        match missing.len() {
            1 => missing[0].copy_from_slice(&row[own_line - 4..]),
            _ => missing.fill(BLACK),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::Pace;
    use std::time::Duration;

    fn format(width: u32, height: u32) -> Format {
        Format {
            width,
            height,
            rate: 30,
            sounds: Vec::new(),
            pace: Pace::Live,
        }
    }

    #[test]
    fn a_usual_size_stays_and_only_becomes_even() {
        assert_eq!(fitting(1920, 1080), (1920, 1080));
        assert_eq!(fitting(1921, 1079), (1922, 1080));
        assert_eq!(fitting(4096, 2304), (4096, 2304));
        assert_eq!(fitting(1, 0), (64, 64));
    }

    #[test]
    fn what_is_too_large_becomes_smaller_and_keeps_its_shape() {
        let all = [
            (5120, 2880),
            (2880, 5120),
            (6016, 3384),
            (7680, 2160),
            (4097, 4097),
            (100_000, 10),
            (u32::MAX, u32::MAX),
        ];
        for (width, height) in all {
            let (new_width, new_height) = fitting(width, height);
            assert!(encoded(&format(new_width, new_height)).is_ok(), "{width}");
            assert_eq!((new_width % 2, new_height % 2), (0, 0));
            if width.max(height) < 8_000 {
                let before = f64::from(width) / f64::from(height);
                let after = f64::from(new_width) / f64::from(new_height);
                assert!((before - after).abs() / before < 0.01, "{width}x{height}");
            }
        }
    }

    #[test]
    fn a_size_that_no_video_has_is_refused() {
        assert_eq!(encoded(&format(0, 100)), Err(Trouble::Empty));
        assert_eq!(encoded(&format(5120, 2880)), Err(Trouble::TooLarge));
        assert_eq!(encoded(&format(u32::MAX, u32::MAX)), Err(Trouble::TooLarge));
        assert_eq!(encoded(&format(101, 33)), Ok((102, 64)));
    }

    #[test]
    fn a_video_gets_neither_too_few_bits_nor_endless_ones() {
        assert_eq!(bits_a_second(64, 64, 0), 1_000_000);
        assert_eq!(bits_a_second(1920, 1080, 30), 6_912_000);
        assert_eq!(bits_a_second(4096, 2304, u32::MAX), 40_000_000);
    }

    fn picture(width: u32, height: u32) -> Picture {
        let pixel = |index: u32| [index as u8, (index >> 8) as u8, 7, 255];
        Picture {
            time: Duration::ZERO,
            width,
            height,
            pixels: (0..width * height).flat_map(pixel).collect(),
        }
    }

    fn at(into: &[u8], line: usize, x: usize, y: usize) -> u8 {
        into[y * line + x * 4]
    }

    #[test]
    fn an_odd_picture_repeats_its_last_column_and_row() {
        let line = 4 * 4 + 12;
        let mut into = vec![99; line * 4];
        lay(&picture(3, 3), (4, 4), line, &mut into);
        assert_eq!(at(&into, line, 0, 0), 0);
        assert_eq!([at(&into, line, 2, 1), at(&into, line, 3, 1)], [5, 5]);
        assert_eq!([at(&into, line, 1, 3), at(&into, line, 3, 3)], [7, 8]);
        assert_eq!(into[16], 99, "what lies between two rows is not ours");
    }

    #[test]
    fn a_picture_of_another_size_is_cut_or_gets_black_around_it() {
        let mut into = vec![99; 8 * 4 * 8];
        lay(&picture(3, 3), (8, 8), 32, &mut into);
        assert_eq!(into[3 * 4..3 * 4 + 4], BLACK);
        assert_eq!(into[7 * 32..7 * 32 + 4], BLACK);
        assert_eq!(at(&into, 32, 2, 2), 8);
        let mut into = vec![99; 2 * 4 * 2];
        lay(&picture(5, 5), (2, 2), 8, &mut into);
        assert_eq!([at(&into, 8, 0, 1), at(&into, 8, 1, 1)], [5, 6]);
        // Without room nothing happens, and nothing breaks.
        lay(&picture(5, 5), (2, 2), 4, &mut into);
        lay(&picture(5, 5), (2, 2), 8, &mut []);
    }

    #[test]
    fn a_picture_with_too_few_bytes_is_noticed() {
        assert!(picture(4, 2).is_whole());
        let mut short = picture(4, 2);
        short.pixels.pop();
        assert!(!short.is_whole());
        assert!(!picture(0, 2).is_whole());
    }
}
