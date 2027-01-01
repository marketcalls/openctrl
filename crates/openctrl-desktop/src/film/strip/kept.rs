//! The file in the folder of a recording in which the strip of its timeline is kept. It can be deleted at any time, and is made again then.
//!
//! All numbers have eight bytes, the lowest first. After [`BEGINS`] comes the length of `screen.mp4` in bytes, then the pictures, each
//! with its time in billionths of a second and a JPEG, then the loudness of each track, and at the end a sum over everything. Each
//! picture and each track has its length before it. So a file that is damaged or that belongs to another video is noticed.

use super::{PICTURES, StripNow};
use crate::video::Picture;
use openctrl_core::film::Recording;
use openctrl_core::private_file::replace;
use openctrl_picture::{Pixmap, file};
use std::sync::Arc;
use std::time::Duration;
use std::{fs, io};

/// The last number goes up if something in the file means something else.
const BEGINS: &[u8] = b"openctrl strip 1";
/// In bytes. An hour needs less than one million.
const LARGEST: u64 = 16 << 20;
/// Of the JPEGs, from 1 to 100.
const QUALITY: u8 = 75;

/// Nothing if there is none, or none for this video.
pub(super) fn read(recording: &Recording) -> Option<StripNow> {
    let file = recording.strip();
    let length = fs::metadata(&file).ok()?.len();
    let bytes = (length <= LARGEST).then(|| fs::read(&file).ok())??;
    let (content, right) = bytes.split_last_chunk()?;
    if sum(content) != u64::from_le_bytes(*right) {
        return None;
    }
    let mut left = content.strip_prefix(BEGINS)?;
    let screen = fs::metadata(recording.screen()).ok()?.len();
    if number(&mut left)? != screen {
        return None;
    }
    let mut pieces = || {
        let count = number(&mut left)?;
        (0..count)
            .map(|_| piece(&mut left))
            .collect::<Option<Vec<_>>>()
    };
    let (pictures, loudness) = (pieces()?, pieces()?);
    if pictures.len() != PICTURES || loudness.len() != recording.recorded.tracks.channels().len() {
        return None;
    }
    let pictures = pictures.into_iter();
    let pictures = pictures.map(|it| Some(Some(Arc::new(unpacked(it)?))));
    Some(StripNow {
        pictures: pictures.collect::<Option<_>>()?,
        loudness: loudness.into_iter().map(<[u8]>::to_vec).collect(),
        is_complete: false,
    })
}

pub(super) fn write(recording: &Recording, strip: &StripNow) -> io::Result<()> {
    let screen = fs::metadata(recording.screen())?.len();
    let pictures = strip.pictures.iter().flatten().filter_map(|it| packed(it));
    let pictures: Vec<Vec<u8>> = pictures.collect();
    let mut bytes = BEGINS.to_vec();
    bytes.extend(screen.to_le_bytes());
    for pieces in [&pictures, &strip.loudness] {
        bytes.extend((pieces.len() as u64).to_le_bytes());
        for piece in pieces {
            bytes.extend((piece.len() as u64).to_le_bytes());
            bytes.extend(piece);
        }
    }
    bytes.extend(sum(&bytes).to_le_bytes());
    replace(&recording.strip(), &bytes)
}

fn number(left: &mut &[u8]) -> Option<u64> {
    let (number, rest) = left.split_first_chunk()?;
    *left = rest;
    Some(u64::from_le_bytes(*number))
}

fn piece<'a>(left: &mut &'a [u8]) -> Option<&'a [u8]> {
    let length = usize::try_from(number(left)?).ok()?;
    let (piece, rest) = left.split_at_checked(length)?;
    *left = rest;
    Some(piece)
}

/// Only against accidents. Nobody has to be kept from changing it on purpose.
fn sum(bytes: &[u8]) -> u64 {
    let all = bytes.iter();
    all.fold(0xCBF2_9CE4_8422_2325, |sum, byte| {
        (sum ^ u64::from(*byte)).wrapping_mul(0x100_0000_01B3)
    })
}

/// A video has blue first, and a picture red.
fn swapped(from: &[u8], into: &mut [u8]) {
    for (into, from) in into
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(from.as_chunks::<4>().0)
    {
        *into = [from[2], from[1], from[0], 255];
    }
}

fn packed(picture: &Picture) -> Option<Vec<u8>> {
    let mut pixels = Pixmap::new(picture.width, picture.height)?;
    swapped(&picture.pixels, pixels.data_mut());
    let mut piece = (picture.time.as_nanos() as u64).to_le_bytes().to_vec();
    piece.extend(file::jpeg(&pixels, QUALITY)?);
    Some(piece)
}

fn unpacked(mut piece: &[u8]) -> Option<Picture> {
    let time = Duration::from_nanos(number(&mut piece)?);
    let pixels = file::read(piece)?;
    let mut picture = Picture {
        time,
        width: pixels.width(),
        height: pixels.height(),
        pixels: vec![0; pixels.data().len()],
    };
    swapped(pixels.data(), &mut picture.pixels);
    Some(picture)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::tests::{Folder, number, numbered};
    use openctrl_core::film::{Recorded, Tracks};

    fn made() -> StripNow {
        let picture = |index: usize| Some(Arc::new(numbered(index as u32, (240, 150))));
        StripNow {
            pictures: (0..PICTURES).map(picture).collect(),
            loudness: vec![vec![1, 2, 3, 255], Vec::new()],
            is_complete: true,
        }
    }

    #[test]
    fn it_comes_back_and_whatever_is_damaged_does_not() {
        let folder = Folder::new();
        let recorded = Recorded {
            tracks: Tracks {
                voice: true,
                computer: true,
                ..Tracks::default()
            },
            ..Recorded::default()
        };
        let mut recording = Recording::create(&folder.file("all"), recorded).unwrap();
        assert_eq!(read(&recording), None);
        fs::write(recording.screen(), "a video").unwrap();
        let strip = made();
        write(&recording, &strip).unwrap();
        let back = read(&recording).unwrap();
        assert_eq!(back.loudness, strip.loudness);
        for (index, picture) in back.pictures.iter().enumerate() {
            let picture = picture.as_ref().unwrap();
            assert_eq!(number(picture, (240, 150)), index as u32);
        }

        let file = recording.strip();
        let whole = fs::read(&file).unwrap();
        println!("{} bytes", whole.len());
        for length in (0..whole.len()).step_by(997) {
            fs::write(&file, &whole[..length]).unwrap();
            assert!(read(&recording).is_none(), "{length}");
        }
        let mut wrong = whole.clone();
        wrong[whole.len() / 2] ^= 1;
        fs::write(&file, wrong).unwrap();
        assert!(read(&recording).is_none());
        // Somebody says that there are endless pictures.
        let mut endless = whole[..BEGINS.len() + 8].to_vec();
        endless.extend(u64::MAX.to_le_bytes());
        endless.extend(sum(&endless).to_le_bytes());
        fs::write(&file, endless).unwrap();
        assert!(read(&recording).is_none());
        fs::write(&file, &whole).unwrap();
        assert!(read(&recording).is_some());
        recording.recorded.tracks.voice = false;
        assert!(read(&recording).is_none(), "other sounds");
    }
}
