//! What waits for the encoder, and in which order it gets it. An encoder that is too slow makes a live recording lose pictures, but
//! never sound, because a person hears a gap of a hundredth of a second and hardly sees a missing picture.

use super::track::Track;
use super::{Format, Pace, Picture, Sound, Trouble};
use openctrl_core::film::Millis;
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// So many bytes of pictures wait at most, and so many pictures.
const MEMORY: u64 = 128 << 20;
const PICTURES: u64 = 10;
/// If more sound than this waits, the encoder stands still and will not catch up.
const SOUND: Duration = Duration::from_secs(30);
/// A track that is so far behind the rest plays nothing now. Real sound is never that late.
const LATE: Duration = Duration::from_secs(2);
/// A picture that nothing changes in is written again after this time. So a crash loses little, and jumping to a place is quick.
const STILL: Duration = Duration::from_secs(1);
/// No video is longer.
const LONGEST: Duration = Duration::from_secs(24 * 3_600);
/// So long somebody waits for an encoder that does nothing.
const PATIENCE: Duration = Duration::from_secs(60);
/// The system does not say when it can take more, so it is asked again after this time.
const ASK_AGAIN: Duration = Duration::from_millis(3);
/// After this time an encoder that takes no picture is probably waiting for a track that has nothing to say.
const STUCK: Duration = Duration::from_millis(500);

