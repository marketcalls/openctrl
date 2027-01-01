//! My voice. Both systems give it through the same library, so it is here once.

use super::pieces::{Piece, Pieces};
use super::source::Opened;
use super::{Trouble, system};
use crate::microphone::{self, Converter, Heard, Permission};
use crate::video::Sound;
use openctrl_core::film::{RATE, Source};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

/// The first sound of a wireless headset can take two seconds.
const PATIENCE: Duration = Duration::from_secs(4);
/// A microphone that works gives something all the time, also when nobody speaks.
const SILENT: Duration = Duration::from_secs(3);
/// How often it is opened again, one after the other, because it changed or stopped. A headset changes when it begins to play.
const TRIES: u32 = 5;
/// After so long without a change these are forgotten.
const SETTLED: Duration = Duration::from_secs(10);
/// So many pieces wait at most, which is several seconds. Each is some hundredths of a second long.
const WAITING: usize = 500;
const TICK: Duration = Duration::from_millis(100);

/// What [`Sources::voice`](super::source::Sources::voice) does. The microphone may also be open for what the person says to openctrl,
/// and both get all of it.
///
/// It is the same microphone that openctrl hears its orders with: the one that the person chose, and otherwise that of the system,
/// but not a headset whose music would get worse. So whoever could say "record with my voice" is heard in the video too.
pub(super) fn open(microphone: Option<&str>, pieces: &Pieces) -> Result<Opened, Trouble> {
    if microphone::permission() != Permission::Allowed {
        return Err(Trouble::NotAllowed(Source::Voice));
    }
    microphone::prepare();
    let all = microphone::list()?;
    let chosen = microphone::choose(&all, microphone);
    let chosen = chosen.ok_or(Trouble::Missing(Source::Voice))?;
    let id = chosen.microphone.id.clone();
    let open = move |tell: SyncSender<Came>| {
        microphone::prepare();
        let trouble = tell.clone();
        // Both are called by a thread of the system that must not wait. If nobody takes the sound for seconds, it is lost.
        let sound = move |samples, at| drop(tell.try_send(Came::Sound(samples, at)));
        let interrupted = move |heard| drop(trouble.try_send(Came::Other(heard)));
        microphone::listen(&id, sound, interrupted)
    };
    record(open, pieces, PATIENCE)
}

/// What comes from the thread of the system.
enum Came {
    /// One channel, and when the first sample was heard, by the clock of the system.
    Sound(Vec<f32>, Duration),
    Other(Heard),
}

