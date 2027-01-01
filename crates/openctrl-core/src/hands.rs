//! What the person does with their own hands while openctrl works, and how it goes on beside that.
//!
//! No movement, click or key of theirs pauses or ends anything. But where both would get in each other's way, openctrl waits until
//! their hands rest, and never for long.

use crate::screen::{Signal, Trouble};
use std::time::{Duration, Instant};

/// So often it is asked what the hands do.
const ASK: Duration = Duration::from_millis(20);

/// As far as somebody watches. Nothing of it says which key it was.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PersonDid {
    /// The last movement of the mouse, or turn of its wheel.
    pub moved: Option<Instant>,
    /// The last click, wherever it was.
    pub clicked: Option<Instant>,
    /// The last key, also one that repeats itself because it is held down.
    pub typed: Option<Instant>,
    /// When they last went to another window with keys, or with the bar of the system that lists them.
    pub switched: Option<Instant>,
    /// A key or a button of the mouse is down at this moment.
    pub holds: bool,
}

impl PersonDid {
    /// The last click or key.
    pub fn pressed(&self) -> Option<Instant> {
        self.clicked.max(self.typed)
    }
}

/// Waits until `last` is `rest` ago, and at most `limit`. Then it goes on in any case. Only Stop and a pause end it early. `nap`
/// passes the time, because some threads have to listen to the system meanwhile.
pub fn wait_until_still(
    mut last: impl FnMut() -> Option<Instant>,
    (rest, limit): (Duration, Duration),
    signal: &Signal,
    nap: impl Fn(Duration),
) -> Result<(), Trouble> {
    let end = Instant::now() + limit;
    loop {
        signal.check()?;
        let now = Instant::now();
        let still_for = last().map_or(rest, |it| now.saturating_duration_since(it));
        let left = rest.saturating_sub(still_for);
        if left.is_zero() || now >= end {
            return Ok(());
        }
        nap(left.min(ASK));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::thread::sleep;

    const REST: Duration = Duration::from_millis(50);
    /// Nobody waits so long here, also not on a slow computer.
    const NEVER: Duration = Duration::from_secs(600);

    #[test]
    fn whoever_does_nothing_is_not_waited_for() {
        let asked = Cell::new(0);
        let last = |at: Option<Instant>| {
            asked.set(asked.get() + 1);
            at
        };
        let signal = Signal::default();
        assert_eq!(
            wait_until_still(|| last(None), (REST, NEVER), &signal, sleep),
            Ok(())
        );
        let before = Instant::now().checked_sub(REST);
        assert_eq!(
            wait_until_still(|| last(before), (REST, NEVER), &signal, sleep),
            Ok(())
        );
        assert_eq!(asked.get(), 2, "once each time");
    }

    #[test]
    fn it_goes_on_as_soon_as_the_hand_rests() {
        let (began, asked) = (Instant::now(), Cell::new(0));
        let last = Cell::new(began);
        let moves = || {
            asked.set(asked.get() + 1);
            if asked.get() < 5 {
                last.set(Instant::now());
            }
            Some(last.get())
        };
        assert_eq!(
            wait_until_still(moves, (REST, NEVER), &Signal::default(), sleep),
            Ok(())
        );
        assert!(last.get().elapsed() >= REST);
        assert!(asked.get() >= 5, "{}", asked.get());
    }

    /// Otherwise a cat on the desk could hold up a task for ever.
    #[test]
    fn a_hand_that_never_rests_does_not_hold_it_up_for_ever() {
        let began = Instant::now();
        let limit = Duration::from_millis(150);
        let moves = || Some(Instant::now());
        assert_eq!(
            wait_until_still(moves, (NEVER, limit), &Signal::default(), sleep),
            Ok(())
        );
        assert!(began.elapsed() >= limit);
    }

    #[test]
    fn stop_and_a_pause_end_the_wait() {
        for (press, expected) in [
            (Signal::stop as fn(&Signal), Trouble::Stopped),
            (Signal::pause, Trouble::Paused),
        ] {
            let (signal, asked) = (Signal::default(), Cell::new(0));
            let moves = || {
                asked.set(asked.get() + 1);
                if asked.get() == 3 {
                    press(&signal);
                }
                Some(Instant::now())
            };
            assert_eq!(
                wait_until_still(moves, (NEVER, NEVER), &signal, sleep),
                Err(expected)
            );
            assert_eq!(asked.get(), 3, "nothing is asked after it");
        }
    }
}
