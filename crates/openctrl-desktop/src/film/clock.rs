//! One clock for everything in a recording.
//!
//! Each system writes on its pictures and sounds when they happened, by a steady clock of its own. So nobody has to guess how long
//! something was on its way, and picture and sound stay together.

use super::system;
use std::time::{Duration, Instant};

/// Its time is counted from when it was started, which is the same moment for all sources. Copies are the same clock.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Clock {
    began: Instant,
    /// The same moment by the clock of the system.
    stamp: Duration,
}

impl Clock {
    pub fn start() -> Clock {
        Clock {
            began: Instant::now(),
            stamp: system::stamp(),
        }
    }

    pub fn now(&self) -> Duration {
        self.began.elapsed()
    }

    /// Nothing if it was before the clock was started.
    pub fn at(&self, moment: Instant) -> Option<Duration> {
        moment.checked_duration_since(self.began)
    }

    /// The time that the system wrote on a picture or a sound. What that is on each system stands beside its `stamp`. Nothing if it was
    /// before the clock was started, so the piece is not wanted.
    pub fn of_system(&self, stamp: Duration) -> Option<Duration> {
        stamp.checked_sub(self.stamp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    /// However long this computer stops the test in between, the time of the system lies between two looks at the clock.
    #[test]
    fn the_clock_of_the_system_and_this_one_go_together() {
        let begin = Instant::now();
        let clock = Clock::start();
        // Both are read one after the other when it starts, and somebody can come in between. The rest is for rounded numbers.
        let apart = begin.elapsed() + Duration::from_millis(5);
        for _ in 0..5 {
            thread::sleep(Duration::from_millis(3));
            let before = clock.now();
            let stamp = clock.of_system(system::stamp()).unwrap();
            let after = clock.now();
            assert!(stamp + apart >= before, "{before:?} {stamp:?}");
            assert!(stamp <= after + apart, "{after:?} {stamp:?}");
        }
        assert_eq!(clock.of_system(Duration::ZERO), None);
        assert_eq!(clock.at(clock.began), Some(Duration::ZERO));
    }
}
