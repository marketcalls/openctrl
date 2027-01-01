//! Makes a moving GIF out of finished pictures.
//!
//! Such a file knows nothing about what a picture has in common with the one before, so it becomes large quickly. Three things keep it
//! small: only the part that changed is written, pixels that stay the same are passed over in it, and differences that only come from
//! the video before it are none. Every picture gets colors of its own if those that are there already do not look right.

use super::colors::{BLACK, Counted, Table, bin};
use ::gif::{DisposalMethod, Encoder, EncodingError, Frame, Repeat};
use std::io::{self, Write};
use std::ops::Range;
use std::time::Duration;

/// Each of the three colors may differ by so much from what was written there, because a video changes still pictures a little by
/// itself.
const SAME: u8 = 7;
/// If more than one in so many pixels changes, something moves. Then only this is the same, or there would be a shadow of what was there
/// before.
const MOVES: usize = 200;
const SAME_IF_IT_MOVES: u8 = 2;
/// In hundredths of a second. Most apps take less for a mistake, and show such a picture for a tenth of a second.
const SHORTEST: u64 = 2;
/// No side can be longer, because the file has only two bytes for it.
pub const LONGEST_SIDE: u32 = 65_535;

/// The file while it is written. It plays again and again.
pub struct Gif<W: Write> {
    file: Encoder<W>,
    width: usize,
    /// What each pixel was when it was written the last time: blue, green, red, and one byte that is not used.
    written: Vec<u8>,
    counted: Counted,
    /// The table at the beginning of the file, which needs no room in a picture.
    first: Table,
    /// The newest one of a single picture.
    own: Option<Table>,
    /// Nobody knows yet how long it is seen.
    waiting: Frame<'static>,
    /// Since when that one is seen, in hundredths of a second.
    since: u64,
}

impl<W: Write> Gif<W> {
    /// With the picture that is seen first: blue, green, red and one byte that is not used, row by row from the top and without gaps.
    pub fn new(file: W, width: u32, height: u32, first: &[u8]) -> io::Result<Gif<W>> {
        let bytes = u64::from(width) * u64::from(height) * 4;
        let sides = (u16::try_from(width), u16::try_from(height));
        let (Ok(wide), Ok(high)) = sides else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        if bytes == 0 || bytes != first.len() as u64 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut counted = Counted::new();
        for pixel in first.as_chunks().0 {
            counted.add(*pixel);
        }
        let mut table = Table::of(&counted);
        let mut file = Encoder::new(file, wide, high, &table.bytes()).map_err(failed)?;
        file.set_repeat(Repeat::Infinite).map_err(failed)?;
        let pixels = first.as_chunks().0.iter().enumerate();
        let wide_row = width as usize;
        let waiting = Frame {
            width: wide,
            height: high,
            dispose: DisposalMethod::Keep,
            buffer: pixels
                .map(|(at, it)| table.color_for(*it, at % wide_row, at / wide_row))
                .collect(),
            ..Frame::default()
        };
        Ok(Gif {
            file,
            width: width as usize,
            written: first.to_vec(),
            counted,
            first: table,
            own: None,
            waiting,
            since: 0,
        })
    }

    /// The next one, which is seen from this time on, counted from the beginning. All have the size of the first one. One that comes
    /// less than two hundredths of a second after the one before is left out.
    pub fn add(&mut self, time: Duration, pixels: &[u8]) -> io::Result<()> {
        if pixels.len() != self.written.len() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let now = hundredths(time);
        if now < self.since + SHORTEST {
            return Ok(());
        }
        let Some((area, same)) = self.changed(pixels) else {
            return Ok(()); // the one before is seen longer
        };
        let next = self.part(pixels, &area, same);
        let waiting = std::mem::replace(&mut self.waiting, next);
        self.write(waiting, now - self.since)?;
        self.since = now;
        Ok(())
    }

    /// The last picture is seen until this time.
    pub fn finish(mut self, until: Duration) -> io::Result<W> {
        let length = hundredths(until).saturating_sub(self.since);
        let waiting = std::mem::take(&mut self.waiting);
        self.write(waiting, length.max(SHORTEST))?;
        self.file.into_inner().map_err(failed)
    }

