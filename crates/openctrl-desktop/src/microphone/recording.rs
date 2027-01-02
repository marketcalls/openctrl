//! What happens between the device and whoever listens: the sound in pieces, a device that changes or disappears, and a
//! microphone that delivers only silence.

use super::Trouble;
use super::convert::{Converter, RATE};
use std::fmt;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq)]
pub enum Event {
    /// The next piece, without gaps. `level` is for the meter: 0 is silence, 1 is very loud. The last sample was heard at `until`,
    /// however long it has waited here since.
    Sound {
        samples: Vec<f32>,
        level: f32,
        until: Instant,
    },
    /// Nothing but plain silence so far, so it is muted or something keeps the sound away. Comes once at most, and it is wrong
    /// as soon as `Recorder::hears` is true. The recording goes on.
    OnlySilence,
    /// No more sound will come. What came before is good.
    Ended(Trouble),
}

/// Without the sound.
impl fmt::Debug for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Event::Sound { samples, level, .. } => {
                write!(f, "Sound({} at {level})", samples.len())
            }
            Event::OnlySilence => f.write_str("OnlySilence"),
            Event::Ended(trouble) => write!(f, "Ended({trouble:?})"),
        }
    }
}

/// What a device tells, from a thread of the system.
pub enum Heard {
    /// One channel, and when its first sample was heard.
    Sound(Vec<f32>, Instant),
    /// It works differently from now on, such as a headset that switches from music to talking. Has to be opened again.
    Changed,
    Ended(Trouble),
}

/// A microphone, or the one of a test.
pub trait Device {
    /// Sound comes until this is dropped.
    type Stream;

    /// Also says how many samples a second it delivers.
    fn open(&self, tell: Sender<Heard>) -> Result<(Self::Stream, u32), Trouble>;
}

/// How often a device may change before it is settled.
const CHANGES: u32 = 5;
/// After so much sound it is, and the changes are counted anew. A headset may switch with every video, for hours.
const SETTLED: usize = 5 * RATE as usize;

pub struct Recorder<D: Device> {
    device: D,
    open: Option<Open<D::Stream>>,
    changes: u32,
    /// The samples since it changed last.
    since_change: usize,
    silence: Silence,
    /// When the last sample so far was heard.
    until: Instant,
    ended: Option<Trouble>,
}

struct Open<S> {
    stream: S,
    /// Samples a second.
    rate: u32,
    heard: Receiver<Heard>,
    converter: Converter,
}

impl<S> Open<S> {
    fn new(device: &impl Device<Stream = S>) -> Result<Open<S>, Trouble> {
        let (tell, heard) = channel();
        let (stream, rate) = device.open(tell)?;
        Ok(Open {
            stream,
            rate,
            heard,
            converter: Converter::new(rate),
        })
    }

    /// Turns it off, and takes what still waits.
    fn close(mut self, into: &mut Vec<f32>) {
        drop(self.stream);
        for heard in self.heard.try_iter() {
            if let Heard::Sound(sound, _) = heard {
                self.converter.convert(&sound, into);
            }
        }
        self.converter.finish(into);
    }
}

impl<D: Device> Recorder<D> {
    /// `patience` is how long it waits for the first sound before it says that there is none.
    pub fn start(device: D, patience: Duration) -> Result<Recorder<D>, Trouble> {
        let open = Open::new(&device)?;
        Ok(Recorder {
            device,
            open: Some(open),
            changes: 0,
            since_change: 0,
            silence: Silence::new(patience),
            until: Instant::now(),
            ended: None,
        })
    }

    /// Waits for the next event, but not longer than `limit`.
    pub fn next(&mut self, limit: Duration) -> Option<Event> {
        let end = Instant::now() + limit;
        loop {
            if self.silence.is_noticed() {
                return Some(Event::OnlySilence);
            }
            let Some(open) = &self.open else {
                let trouble = self.ended.clone().unwrap_or(Trouble::Gone);
                return Some(Event::Ended(trouble));
            };
            let left = end.saturating_duration_since(Instant::now());
            let wait = self.silence.wait().map_or(left, |wait| wait.min(left));
            let heard = match open.heard.recv_timeout(wait) {
                Ok(heard) => heard,
                Err(RecvTimeoutError::Disconnected) => Heard::Ended(Trouble::Gone),
                Err(RecvTimeoutError::Timeout) if left.is_zero() => return None,
                Err(RecvTimeoutError::Timeout) => continue,
            };
            let samples = self.take(heard);
            if !samples.is_empty() {
                self.since_change += samples.len();
                if self.since_change >= SETTLED {
                    self.changes = 0;
                }
                self.silence.listen(&samples);
                let level = level(&samples);
                return Some(Event::Sound {
                    samples,
                    level,
                    until: self.until,
                });
            }
        }
    }

