//! My voice. Both systems give it through the same library, so it is here once.

use super::pieces::{Piece, Pieces};
use super::source::Opened;
use super::steady::{self, Steady};
use crate::film::Trouble;
use crate::microphone::{self, Heard, Permission};
use crate::video::Sound;
use openctrl_core::film::Source;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

/// The first sound of a wireless headset can take two seconds.
const PATIENCE: Duration = Duration::from_secs(4);
/// A microphone that works gives something all the time, also when nobody speaks.
const SILENT: Duration = Duration::from_secs(3);
/// How often it is opened again, one after the other, because it changed or stopped. A headset changes when it begins to play. After
/// that the person is told, and it is still looked for until the recording ends, but less often.
const TRIES: u32 = 5;
const AGAIN: Duration = Duration::from_millis(500);
const LATER: Duration = Duration::from_secs(3);
/// Only after so long the person hears that it is back. One that comes and goes would say so again and again.
const STAYS: Duration = Duration::from_secs(2);
/// After so long without a change these are forgotten.
const SETTLED: Duration = Duration::from_secs(10);
/// So many pieces wait at most, which is several seconds. Each is some hundredths of a second long.
const WAITING: usize = 500;
const TICK: Duration = Duration::from_millis(100);

/// What [`Sources::voice`](super::source::Sources::voice) does. The microphone may also be open for what the person says to openctrl,
/// and both get all of it.
///
/// It is the same microphone that openctrl hears its orders with: the one that the person chose, and otherwise that of the system,
/// but not a headset whose music would get worse. So whoever could say "record with my voice" is heard in the video too. If it is pulled
/// out, the same rule finds the next one.
pub(super) fn open(microphone: Option<&str>, pieces: &Pieces) -> Result<Opened, Trouble> {
    if microphone::permission() != Permission::Allowed {
        return Err(Trouble::NotAllowed(Source::Voice));
    }
    let wanted = microphone.map(str::to_owned);
    let open = move |tell: SyncSender<Came>| {
        microphone::prepare();
        let all = microphone::list()?;
        let chosen = microphone::choose(&all, wanted.as_deref());
        let chosen = chosen.ok_or(microphone::Trouble::Gone)?.microphone;
        let trouble = tell.clone();
        // Both are called by a thread of the system that must not wait. If nobody takes the sound for seconds, it is lost.
        let sound = move |samples, at, _| drop(tell.try_send(Came::Sound(samples, at)));
        let interrupted = move |heard| drop(trouble.try_send(Came::Other(heard)));
        let (stream, rate) = microphone::listen(&chosen.id, sound, interrupted)?;
        Ok(Open {
            stream,
            rate,
            name: chosen.name.clone(),
        })
    };
    record(open, pieces, PATIENCE)
}

