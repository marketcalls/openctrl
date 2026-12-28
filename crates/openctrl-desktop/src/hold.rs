//! Tells when a key for speech is held and let go, on a thread of its own.
//!
//! It never holds back a key. To know that a shortcut was meant it looks whether another key goes down, but which one that was
//! stays inside of `read` and goes nowhere from there.

use openctrl_core::hold::{Change, Hold, HoldKey, Now};
use std::fmt;
use std::sync::mpsc::channel;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
use mac as system;
#[cfg(target_os = "windows")]
use windows as system;

/// Keys that a person can choose for speaking into a field, the best one first. Not every keyboard has each of them, so let the
/// person try.
pub const CHOICES: &[HoldKey] = system::CHOICES;

/// Watches as long as it lives.
pub struct HoldWatch {
    ending: system::Ending,
    thread: Option<JoinHandle<()>>,
}

/// The system did not let openctrl watch the keyboard. On the Mac this takes the same permission as the stop keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoldError;

impl fmt::Display for HoldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("The system does not let openctrl watch the keyboard")
    }
}

impl std::error::Error for HoldError {}

impl HoldWatch {
    /// `tell` runs on the thread of the watcher, and every key of the person waits for that thread. So it must only pass the
    /// change on, such as into a channel.
    pub fn start(
        keys: &[HoldKey],
        tell: impl FnMut(HoldKey, Change) + Send + 'static,
    ) -> Result<HoldWatch, HoldError> {
        let watched = Watched::new(keys, tell);
        let (send_started, started) = channel();
        let thread = thread::Builder::new()
            .name("hold".into())
            .spawn(move || system::watch(watched, &send_started))
            .map_err(|_| HoldError)?;
        let ending = started.recv().ok().flatten().ok_or(HoldError)?;
        Ok(HoldWatch {
            ending,
            thread: Some(thread),
        })
    }

    /// False if the system took the keyboard away, such as after the person withdrew the permission. Then start a new one.
    pub fn is_watching(&self) -> bool {
        let thread = self.thread.as_ref();
        thread.is_some_and(|thread| !thread.is_finished())
    }
}

impl Drop for HoldWatch {
    /// Whoever speaks at this moment gets a `Change::End` first.
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take() {
            self.ending.end();
            let _ = thread.join();
        }
    }
}

/// What an event means for one of the keys. Nothing in here says which other key it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    /// Alone, or with exactly the keys that belong to it.
    Down,
    Up,
    OtherKey,
    Click,
    Nothing,
}

/// The keys that are watched, and whom to tell.
struct Watched {
    holds: Vec<(HoldKey, Hold)>,
    since: Instant,
    tell: Box<dyn FnMut(HoldKey, Change) + Send>,
}

impl Watched {
    fn new(keys: &[HoldKey], tell: impl FnMut(HoldKey, Change) + Send + 'static) -> Watched {
        Watched {
            holds: keys.iter().map(|key| (*key, Hold::default())).collect(),
            since: Instant::now(),
            tell: Box::new(tell),
        }
    }

    fn now(&self) -> Duration {
        self.since.elapsed()
    }

    fn saw(&mut self, now: Duration, read: impl Fn(HoldKey) -> Seen) {
        for (key, hold) in &mut self.holds {
            let change = match read(*key) {
                Seen::Down => {
                    hold.down(now);
                    None
                }
                Seen::Up => hold.up(),
                Seen::OtherKey => hold.other_key(),
                Seen::Click => {
                    hold.click();
                    None
                }
                Seen::Nothing => None,
            };
            if let Some(change) = change {
                (self.tell)(*key, change);
            }
        }
    }

    /// Asks the system about every key that is held. Has to be called when `wait` is over.
    fn check(&mut self, now: Duration, ask: impl Fn(HoldKey) -> Now) {
        for (key, hold) in &mut self.holds {
            if hold.wait(now).is_some()
                && let Some(change) = hold.check(now, ask(*key))
            {
                (self.tell)(*key, change);
            }
        }
    }

    /// How long until the next `check`. Nothing while no key is held.
    fn wait(&self, now: Duration) -> Option<Duration> {
        let waits = self.holds.iter().filter_map(|(_, hold)| hold.wait(now));
        waits.min()
    }