    /// What changed, and how much a pixel has to differ to count. Nothing if everything is the same.
    fn changed(&self, pixels: &[u8]) -> Option<(Area, u8)> {
        let area = self.area(pixels, SAME)?;
        if area.count * MOVES < self.written.len() / 4 {
            return Some((area, SAME));
        }
        Some((self.area(pixels, SAME_IF_IT_MOVES)?, SAME_IF_IT_MOVES))
    }

    fn area(&self, pixels: &[u8], same: u8) -> Option<Area> {
        let line = self.width * 4;
        let rows = self
            .written
            .chunks_exact(line)
            .zip(pixels.chunks_exact(line));
        let (mut top, mut bottom, mut count) = (None, 0, 0);
        let (mut left, mut right) = (self.width, 0);
        for (index, (written, row)) in rows.enumerate() {
            if written == row {
                continue;
            }
            let pairs = written.as_chunks().0.iter().zip(row.as_chunks().0);
            let others = pairs
                .enumerate()
                .filter(|(_, it)| is_other(it.0, it.1, same));
            let before = count;
            for (column, _) in others {
                left = left.min(column);
                right = right.max(column + 1);
                count += 1;
            }
            if count > before {
                top.get_or_insert(index);
                bottom = index + 1;
            }
        }
        Some(Area {
            rows: top?..bottom,
            columns: left..right,
            count,
        })
    }

    /// A picture of this part, in which everything that did not change is left open.
    fn part(&mut self, pixels: &[u8], area: &Area, same: u8) -> Frame<'static> {
        self.count(pixels, area, same);
        let is_first = self.first.fits(&self.counted);
        let table = match &mut self.own {
            _ if is_first => &mut self.first,
            own => {
                if !own.as_mut().is_some_and(|it| it.fits(&self.counted)) {
                    *own = None;
                }
                own.get_or_insert_with(|| Table::of(&self.counted))
            }
        };
        let open = table.open();
        let (rows, columns, line) = (&area.rows, &area.columns, self.width * 4);
        let mut buffer = Vec::with_capacity(rows.len() * columns.len());
        for y in rows.clone() {
            let bytes = y * line + columns.start * 4..y * line + columns.end * 4;
            let written = self.written[bytes.clone()].as_chunks_mut().0.iter_mut();
            let pairs = written.zip(pixels[bytes].as_chunks().0);
            buffer.extend(pairs.enumerate().map(|(x, (written, pixel))| {
                if !is_other(written, pixel, same) {
                    return open;
                }
                *written = *pixel;
                table.color_for(*pixel, columns.start + x, y)
            }));
        }
        // Nothing here is larger than a side of the whole picture, and that fits.
        let side = |pixels: usize| pixels as u16;
        Frame {
            left: side(columns.start),
            top: side(rows.start),
            width: side(columns.len()),
            height: side(rows.len()),
            dispose: DisposalMethod::Keep,
            transparent: Some(open),
            palette: (!is_first).then(|| table.bytes()),
            buffer: buffer.into(),
            ..Frame::default()
        }
    }

    /// The colors of everything that changed.
    fn count(&mut self, pixels: &[u8], area: &Area, same: u8) {
        self.counted.clear();
        for y in area.rows.clone() {
            let from = y * self.width * 4;
            let bytes = from + area.columns.start * 4..from + area.columns.end * 4;
            let written = self.written[bytes.clone()].as_chunks().0.iter();
            for (written, pixel) in written.zip(pixels[bytes].as_chunks().0) {
                if is_other(written, pixel, same) {
                    self.counted.add(*pixel);
                }
            }
        }
    }

    /// Seen for so many hundredths of a second.
    fn write(&mut self, mut frame: Frame, length: u64) -> io::Result<()> {
        let most = u64::from(u16::MAX);
        let mut left = length;
        loop {
            let now = match left {
                // What is left for the last one must not be too short either.
                ..=65_535 => left,
                _ => most - SHORTEST,
            };
            frame.delay = now as u16;
            self.file.write_frame(&frame).map_err(failed)?;
            left -= now;
            if left == 0 {
                return Ok(());
            }
            // More than ten minutes: one pixel that changes nothing has to follow.
            frame = Frame {
                width: 1,
                height: 1,
                transparent: Some(0),
                palette: Some(vec![0; 3]),
                buffer: vec![0].into(),
                ..Frame::default()
            };
        }
    }
}

