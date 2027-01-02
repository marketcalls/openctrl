//! Reads a video.

use super::media::{Media, bytes, read};
use super::{Trouble, from_time, to_time, trouble};
use crate::video::colors::{Colors, Decoded};
use crate::video::decoded::{Evened, Kind, seen};
use crate::video::kinds::kinds;
use crate::video::since::{Since, is_later};
use crate::video::{About, Picture, Sound, samples};
use openctrl_core::film::frames;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;
use windows::Win32::Media::MediaFoundation::{
    IMFMediaType, IMFSample, IMFSourceReader, MF_E_INVALIDSTREAMNUMBER,
    MF_MT_AUDIO_BITS_PER_SAMPLE, MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND,
    MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_MINIMUM_DISPLAY_APERTURE,
    MF_MT_MPEG4_SAMPLE_DESCRIPTION, MF_MT_SUBTYPE, MF_MT_VIDEO_NOMINAL_RANGE, MF_MT_YUV_MATRIX,
    MF_PD_DURATION, MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_MEDIASOURCE,
    MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED, MF_SOURCE_READERF_ENDOFSTREAM,
    MF_SOURCE_READERF_ERROR, MFAudioFormat_Float, MFAudioFormat_PCM, MFMediaType_Audio,
    MFMediaType_Video, MFNominalRange_0_255, MFVideoFormat_NV12, MFVideoTransferMatrix_BT601,
    MFVideoTransferMatrix_BT709, MFVideoTransferMatrix_BT2020_10, MFVideoTransferMatrix_BT2020_12,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::core::GUID;

/// No usual file has more. Only so that a broken one cannot keep openctrl busy.
const MOST_STREAMS: u32 = 64;
/// So often the system may say that there is nothing yet.
const MOST_NOTHINGS: u32 = 10_000;
/// The decoder needs a little of the sound before a place, or it begins too quietly.
const BEFORE: Duration = Duration::from_millis(100);

pub struct Source {
    file: PathBuf,
    length: Duration,
    /// Their numbers in the file.
    picture: u32,
    sounds: Vec<u32>,
    /// Stays open for the small pictures of a timeline, because there are many of them.
    quick: RefCell<Frames>,
}

impl Source {
    pub fn open(file: &Path) -> Result<(Source, About), Trouble> {
        // Whatever is wrong with it, a person can only take another file.
        Source::look_into(file).map_err(|trouble| match trouble {
            Trouble::Broken(_) => Trouble::Unreadable,
            other => other,
        })
    }

    fn look_into(file: &Path) -> Result<(Source, About), Trouble> {
        let mut run = Run::open(file)?;
        let (mut picture, mut sounds) = (None, Vec::new());
        // A file of another kind says nothing of this, and a broken one is noticed below.
        let kinds = kinds(file).unwrap_or_default();
        for (stream, kind) in in_order(run.streams(), &kinds) {
            // SAFETY: only reads.
            match unsafe { kind.GetMajorType() } {
                Ok(major) if major == MFMediaType_Video => {
                    picture = picture.or(Some((stream, kind)));
                }
                // One that no decoder knows is left out.
                Ok(major) if major == MFMediaType_Audio => {
                    let channels = run.plain_sound(stream).map(|(kind, _)| kind.channels);
                    sounds.extend(channels.map(|it| (stream, it.clamp(1, 2) as u16)));
                }
                _ => {}
            }
        }
        let (picture, kind) = picture.ok_or(Trouble::Unreadable)?;
        let (length, rate) = run.length_and_rate(picture, &kind)?;
        // The first picture says how large it really is, and that it can be read at all.
        let mut frames = Frames::open(file, picture)?;
        let (_, first) = frames.next().ok_or(Trouble::Unreadable)??;
        let (_, _, width, height) = first.shape.seen;
        if length.is_zero() {
            return Err(Trouble::Unreadable);
        }
        let about = About {
            length,
            width: width as u32,
            height: height as u32,
            rate,
            sounds: sounds.iter().map(|it| it.1).collect(),
        };
        let source = Source {
            file: file.to_owned(),
            length,
            picture,
            sounds: sounds.into_iter().map(|it| it.0).collect(),
            quick: RefCell::new(frames),
        };
        Ok((source, about))
    }

    pub fn pictures(&self, from: Duration, size: (u32, u32)) -> Result<Pictures, Trouble> {
        let mut frames = Frames::open(&self.file, self.picture)?;
        frames.run.go_to(from);
        Ok(Pictures {
            all: Since::new(frames, from),
            size,
            is_over: false,
        })
    }

    pub fn sounds(&self, track: usize, from: Duration, channels: u16) -> Result<Sounds, Trouble> {
        let stream = *self.sounds.get(track).ok_or(Trouble::Unreadable)?;
        let mut run = Run::open(&self.file)?;
        run.choose(stream)?;
        let (kind, has_point) = run.plain_sound(stream)?;
        run.go_to(from.saturating_sub(BEFORE));
        run.asked = None; // it may begin later, or be over
        Ok(Sounds {
            run,
            evened: Evened::new(kind, channels),
            has_point,
            channels,
            from,
            is_over: false,
        })
    }

    /// The picture that a player can begin with before this moment, because nothing else has to be read for it.
    pub fn small(&self, near: Duration, size: (u32, u32)) -> Result<Picture, Trouble> {
        let mut frames = self.quick.borrow_mut();
        // At the very end there is nothing any more.
        let last = self.length.saturating_sub(Duration::from_millis(100));
        frames.run.go_to(near.min(last));
        let (time, frame) = frames.next().ok_or(Trouble::Unreadable)??;
        frame.picture(time, size)
    }
}

/// As they stand in the file. Windows lists them in another order, the last one first, and has written that down nowhere, so nobody
/// can count on it. Each one is found by what the file says about it. If a file of somebody else says the same about two of them,
/// these stay as Windows has them.
fn in_order(mut streams: Vec<(u32, IMFMediaType)>, kinds: &[Vec<u8>]) -> Vec<(u32, IMFMediaType)> {
    streams.sort_by_cached_key(|(_, kind)| {
        let own = bytes(kind, &MF_MT_MPEG4_SAMPLE_DESCRIPTION);
        let place = kinds.iter().position(|it| Some(it) == own.as_ref());
        place.unwrap_or(usize::MAX)
    });
    streams
}

/// One way through a file.
struct Run {
    reader: IMFSourceReader,
    stream: u32,
    /// Where it was sent to, until the first piece came from there.
    asked: Option<Duration>,
    media: Media,
}

struct Piece {
    time: Duration,
    content: IMFSample,
    /// From here on it has another size, or another number of channels.
    is_new_kind: bool,
}

impl Run {
    fn open(file: &Path) -> Result<Run, Trouble> {
        let media = Media::start()?;
        Ok(Run {
            reader: media.reader(file)?,
            stream: 0,
            asked: None,
            media,
        })
    }

    /// Everything in the file, with its number and how it is encoded.
    fn streams(&self) -> Vec<(u32, IMFMediaType)> {
        let mut all = Vec::new();
        for stream in 0..MOST_STREAMS {
            // SAFETY: only reads what the system knows about the file.
            match unsafe { self.reader.GetNativeMediaType(stream, 0) } {
                Ok(kind) => all.push((stream, kind)),
                Err(error) if error.code() == MF_E_INVALIDSTREAMNUMBER => break,
                Err(_) => {} // something that is neither seen nor heard
            }
        }
        all
    }

    /// Reads only this one.
    fn choose(&mut self, stream: u32) -> Result<(), Trouble> {
        self.stream = stream;
        let all = MF_SOURCE_READER_ALL_STREAMS.0 as u32;
        // SAFETY: numbers of the system and of the file.
        unsafe {
            (self.reader.SetStreamSelection(all, false)).map_err(trouble)?;
            (self.reader.SetStreamSelection(stream, true)).map_err(trouble)
        }
    }

    /// The system begins a little before this, where a decoder can begin.
    fn go_to(&mut self, time: Duration) {
        let place = PROPVARIANT::from(to_time(time));
        self.asked = Some(time);
        // SAFETY: both live during the call. In a file where it cannot go anywhere it goes on from where it is, which is the
        // beginning, and everything before the wanted moment is left out anyway.
        let _ = unsafe { (self.reader).SetCurrentPosition(&GUID::zeroed(), &place) };
    }

    /// Nothing at the end.
    fn next(&mut self) -> Result<Option<Piece>, Trouble> {
        let mut is_new_kind = false;
        for _ in 0..MOST_NOTHINGS {
            let (mut flags, mut time, mut content) = (0, 0, None);
            // SAFETY: the system writes to the three places during the call, and what it leaves there is ours.
            unsafe {
                self.reader.ReadSample(
                    self.stream,
                    0,
                    None,
                    Some(&mut flags),
                    Some(&mut time),
                    Some(&mut content),
                )
            }
            .map_err(trouble)?;
            let has = |flag: i32| flags & flag as u32 != 0;
            if has(MF_SOURCE_READERF_ERROR.0) {
                return Err(Trouble::Unreadable);
            }
            is_new_kind |= has(MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0);
            let time = from_time(time);
            let is_end = content.is_none() && has(MF_SOURCE_READERF_ENDOFSTREAM.0);
            if content.is_none() && !is_end {
                continue;
            }
            // A video has a picture for every moment. If the system went too far, it has to be looked for from the beginning.
            if let Some(asked) = self.asked.take()
                && !asked.is_zero()
                && (is_end || is_later(time, asked))
            {
                self.go_to(Duration::ZERO);
                continue;
            }
            return Ok(content.map(|content| Piece {
                time,
                content,
                is_new_kind,
            }));
        }
        Err(Trouble::TooSlow)
    }

    /// Lets the system decode this track, with four bytes for each number if it can, or with two. Says what comes then.
    fn plain_sound(&self, stream: u32) -> Result<(Kind, bool), Trouble> {
        let with_point = self.media.kind(MFMediaType_Audio, MFAudioFormat_Float)?;
        let short = self.media.kind(MFMediaType_Audio, MFAudioFormat_PCM)?;
        // SAFETY: only names and numbers of the system and of the file.
        unsafe {
            let set = |kind| self.reader.SetCurrentMediaType(stream, None, kind);
            if set(&with_point).is_err() {
                (short.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)).map_err(trouble)?;
                set(&short).map_err(trouble)?;
            }
        }
        self.sound_kind(stream)
    }

    fn sound_kind(&self, stream: u32) -> Result<(Kind, bool), Trouble> {
        // SAFETY: only reads.
        unsafe {
            let kind = (self.reader.GetCurrentMediaType(stream)).map_err(trouble)?;
            let number = |key| kind.GetUINT32(key).map_err(trouble);
            let has_point = kind.GetGUID(&MF_MT_SUBTYPE) == Ok(MFAudioFormat_Float);
            let kind = Kind {
                rate: number(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?,
                channels: number(&MF_MT_AUDIO_NUM_CHANNELS)? as usize,
            };
            match kind.rate == 0 || kind.channels == 0 {
                true => Err(Trouble::Unreadable),
                false => Ok((kind, has_point)),
            }
        }
    }

    /// Goes through all of it if the file does not say how long it is. That is so after a crash.
    fn length_and_rate(
        &mut self,
        picture: u32,
        kind: &IMFMediaType,
    ) -> Result<(Duration, f32), Trouble> {
        let all = MF_SOURCE_READER_MEDIASOURCE.0 as u32;
        // SAFETY: only reads what the system knows about the file.
        let (said, rate) = unsafe {
            let length = (self.reader).GetPresentationAttribute(all, &MF_PD_DURATION);
            let length = length.and_then(|it| u64::try_from(&it)).unwrap_or(0);
            let rate = two(kind, &MF_MT_FRAME_RATE).unwrap_or((0, 1));
            (length, rate.0 as f32 / rate.1.max(1) as f32)
        };
        let said = from_time(i64::try_from(said).unwrap_or(0));
        let is_rate = (0.01..1_000.0).contains(&rate);
        if !said.is_zero() && is_rate {
            return Ok((said, rate));
        }
        self.choose(picture)?;
        let (mut length, mut count) = (Duration::ZERO, 0_u32);
        while let Some(piece) = self.next()? {
            // SAFETY: only reads.
            let own = unsafe { piece.content.GetSampleDuration() }.unwrap_or(0);
            length = length.max(piece.time + from_time(own));
            count += 1;
        }
        let length = if said.is_zero() { length } else { said };
        let measured = f64::from(count) / length.as_secs_f64().max(0.001);
        Ok((length, if is_rate { rate } else { measured as f32 }))
    }
}

/// Decoded pictures, in the form that the system has them in.
struct Frames {
    run: Run,
    shape: Option<Rc<Shape>>,
}

pub(super) struct Frame {
    pub content: IMFSample,
    pub shape: Rc<Shape>,
}

impl Frames {
    fn open(file: &Path, stream: u32) -> Result<Frames, Trouble> {
        let mut run = Run::open(file)?;
        run.choose(stream)?;
        let wanted = run.media.kind(MFMediaType_Video, MFVideoFormat_NV12)?;
        // SAFETY: a kind of the system and a number of the file.
        unsafe { (run.reader).SetCurrentMediaType(stream, None, &wanted) }.map_err(trouble)?;
        Ok(Frames { run, shape: None })
    }

    fn frame(&mut self, piece: Piece) -> Result<Frame, Trouble> {
        let shape = match &self.shape {
            Some(shape) if !piece.is_new_kind => shape.clone(),
            _ => {
                // SAFETY: only reads.
                let kind = unsafe { self.run.reader.GetCurrentMediaType(self.run.stream) };
                let kind = kind.map_err(trouble)?;
                // Those that openctrl writes say it, and most others have the colors of today.
                let shape = Shape::of(&kind, |_| Colors::USUAL).ok_or(Trouble::Unreadable)?;
                self.shape.insert(Rc::new(shape)).clone()
            }
        };
        Ok(Frame {
            content: piece.content,
            shape,
        })
    }
}

impl Iterator for Frames {
    type Item = Result<(Duration, Frame), Trouble>;

    fn next(&mut self) -> Option<Self::Item> {
        let piece = self.run.next().transpose()?;
        Some(piece.and_then(|piece| {
            let time = piece.time;
            Ok((time, self.frame(piece)?))
        }))
    }
}

impl Frame {
    pub fn picture(&self, time: Duration, size: (u32, u32)) -> Result<Picture, Trouble> {
        let shape = &self.shape;
        let pixels = read(&self.content, |bytes| {
            let has_gaps = bytes.len() >= shape.line * (shape.rows + shape.rows.div_ceil(2));
            let decoded = Decoded {
                bytes,
                line: if has_gaps { shape.line } else { shape.width },
                rows: shape.rows,
                seen: shape.seen,
                colors: shape.colors,
            };
            decoded.to_bgra((size.0 as usize, size.1 as usize))
        })?;
        let no_room = || Trouble::Broken("a picture is smaller than the file says".into());
        Ok(Picture {
            time,
            width: size.0,
            height: size.1,
            pixels: pixels.ok_or_else(no_room)?,
        })
    }
}

/// How the bytes of a decoded picture are to be read.
pub(super) struct Shape {
    width: usize,
    /// Bytes from one row to the next, if the decoder leaves gaps.
    line: usize,
    rows: usize,
    pub seen: (usize, usize, usize, usize),
    colors: Colors,
}

impl Shape {
    /// `unsaid` are the colors for so many rows if the kind does not say which ones it has.
    pub fn of(kind: &IMFMediaType, unsaid: impl FnOnce(usize) -> Colors) -> Option<Shape> {
        // SAFETY: only reads, and the system writes no more bytes than there is room for.
        let (number, area) = unsafe {
            let mut area = [0; 16];
            let found = kind.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, &mut area, None);
            (
                |key| kind.GetUINT32(key).ok().map(|it| it as i32),
                found.ok().map(|()| area),
            )
        };
        let (width, rows) = two(kind, &MF_MT_FRAME_SIZE)?;
        let (width, rows) = (width as usize, rows as usize);
        let line = number(&MF_MT_DEFAULT_STRIDE).map_or(0, |it| it.unsigned_abs() as usize);
        let colors = match number(&MF_MT_YUV_MATRIX) {
            Some(it) if it == MFVideoTransferMatrix_BT601.0 => Colors::OLD,
            Some(it) if it == MFVideoTransferMatrix_BT709.0 => Colors::USUAL,
            Some(it) if it == MFVideoTransferMatrix_BT2020_10.0 => Colors::WIDE,
            Some(it) if it == MFVideoTransferMatrix_BT2020_12.0 => Colors::WIDE,
            _ => unsaid(rows),
        };
        let range = number(&MF_MT_VIDEO_NOMINAL_RANGE);
        Some(Shape {
            width,
            line: line.max(width),
            rows,
            seen: seen(area, (width, rows)),
            colors: Colors {
                is_full: range == Some(MFNominalRange_0_255.0),
                ..colors
            },
        })
    }
}

