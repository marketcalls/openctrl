//! Ends a recording when the computer goes to sleep, when somebody locks it, and when what is recorded is not there any more. Nobody
//! knows what is on the screen of a locked computer, and nobody is there who sees the sign of the recording.

use super::lookout::begin;
use crate::film::Trouble;
use crate::film::pieces::{Piece, Pieces};
use crate::session::{self, StayAwake};
use openctrl_core::film::Source;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;

const EVERY: Duration = Duration::from_millis(250);

/// Until it is dropped. Meanwhile the display does not go dark by itself, because whoever speaks or shows a video to somebody touches
/// nothing for a long time.
pub(super) struct Watch {
    _end: Sender<()>,
    _awake: StayAwake,
}

impl Watch {
    /// `is_there` says whether what is recorded is still there.
    pub fn open(
        pieces: &Pieces,
        is_there: impl Fn() -> bool + Send + 'static,
    ) -> Result<Watch, Trouble> {
        let (end, ended) = channel::<()>();
        let pieces = pieces.clone();
        let work = move || {
            let mut sleep = Sleep::new(Clocks::now());
            while ended.recv_timeout(EVERY) == Err(RecvTimeoutError::Timeout) {
                let why = match () {
                    _ if sleep.was(Clocks::now()) => "The computer went to sleep",
                    _ if session::is_locked() => "The screen was locked",
                    _ if !is_there() => {
                        pieces.give(Piece::Gone);
                        return;
                    }
                    _ => continue,
                };
                pieces.give(Piece::Lost(Source::Screen, why.into()));
                return;
            }
        };
        begin("recording watch", work)?;
        Ok(Watch {
            _end: end,
            _awake: StayAwake::new(),
        })
    }
}

/// Two clocks of the Mac. Both count since it was started, and only the first one goes on while it sleeps (`man clock_gettime`).
#[derive(Clone, Copy)]
struct Clocks {
    all: Duration,
    awake: Duration,
}

impl Clocks {
    fn now() -> Clocks {
        Clocks {
            all: super::read(libc::CLOCK_MONOTONIC_RAW),
            awake: super::read(libc::CLOCK_UPTIME_RAW),
        }
    }
}

/// Both clocks are read one after the other, and a busy computer can take a while in between.
const APART: Duration = Duration::from_secs(2);

/// Finds out that the computer was asleep.
struct Sleep {
    /// How far the clocks were apart.
    slept: Duration,
}

impl Sleep {
    fn new(now: Clocks) -> Sleep {
        Sleep {
            slept: now.all.saturating_sub(now.awake),
        }
    }

    fn was(&mut self, now: Clocks) -> bool {
        let slept = now.all.saturating_sub(now.awake);
        let more = slept.saturating_sub(self.slept);
        self.slept = slept;
        more > APART
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECONDS: fn(u64) -> Duration = Duration::from_secs;

    #[test]
    fn only_sleep_moves_the_clocks_apart() {
        let clocks = |all, awake| Clocks {
            all: SECONDS(all),
            awake: SECONDS(awake),
        };
        let mut sleep = Sleep::new(clocks(1_000, 400));
        assert!(!sleep.was(clocks(1_001, 401)));
        assert!(!sleep.was(clocks(1_600, 1_000)), "busy for ten minutes");
        assert!(sleep.was(clocks(1_700, 1_040)));
        assert!(!sleep.was(clocks(1_701, 1_041)), "only once");
        assert!(!sleep.was(clocks(1_703, 1_042)), "read at two moments");
    }

    /// Whatever this computer does during the test, it does not sleep.
    #[test]
    fn a_computer_that_is_awake_is_awake() {
        let mut sleep = Sleep::new(Clocks::now());
        std::thread::sleep(Duration::from_millis(5));
        assert!(!sleep.was(Clocks::now()));
    }
}
