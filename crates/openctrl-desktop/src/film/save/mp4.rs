//! Writes the finished pictures, and both sounds as one, into an MP4 that plays everywhere.

use super::super::finished::{Finished, Pace};
use super::{Going, Job, Shared, Trouble, smaller};
use crate::video::{self, About, Block, Cuts, Feed, File, Format, Mixer, Reader, Sound, Writer};
use openctrl_core::film::{Changes, Recording, Track, frames, time};
use std::fs;
use std::path::Path;
use std::time::Duration;

/// The pointer and the camera move no smoother than this over a screen that stands still.
const MOVES: Duration = Duration::from_nanos(33_333_333);
/// A video that shows nothing new for longer is hard to jump in, and the sound would be written far away from its picture.
const AGAIN: Duration = Duration::from_secs(1);
/// What the encoder has to expect: as many as there were, but not fewer than this, because the pointer moves, too.
const RATE: std::ops::RangeInclusive<f32> = 30.0..=60.0;
/// In each second of each channel.
const SOUND_BYTES: f64 = 12_000.0;
/// How much of the work the pictures are. The rest is putting the list to the beginning.
const PICTURES: f32 = 0.97;

pub(super) fn write(job: &Job, file: &Path, shared: &Shared) -> Result<(), Trouble> {
    let (recording, changes) = (&job.recording, &job.changes);
    let about = Reader::open(&recording.screen())?.about().clone();
    let pace = Pace {
        screen: Duration::ZERO,
        over_it: MOVES,
        again: AGAIN,
    };
    let pictures = Finished::open(recording, changes, smaller(job.size, &about), pace)?;
    let sound = Together::open(recording, changes)?;
    let (width, height) = pictures.size();
    let format = Format {
        width,
        height,
        rate: rate(&about),
        sounds: sound.iter().map(|_| 2).collect(),
        pace: video::Pace::Patient,
    };
    let length = changes.cuts(&recording.recorded).length();
    let writer = Writer::new(file, &format)?;
    match fill(&writer, pictures, sound, length, Going::new(file, shared)) {
        Ok(()) => writer.close(length)?,
        Err(why) => {
            writer.throw_away();
            return Err(why);
        }
    }
    video::list_first(file, |done| {
        shared.goes_on(PICTURES + done * (1.0 - PICTURES))
    })
}

/// In bytes. It is made in the same way as the recording, so that one says how much moves. A smaller picture needs nearly as much, until
/// the encoder is not allowed more for its size.
pub(super) fn about_how_large(job: &Job) -> Result<u64, Trouble> {
    let (recording, changes) = (&job.recording, &job.changes);
    let about = Reader::open(&recording.screen())?.about().clone();
    let length = changes.cuts(&recording.recorded).length().as_secs_f64();
    let sound = |channels: u16| f64::from(channels) * SOUND_BYTES;
    let sounds: f64 = about.sounds.iter().copied().map(sound).sum();
    let whole = about.length.as_secs_f64().max(0.001);
    let pictures = fs::metadata(recording.screen())?.len() as f64 / whole - sounds;
    let (width, height) = match smaller(job.size, &about) {
        Some((width, height)) => about.fitting(width, height),
        None => (about.width, about.height),
    };
    let most = f64::from(video::bits_a_second(width, height, rate(&about))) / 8.0;
    Ok((length * (pictures.clamp(0.0, most) + sound(2))) as u64)
}

fn rate(about: &About) -> u32 {
    about.rate.clamp(*RATE.start(), *RATE.end()).ceil() as u32
}

fn fill(
    writer: &Writer,
    pictures: Finished,
    mut sound: Option<Together>,
    length: Duration,
    mut going: Going,
) -> Result<(), Trouble> {
    for picture in pictures {
        let picture = picture?;
        let now = picture.time;
        // The sound comes first, because the writer takes a sound that is far behind its picture for silence.
        if let Some(sound) = &mut sound {
            sound.write(writer, now)?;
        }
        writer.picture(picture)?;
        going.on(now.as_secs_f32() / length.as_secs_f32() * PICTURES)?;
    }
    match &mut sound {
        Some(sound) => sound.write(writer, length),
        None => Ok(()),
    }
}

/// My voice and the computer as one track, with their loudness and without what is cut out.
struct Together {
    film: File,
    feed: Feed<File>,
    mixer: Mixer,
    /// The mixer has to know it before the one before it is done.
    next: Block,
    /// In samples of the finished video.
    place: u64,
}

impl Together {
    /// Nothing if there is nothing to hear.
    fn open(recording: &Recording, changes: &Changes) -> Result<Option<Together>, Trouble> {
        let (recorded, mut mixer) = (&recording.recorded, Mixer::new(2));
        let mut is_heard = false;
        for track in [Track::Voice, Track::Computer] {
            if let Some(number) = recorded.tracks.number(track) {
                mixer.set_loudness(number, changes.loudness(track).factor());
                is_heard |= mixer.loudness(number) > 0.0;
            }
        }
        if !is_heard {
            return Ok(None);
        }
        mixer.jump();
        let film = File {
            reader: Reader::open(&recording.screen())?,
            at_most: None,
        };
        let cuts: Cuts = changes.cuts(recorded);
        let mut feed = Feed::new(&film, cuts, 0)?;
        let next = feed.next(&film)?;
        Ok(Some(Together {
            film,
            feed,
            mixer,
            next,
            place: 0,
        }))
    }

    /// Everything that is heard before this moment, and a little more.
    fn write(&mut self, writer: &Writer, until: Duration) -> Result<(), Trouble> {
        let until = frames(until);
        while self.place <= until && self.next.length > 0 {
            let next = self.feed.next(&self.film)?;
            let block = std::mem::replace(&mut self.next, next);
            let after = Some(&self.next).filter(|it| it.length > 0);
            let sound = Sound {
                time: time(self.place),
                samples: self.mixer.mix(&block, after),
            };
            writer.sound(0, &sound)?;
            self.place += block.length;
        }
        Ok(())
    }
}