/// The system keeps the two numbers of a size or of a part in one.
pub(super) fn two(kind: &IMFMediaType, key: &GUID) -> Option<(u32, u32)> {
    // SAFETY: only reads.
    let both = unsafe { kind.GetUINT64(key) }.ok()?;
    Some(((both >> 32) as u32, both as u32))
}

pub struct Pictures {
    all: Since<Frames, Frame>,
    size: (u32, u32),
    is_over: bool,
}

impl Iterator for Pictures {
    type Item = Result<Picture, Trouble>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.is_over {
            return None;
        }
        let next = self.all.next();
        let next = next.map(|it| it.and_then(|(time, frame)| frame.picture(time, self.size)));
        self.is_over = !matches!(next, Some(Ok(_)));
        next
    }
}

pub struct Sounds {
    run: Run,
    evened: Evened,
    has_point: bool,
    channels: u16,
    from: Duration,
    is_over: bool,
}

impl Sounds {
    fn read(&mut self) -> Result<Option<Sound>, Trouble> {
        while let Some(piece) = self.run.next()? {
            if piece.is_new_kind {
                let (kind, has_point) = self.run.sound_kind(self.run.stream)?;
                self.has_point = has_point;
                if kind != self.evened.kind() {
                    self.evened = Evened::new(kind, self.channels);
                }
            }
            let has_point = self.has_point;
            let all = read(&piece.content, |bytes| {
                samples::from_bytes(bytes, has_point)
            })?;
            let sound = self.evened.take(piece.time, &all);
            let count = sound.samples.len() / usize::from(self.channels.max(1));
            // Everything before the moment was only for the decoder.
            if count > 0 && frames(sound.time) + count as u64 > frames(self.from) {
                return Ok(Some(sound));
            }
        }
        Ok(None)
    }
}