    /// Whether anything but plain silence came. Only from then on it is true to tell the person to speak.
    pub fn hears(&self) -> bool {
        self.silence.is_over
    }

    /// Turns the microphone off and gives the sound that `next` has not given yet.
    pub fn finish(mut self) -> Vec<f32> {
        let mut rest = Vec::new();
        if let Some(open) = self.open.take() {
            open.close(&mut rest);
        }
        rest
    }

    /// This one and all that wait behind it, in one piece.
    fn take(&mut self, first: Heard) -> Vec<f32> {
        let mut samples = Vec::new();
        let mut next = Some(first);
        while let Some(heard) = next {
            match heard {
                Heard::Sound(sound, since) => {
                    if let Some(open) = &mut self.open {
                        open.converter.convert(&sound, &mut samples);
                        let length = sound.len() as f64 / f64::from(open.rate.max(1));
                        self.until = since + Duration::from_secs_f64(length);
                    }
                }
                Heard::Changed => self.open_again(&mut samples),
                Heard::Ended(trouble) => self.end(trouble, &mut samples),
            }
            let open = self.open.as_ref();
            next = open.and_then(|open| open.heard.try_recv().ok());
        }
        samples
    }

    fn open_again(&mut self, samples: &mut Vec<f32>) {
        if let Some(open) = self.open.take() {
            open.close(samples);
        }
        self.changes += 1;
        self.since_change = 0;
        if self.changes > CHANGES {
            return self.end(Trouble::Broken("it changes all the time".into()), samples);
        }
        match Open::new(&self.device) {
            Ok(open) => self.open = Some(open),
            Err(trouble) => self.end(trouble, samples),
        }
    }

    fn end(&mut self, trouble: Trouble, samples: &mut Vec<f32>) {
        if let Some(open) = self.open.take() {
            open.close(samples);
        }
        self.ended = Some(trouble);
    }
}

/// Notices a microphone that delivers nothing. A real one always has a little noise, also in a quiet room.
struct Silence {
    since: Instant,
    patience: Duration,
    samples: usize,
    is_over: bool,
    was_noticed: bool,
}

/// The smallest step of a microphone with 16 bits is a little larger.
const NOTHING: f32 = 0.000_02;

impl Silence {
    fn new(patience: Duration) -> Silence {
        Silence {
            since: Instant::now(),
            patience,
            samples: 0,
            is_over: false,
            was_noticed: false,
        }
    }

    fn listen(&mut self, samples: &[f32]) {
        self.is_over |= samples.iter().any(|sample| sample.abs() > NOTHING);
        self.samples += samples.len();
    }

    /// True once at most: after a second of it, or if hardly anything arrives.
    fn is_noticed(&mut self) -> bool {
        let is_long = self.samples >= RATE as usize || self.since.elapsed() >= self.patience;
        let is_new = is_long && !self.is_over && !self.was_noticed;
        self.was_noticed |= is_new;
        is_new
    }

    fn wait(&self) -> Option<Duration> {
        let waits = !self.is_over && !self.was_noticed;
        waits.then(|| self.patience.saturating_sub(self.since.elapsed()))
    }
}