/// A microphone that is on until `stream` is dropped.
struct Open<S> {
    stream: S,
    rate: u32,
    /// As the system calls it.
    name: String,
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

/// This waits for the first sound.
fn record<S>(
    open: impl Fn(SyncSender<Came>) -> Result<Open<S>, microphone::Trouble> + Send + 'static,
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
        name: None,
        is_lost: false,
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
    /// Of the microphone that hears the person, as far as they know.
    name: Option<String>,
    /// They were told that nobody hears them.
    is_lost: bool,
}

impl Listener {
    fn run<S>(mut self, open: impl Fn(SyncSender<Came>) -> Result<Open<S>, microphone::Trouble>) {
        loop {
            let (tell, came) = sync_channel(WAITING);
            let why = match open(tell) {
                Ok(on) => {
                    let why = self.listen(&came, on.rate, &on.name);
                    drop(on.stream);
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
            // Without a reason it only works differently from now on, and is opened again at once.
            let wait = match (&why, self.tries) {
                (_, TRIES..) => LATER,
                (Some(_), _) => AGAIN,
                (None, _) => Duration::ZERO,
            };
            let is_enough = self.tries >= TRIES;
            let why = why.or_else(|| {
                is_enough.then(|| microphone::Trouble::Broken("it changes all the time".into()))
            });
            if let Some(why) = why {
                // Whoever waits for the first sound decides what comes of it.
                if let Some(began) = self.began.take() {
                    let _ = began.send(Err(why)); // they may have given up
                    return;
                }
                if is_enough {
                    self.lost(&why);
                }
            }
            if self.is_over_after(wait) {
                return;
            }
        }
    }

    /// Waits so long, or until the recording is over.
    fn is_over_after(&self, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if self.end.load(Ordering::Relaxed) || left.is_zero() {
                return self.end.load(Ordering::Relaxed);
            }
            thread::sleep(left.min(TICK));
        }
    }

    /// Until it changes, which has no reason, or until it does not go on.
    fn listen(
        &mut self,
        came: &Receiver<Came>,
        rate: u32,
        name: &str,
    ) -> Option<microphone::Trouble> {
        let mut steady = Steady::new(rate, 1);
        let since = Instant::now();
        let mut last = since;
        let why = loop {
            if self.end.load(Ordering::Relaxed) {
                break None;
            }
            match came.recv_timeout(TICK) {
                Ok(Came::Sound(samples, at)) => {
                    last = Instant::now();
                    self.hear(&mut steady, &samples, at);
                    if !self.is_lost || since.elapsed() > STAYS {
                        self.hears(name);
                    }
                }
                Ok(Came::Other(Heard::Ended(why))) => break Some(why),
                Ok(Came::Other(_)) => break None,
                Err(RecvTimeoutError::Timeout) if last.elapsed() < SILENT => {}
                // It is opened again, and if that does not help, the person is told after some tries.
                Err(_) => break None,
            }
        };
        self.give(steady.finish());
        why
    }

    fn hear(&mut self, steady: &mut Steady, samples: &[f32], at: Duration) {
        if let Some(began) = self.began.take() {
            let _ = began.send(Ok(())); // whoever waited may have given up
        }
        let clock = self.pieces.clock();
        self.give(steady.take(&steady::Heard {
            at: clock.of_system(at),
            arrived: clock.now(),
            is_new: false,
            samples,
        }));
    }

    fn give(&self, sounds: impl IntoIterator<Item = Sound>) {
        for sound in sounds {
            self.pieces.give(Piece::Voice(sound));
        }
    }

    /// The person hears of it if it is another microphone than before, or if there was none.
    fn hears(&mut self, name: &str) {
        let is_other = self.name.as_deref().is_some_and(|it| it != name);
        if std::mem::take(&mut self.is_lost) {
            let words = format!("Your voice is recorded again, by \u{201c}{name}\u{201d}");
            self.pieces.give(Piece::Back(Source::Voice, words));
        } else if is_other {
            let words = format!("Your voice is recorded by \u{201c}{name}\u{201d} now");
            self.pieces.give(Piece::Note(Source::Voice, words));
        }
        if self.name.as_deref() != Some(name) {
            self.name = Some(name.into());
        }
    }

    /// Only once, until it is back.
    fn lost(&mut self, why: &microphone::Trouble) {
        if !std::mem::replace(&mut self.is_lost, true) {
            let words = format!(
                "Your voice is not recorded any more: {why}. openctrl goes on looking for a microphone"
            );
            self.pieces.give(Piece::Lost(Source::Voice, words));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::clock::Clock;
    use crate::film::system;
    use openctrl_core::film::{RATE, time};
    use std::sync::Mutex;

    /// A made-up microphone. It says what it gets to say each time it is opened, and the last one goes on until it is turned off.
    struct Made {
        opened: Arc<Mutex<Vec<On>>>,
        /// It cannot be opened so often from now on.
        fails: Arc<Mutex<u32>>,
        name: Arc<Mutex<&'static str>>,
        pieces: Pieces,
    }

    /// To say something as this microphone, and when it was opened.
    type On = (SyncSender<Came>, Instant);

    /// Longer than any computer needs, and the tests end as soon as it happens.
    const LONG: Duration = Duration::from_secs(30);

    impl Made {
        fn new() -> Made {
            Made {
                opened: Arc::default(),
                fails: Arc::default(),
                name: Arc::new(Mutex::new("Desk")),
                pieces: Pieces::new(Clock::start()),
            }
        }

        /// Gives its first sound at once.
        fn open(&self, rate: u32) -> Result<Opened, Trouble> {
            let (opened, fails) = (self.opened.clone(), self.fails.clone());
            let name = self.name.clone();
            let open = move |tell: SyncSender<Came>| {
                let mut fails = fails.lock().unwrap();
                if *fails > 0 {
                    *fails -= 1;
                    return Err(microphone::Trouble::Gone);
                }
                let _ = tell.try_send(sound(0.5));
                opened.lock().unwrap().push((tell.clone(), Instant::now()));
                Ok(Open {
                    stream: tell,
                    rate,
                    name: (*name.lock().unwrap()).into(),
                })
            };
            record(open, &self.pieces, LONG)
        }

        fn say(&self, came: Came) {
            let opened = self.opened.lock().unwrap();
            let _ = opened.last().unwrap().0.try_send(came);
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

    /// A headset answers only after a moment when it is turned on again, and one failure is no reason to lose half an hour of talking.
    #[test]
    fn a_microphone_that_cannot_be_opened_at_once_is_tried_again() {
        let made = Made::new();
        let _voice = made.open(RATE).unwrap();
        made.next();
        *made.fails.lock().unwrap() = 1;
        made.say(Came::Other(Heard::Changed));
        made.wait_for(2);
        assert!(matches!(made.next(), Piece::Voice(_)), "it goes on");
        // Then somebody pulls it out, and the person hears who records them now.
        *made.name.lock().unwrap() = "Camera";
        made.say(Came::Other(Heard::Ended(microphone::Trouble::Gone)));
        made.wait_for(3);
        assert!(matches!(made.next(), Piece::Voice(_)));
        let Piece::Note(Source::Voice, words) = made.next() else {
            panic!("nobody said it");
        };
        assert!(words.contains("Camera"), "{words}");
    }

    /// Somebody plugs it in again a little later.
    #[test]
    fn a_microphone_that_disappears_is_said_in_words_and_looked_for() {
        let made = Made::new();
        let _voice = made.open(RATE).unwrap();
        made.next();
        *made.fails.lock().unwrap() = TRIES + 1;
        made.say(Came::Other(Heard::Ended(microphone::Trouble::Gone)));
        let Piece::Lost(Source::Voice, why) = made.next() else {
            panic!("nobody said it");
        };
        assert!(why.contains("not connected"), "{why}");
        made.wait_for(2);
        let since = made.opened.lock().unwrap()[1].1;
        loop {
            match made.pieces.next(TICK) {
                Some(Piece::Back(Source::Voice, words)) => break println!("{words}"),
                Some(Piece::Voice(_)) | None => made.say(sound(0.5)),
                Some(_) => panic!("it was said before"),
            }
            thread::sleep(Duration::from_millis(10));
            assert!(since.elapsed() < LONG, "nobody said that it is back");
        }
        assert!(since.elapsed() >= STAYS, "it could go again at once");
    }

    #[test]
    fn one_that_cannot_be_opened_or_stays_silent_begins_nothing() {
        let pieces = Pieces::new(Clock::start());
        let refused = |_| Err::<Open<()>, _>(microphone::Trouble::NotAllowed);
        let why = record(refused, &pieces, LONG).err();
        assert_eq!(why, Some(Trouble::NotAllowed(Source::Voice)));
        let silent = |tell: SyncSender<Came>| {
            Ok(Open {
                stream: tell,
                rate: RATE,
                name: "Desk".into(),
            })
        };
        let why = record(silent, &pieces, Duration::from_millis(50)).err();
        assert_eq!(why, Some(Trouble::Failed(NO_SOUND.into())));
        assert!(pieces.next(Duration::ZERO).is_none());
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