impl Iterator for Sounds {
    type Item = Result<Sound, Trouble>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.is_over {
            return None;
        }
        let next = self.read().transpose();
        self.is_over = !matches!(next, Some(Ok(_)));
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::line::Encoder;
    use crate::video::tests::{Folder, SIZE, format, not_tried, numbered, strength, time_of, tone};
    use crate::video::windows::encode::File;
    use crate::video::{Pace, RATE};

    /// A tone of 440 Hz in the first one and one of 1,000 Hz in the second. Without an end it is as after a crash.
    fn with_two_tones(file: &Path, channels: [u16; 2], is_finished: bool) -> Result<(), Trouble> {
        const PICTURES: u32 = 45;
        let mut out = File::create(file, &format(SIZE, &channels, Pace::Live))?;
        for index in 0..PICTURES {
            out.picture(&numbered(index, SIZE))?;
            let start = u64::from(index) * u64::from(RATE) / 30;
            for (track, hertz) in [440.0, 1_000.0].into_iter().enumerate() {
                let sound = tone(hertz, channels[track], time_of(index), time_of(1));
                out.sound(track, start, &sound.samples)?;
            }
        }
        match is_finished {
            true => out.finish(time_of(PICTURES)),
            false => Ok(()),
        }
    }

    #[test]
    fn each_track_of_sound_is_the_one_that_was_written() {
        let folder = Folder::new();
        for channels in [[1, 2], [2, 1], [1, 1], [2, 2]] {
            for is_finished in [true, false] {
                let file = folder.file(&format!("{channels:?} {is_finished}.mp4"));
                match with_two_tones(&file, channels, is_finished) {
                    Err(Trouble::Missing) => return not_tried(),
                    result => result.unwrap(),
                }
                let (source, about) = Source::open(&file).unwrap();
                assert_eq!(about.sounds, channels, "finished: {is_finished}");
                for (track, hertz) in [440.0, 1_000.0].into_iter().enumerate() {
                    let all = source.sounds(track, Duration::ZERO, channels[track]);
                    let all: Vec<f32> = all.unwrap().flat_map(|it| it.unwrap().samples).collect();
                    let middle = &all[all.len() / 4..all.len() / 4 * 3];
                    let strong = strength(middle, channels[track], hertz);
                    assert!(
                        strong > 0.4,
                        "{channels:?}, {track}, finished: {is_finished}"
                    );
                }
            }
        }
    }
}