/// How loud it is, from 0 to 1. A normal voice is around the middle.
pub fn level(samples: &[f32]) -> f32 {
    let sum: f32 = samples.iter().map(|sample| sample * sample).sum();
    let decibels = 10.0 * (sum / samples.len().max(1) as f32).log10();
    ((decibels + 60.0) / 50.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    const SOON: Duration = Duration::from_secs(5);
    const AT_ONCE: Duration = Duration::from_millis(1);

    /// A microphone that does what the test says. Every opening gets the next rate, or the next trouble.
    #[derive(Clone, Default)]
    struct Fake(Rc<RefCell<State>>);

    #[derive(Default)]
    struct State {
        openings: Vec<Result<u32, Trouble>>,
        tell: Option<Sender<Heard>>,
        open: usize,
    }

    struct Stream(Rc<RefCell<State>>);

    impl Drop for Stream {
        fn drop(&mut self) {
            self.0.borrow_mut().open -= 1;
        }
    }

    impl Device for Fake {
        type Stream = Stream;

        fn open(&self, tell: Sender<Heard>) -> Result<(Stream, u32), Trouble> {
            let mut state = self.0.borrow_mut();
            assert_eq!(state.open, 0, "the old one is closed first");
            let rate = state.openings.remove(0)?;
            state.tell = Some(tell);
            state.open += 1;
            Ok((Stream(self.0.clone()), rate))
        }
    }

    impl Fake {
        fn new(openings: &[Result<u32, Trouble>]) -> Fake {
            let fake = Fake::default();
            fake.0.borrow_mut().openings = openings.to_vec();
            fake
        }

        fn tell(&self, heard: Heard) {
            let state = self.0.borrow();
            let _ = state.tell.as_ref().unwrap().send(heard);
        }

        fn sound(&self, value: f32, samples: usize) {
            self.tell(Heard::Sound(vec![value; samples], Instant::now()));
        }

        fn is_open(&self) -> bool {
            self.0.borrow().open > 0
        }
    }

    fn start(fake: &Fake) -> Recorder<Fake> {
        Recorder::start(fake.clone(), SOON).unwrap()
    }

    fn samples(event: Option<Event>) -> usize {
        match event {
            Some(Event::Sound { samples, .. }) => samples.len(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn all_sound_arrives_also_the_last_bit() {
        let fake = Fake::new(&[Ok(48_000)]);
        let mut recorder = start(&fake);
        fake.sound(0.1, 24_000);
        fake.sound(0.1, 24_000);
        let first = samples(recorder.next(SOON));
        assert!(first > 15_900, "what waits comes in one piece: {first}");
        assert_eq!(recorder.next(AT_ONCE), None);
        fake.sound(0.1, 48_000);
        let rest = recorder.finish();
        assert_eq!(first + rest.len(), 2 * RATE as usize);
        assert!(!fake.is_open());
    }

    /// Somebody may read them much later, and a sentence is cut out of a recording by this time.
    #[test]
    fn it_says_when_the_sound_was_heard_and_not_when_it_was_read() {
        let fake = Fake::new(&[Ok(48_000)]);
        let mut recorder = start(&fake);
        let began = Instant::now();
        let second = Duration::from_secs(1);
        for number in 0..3 {
            let since = began + second * number;
            fake.tell(Heard::Sound(vec![0.1; 48_000], since));
        }
        let Some(Event::Sound { until, .. }) = recorder.next(SOON) else {
            panic!("nothing was heard");
        };
        assert_eq!(until, began + second * 3);
    }

    #[test]
    fn the_microphone_is_off_as_soon_as_nobody_listens() {
        let fake = Fake::new(&[Ok(16_000)]);
        let recorder = start(&fake);
        assert!(fake.is_open());
        drop(recorder);
        assert!(!fake.is_open());
    }

    #[test]
    fn what_was_said_before_the_headset_disconnected_stays() {
        let fake = Fake::new(&[Ok(16_000)]);
        let mut recorder = start(&fake);
        fake.sound(0.1, 1_600);
        fake.tell(Heard::Ended(Trouble::Gone));
        let first = samples(recorder.next(SOON));
        assert_eq!(recorder.next(SOON), Some(Event::Ended(Trouble::Gone)));
        assert!(!fake.is_open(), "off");
        let again = recorder.next(SOON);
        assert_eq!(again, Some(Event::Ended(Trouble::Gone)), "it stays so");
        assert_eq!(first + recorder.finish().len(), 1_600);
    }

    #[test]
    fn a_device_that_stops_without_a_word_is_gone() {
        let fake = Fake::new(&[Ok(16_000)]);
        let mut recorder = start(&fake);
        fake.0.borrow_mut().tell = None;
        assert_eq!(recorder.next(SOON), Some(Event::Ended(Trouble::Gone)));
    }

    #[test]
    fn a_headset_that_switches_to_talking_is_opened_again_without_a_gap() {
        let fake = Fake::new(&[Ok(48_000), Ok(24_000)]);
        let mut recorder = start(&fake);
        fake.sound(0.1, 4_800);
        fake.tell(Heard::Changed);
        let first = samples(recorder.next(SOON));
        assert_eq!(recorder.next(AT_ONCE), None);
        fake.sound(0.1, 2_400);
        let second = samples(recorder.next(SOON));
        assert!(fake.is_open());
        assert_eq!(first + second + recorder.finish().len(), 3_200);
    }

    #[test]
    fn a_device_that_never_settles_ends() {
        let fake = Fake::new(&vec![Ok(48_000); 50]);
        let mut recorder = start(&fake);
        for _ in 0..50 {
            fake.tell(Heard::Changed);
            if let Some(event) = recorder.next(AT_ONCE) {
                assert!(matches!(event, Event::Ended(Trouble::Broken(_))));
                assert!(!fake.is_open());
                return;
            }
        }
        panic!("it opens it again and again");
    }

    /// Hands-free is one recording for hours, and a headset may change with every video.
    #[test]
    fn a_headset_that_changes_now_and_then_is_no_fault() {
        let fake = Fake::new(&vec![Ok(16_000); 50]);
        let mut recorder = start(&fake);
        for _ in 0..20 {
            fake.tell(Heard::Changed);
            let next = recorder.next(AT_ONCE);
            assert!(!matches!(next, Some(Event::Ended(_))), "{next:?}");
            for _ in 0..5 {
                fake.sound(0.1, RATE as usize);
                samples(recorder.next(SOON));
            }
        }
        assert!(fake.is_open());
        // A little sound in between does not make it a good one.
        for _ in 0..50 {
            fake.tell(Heard::Changed);
            fake.sound(0.1, RATE as usize / 10);
            if let Some(Event::Ended(trouble)) = recorder.next(AT_ONCE) {
                return assert!(matches!(trouble, Trouble::Broken(_)));
            }
        }
        panic!("it opens it again and again");
    }

    #[test]
    fn a_device_that_does_not_open_again_ends() {
        let fake = Fake::new(&[Ok(48_000), Err(Trouble::Gone)]);
        let mut recorder = start(&fake);
        fake.tell(Heard::Changed);
        assert_eq!(recorder.next(SOON), Some(Event::Ended(Trouble::Gone)));
    }

    #[test]
    fn a_refused_start_says_so() {
        let fake = Fake::new(&[Err(Trouble::NotAllowed)]);
        let refused = Recorder::start(fake, SOON).err();
        assert_eq!(refused, Some(Trouble::NotAllowed));
    }

    #[test]
    fn a_muted_microphone_is_noticed_once() {
        let fake = Fake::new(&[Ok(16_000)]);
        let mut recorder = start(&fake);
        fake.sound(0.0, 8_000);
        let Some(Event::Sound { level, .. }) = recorder.next(SOON) else {
            panic!("the silence belongs to the recording");
        };
        assert_eq!(level, 0.0);
        assert_eq!(recorder.next(AT_ONCE), None, "half a second is too short");
        fake.sound(0.0, 8_100);
        samples(recorder.next(SOON));
        assert_eq!(recorder.next(AT_ONCE), Some(Event::OnlySilence));
        assert!(!recorder.hears());
        fake.sound(0.0, 32_000);
        samples(recorder.next(SOON));
        assert_eq!(recorder.next(AT_ONCE), None);
        fake.sound(0.1, 1_600);
        samples(recorder.next(SOON));
        assert!(recorder.hears(), "switched on again");
    }

    /// A quiet room is not plain silence: every microphone has a little noise.
    #[test]
    fn a_quiet_room_and_a_long_pause_are_not_a_muted_microphone() {
        let fake = Fake::new(&[Ok(16_000), Ok(16_000)]);
        let mut recorder = start(&fake);
        fake.sound(0.000_1, 48_000);
        samples(recorder.next(SOON));
        assert!(recorder.hears());
        fake.sound(0.0, 48_000);
        samples(recorder.next(SOON));
        assert_eq!(recorder.next(AT_ONCE), None);
    }

    #[test]
    fn a_microphone_that_sends_nothing_at_all_is_noticed() {
        const PATIENCE: Duration = Duration::from_millis(30);
        let fake = Fake::new(&[Ok(16_000)]);
        let start = Instant::now();
        let mut recorder = Recorder::start(fake.clone(), PATIENCE).unwrap();
        assert_eq!(recorder.next(SOON), Some(Event::OnlySilence));
        assert!(start.elapsed() >= PATIENCE, "it can still come");
        assert_eq!(recorder.next(AT_ONCE), None, "once");
        fake.sound(0.1, 1_600);
        samples(recorder.next(SOON));
        assert!(recorder.hears());
    }

    #[test]
    fn the_meter_moves_with_the_loudness() {
        let levels: Vec<f32> = [0.0, 0.000_1, 0.01, 0.1, 0.5, 1.0]
            .into_iter()
            .map(|value| level(&[value, -value, value, -value]))
            .collect();
        assert_eq!(levels[..2], [0.0, 0.0], "a quiet room");
        assert!(levels[2] > 0.2 && levels[3] > 0.6, "a voice: {levels:?}");
        assert!(levels.is_sorted());
        assert_eq!(levels[5], 1.0);
        assert_eq!(level(&[]), 0.0);
    }

    #[test]
    fn the_sound_is_never_printed() {
        let samples = vec![0.123_f32; 3];
        let text = format!(
            "{:?}",
            Event::Sound {
                samples,
                level: 0.5,
                until: Instant::now()
            }
        );
        assert_eq!(text, "Sound(3 at 0.5)");
    }
}
