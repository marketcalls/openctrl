//! What the timeline shows of a recording: small pictures at even distances, and how loud each sound is.
//!
//! Both take some seconds in a long video, so they are made in the background and shown as they come. Then they are kept in a small file
//! beside the recording, because the recording itself never changes.

mod kept;

use super::Trouble;
use super::finished::finish;
use crate::microphone::level;
use crate::video::{Picture, Reader, Sound};
use openctrl_core::film::{Changes, Millis, RATE, Recorded, Recording, Trail, frames};
use openctrl_picture::film::Overlay;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// So many pictures. More would not fit beside each other in a window.
const PICTURES: usize = 64;
/// Each is no larger than this, in pixels.
const SIZE: (u32, u32) = (240, 150);
/// The quick way to a picture can be so far off. If they are closer together, each of them is looked for exactly.
const FAR: Duration = Duration::from_secs(4);
/// One number for the loudness of so many samples. That is a twentieth of a second.
const LOUDNESS: u64 = RATE as u64 / 20;
/// The window gets what is new after this time.
const NEWS: Duration = Duration::from_millis(200);

/// As much of it as is known now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StripNow {
    /// As they were recorded, so nobody outside gets them without what is hidden now. See [`Strip::picture`].
    pictures: Vec<Option<Arc<Picture>>>,
    /// For each track of sound in the order of the file, see [`Tracks::number`](openctrl_core::film::Tracks::number): one number for
    /// each [`Strip::EACH`], from 0 for silence to 255. A track that is not read to its end yet is shorter.
    pub loudness: Vec<Vec<u8>>,
    /// Nothing more will come.
    pub is_complete: bool,
}

/// Makes it, or finds it beside the recording. Everything returns at once. If it is dropped, the work ends.
pub struct Strip {
    recorded: Recorded,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct Shared {
    now: Mutex<Arc<StripNow>>,
    is_over: AtomicBool,
}

impl Strip {
    /// So many small pictures there are. Each stands for an equal part of the whole recording.
    pub const PICTURES: usize = PICTURES;
    /// How long each number of the loudness stands for.
    pub const EACH: Millis = Millis(1_000 * LOUDNESS / RATE as u64);

    pub fn start(recording: &Recording) -> Result<Strip, Trouble> {
        let shared = Arc::new(Shared::default());
        let work = {
            let (shared, recording) = (shared.clone(), recording.clone());
            move || {
                make(&recording, &shared);
                shared.change(|now| now.is_complete = true);
            }
        };
        let thread = thread::Builder::new().name("timeline".into()).spawn(work);
        Ok(Strip {
            recorded: recording.recorded.clone(),
            shared,
            thread: Some(thread.map_err(|why| Trouble::Failed(why.to_string()))?),
        })
    }

    /// The same one as before if nothing is new, which [`Arc::ptr_eq`] says.
    pub fn now(&self) -> Arc<StripNow> {
        self.shared.lock().clone()
    }

    /// The small picture of one of these parts, with black over everything that is hidden then. It shows the middle of the part, or a moment
    /// shortly before. Nothing as long as it is not there yet. Ask again after every change of what is hidden. It is black all over if a
    /// newer openctrl may have hidden something in a way that nobody here knows.
    pub fn picture(&self, index: usize, changes: &Changes) -> Option<Picture> {
        let now = self.now();
        let mut picture = Picture::clone(now.pictures.get(index)?.as_ref()?);
        if changes.understood(&self.recorded).is_err() {
            picture.pixels.as_chunks_mut().0.fill([0, 0, 0, 255]);
            return Some(picture);
        }
        // Nobody would see the pointer on such a small one.
        let mut overlay = Overlay::new(&self.recorded, Arc::new(Trail::default()));
        let at = picture.time.into();
        finish(&mut overlay, changes, at, &mut picture, None);
        Some(picture)
    }

    /// Waits until the files are free, because Windows neither moves nor deletes one that is still open. Otherwise it is enough to
    /// drop it.
    pub fn close(mut self) {
        self.shared.is_over.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join(); // it has nothing to say
        }
    }
}