    /// From now on nobody would see the release, and the microphone would stay open.
    fn give_up(&mut self) {
        let mut now = self.now();
        while let Some(wait) = self.wait(now) {
            now += wait;
            self.check(now, |_| Now {
                down: false,
                password: false,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::hold::{Cancel, End};
    use openctrl_core::settings::Keys;

    const FIELD: HoldKey = HoldKey::RightControl;
    const BAR: HoldKey = HoldKey::Shortcut(Keys::AltSpace);
    const HELD: Now = Now {
        down: true,
        password: false,
    };

    const fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn each_key_is_told_for_itself() {
        let (send, told) = channel();
        let mut watched = Watched::new(&[FIELD, BAR], move |key, change| {
            send.send((key, change)).unwrap();
        });
        assert_eq!(watched.wait(ms(0)), None, "nothing is held");
        let field = |seen| move |key| if key == FIELD { seen } else { Seen::OtherKey };
        watched.saw(ms(0), field(Seen::Down));
        assert_eq!(watched.wait(ms(0)), Some(ms(250)));
        watched.check(ms(250), |key| {
            assert_eq!(key, FIELD, "nobody asks about a key that is up");
            HELD
        });
        assert_eq!(told.try_recv(), Ok((FIELD, Change::Begin)));
        watched.saw(ms(900), field(Seen::Up));
        assert_eq!(told.try_recv(), Ok((FIELD, Change::End(End::Released))));

        let bar = |seen| move |key| if key == BAR { seen } else { Seen::OtherKey };
        watched.saw(ms(2000), bar(Seen::Down));
        watched.check(ms(2300), |_| HELD);
        assert_eq!(told.try_recv(), Ok((BAR, Change::Begin)));
        watched.saw(ms(2400), |_| Seen::OtherKey);
        assert_eq!(told.try_recv(), Ok((BAR, Change::Cancel(Cancel::OtherKey))));
        assert!(told.try_recv().is_err());
    }

    #[test]
    fn a_click_before_the_beginning_is_a_shortcut() {
        let mut watched = Watched::new(&[FIELD], |_, change| panic!("{change:?}"));
        watched.saw(ms(0), |_| Seen::Down);
        watched.saw(ms(100), |_| Seen::Click);
        watched.check(ms(300), |_| HELD);
        watched.saw(ms(400), |_| Seen::Up);
    }

    #[test]
    fn a_watcher_that_ends_cuts_off_whoever_speaks() {
        let (send, told) = channel();
        let mut watched = Watched::new(&[FIELD], move |_, change| send.send(change).unwrap());
        watched.saw(ms(0), |_| Seen::Down);
        watched.check(ms(300), |_| HELD);
        assert_eq!(told.try_recv(), Ok(Change::Begin));
        watched.give_up();
        assert_eq!(told.try_recv(), Ok(Change::End(End::Lost)));
        watched.give_up();
        assert!(told.try_recv().is_err());
    }

    #[test]
    fn there_is_something_to_choose() {
        assert!(!CHOICES.is_empty());
        assert!(!CHOICES.contains(&BAR), "that one opens the bar");
    }

    /// Hold each of the keys for a second when it runs, and press Esc once while holding. Shows what the watcher tells:
    /// `cargo test -p openctrl-desktop --lib -- --ignored --nocapture what_the_watcher_tells`
    #[test]
    #[ignore = "needs a person at the keyboard, and on the Mac the permission to watch input"]
    fn what_the_watcher_tells() {
        let mut keys = CHOICES.to_vec();
        keys.push(BAR);
        let since = Instant::now();
        let watch = HoldWatch::start(&keys, move |key, change| {
            println!(
                "{:>6.2} s  {key:?}  {change:?}",
                since.elapsed().as_secs_f32()
            );
        });
        let watch = watch.expect("the permission to watch input");
        thread::sleep(Duration::from_secs(20));
        let start = Instant::now();
        drop(watch);
        assert!(start.elapsed() < Duration::from_millis(500), "ends at once");
    }
}