/// Ends the thread that has the microphone, and that one turns it off.
struct Running(Arc<AtomicBool>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// `open` turns the microphone on until what it gives back is dropped. This waits for the first sound.
fn record<S>(
    open: impl Fn(SyncSender<Came>) -> Result<(S, u32), microphone::Trouble> + Send + 'static,
    pieces: &Pieces,
    patience: Duration,
) -> Result<Opened, Trouble> {
    let end = Arc::new(AtomicBool::new(false));
    let running = Running(end.clone());
    let (tell, began) = channel();
    let listener = Listener {
        pieces: pieces.clone(),
        end,
        began: Some(tell),
        changed: Instant::now(),
        tries: 0,
    };
    let thread = thread::Builder::new().name("recording voice".into());
    let thread = thread.spawn(move || listener.run(open));
    thread.map_err(|why| Trouble::Failed(why.to_string()))?;
    match began.recv_timeout(patience) {
        Ok(Ok(())) => Ok(Box::new(running)),
        Ok(Err(why)) => Err(why.into()),
        Err(_) => Err(Trouble::Failed(NO_SOUND.into())),
    }
}

const NO_SOUND: &str = "The microphone gives no sound";

struct Listener {
    pieces: Pieces,
    end: Arc<AtomicBool>,
    /// Whoever waits for the first sound. Gone when it came.
    began: Option<Sender<Result<(), microphone::Trouble>>>,
    /// When it was opened the last time, and how often shortly after each other.
    changed: Instant,
    tries: u32,
}

impl Listener {
    fn run<S>(mut self, open: impl Fn(SyncSender<Came>) -> Result<(S, u32), microphone::Trouble>) {
        loop {
            let (tell, came) = sync_channel(WAITING);
            let why = match open(tell) {
                Ok((stream, rate)) => {
                    let why = self.listen(&came, rate);
                    drop(stream);
                    why
                }
                Err(why) => Some(why),
            };
            if self.end.load(Ordering::Relaxed) {
                return;
            }
            if self.changed.elapsed() > SETTLED {
                self.tries = 0;
            }
            (self.changed, self.tries) = (Instant::now(), self.tries + 1);
            // Without a reason it only works differently from now on, and is opened again.
            let why = why.or_else(|| {
                let is_enough = self.tries >= TRIES;
                is_enough.then(|| microphone::Trouble::Broken("it changes all the time".into()))
            });
            if let Some(why) = why {
                self.lost(why);
                return;
            }
        }
    }

    /// Until it changes, which has no reason, or until it does not go on.
    fn listen(&mut self, came: &Receiver<Came>, rate: u32) -> Option<microphone::Trouble> {
        let mut ears = Ears::new(rate);
        let mut last = Instant::now();
        while !self.end.load(Ordering::Relaxed) {
            match came.recv_timeout(TICK) {
                Ok(Came::Sound(samples, at)) => {
                    last = Instant::now();
                    self.hear(&mut ears, samples, at, rate);
                }
                Ok(Came::Other(Heard::Ended(why))) => return Some(why),
                Ok(Came::Other(_)) => return None,
                Err(RecvTimeoutError::Timeout) if last.elapsed() < SILENT => {}
                // It is opened again, and if that does not help, it is lost after some tries.
                Err(_) => return None,
            }
        }
        None
    }

    fn hear(&mut self, ears: &mut Ears, samples: Vec<f32>, at: Duration, rate: u32) {
        let length = Duration::from_secs_f64(samples.len() as f64 / f64::from(rate.max(1)));
        let at = likely(at, system::stamp(), length);
        if let Some(began) = self.began.take() {
            let _ = began.send(Ok(())); // whoever waited may have given up
        }
        let clock = self.pieces.clock();
        let sound = ears.hear(at, samples);
        // What was heard before the clock was started is not wanted.
        let sound = sound.and_then(|it| {
            let time = clock.of_system(it.time)?;
            Some(Sound { time, ..it })
        });
        if let Some(sound) = sound {
            self.pieces.give(Piece::Voice(sound));
        }
    }

    fn lost(&mut self, why: microphone::Trouble) {
        match self.began.take() {
            Some(began) => {
                let _ = began.send(Err(why)); // as above
            }
            None => {
                let words = format!("Your voice is not recorded any more: {why}");
                self.pieces.give(Piece::Lost(Source::Voice, words));
            }
        }
    }
}

/// When a piece of this length was heard. A driver can say nonsense about it, or nothing. Then it was just now.
fn likely(at: Duration, now: Duration, length: Duration) -> Duration {
    const FAR: Duration = Duration::from_secs(2);
    match at.abs_diff(now) > FAR + length {
        true => now.saturating_sub(length),
        false => at,
    }
}

/// When each sample was heard, by the clock of the computer.
///
/// A microphone has a clock of its own that runs a little too fast or too slow. So its samples are never counted to know the time:
/// each piece comes with the moment at which it was heard, and only within a piece the samples are counted. What is too much or too
/// little in the end is taken out or put in by whoever writes the file.
struct Times {
    /// Samples a second that the microphone says it gives.
    rate: u32,
    /// How many came before the newest piece, and when that began.
    before: u64,
    at: Duration,
    /// How many came in all, and how many were given on with the rate of a video.
    came: u64,
    given: u64,
}

impl Times {
    fn new(rate: u32) -> Times {
        Times {
            rate: rate.max(1),
            before: 0,
            at: Duration::ZERO,
            came: 0,
            given: 0,
        }
    }

    /// So many samples came, and the first one was heard then.
    fn came(&mut self, at: Duration, samples: u64) {
        (self.before, self.at) = (self.came, at);
        self.came += samples;
    }

    /// So many are given on. Gives back when the first of them was heard.
    fn given(&mut self, samples: u64) -> Duration {
        let (ours, theirs) = (i128::from(RATE), i128::from(self.rate));
        // In such small parts of a second both are whole numbers. What was held back is from before the newest piece.
        let after = i128::from(self.given) * theirs - i128::from(self.before) * ours;
        let after = after * 1_000_000_000 / (ours * theirs);
        self.given += samples;
        let apart = Duration::from_nanos(u64::try_from(after.unsigned_abs()).unwrap_or(u64::MAX));
        match after < 0 {
            true => self.at.saturating_sub(apart),
            false => self.at + apart,
        }
    }
}

/// Turns what the microphone gives into what a video wants.
struct Ears {
    times: Times,
    /// Nothing if nothing has to be changed.
    converter: Option<Converter>,
}

impl Ears {
    fn new(rate: u32) -> Ears {
        Ears {
            times: Times::new(rate),
            converter: (rate != RATE).then(|| Converter::between(rate, RATE)),
        }
    }

    /// One channel, and when its first sample was heard. Nothing if all of it is still held back.
    fn hear(&mut self, at: Duration, samples: Vec<f32>) -> Option<Sound> {
        self.times.came(at, samples.len() as u64);
        let samples = match &mut self.converter {
            Some(converter) => {
                let mut converted = Vec::new();
                converter.convert(&samples, &mut converted);
                converted
            }
            None => samples,
        };
        let time = self.times.given(samples.len() as u64);
        (!samples.is_empty()).then_some(Sound { time, samples })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::clock::Clock;
    use openctrl_core::film::time;
    use std::sync::Mutex;

    /// `wrong` is by how many parts in a million the clock of the microphone is too fast. Gives back how far the times of the pieces
    /// are from the truth at most, in seconds.
    fn apart(rate: u32, wrong: f64, hours: f64) -> f64 {
        let real = f64::from(rate) * (1.0 + wrong / 1e6);
        let piece = u64::from(rate / 100);
        let mut times = Times::new(rate);
        let (mut came, mut given) = (0_u64, 0_u64);
        let mut most = 0.0_f64;
        while (came as f64) < hours * 3_600.0 * real {
            let heard = came as f64 / real;
            // The system says it with a small tremble.
            let trembling = (came / piece % 7) as f64 * 1e-4;
            times.came(Duration::from_secs_f64(heard + trembling), piece);
            came += piece;
            // The converter keeps the last thousandths of a second back.
            let held = u64::from(rate / 300);
            let ready = (came - held.min(came)) * u64::from(RATE) / u64::from(rate);
            let first = times.given(ready - given).as_secs_f64();
            let truth = given as f64 * f64::from(rate) / f64::from(RATE) / real;
            if ready > given {
                most = most.max((first - truth).abs());
            }
            given = ready;
        }
        most
    }

    #[test]
    fn a_microphone_with_a_wrong_clock_stays_together_with_the_pictures_for_an_hour() {
        for rate in [48_000, 44_100, 16_000] {
            for wrong in [200.0, -200.0, 0.0] {
                let apart = apart(rate, wrong, 1.0);
                println!("{rate} {wrong}: {apart} s apart at most");
                assert!(apart < 0.001, "{rate} {wrong}: {apart} s");
            }
        }
    }

    /// Whatever is done to the sound on its way, somebody who claps is heard when one sees it.
    #[test]
    fn a_clap_is_heard_when_it_happened() {
        for rate in [48_000_u32, 44_100, 16_000] {
            let began = Duration::from_millis(2_500);
            let clap = rate / 4 + 7;
            let mut ears = Ears::new(rate);
            let each = rate / 100;
            let mut heard = Vec::new();
            for piece in 0..50 {
                let first = piece * each;
                let samples = (first..first + each).map(|it| f32::from(u8::from(it == clap)));
                let at = began + Duration::from_secs_f64(f64::from(first) / f64::from(rate));
                let Some(sound) = ears.hear(at, samples.collect()) else {
                    continue;
                };
                let all = sound.samples.iter().enumerate();
                let all = all.map(|(index, it)| (it.abs(), sound.time + time(index as u64)));
                heard.extend(all);
            }
            let loudest = heard.iter().max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
            let wanted = began.as_secs_f64() + f64::from(clap) / f64::from(rate);
            let apart = (loudest.1.as_secs_f64() - wanted).abs();
            assert!(apart < 0.000_1, "{rate}: {apart} s, {loudest:?}");
            assert!(heard.len() > 23_000, "{rate}: {}", heard.len());
        }
    }

    /// A made-up microphone. It says what it gets to say each time it is opened, and the last one goes on until it is turned off.
    struct Made {
        opened: Arc<Mutex<Vec<SyncSender<Came>>>>,
        pieces: Pieces,
    }

    /// Longer than any computer needs, and the tests end as soon as it happens.
    const LONG: Duration = Duration::from_secs(30);

    impl Made {
        fn new() -> Made {
            Made {
                opened: Arc::default(),
                pieces: Pieces::new(Clock::start()),
            }
        }

        /// Gives its first sound at once.
        fn open(&self, rate: u32) -> Result<Opened, Trouble> {
            let opened = self.opened.clone();
            let open = move |tell: SyncSender<Came>| {
                let _ = tell.try_send(sound(0.5));
                opened.lock().unwrap().push(tell.clone());
                Ok((tell, rate))
            };
            record(open, &self.pieces, LONG)
        }

        fn say(&self, came: Came) {
            let opened = self.opened.lock().unwrap();
            let _ = opened.last().unwrap().try_send(came);
        }

        fn wait_for(&self, times: usize) {
            let end = Instant::now() + LONG;
            while self.opened.lock().unwrap().len() < times {
                assert!(Instant::now() < end, "it was not opened again");
                thread::sleep(Duration::from_millis(5));
            }
        }

        fn next(&self) -> Piece {
            self.pieces.next(LONG).expect("nothing came")
        }
    }

    fn sound(loud: f32) -> Came {
        Came::Sound(vec![loud; 480], system::stamp())
    }

    #[test]
    fn it_begins_with_the_first_sound_and_goes_on_when_the_microphone_changes() {
        let made = Made::new();
        let voice = made.open(RATE).unwrap();
        let Piece::Voice(first) = made.next() else {
            panic!("the first sound is missing");
        };
        assert_eq!(first.samples, vec![0.5; 480]);
        assert!(first.time <= made.pieces.clock().now());
        made.say(Came::Other(Heard::Changed));
        made.wait_for(2);
        made.say(sound(0.25));
        let all = [made.next(), made.next()];
        let loud = all.iter().map(|it| match it {
            Piece::Voice(sound) => sound.samples[0],
            _ => panic!("it is still there"),
        });
        assert_eq!(loud.collect::<Vec<_>>(), [0.5, 0.25]);
        // The thread ends by itself and turns it off.
        drop(voice);
        let end = Instant::now() + LONG;
        while Arc::strong_count(&made.opened) > 1 {
            assert!(Instant::now() < end, "the microphone is still on");
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_microphone_that_disappears_is_said_in_words() {
        let made = Made::new();
        let _voice = made.open(RATE).unwrap();
        made.next();
        made.say(Came::Other(Heard::Ended(microphone::Trouble::Gone)));
        let Piece::Lost(Source::Voice, why) = made.next() else {
            panic!("nobody said it");
        };
        assert!(why.contains("not connected"), "{why}");
    }

    #[test]
    fn one_that_cannot_be_opened_or_stays_silent_begins_nothing() {
        let pieces = Pieces::new(Clock::start());
        let refused = |_| Err::<((), u32), _>(microphone::Trouble::NotAllowed);
        let why = record(refused, &pieces, LONG).err();
        assert_eq!(why, Some(Trouble::NotAllowed(Source::Voice)));
        let silent = |tell: SyncSender<Came>| Ok((tell, RATE));
        let why = record(silent, &pieces, Duration::from_millis(50)).err();
        assert_eq!(why, Some(Trouble::Failed(NO_SOUND.into())));
        assert!(pieces.next(Duration::ZERO).is_none());
    }

    #[test]
    fn a_time_that_makes_no_sense_is_now() {
        let (now, length) = (Duration::from_secs(100), Duration::from_millis(10));
        let usual = now - Duration::from_millis(30);
        assert_eq!(likely(usual, now, length), usual);
        assert_eq!(likely(Duration::ZERO, now, length), now - length);
        assert_eq!(likely(now * 2, now, length), now - length);
    }

    /// Speak for five seconds. What was heard is thrown away at once.
    #[test]
    #[ignore = "turns on the microphone"]
    fn a_real_microphone_gives_its_sound_with_the_right_times() {
        let pieces = Pieces::new(Clock::start());
        let voice = open(None, &pieces).unwrap();
        let (mut length, mut last, mut most) = (Duration::ZERO, None, Duration::ZERO);
        while length < Duration::from_secs(5) {
            let Some(Piece::Voice(sound)) = pieces.next(LONG) else {
                panic!("it stopped");
            };
            if let Some(last) = last {
                most = most.max(sound.time.abs_diff(last));
            }
            let piece = time(sound.samples.len() as u64);
            last = Some(sound.time + piece);
            length += piece;
        }
        let late = pieces.clock().now().saturating_sub(last.unwrap());
        drop(voice);
        println!(
            "the pieces are at most {most:?} apart, and arrive {late:?} after they were heard"
        );
        assert!(most < Duration::from_millis(40), "{most:?}");
        assert!(late < Duration::from_millis(500), "{late:?}");
    }
}