impl Drop for Strip {
    fn drop(&mut self) {
        self.shared.is_over.store(true, Ordering::Relaxed);
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Arc<StripNow>> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, change: impl FnOnce(&mut StripNow)) {
        change(Arc::make_mut(&mut self.lock()));
    }

    fn is_over(&self) -> bool {
        self.is_over.load(Ordering::Relaxed)
    }
}

/// What cannot be read stays empty. The preview says why, and a timeline without pictures is still one.
fn make(recording: &Recording, shared: &Shared) {
    if let Some(kept) = kept::read(recording) {
        shared.change(|now| *now = kept);
        return;
    }
    let tracks = recording.recorded.tracks.channels().len();
    shared.change(|now| {
        now.pictures = vec![None; PICTURES];
        now.loudness = vec![Vec::new(); tracks];
    });
    // Each on a thread of its own, because the person needs the pictures and the loudness at the same time.
    let is_whole = thread::scope(|all| {
        let sounds: Vec<_> = (0..tracks)
            .map(|track| all.spawn(move || measure(recording, track, shared)))
            .collect();
        let pictures = look(recording, shared);
        let sounds = sounds.into_iter().map(|it| matches!(it.join(), Ok(Ok(()))));
        sounds.fold(pictures.is_ok(), |all, it| all && it)
    });
    if is_whole && !shared.is_over() {
        // If the disk is full, it is made again the next time.
        let _ = kept::write(recording, &shared.lock().clone());
    }
}

/// The small pictures, first a few over the whole length and then those between them.
fn look(recording: &Recording, shared: &Shared) -> Result<(), Trouble> {
    let reader = Reader::open(&recording.screen())?;
    let length = reader.about().length;
    let (width, height) = SIZE;
    for index in coarse_first() {
        if shared.is_over() {
            return Err(Trouble::Stopped);
        }
        let middle = length * (2 * index + 1) / (2 * PICTURES as u32);
        let picture = match length / PICTURES as u32 > FAR {
            true => reader.small_picture(middle, width, height)?,
            false => {
                let mut pictures = reader.pictures_from(middle, Some(SIZE))?;
                let missing = Err(crate::video::Trouble::Unreadable);
                pictures.next().unwrap_or(missing)?
            }
        };
        shared.change(|now| now.pictures[index as usize] = Some(Arc::new(picture)));
    }
    Ok(())
}

/// All of them once: every 32nd, then those in the middle between two of these, and so on.
fn coarse_first() -> impl Iterator<Item = u32> {
    const ALL: u32 = PICTURES as u32;
    let steps = (0..ALL.ilog2()).rev().map(|it| 1 << it);
    let between = steps.flat_map(|step| (step..ALL).step_by(step as usize * 2));
    std::iter::once(0).chain(between)
}

/// How loud one track is.
fn measure(recording: &Recording, track: usize, shared: &Shared) -> Result<(), Trouble> {
    let reader = Reader::open(&recording.screen())?;
    let channels = usize::from(reader.about().sounds.get(track).copied().unwrap_or(1));
    let mut loudness = Loudness::new(channels);
    let mut told = Instant::now();
    for sound in reader.sound_from(track, Duration::ZERO)? {
        if shared.is_over() {
            return Err(Trouble::Stopped);
        }
        loudness.add(&sound?);
        if told.elapsed() > NEWS {
            told = Instant::now();
            shared.change(|now| now.loudness[track].append(&mut loudness.ready));
        }
    }
    loudness.finish(frames(reader.about().length));
    shared.change(|now| now.loudness[track].append(&mut loudness.ready));
    Ok(())
}

/// Turns samples into one number for each twentieth of a second.
struct Loudness {
    channels: usize,
    /// The samples of the one that is not full yet.
    part: Vec<f32>,
    /// In samples of one channel: everything before `part`.
    place: u64,
    ready: Vec<u8>,
}

impl Loudness {
    fn new(channels: usize) -> Loudness {
        Loudness {
            channels: channels.max(1),
            part: Vec::new(),
            place: 0,
            ready: Vec::new(),
        }
    }

