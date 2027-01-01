//! Notices that the person presses Escape twice, which stops whatever openctrl does. The watchers of the systems feed it.
//!
//! The mouse is no sign to stop or to wait: it belongs to the person all the time, and openctrl goes on beside
//! it.

use crate::screen::Signal;
use std::time::Duration;

/// Two presses within this time stop the task.
const TWICE: Duration = Duration::from_millis(600);

/// All times count from the same moment, such as the start of the watcher.
pub struct EscapeTwice {
    signal: Signal,
    first: Option<Duration>,
}

impl EscapeTwice {
    pub fn new(signal: Signal) -> EscapeTwice {
        EscapeTwice {
            signal,
            first: None,
        }
    }

    /// Only the moment when a key goes down. A key that is held down does not count again.
    pub fn key(&mut self, escape: bool, now: Duration) {
        let before = self.first.take();
        if !escape {
            return;
        }
        if before.is_some_and(|before| now.saturating_sub(before) <= TWICE) {
            self.signal.stop();
        } else {
            self.first = Some(now);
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

    fn escape() -> (EscapeTwice, Signal) {
        let signal = Signal::default();
        (EscapeTwice::new(signal.clone()), signal)
    }

    #[test]
    fn escape_twice_stops() {
        let (mut escape, signal) = escape();
        escape.key(true, ms(1000));
        assert_eq!(signal.check(), Ok(()));
        escape.key(true, ms(1400));
        assert_eq!(signal.check(), Err(Trouble::Stopped));
    }

    #[test]
    fn two_escapes_that_do_not_belong_together_do_not_stop() {
        let (mut escape, signal) = escape();
        escape.key(true, ms(1000));
        escape.key(true, ms(1700)); // too late, but this can be the first of the next two
        escape.key(false, ms(1800));
        escape.key(true, ms(1900));
        assert_eq!(signal.check(), Ok(()));
        escape.key(true, ms(2400));
        assert_eq!(signal.check(), Err(Trouble::Stopped));
    }

    /// A person can also wait first, and a task that waits is stopped just the same.
    #[test]
    fn escape_twice_stops_a_task_that_waits() {
        let (mut escape, signal) = escape();
        signal.pause();
        escape.key(true, ms(1000));
        escape.key(true, ms(1400));
        assert_eq!(signal.check(), Err(Trouble::Stopped));
    }
}
