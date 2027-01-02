//! Writes the finished pictures as a moving GIF, without the sounds and with fewer pictures.

use super::super::finished::{Finished, Pace};
use super::{Going, Job, Shared, Trouble};
use crate::video::{About, Picture, Reader};
use openctrl_core::film::{GIF_WIDE, Kind, Size};
use openctrl_picture::film::Gif;
use std::cell::Cell;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::time::Duration;

/// 15 a second at most. Each of them needs much room.
const APART: Duration = Duration::from_nanos(66_666_667);
const PACE: Pace = Pace {
    screen: APART,
    over_it: APART,
    // A picture stays as long as it likes.
    again: Duration::from_secs(24 * 3_600),
};
/// To say how large it will be, so many short stretches are tried out, and so many pictures of each.
const STRETCHES: u32 = 8;
const PICTURES: u32 = 6;

pub(super) fn write(job: &Job, file: &Path, shared: &Shared) -> Result<(), Trouble> {
    let length = job.changes.cuts(&job.recording.recorded).length();
    let mut going = Going::new(file, shared);
    let mut pictures = open(job, Duration::ZERO)?;
    let Some(first) = pictures.next().transpose()? else {
        return Ok(()); // nobody saves a video without a length
    };
    let mut gif = begin(BufWriter::new(File::create_new(file)?), &first)?;
    for picture in pictures {
        let picture = picture?;
        gif.add(picture.time, &picture.pixels)?;
        going.on(picture.time.as_secs_f32() / length.as_secs_f32())?;
    }
    gif.finish(length)?.flush()?;
    Ok(())
}

fn open(job: &Job, from: Duration) -> Result<Finished, Trouble> {
    let recording = &job.recording;
    if recording.recorded.kind == Kind::Sound {
        return Err(Trouble::Failed(ONLY_SOUND.into()));
    }
    let about = Reader::open(&recording.screen())?.about().clone();
    Finished::open_at(
        recording,
        &job.changes,
        Some(at_most(job.size, &about)),
        PACE,
        from,
    )
}

/// The size that the pictures have to fit into. A percentage is one of the usual size, or half a GIF would be larger than a whole one.
fn at_most(size: Size, about: &About) -> (u32, u32) {
    match size {
        Size::Usual => (GIF_WIDE, u32::MAX),
        Size::Within(width, height) => (width, height),
        Size::Percent(percent) => {
            let (usual, _) = about.fitting(GIF_WIDE, u32::MAX);
            ((usual.saturating_mul(percent) / 100).max(1), u32::MAX)
        }
    }
}

const ONLY_SOUND: &str = "This recording has only sound, and a GIF has none. Save it as a video";

fn begin<W: Write>(file: W, first: &Picture) -> io::Result<Gif<W>> {
    Gif::new(file, first.width, first.height, &first.pixels)
}

/// In bytes. What moves is different everywhere, so some short stretches are made and thrown away.
pub(super) fn about_how_large(job: &Job) -> Result<u64, Trouble> {
    let length = job.changes.cuts(&job.recording.recorded).length();
    let stretch = APART * PICTURES;
    let count = (length.as_millis() / stretch.as_millis() / 2).clamp(1, STRETCHES.into()) as u32;
    let (mut begins, mut tried, mut bytes) = (0, Duration::ZERO, 0);
    for index in 0..count {
        // In the middle of each part, because something may begin and end at the borders.
        let from = (length * (2 * index + 1) / (2 * count)).saturating_sub(stretch / 2);
        let mut pictures = open(job, from)?;
        let Some(first) = pictures.next().transpose()? else {
            continue;
        };
        let (all, alone) = (Count::default(), Count::default());
        begin(&alone, &first)?.finish(APART)?;
        let mut gif = begin(&all, &first)?;
        let mut until = first.time;
        for picture in pictures {
            let picture = picture?;
            if picture.time >= from + stretch {
                break;
            }
            until = picture.time;
            gif.add(picture.time - first.time, &picture.pixels)?;
        }
        gif.finish(until - first.time + APART)?;
        begins += alone.0.get();
        bytes += all.0.get().saturating_sub(alone.0.get());
        tried += stretch.min(length);
    }
    let times = length.as_secs_f64() / tried.as_secs_f64().max(0.001);
    Ok(begins / u64::from(count) + (bytes as f64 * times) as u64)
}

/// Only counts the bytes.
#[derive(Default)]
struct Count(Cell<u64>);

impl Write for &Count {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.set(self.0.get() + bytes.len() as u64);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Save a small GIF" of a large screen gave a larger one than "save it as a GIF".
    #[test]
    fn a_small_one_is_smaller_than_the_usual_one() {
        let of = |width, height, size| {
            let about = About {
                length: Duration::from_secs(1),
                width,
                height,
                rate: 30.0,
                sounds: Vec::new(),
            };
            let (wide, high) = at_most(size, &about);
            about.fitting(wide, high).0
        };
        for (size, large, small) in [
            (Size::Usual, 1_000, 642),
            (Size::MEDIUM_GIF, 640, 640),
            (Size::Percent(50), 500, 321),
            (Size::SMALL_GIF, 400, 400),
            (Size::Percent(25), 250, 160),
            (Size::AS_RECORDED, 3_024, 642),
        ] {
            let wide = [of(3_024, 1_890, size), of(642, 360, size)];
            assert_eq!(wide, [large, small], "{size:?}");
        }
    }
}