    fn add(&mut self, sound: &Sound) {
        let here = self.place + (self.part.len() / self.channels) as u64;
        let from = frames(sound.time);
        self.silence(from.saturating_sub(here));
        // What comes twice counts once.
        let twice = here.saturating_sub(from) as usize * self.channels;
        let mut left = sound.samples.get(twice..).unwrap_or_default();
        while !left.is_empty() {
            let missing = self.whole() - self.part.len();
            let (now, rest) = left.split_at(missing.min(left.len()));
            self.part.extend_from_slice(now);
            left = rest;
            self.take_if_full();
        }
    }

    fn silence(&mut self, mut samples: u64) {
        while samples > 0 {
            let missing = (self.whole() - self.part.len()) / self.channels;
            let now = samples.min(missing as u64);
            let length = self.part.len() + now as usize * self.channels;
            self.part.resize(length, 0.0);
            samples -= now;
            self.take_if_full();
        }
    }

    /// Up to the end of the video.
    fn finish(&mut self, until: u64) {
        let here = self.place + (self.part.len() / self.channels) as u64;
        self.silence(until.saturating_sub(here));
        if !self.part.is_empty() {
            self.part.resize(self.whole(), 0.0);
            self.take_if_full();
        }
    }

    fn whole(&self) -> usize {
        LOUDNESS as usize * self.channels
    }