/// The part of the system that makes the file.
pub(super) trait Encoder {
    /// Whether it takes something of this kind without waiting.
    fn is_ready(&mut self, stream: Stream) -> Result<bool, Trouble>;
    fn picture(&mut self, picture: &Picture) -> Result<(), Trouble>;
    /// The last picture at a later time, too.
    fn same_picture(&mut self, time: Duration) -> Result<(), Trouble>;
    /// `start` counts the samples of one channel from the beginning. Every piece follows the one before without a gap.
    fn sound(&mut self, track: usize, start: u64, samples: &[f32]) -> Result<(), Trouble>;
    /// The last picture is seen until `end`.
    fn finish(&mut self, end: Duration) -> Result<(), Trouble>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stream {
    Picture,
    Sound(usize),
}

enum Job {
    Picture(Picture),
    SamePicture(Duration),
    Sound(usize, u64, Vec<f32>),
    Finish(Duration),
}

pub(super) struct Line {
    pace: Pace,
    waiting: Mutex<Waiting>,
    /// Something came, or something was taken away.
    changed: Condvar,
}

impl Line {
    pub fn new(format: &Format) -> Line {
        Line {
            pace: format.pace,
            waiting: Mutex::new(Waiting::new(format)),
            changed: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until this is so, or until everything is over.
    fn wait_until(
        &self,
        is_so: impl Fn(&Waiting) -> bool,
    ) -> Result<MutexGuard<'_, Waiting>, Trouble> {
        let waits = |waiting: &mut Waiting| waiting.result.is_none() && !is_so(waiting);
        let (waiting, time) = self
            .changed
            .wait_timeout_while(self.lock(), PATIENCE, waits)
            .unwrap_or_else(PoisonError::into_inner);
        match time.timed_out() {
            true => Err(Trouble::TooSlow),
            false => Ok(waiting),
        }
    }

    pub fn add_picture(&self, picture: Picture) -> Result<(), Trouble> {
        let mut waiting = match self.pace {
            Pace::Live => self.lock(),
            Pace::Patient => self.wait_until(Waiting::has_room)?,
        };
        waiting.add_picture(picture)?;
        drop(waiting);
        self.changed.notify_all();
        Ok(())
    }

    pub fn add_sound(&self, track: usize, sound: &Sound) -> Result<(), Trouble> {
        let mut waiting = match self.pace {
            Pace::Live => self.lock(),
            Pace::Patient => self.wait_until(|it| {
                let track = it.tracks.get(track);
                track.is_none_or(|it| it.waits() < LATE)
            })?,
        };
        waiting.add_sound(track, sound)?;
        drop(waiting);
        self.changed.notify_all();
        Ok(())
    }

    pub fn left_out(&self) -> u64 {
        self.lock().left_out
    }

    /// Only for trying.
    #[cfg(test)]
    pub fn tells(&self) -> String {
        let waiting = self.lock();
        let first = waiting.pictures.front().map(Seen::time);
        let sounds: Vec<_> = waiting
            .tracks
            .iter()
            .map(|it| (it.next(), it.end()))
            .collect();
        format!(
            "{} pictures from {first:?}, sounds {sounds:?}, newest {:?}",
            waiting.pictures.len(),
            waiting.newest
        )
    }

    /// Something still waits for the encoder, and it has not given up.
    #[cfg(test)]
    pub fn has_work(&self) -> bool {
        let waiting = self.lock();
        waiting.result.is_none() && !waiting.is_empty()
    }

    /// Waits until the file is complete.
    pub fn finish(&self, until: Duration) -> Result<(), Trouble> {
        self.lock().end.get_or_insert(until.min(LONGEST));
        self.changed.notify_all();
        let waiting = self.wait_until(|_| false)?;
        waiting.result.clone().unwrap_or(Err(Trouble::TooSlow))
    }

    /// There is no encoder, or nobody wants the video any more. What waits is not written, and nobody has to wait for it.
    pub fn give_up(&self, trouble: Trouble) {
        let mut waiting = self.lock();
        waiting.end.get_or_insert(Duration::ZERO);
        waiting.result.get_or_insert(Err(trouble));
        drop(waiting);
        self.changed.notify_all();
    }

    /// Gives the encoder everything that comes, until the end.
    pub fn run(&self, encoder: &mut impl Encoder) -> Result<(), Trouble> {
        let result = loop {
            let job = match self.next(encoder) {
                Ok(job) => job,
                Err(trouble) => break Err(trouble),
            };
            let is_last = matches!(job, Job::Finish(_));
            let done = carry_out(job, encoder);
            if is_last || done.is_err() {
                break done;
            }
        };
        let mut waiting = self.lock();
        waiting.pictures.clear();
        waiting.result = Some(result.clone());
        drop(waiting);
        self.changed.notify_all();
        result
    }

    fn next(&self, encoder: &mut impl Encoder) -> Result<Job, Trouble> {
        let mut waiting = self.lock();
        let mut since = Instant::now();
        loop {
            if let Some(Err(trouble)) = &waiting.result {
                return Err(trouble.clone()); // somebody gave it up
            }
            if let Some(job) = waiting.next(encoder)? {
                drop(waiting);
                self.changed.notify_all();
                return Ok(job);
            }
            if waiting.is_empty() {
                let more = self.changed.wait(waiting);
                waiting = more.unwrap_or_else(PoisonError::into_inner);
                since = Instant::now();
                continue;
            }
            match since.elapsed() {
                time if time > PATIENCE => return Err(Trouble::TooSlow),
                time if time > STUCK => waiting.fill_up_to_the_picture(),
                _ => {}
            }
            let later = self.changed.wait_timeout(waiting, ASK_AGAIN);
            waiting = later.unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}

fn carry_out(job: Job, encoder: &mut impl Encoder) -> Result<(), Trouble> {
    match job {
        Job::Picture(picture) => encoder.picture(&picture),
        Job::SamePicture(time) => encoder.same_picture(time),
        Job::Sound(track, start, samples) => encoder.sound(track, start, &samples),
        Job::Finish(end) => encoder.finish(end),
    }
}

/// What is seen from a moment on.
enum Seen {
    New(Picture),
    /// Still the one before.
    Same(Duration),
}

impl Seen {
    fn time(&self) -> Duration {
        match self {
            Seen::New(picture) => picture.time,
            Seen::Same(time) => *time,
        }
    }
}

struct Waiting {
    pace: Pace,
    /// For pictures.
    room: usize,
    /// How long one picture is seen.
    each: Duration,
    pictures: VecDeque<Seen>,
    tracks: Vec<Track>,
    /// From when on the last picture is seen that came.
    newest: Option<Duration>,
    left_out: u64,
    /// No more will come. The video is at least so long.
    end: Option<Duration>,
    /// Whether everything reaches up to the end.
    is_closed: bool,
    /// What came of it. Nothing while it is written.
    result: Option<Result<(), Trouble>>,
}

impl Waiting {
    fn new(format: &Format) -> Waiting {
        let bytes = u64::from(format.width.max(1)) * u64::from(format.height.max(1)) * 4;
        Waiting {
            pace: format.pace,
            room: (MEMORY / bytes).clamp(2, PICTURES) as usize,
            each: Duration::from_secs(1) / format.rate.clamp(1, 1_000),
            pictures: VecDeque::new(),
            tracks: format.sounds.iter().map(|it| Track::new(*it)).collect(),
            newest: None,
            left_out: 0,
            end: None,
            is_closed: false,
            result: None,
        }
    }

    fn is_empty(&self) -> bool {
        self.pictures.is_empty() && self.tracks.iter().all(|it| it.next().is_none())
    }

    fn has_room(&self) -> bool {
        let takes_memory = |it: &&Seen| matches!(it, Seen::New(_));
        self.pictures.iter().filter(takes_memory).count() < self.room
    }

    /// Nothing may come after the end or after an error.
    fn check(&self, time: Duration) -> Result<(), Trouble> {
        if let Some(Err(trouble)) = &self.result {
            return Err(trouble.clone());
        }
        match () {
            _ if self.end.is_some() => Err(Trouble::Broken(OVER.into())),
            _ if time > LONGEST => Err(Trouble::Broken(TOO_LONG.into())),
            _ => Ok(()),
        }
    }

    fn add_picture(&mut self, mut picture: Picture) -> Result<(), Trouble> {
        self.check(picture.time)?;
        if !picture.is_whole() {
            return Err(Trouble::Broken(NOT_WHOLE.into()));
        }
        match self.newest {
            // A player shows nothing before the first picture, so that one stands from the beginning.
            None => picture.time = Duration::ZERO,
            Some(newest) if picture.time <= newest => {
                self.left_out += 1;
                return Ok(());
            }
            Some(_) => {}
        }
        if !self.has_room() {
            // Not the one that just came. It may be the last one for a long time, if nothing changes on the screen after it.
            let last = self
                .pictures
                .iter()
                .rposition(|it| matches!(it, Seen::New(_)));
            last.and_then(|it| self.pictures.remove(it));
            self.left_out += 1;
        }
        let time = picture.time;
        self.newest = Some(time);
        self.pictures.push_back(Seen::New(picture));
        self.fill_gaps(time);
        Ok(())
    }

    fn add_sound(&mut self, track: usize, sound: &Sound) -> Result<(), Trouble> {
        self.check(sound.time)?;
        let track = self.tracks.get_mut(track);
        let track = track.ok_or_else(|| Trouble::Broken(NO_TRACK.into()))?;
        let lost = track.add(sound.time, &sound.samples);
        if self.pace == Pace::Patient && !lost.is_zero() {
            return Err(Trouble::Broken(NOT_TOGETHER.into()));
        }
        if track.waits() > SOUND {
            return Err(Trouble::TooSlow);
        }
        let end = track.end();
        self.fill_gaps(end);
        Ok(())
    }

    /// An encoder writes everything side by side, so a track without sound would hold up all others, and so would a screen on which
    /// nothing changes.
    fn fill_gaps(&mut self, now: Duration) {
        let safe = now.saturating_sub(LATE);
        for track in &mut self.tracks {
            track.fill_up_to(safe);
        }
        let Some(mut newest) = self.newest else {
            return;
        };
        while self.pace == Pace::Live && newest + STILL <= safe {
            newest += STILL;
            self.pictures.push_back(Seen::Same(newest));
        }
        self.newest = Some(newest);
    }

    fn fill_up_to_the_picture(&mut self) {
        if let Some(next) = self.pictures.front().map(Seen::time) {
            for track in &mut self.tracks {
                track.fill_up_to(next);
            }
        }
    }

    /// The earliest of all that the encoder takes now. Nothing if there is nothing to do yet.
    fn next(&mut self, encoder: &mut impl Encoder) -> Result<Option<Job>, Trouble> {
        if let Some(until) = self.end {
            self.close(until)?;
            if self.is_empty() {
                return Ok(self.end.map(Job::Finish));
            }
        }
        let sounds = self.tracks.iter().enumerate();
        let sounds =
            sounds.filter_map(|(index, track)| Some((track.next()?, Stream::Sound(index))));
        let picture = self.pictures.front().map(|it| (it.time(), Stream::Picture));
        let mut streams: Vec<(Duration, Stream)> = picture.into_iter().chain(sounds).collect();
        streams.sort_by_key(|it| it.0);
        for (_, stream) in streams {
            if encoder.is_ready(stream)? {
                return Ok(self.take(stream));
            }
        }
        Ok(None)
    }

    fn take(&mut self, stream: Stream) -> Option<Job> {
        match stream {
            Stream::Picture => self.pictures.pop_front().map(|it| match it {
                Seen::New(picture) => Job::Picture(picture),
                Seen::Same(time) => Job::SamePicture(time),
            }),
            Stream::Sound(index) => {
                let (start, samples) = self.tracks.get_mut(index)?.take()?;
                Some(Job::Sound(index, start, samples))
            }
        }
    }

    /// Once no more comes, the last picture and all tracks reach up to the same end.
    fn close(&mut self, until: Duration) -> Result<(), Trouble> {
        if self.is_closed {
            return Ok(());
        }
        let newest = self.newest.ok_or(Trouble::Empty)?;
        let longest = self.tracks.iter().map(Track::end).max().unwrap_or_default();
        let end = until.max(longest).max(newest + self.each);
        for track in &mut self.tracks {
            track.fill_up_to(end);
        }
        // Not every program knows how long the last picture is seen, but every one shows a picture that is there. Like all others of a
        // recording it begins where something can be cut.
        if end > newest + self.each * 2 {
            let last = Millis::whole(end - self.each);
            self.pictures.push_back(Seen::Same(last));
        }
        self.end = Some(end);
        self.is_closed = true;
        Ok(())
    }
}

const OVER: &str = "the recording is over already";
const TOO_LONG: &str = "it would be longer than a day";
const NOT_WHOLE: &str = "a picture has another size than it says";
const NO_TRACK: &str = "there is no such track of sound";
const NOT_TOGETHER: &str =
    "a part of the sound comes much later than the picture that belongs to it";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::RATE;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;

    /// Writes down what it gets.
    #[derive(Default)]
    struct Fake {
        takes: Vec<Stream>,
        pictures: Vec<(Duration, Option<u8>)>,
        sounds: [Vec<f32>; 2],
        end: Option<Duration>,
        /// Takes a picture only if both tracks reach up to this time before it.
        ahead: Option<Duration>,
    }

    impl Encoder for Fake {
        fn is_ready(&mut self, stream: Stream) -> Result<bool, Trouble> {
            let sound = (self.sounds[0].len() / 2).min(self.sounds[1].len() / 2);
            let sound = Duration::from_secs_f64(sound as f64 / f64::from(RATE));
            let last = self.pictures.last().map_or(Duration::ZERO, |it| it.0);
            let waits = self.ahead.is_some_and(|ahead| last > sound + ahead);
            Ok(self.takes.contains(&stream) && !(stream == Stream::Picture && waits))
        }
        fn picture(&mut self, picture: &Picture) -> Result<(), Trouble> {
            self.pictures.push((picture.time, Some(picture.pixels[0])));
            Ok(())
        }
        fn same_picture(&mut self, time: Duration) -> Result<(), Trouble> {
            self.pictures.push((time, None));
            Ok(())
        }
        fn sound(&mut self, track: usize, start: u64, samples: &[f32]) -> Result<(), Trouble> {
            assert_eq!(start as usize * 2, self.sounds[track].len(), "a gap");
            self.sounds[track].extend(samples);
            Ok(())
        }
        fn finish(&mut self, end: Duration) -> Result<(), Trouble> {
            self.end = Some(end);
            Ok(())
        }
    }

    const ALL: [Stream; 3] = [Stream::Picture, Stream::Sound(0), Stream::Sound(1)];
    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    fn fast() -> Fake {
        Fake {
            takes: ALL.to_vec(),
            ..Fake::default()
        }
    }

    fn format(pace: Pace, tracks: usize) -> Format {
        Format {
            width: 2,
            height: 2,
            rate: 30,
            sounds: vec![2; tracks],
            pace,
        }
    }

    fn live(tracks: usize) -> Waiting {
        Waiting::new(&format(Pace::Live, tracks))
    }

    fn picture(time: Duration, color: u8) -> Picture {
        Picture {
            time,
            width: 2,
            height: 2,
            pixels: vec![color; 16],
        }
    }

    /// A tenth of a second.
    fn sound(time: Duration) -> Sound {
        Sound {
            time,
            samples: vec![0.5; 9_600],
        }
    }

    /// Lets the encoder take what it takes.
    fn give(waiting: &mut Waiting, encoder: &mut Fake) {
        while encoder.end.is_none()
            && let Some(job) = waiting.next(encoder).unwrap()
        {
            carry_out(job, encoder).unwrap();
        }
    }

    #[test]
    fn a_slow_encoder_costs_pictures_and_no_sound() {
        let mut waiting = live(1);
        let mut busy = Fake::default();
        for index in 0..300 {
            let time = MILLI(index * 33);
            waiting.add_picture(picture(time, index as u8)).unwrap();
            if index % 3 == 0 {
                waiting
                    .add_sound(0, &sound(MILLI(index / 3 * 100)))
                    .unwrap();
            }
            give(&mut waiting, &mut busy);
            assert!(waiting.pictures.len() <= PICTURES as usize, "memory grows");
        }
        assert_eq!(waiting.left_out, 290);
        let mut encoder = fast();
        waiting.end = Some(Duration::ZERO);
        give(&mut waiting, &mut encoder);
        encoder.pictures.retain(|it| it.1.is_some());
        assert_eq!(encoder.pictures.len(), 10);
        assert_eq!(encoder.pictures[0], (Duration::ZERO, Some(0)));
        // The last one may stand for a long time, so it is never the one that is missing.
        assert_eq!(encoder.pictures[9], (MILLI(299 * 33), Some(43)));
        assert_eq!(encoder.sounds[0].len(), 960_000);
        assert!(encoder.sounds[0].iter().all(|it| *it == 0.5));
    }

    #[test]
    fn an_encoder_that_stands_still_ends_the_recording_before_the_memory_is_full() {
        let mut waiting = live(1);
        let all = (0..).map(|index| waiting.add_sound(0, &sound(MILLI(index * 100))));
        let count = all.take_while(Result::is_ok).count();
        assert_eq!(count, 300);
    }

    #[test]
    fn pictures_and_sound_go_out_in_the_order_of_their_time() {
        let mut waiting = live(1);
        for index in 0..5 {
            waiting.add_sound(0, &sound(MILLI(index * 100))).unwrap();
        }
        waiting.add_picture(picture(Duration::ZERO, 1)).unwrap();
        waiting.add_picture(picture(MILLI(250), 2)).unwrap();
        let mut encoder = fast();
        let mut before = Vec::new();
        while let Some(job) = waiting.next(&mut encoder).unwrap() {
            if matches!(job, Job::Picture(_)) {
                before.push(encoder.sounds[0].len() / 9_600);
            }
            carry_out(job, &mut encoder).unwrap();
        }
        assert_eq!(before, [0, 3]);
    }

    /// The sound of the computer, while nothing plays on Windows.
    #[test]
    fn a_track_without_sound_holds_up_nobody() {
        let mut waiting = live(2);
        let mut encoder = fast();
        for index in 0..100 {
            waiting.add_picture(picture(MILLI(index * 100), 1)).unwrap();
            waiting.add_sound(0, &sound(MILLI(index * 100))).unwrap();
            give(&mut waiting, &mut encoder);
        }
        let silent = encoder.sounds[1].len() / 2;
        assert!(silent >= 7 * RATE as usize, "only {silent} samples");
        // When it plays again, its sound is at its own time.
        waiting
            .add_sound(1, &sound(Duration::from_secs(10)))
            .unwrap();
        waiting.end = Some(Duration::ZERO);
        give(&mut waiting, &mut encoder);
        assert_eq!(encoder.sounds[0].len(), encoder.sounds[1].len());
        let first = encoder.sounds[1].iter().position(|it| *it != 0.0);
        assert_eq!(first, Some(960_000));
    }

    /// Some systems send a picture only when something changes.
    #[test]
    fn a_picture_that_stands_still_is_in_the_video_until_the_end() {
        let mut waiting = live(1);
        let mut encoder = fast();
        waiting.add_picture(picture(MILLI(70), 1)).unwrap();
        for index in 0..100 {
            waiting.add_sound(0, &sound(MILLI(index * 100))).unwrap();
            give(&mut waiting, &mut encoder);
        }
        let seconds = encoder.pictures.iter().map(|it| it.0.as_secs());
        assert_eq!(seconds.collect::<Vec<_>>(), (0..=8).collect::<Vec<_>>());
        assert!(encoder.pictures[1..].iter().all(|it| it.1.is_none()));
        waiting.end = Some(Duration::from_secs(12));
        give(&mut waiting, &mut encoder);
        assert_eq!(encoder.end, Some(Duration::from_secs(12)));
        let last = encoder.pictures.last().unwrap().0;
        assert!(last > Duration::from_millis(11_900) && last < Duration::from_secs(12));
        assert_eq!(encoder.sounds[0].len(), 12 * RATE as usize * 2);
    }

    /// A person cuts only at whole thousandths of a second. The sound ends somewhere in between.
    #[test]
    fn the_last_picture_begins_where_something_can_be_cut() {
        let mut waiting = live(1);
        waiting.add_picture(picture(Duration::ZERO, 1)).unwrap();
        let late = Duration::from_micros(902_055);
        waiting.add_sound(0, &sound(late)).unwrap();
        waiting.end = Some(Duration::ZERO);
        let mut encoder = fast();
        give(&mut waiting, &mut encoder);
        assert_eq!(
            encoder.pictures,
            [(Duration::ZERO, Some(1)), (MILLI(968), None)]
        );
    }

    #[test]
    fn pictures_that_go_back_in_time_are_left_out() {
        let mut waiting = live(0);
        for (time, color) in [(0, 1), (100, 2), (100, 3), (50, 4), (150, 5)] {
            waiting.add_picture(picture(MILLI(time), color)).unwrap();
        }
        let mut encoder = fast();
        give(&mut waiting, &mut encoder);
        let colors: Vec<_> = encoder.pictures.iter().filter_map(|it| it.1).collect();
        assert_eq!((colors, waiting.left_out), (vec![1, 2, 5], 2));
    }

    #[test]
    fn nonsense_is_refused_in_words() {
        let mut waiting = live(1);
        let broken = |words: &str| Err(Trouble::Broken(words.into()));
        assert_eq!(
            waiting.add_picture(picture(Duration::MAX, 1)),
            broken(TOO_LONG)
        );
        assert_eq!(
            waiting.add_sound(0, &sound(Duration::MAX)),
            broken(TOO_LONG)
        );
        assert_eq!(
            waiting.add_sound(1, &sound(Duration::ZERO)),
            broken(NO_TRACK)
        );
        let small = Picture {
            width: 200,
            ..picture(Duration::ZERO, 1)
        };
        assert_eq!(waiting.add_picture(small), broken(NOT_WHOLE));
        waiting.end = Some(Duration::ZERO);
        assert_eq!(waiting.add_sound(0, &sound(Duration::ZERO)), broken(OVER));
        assert!(matches!(waiting.next(&mut fast()), Err(Trouble::Empty)));
    }

    /// Saving a video has all the time it needs, and nothing of it may be missing.
    #[test]
    fn a_patient_writer_waits_for_the_encoder() {
        let mut format = format(Pace::Patient, 1);
        format.rate = 10;
        let line = Line::new(&format);
        let is_open = AtomicBool::new(false);
        thread::scope(|scope| {
            let encoder = scope.spawn(|| {
                thread::sleep(MILLI(30));
                assert!(!is_open.load(Ordering::SeqCst), "nobody waited");
                let mut encoder = fast();
                line.run(&mut encoder).unwrap();
                encoder
            });
            for index in 0..60 {
                let time = MILLI(index * 100);
                line.add_picture(picture(time, index as u8)).unwrap();
                line.add_sound(0, &sound(time)).unwrap();
            }
            is_open.store(true, Ordering::SeqCst);
            line.finish(Duration::ZERO).unwrap();
            let encoder = encoder.join().unwrap();
            assert_eq!((encoder.pictures.len(), line.left_out()), (60, 0));
            assert_eq!(encoder.sounds[0].len(), 60 * 9_600);
            assert_eq!(line.finish(Duration::ZERO), Ok(()), "asked twice");
        });
    }

    /// The video goes on after the sound has ended, and the system wants both side by side.
    #[test]
    fn a_track_that_ends_early_stops_nobody_who_is_patient() {
        let line = Line::new(&format(Pace::Patient, 2));
        thread::scope(|scope| {
            let encoder = scope.spawn(|| {
                let mut encoder = fast();
                encoder.ahead = Some(MILLI(200));
                line.run(&mut encoder).unwrap();
                encoder
            });
            for index in 0..30 {
                line.add_picture(picture(MILLI(index * 100), 1)).unwrap();
            }
            line.finish(Duration::ZERO).unwrap();
            assert_eq!(encoder.join().unwrap().pictures.len(), 30);
        });
    }

    #[test]
    fn an_error_of_the_encoder_reaches_whoever_writes() {
        struct Full;
        impl Encoder for Full {
            fn is_ready(&mut self, _: Stream) -> Result<bool, Trouble> {
                Ok(true)
            }
            fn picture(&mut self, _: &Picture) -> Result<(), Trouble> {
                Err(Trouble::NoSpace)
            }
            fn same_picture(&mut self, _: Duration) -> Result<(), Trouble> {
                Ok(())
            }
            fn sound(&mut self, _: usize, _: u64, _: &[f32]) -> Result<(), Trouble> {
                Ok(())
            }
            fn finish(&mut self, _: Duration) -> Result<(), Trouble> {
                Ok(())
            }
        }
        let line = Line::new(&format(Pace::Live, 0));
        line.add_picture(picture(Duration::ZERO, 1)).unwrap();
        assert_eq!(line.run(&mut Full), Err(Trouble::NoSpace));
        let more = line.add_picture(picture(MILLI(100), 1));
        assert_eq!(more, Err(Trouble::NoSpace));
        assert_eq!(line.finish(Duration::ZERO), Err(Trouble::NoSpace));
    }
}
