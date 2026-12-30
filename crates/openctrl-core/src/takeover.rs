//! Notices when the person wants to stop, or takes the mouse, while openctrl works. The watchers of the systems feed it.

use crate::screen::Signal;
use std::time::Duration;

/// Two presses of Escape within this time stop the task.
const TWICE: Duration = Duration::from_millis(600);
/// After this long without moving, the next movement is a new one.
const REST: Duration = Duration::from_millis(400);
/// In points. Less than this is somebody who bumped into the desk.
const NUDGE: f32 = 24.0;

/// All times count from the same moment, such as the start of the watcher.
pub struct Takeover {
    signal: Signal,
    escape: Option<Duration>,
    moved: Moved,
}

struct Moved {
    last: Duration,
    way: f32,
    /// The movement began while openctrl was working. One that comes from pressing Resume or Send is no wish to pause.
    counts: bool,
}

impl Takeover {
    pub fn new(signal: Signal, now: Duration) -> Takeover {
        let moved = Moved {
            last: now,
            way: 0.0,
            counts: false,
        };
        Takeover {
            signal,
            escape: None,
            moved,
        }
    }

    /// Only the moment when a key goes down. A key that is held down does not count again.
    pub fn key(&mut self, escape: bool, now: Duration) {
        let before = self.escape.take();
        if !escape {
            return;
        }
        if before.is_some_and(|before| now.saturating_sub(before) <= TWICE) {
            self.signal.stop();
        } else {
            self.escape = Some(now);
        }
    }

    /// By how much, since the last call.
    pub fn mouse(&mut self, way: f32, now: Duration) {
        let moved = &mut self.moved;
        if now.saturating_sub(moved.last) > REST {
            moved.way = 0.0;
            moved.counts = true;
        }
        moved.last = now;
        moved.way += way;
        if self.signal.check().is_err() || self.signal.is_only_watching() {
            moved.counts = false;
        } else if moved.counts && moved.way > NUDGE {
            self.signal.pause();
            moved.counts = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::Trouble;

    const fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn takeover() -> (Takeover, Signal) {
        let signal = Signal::default();
        (Takeover::new(signal.clone(), ms(0)), signal)
    }

    #[test]
    fn escape_twice_stops() {
        let (mut takeover, signal) = takeover();
        takeover.key(true, ms(1000));
        assert_eq!(signal.check(), Ok(()));
        takeover.key(true, ms(1400));
        assert_eq!(signal.check(), Err(Trouble::Stopped));
    }

    #[test]
    fn two_escapes_that_do_not_belong_together_do_not_stop() {
        let (mut takeover, signal) = takeover();
        takeover.key(true, ms(1000));
        takeover.key(true, ms(1700)); // too late, but this can be the first of the next two
        takeover.key(false, ms(1800));
        takeover.key(true, ms(1900));
        assert_eq!(signal.check(), Ok(()));
        takeover.key(true, ms(2400));
        assert_eq!(signal.check(), Err(Trouble::Stopped));
    }

    #[test]
    fn whoever_takes_the_mouse_gets_it() {
        let (mut takeover, signal) = takeover();
        takeover.mouse(10.0, ms(5000));
        takeover.mouse(10.0, ms(5010));
        assert_eq!(signal.check(), Ok(()), "a bump");
        takeover.mouse(10.0, ms(5020));
        assert_eq!(signal.check(), Err(Trouble::Paused));
    }

    #[test]
    fn many_bumps_are_no_movement() {
        let (mut takeover, signal) = takeover();
        for bump in 1..50 {
            takeover.mouse(10.0, ms(bump * 1000));
        }
        assert_eq!(signal.check(), Ok(()));
    }

    #[test]
    fn whoever_uses_the_mouse_while_openctrl_only_watches_takes_it_from_nobody() {
        let (mut takeover, signal) = takeover();
        signal.only_watches(true);
        for step in 0..50 {
            takeover.mouse(20.0, ms(5000 + step * 10));
        }
        assert_eq!(signal.check(), Ok(()));
        // The same movement goes on when openctrl does something again.
        signal.only_watches(false);
        takeover.mouse(20.0, ms(5510));
        takeover.mouse(20.0, ms(5520));
        assert_eq!(signal.check(), Ok(()));
        takeover.mouse(20.0, ms(7000));
        takeover.mouse(20.0, ms(7010));
        assert_eq!(signal.check(), Err(Trouble::Paused));
        signal.resume();
        signal.only_watches(true);
        takeover.key(true, ms(8000));
        takeover.key(true, ms(8300));
        assert_eq!(signal.check(), Err(Trouble::Stopped));
    }

    /// The hand is still on the way back from the button.
    #[test]
    fn a_movement_from_before_does_not_pause() {
        let (mut takeover, signal) = takeover();
        let mut go = |from: u64| {
            for step in 0..50 {
                takeover.mouse(20.0, ms(from + step * 10));
            }
        };
        go(100); // a click on a suggestion has started the task
        assert_eq!(signal.check(), Ok(()));
        go(2000);
        assert_eq!(signal.check(), Err(Trouble::Paused));
        go(3000); // to the button
        signal.resume();
        go(3500); // and away from it
        assert_eq!(signal.check(), Ok(()));
        go(5000);
        assert_eq!(signal.check(), Err(Trouble::Paused));
    }
}