    fn take_if_full(&mut self) {
        if self.part.len() >= self.whole() {
            self.ready.push((level(&self.part) * 255.0).round() as u8);
            self.part.clear();
            self.place += LOUDNESS;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::sample::{RATE as EACH_SECOND, Sample, VOICE};
    use super::*;
    use crate::video::tests::{Folder, number, tone};
    use openctrl_core::editor::Area;
    use openctrl_core::film::{Part, time};
    use std::fs;

    const LIMIT: Duration = Duration::from_secs(300);

    fn complete(strip: &Strip) -> Arc<StripNow> {
        let since = Instant::now();
        loop {
            let now = strip.now();
            if now.is_complete {
                return now;
            }
            assert!(since.elapsed() < LIMIT);
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn every_picture_comes_once_and_a_few_first() {
        let all: Vec<u32> = coarse_first().collect();
        assert_eq!(all[..8], [0, 32, 16, 48, 8, 24, 40, 56]);
        let mut sorted = all.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..PICTURES as u32).collect::<Vec<_>>());
    }

    #[test]
    fn gaps_are_silent_and_pieces_can_have_any_length() {
        let mut loudness = Loudness::new(2);
        // A second of a tone in odd pieces, a gap of a second, and a tenth of a second that comes twice
        let mut from = 0;
        for length in (1..).map(|it| it * 613 % 2_000 + 1) {
            let length = u64::min(length, 48_000 - from);
            loudness.add(&tone(VOICE, 2, time(from), time(length)));
            from += length;
            if from == 48_000 {
                break;
            }
        }
        let tenth = Duration::from_millis(100);
        loudness.add(&tone(VOICE, 2, Duration::from_secs(2), tenth));
        loudness.add(&tone(VOICE, 2, Duration::from_secs(2), tenth * 2));
        loudness.finish(48_000 * 3 - 7);
        let all = loudness.ready;
        assert_eq!(all.len(), 60);
        let is_loud: Vec<bool> = all.iter().map(|it| *it > 200).collect();
        let right = (0..60).map(|it| it < 20 || (40..44).contains(&it));
        assert_eq!(is_loud, right.collect::<Vec<_>>());
        assert!(all.iter().all(|it| *it == 0 || *it > 200));
    }

    #[test]
    fn a_strip_shows_the_whole_recording_and_is_made_only_once() {
        let folder = Folder::new();
        let sample = Sample {
            seconds: 8,
            beats: true,
            ..Sample::default()
        };
        let Some(recording) = sample.record(&folder) else {
            return;
        };
        let strip = Strip::start(&recording).unwrap();
        let first = complete(&strip);
        assert!(Arc::ptr_eq(&first, &strip.now()), "nothing is new");
        strip.close();
        for (index, picture) in first.pictures.iter().enumerate() {
            let picture = picture.as_ref().unwrap();
            assert_eq!((picture.width, picture.height), (200, 150));
            let middle = (index as f32 + 0.5) * 8.0 / PICTURES as f32;
            let right = (middle * EACH_SECOND as f32) as u32;
            assert_eq!(number(picture, sample.size), right, "{index}");
        }
        assert_eq!(first.loudness.len(), 2);
        for track in &first.loudness {
            // Files of sound are a little longer than they should be.
            assert!((160..=162).contains(&track.len()), "{}", track.len());
            for (index, loud) in track.iter().enumerate().take(160) {
                match index % 20 {
                    0 | 1 => assert!(*loud > 180, "{index} is {loud}"),
                    3..19 => assert!(*loud < 90, "{index} is {loud}"),
                    _ => {} // an encoder is not that exact
                }
            }
        }

        // The video is not needed for it any more.
        let screen = fs::read(recording.screen()).unwrap();
        fs::write(recording.screen(), vec![0; screen.len()]).unwrap();
        let strip = Strip::start(&recording).unwrap();
        let again = complete(&strip);
        assert_eq!(again.loudness, first.loudness);
        // The same ones, and what is hidden is hidden here, too.
        let (width, height) = sample.size;
        let mut changes = Changes::first(&recording.recorded);
        changes.hide(
            Area {
                x: 0.0,
                y: 0.0,
                width: width as f32,
                height: height as f32,
            },
            Part::between(Millis(2_000), Millis(4_000)),
        );
        for (index, kept) in first.pictures.iter().enumerate() {
            let picture = strip.picture(index, &changes).unwrap();
            let time = kept.as_ref().unwrap().time;
            assert_eq!(picture.time, time);
            let is_black = picture.pixels.as_chunks::<4>().0.iter();
            let is_black = is_black.clone().all(|it| it[..3] == [0; 3]);
            let is_hidden = (16..32).contains(&index);
            assert_eq!(is_black, is_hidden, "{index}");
            if !is_hidden {
                let right = (time.as_secs_f32() * EACH_SECOND as f32).round() as u32;
                assert_eq!(number(&picture, sample.size), right, "{index}");
            }
        }
        assert_eq!(strip.picture(Strip::PICTURES, &changes), None);
        strip.close();
        // But it belongs to this video and to no other.
        fs::write(recording.screen(), &screen[1..]).unwrap();
        let strip = Strip::start(&recording).unwrap();
        assert_ne!(complete(&strip).loudness, first.loudness);
    }

    #[test]
    fn whoever_closes_the_window_waits_for_nothing() {
        let folder = Folder::new();
        let sample = Sample {
            seconds: 20,
            ..Sample::default()
        };
        let Some(recording) = sample.record(&folder) else {
            return;
        };
        Strip::start(&recording).unwrap().close();
        // All files are free again, and half of a strip is not kept.
        for file in fs::read_dir(recording.folder()).unwrap() {
            let file = file.unwrap();
            assert!(!file.file_name().to_string_lossy().starts_with("strip"));
            fs::remove_file(file.path()).unwrap();
        }
    }
    #[test]
    #[ignore = "measures, and proves nothing"]
    fn how_long_an_hour_takes() {
        let folder = Folder::new();
        let sample = Sample {
            seconds: 3_600,
            each: EACH_SECOND,
            ..Sample::default()
        };
        let Some(recording) = sample.record(&folder) else {
            return;
        };
        for way in ["made", "found"] {
            let since = Instant::now();
            let strip = Strip::start(&recording).unwrap();
            let first = loop {
                let now = strip.now();
                if now.pictures.iter().flatten().count() >= 8 {
                    break since.elapsed();
                }
                thread::sleep(Duration::from_millis(1));
            };
            complete(&strip);
            let all = since.elapsed();
            println!("{way}: 8 pictures after {first:?}, everything after {all:?}");
            strip.close();
        }
    }
}