/// A part of the picture.
struct Area {
    rows: Range<usize>,
    columns: Range<usize>,
    /// So many pixels in it changed.
    count: usize,
}

/// Whether a person would see that a pixel is not what was written. What is hidden is black, and there not even a trace may stay that
/// nobody sees.
fn is_other(written: &[u8; 4], pixel: &[u8; 4], same: u8) -> bool {
    written[0].abs_diff(pixel[0]) > same
        || written[1].abs_diff(pixel[1]) > same
        || written[2].abs_diff(pixel[2]) > same
        || (bin(*pixel) == BLACK && bin(*written) != BLACK)
}

/// Rounded, so that every picture is seen for as long as it should be on average.
fn hundredths(time: Duration) -> u64 {
    (time.as_millis() as u64 + 5) / 10
}

fn failed(why: EncodingError) -> io::Error {
    match why {
        EncodingError::Io(why) => why,
        other => io::Error::other(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::gif::{ColorOutput, DecodeOptions};

    const SIZE: (usize, usize) = (200, 120);
    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    fn picture(color: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
        let places = (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y)));
        let pixels = places.map(|(x, y)| color(x, y));
        pixels
            .flat_map(|[red, green, blue]| [blue, green, red, 255])
            .collect()
    }

    fn begin(first: &[u8]) -> Gif<Vec<u8>> {
        Gif::new(Vec::new(), SIZE.0 as u32, SIZE.1 as u32, first).unwrap()
    }

    struct Seen {
        /// In hundredths of a second.
        length: u64,
        /// How large the part is that was written.
        size: (u16, u16),
        pixels: Vec<u8>,
    }

    /// Everything as an app shows it.
    fn play(file: &[u8]) -> Vec<Seen> {
        let mut options = DecodeOptions::new();
        options.set_color_output(ColorOutput::RGBA);
        let mut reader = options.read_info(file).unwrap();
        assert_eq!(reader.repeat(), Repeat::Infinite);
        let mut screen = picture(|_, _| [1, 2, 3]);
        let mut all = Vec::new();
        while let Some(frame) = reader.read_next_frame().unwrap() {
            let width = usize::from(frame.width);
            for (index, pixel) in frame.buffer.as_chunks::<4>().0.iter().enumerate() {
                let x = usize::from(frame.left) + index % width;
                let y = usize::from(frame.top) + index / width;
                let [red, green, blue, seen] = *pixel;
                if seen == 255 {
                    let at = (y * SIZE.0 + x) * 4;
                    screen[at..at + 4].copy_from_slice(&[blue, green, red, 255]);
                }
            }
            all.push(Seen {
                length: frame.delay.into(),
                size: (frame.width, frame.height),
                pixels: screen.clone(),
            });
        }
        all
    }

    /// How far the colors are off: at worst, and on average.
    fn off(one: &[u8], other: &[u8]) -> (u8, f64) {
        let all = one
            .iter()
            .zip(other)
            .map(|(one, other)| one.abs_diff(*other));
        let sum: u64 = all.clone().map(u64::from).sum();
        (all.max().unwrap(), sum as f64 / one.len() as f64)
    }

    /// An even page with a line of something like letters in many shades, and a small button.
    fn page(x: usize, y: usize) -> [u8; 3] {
        match (x, y) {
            (150..180, 90..100) => [230, 40, 60],
            (10..190, 20..30) if x % 3 == 0 => [(x + y * 7 % 50 + 15) as u8; 3],
            _ => [250, 250, 252],
        }
    }

    #[test]
    fn a_page_keeps_its_colors_and_only_what_changes_is_written() {
        let first = picture(page);
        let mut gif = begin(&first);
        let changed = picture(|x, y| match (x, y) {
            (40..52, 60..70) => [10, 120, 230],
            _ => page(x, y),
        });
        gif.add(MILLI(500), &changed).unwrap();
        let after = picture(|x, y| page(x + 50, y + 40));
        gif.add(MILLI(1_250), &after).unwrap();
        let file = gif.finish(MILLI(3_000)).unwrap();
        let all = play(&file);
        assert_eq!(
            all.iter().map(|it| it.length).collect::<Vec<_>>(),
            [50, 75, 175]
        );
        assert_eq!(all[1].size, (12, 10));
        for (seen, right) in all.iter().zip([&first, &changed, &after]) {
            let (worst, average) = off(&seen.pixels, right);
            assert!(worst <= 8 && average < 0.5, "{worst} {average}");
        }
    }

    #[test]
    fn many_colors_become_the_nearest_ones() {
        // Each picture has much more than 256, and they have nothing in common.
        let light = picture(|x, y| [(x + 55) as u8, (y * 2) as u8, 200]);
        let dark = picture(|x, y| [30, (x / 4) as u8, (y + 40) as u8]);
        let mut gif = begin(&light);
        gif.add(MILLI(100), &dark).unwrap();
        gif.add(MILLI(200), &light).unwrap();
        let all = play(&gif.finish(MILLI(300)).unwrap());
        for (seen, right) in all.iter().zip([&light, &dark, &light]) {
            let (worst, average) = off(&seen.pixels, right);
            assert!(worst < 20 && average < 4.0, "{worst} {average}");
        }
    }

    #[test]
    fn what_a_video_changes_by_itself_is_no_change() {
        let first = picture(page);
        let mut gif = begin(&first);
        let noise = |by: usize| {
            picture(|x, y| page(x, y).map(|it| it.saturating_sub(((x * y + by) % 5) as u8)))
        };
        for index in 1..20 {
            gif.add(MILLI(index * 70), &noise(index as usize)).unwrap();
        }
        // It may become darker slowly, and that is seen in the end.
        for index in 20..40_u64 {
            let darker = picture(|x, y| page(x, y).map(|it| it.saturating_sub(index as u8 - 20)));
            gif.add(MILLI(index * 70), &darker).unwrap();
        }
        let all = play(&gif.finish(MILLI(2_800)).unwrap());
        assert!(all.len() < 6, "{} pictures", all.len());
        assert_eq!(all.iter().map(|it| it.length).sum::<u64>(), 280);
        let last = picture(|x, y| page(x, y).map(|it| it.saturating_sub(19)));
        let (worst, _) = off(&all.last().unwrap().pixels, &last);
        assert!(worst <= SAME + 8, "{worst}");
    }

    /// Dark letters on black are still there in the numbers, even if nobody sees them.
    #[test]
    fn nothing_stays_of_what_is_hidden() {
        let other = picture(|x, _| [(x + 20) as u8, 90, 200]);
        let faint = picture(|x, _| [if x % 2 == 0 { 2 } else { SAME - 1 }; 3]);
        let hidden = picture(|_, _| [0; 3]);
        let mut gif = begin(&other);
        gif.add(MILLI(100), &faint).unwrap();
        gif.add(MILLI(200), &hidden).unwrap();
        let last = play(&gif.finish(MILLI(300)).unwrap()).pop().unwrap();
        let first = &last.pixels[..4];
        assert!(last.pixels.chunks(4).all(|it| it == first));
    }

    #[test]
    fn odd_times_and_sizes_break_nothing() {
        let (one, other) = (picture(page), picture(|_, _| [0, 90, 0]));
        let mut gif = begin(&one);
        gif.add(MILLI(4), &other).unwrap();
        gif.add(MILLI(2_000_000), &other).unwrap();
        gif.add(MILLI(1_000), &one).unwrap();
        assert!(gif.add(MILLI(2_001_000), &one[4..]).is_err());
        let all = play(&gif.finish(MILLI(0)).unwrap());
        // A file can only say a little more than ten minutes, so it says it several times.
        let lengths: Vec<u64> = all.iter().map(|it| it.length).collect();
        assert_eq!(lengths.iter().sum::<u64>(), 200_000 + SHORTEST);
        assert_eq!(lengths.len(), 5);
        assert!(off(&all[3].pixels, &one).0 <= 8 && off(&all[4].pixels, &other).0 <= 8);
        for (width, height) in [(0, 0), (70_000, 1), (2, 2)] {
            assert!(Gif::new(Vec::new(), width, height, &one).is_err());
        }
    }
}
