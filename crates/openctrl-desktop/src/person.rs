//! What the hands of the person do while openctrl works, so that it does not get in their way.
//!
//! The watcher of the stop keys tells this. Which key it was is neither passed on nor kept. Whoever wants to know that a person
//! has answered a question asks `press` instead, which trusts no program.

use crate::press::Watchers;
use openctrl_core::hands::PersonDid;
use openctrl_core::screen::Signal;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

/// What they do. A finger, a pen and somebody who controls this computer from afar count as well, and the system may say that a
/// program made those. Only what openctrl makes itself is not theirs.
pub(crate) enum Hand {
    /// The mouse goes to this place, in the numbers of the system.
    Moves((i32, i32)),
    /// Its wheel turns.
    Turns,
    /// A key goes down or repeats itself. `switches` is whether that leads to another window.
    Types { switches: bool },
    /// A button of the mouse goes down or up there. An app does something only when it goes up.
    Clicks(Reached),
}

/// What is under the pointer at the moment of a click. Later, another window can lie there.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Reached {
    /// In the numbers of the system. What is clicked in a menu also counts for the window that it belongs to. Nothing if it is a
    /// window of openctrl.
    pub windows: Vec<u64>,
    /// It is the bar of the system that lists the windows, or something else of that kind.
    pub switches: bool,
}

/// A hand that rests on the mouse trembles a little, in points or pixels.
const TREMBLES: i32 = 5;
/// For so many windows the last click is kept.
const WINDOWS: usize = 32;

#[derive(Default)]
struct Noted {
    watching: Watchers,
    did: PersonDid,
    /// The last click into each window.
    clicks: Vec<(Instant, u64)>,
    /// Where the mouse was when it was last counted as moved.
    place: Option<(i32, i32)>,
}

static NOTED: LazyLock<Mutex<Noted>> = LazyLock::new(Mutex::default);

fn noted() -> MutexGuard<'static, Noted> {
    NOTED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What they did last. Known only while a task runs, while openctrl types what somebody dictates, and between two calls of a coding agent.
/// Otherwise nobody is waited for. Whether they hold something down has to be asked from the system.
pub(crate) fn did() -> PersonDid {
    #[cfg(test)]
    if let Some(did) = tests::ask() {
        return did;
    }
    noted().did
}

/// When a button of their mouse last went down or up in a window of which this is so.
pub(crate) fn last_click_into(is_it: impl Fn(u64) -> bool) -> Option<Instant> {
    #[cfg(test)]
    if let Some((at, window)) = tests::pretended_click() {
        return is_it(window).then_some(at);
    }
    let clicks = noted().clicks.clone();
    let those = clicks.into_iter().filter(|(_, window)| is_it(*window));
    those.map(|(at, _)| at).max()
}

/// Whether anybody would know what they do.
pub(crate) fn is_watched() -> bool {
    #[cfg(test)]
    if tests::is_pretended() {
        return true;
    }
    noted().watching.is_there()
}

/// Whether the hand has gone from one of these places to the other, and does not only tremble.
pub(crate) fn has_moved(from: (i32, i32), to: (i32, i32)) -> bool {
    from.0.abs_diff(to.0).max(from.1.abs_diff(to.1)) > TREMBLES.unsigned_abs()
}

impl Noted {
    fn sees(&mut self, hand: Hand, now: Instant) {
        let did = &mut self.did;
        let switches = match hand {
            Hand::Moves(place) => {
                if self.place.is_none_or(|it| has_moved(it, place)) {
                    self.place = Some(place);
                    did.moved = Some(now);
                }
                false
            }
            Hand::Turns => {
                did.moved = Some(now);
                false
            }
            Hand::Types { switches } => {
                did.typed = Some(now);
                switches
            }
            Hand::Clicks(Reached { windows, switches }) => {
                did.clicked = Some(now);
                self.clicks.retain(|(_, it)| !windows.contains(it));
                self.clicks.extend(windows.into_iter().map(|it| (now, it)));
                let too_many = self.clicks.len().saturating_sub(WINDOWS);
                self.clicks.drain(..too_many);
                switches
            }
        };
        if switches {
            did.switched = Some(now);
        }
    }
}

/// While this lives, somebody notes what they do.
pub(crate) struct Watching(());

impl Watching {
    pub(crate) fn begin() -> Watching {
        noted().watching.one_more();
        Watching(())
    }

    pub(crate) fn sees(&self, hand: Hand) {
        noted().sees(hand, Instant::now());
    }
}

impl Drop for Watching {
    /// What they do from now on, nobody would know.
    fn drop(&mut self) {
        let mut noted = noted();
        if noted.watching.one_less() {
            *noted = Noted::default();
        }
    }
}

/// For whom the keyboard is watched.
pub(crate) enum Watched {
    /// Only to prove that the system passes keys on.
    Nobody,
    /// It uses neither the mouse nor the keyboard, and only Escape ends it. So what else the hands do is not noted.
    Recording(Signal),
    /// A task, or words that are typed. They need the same mouse and keyboard, and have to keep out of the way of the hands.
    Task(Signal),
}

impl Watched {
    /// What pressing Escape twice ends.
    pub(crate) fn signal(&self) -> Option<Signal> {
        match self {
            Watched::Nobody => None,
            Watched::Recording(signal) | Watched::Task(signal) => Some(signal.clone()),
        }
    }

    pub(crate) fn notes_hands(&self) -> bool {
        matches!(self, Watched::Task(_))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::Cell;
    use std::time::Duration;

    thread_local! {
        static PRETENDED: Cell<Option<PersonDid>> = const { Cell::new(None) };
        static CLICKED: Cell<Option<(Instant, u64)>> = const { Cell::new(None) };
        static ASKED: Cell<usize> = const { Cell::new(0) };
    }

    pub(super) fn pretended_click() -> Option<(Instant, u64)> {
        CLICKED.get()
    }

    /// The same for a click into this window. See [`pretend`].
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(crate) fn pretend_click(at: Instant, window: u64) -> impl Drop {
        CLICKED.set(Some((at, window)));
        Pretends
    }

    pub(super) fn ask() -> Option<PersonDid> {
        ASKED.set(ASKED.get() + 1);
        PRETENDED.get()
    }

    pub(super) fn is_pretended() -> bool {
        PRETENDED.get().is_some()
    }

    /// How often somebody on this thread wanted to know what they do, since this was asked last.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(crate) fn asked() -> usize {
        ASKED.take()
    }

    /// Until this is dropped, and only on this thread, the person did that.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(crate) fn pretend(did: PersonDid) -> impl Drop {
        PRETENDED.set(Some(did));
        Pretends
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    struct Pretends;

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    impl Drop for Pretends {
        fn drop(&mut self) {
            PRETENDED.set(None);
            CLICKED.set(None);
        }
    }

    /// So many milliseconds after the beginning.
    fn clock() -> impl Fn(u64) -> Instant {
        let start = Instant::now();
        move |millis| start + Duration::from_millis(millis)
    }

    fn click(windows: &[u64]) -> Hand {
        Hand::Clicks(Reached {
            windows: windows.to_vec(),
            switches: false,
        })
    }

    /// Otherwise every line would wait for somebody who only lays the hand on the mouse.
    #[test]
    fn a_hand_that_trembles_does_not_move_the_mouse() {
        let (at, mut noted) = (clock(), Noted::default());
        noted.sees(Hand::Moves((100, 100)), at(0));
        for (time, place) in [(10, (101, 99)), (20, (105, 95)), (30, (100, 100))] {
            noted.sees(Hand::Moves(place), at(time));
            assert_eq!(noted.did.moved, Some(at(0)), "{place:?}");
        }
        // Whoever moves it slowly moves it as well.
        for step in 1..=9 {
            noted.sees(Hand::Moves((100 + step * 2, 100)), at(100 + step as u64));
        }
        assert_eq!(noted.did.moved, Some(at(109)));
        noted.sees(Hand::Turns, at(200));
        assert_eq!(noted.did.moved, Some(at(200)));
    }

    #[test]
    fn every_window_keeps_its_last_click() {
        let (at, mut noted) = (clock(), Noted::default());
        noted.sees(click(&[1]), at(0));
        noted.sees(click(&[2, 3]), at(10));
        noted.sees(click(&[3]), at(20));
        // Such as one into the bar of openctrl.
        noted.sees(click(&[]), at(30));
        assert_eq!(noted.clicks, [(at(0), 1), (at(10), 2), (at(20), 3)]);
        assert_eq!(noted.did.clicked, Some(at(30)));
        assert_eq!(noted.did.switched, None);
        for window in 10..1_000 {
            noted.sees(click(&[window]), at(40));
        }
        assert_eq!(noted.clicks.len(), WINDOWS);
        assert_eq!(noted.clicks.last(), Some(&(at(40), 999)));
    }

    #[test]
    fn a_switch_to_another_window_is_kept_apart() {
        let (at, mut noted) = (clock(), Noted::default());
        noted.sees(Hand::Types { switches: true }, at(0));
        noted.sees(Hand::Types { switches: false }, at(10));
        let did = noted.did;
        assert_eq!((did.typed, did.switched), (Some(at(10)), Some(at(0))));
        let bar = Reached {
            switches: true,
            ..Reached::default()
        };
        noted.sees(Hand::Clicks(bar), at(20));
        assert_eq!(noted.did.switched, Some(at(20)));
    }

    #[test]
    fn nobody_knows_what_they_did_once_the_watching_is_over() {
        assert!(!is_watched());
        let watching = Watching::begin();
        assert!(is_watched());
        watching.sees(Hand::Turns);
        watching.sees(click(&[7]));
        assert!(last_click_into(|it| it == 7).is_some());
        assert_eq!(last_click_into(|it| it == 8), None);
        assert!(did().clicked.is_some() && did().moved.is_some());
        // Between two calls of a coding agent, the watch of the last one stays until the next one has its own.
        let next = Watching::begin();
        drop(watching);
        assert!(is_watched() && did().clicked.is_some());
        drop(next);
        assert_eq!(did(), PersonDid::default());
        assert_eq!(last_click_into(|_| true), None);
        assert!(!is_watched());
    }

    /// Who only records has the mouse and the keyboard for themselves.
    #[test]
    fn a_recording_notes_nothing_that_the_hands_do() {
        let signal = Signal::default();
        let of = |watched: Watched| (watched.signal().is_some(), watched.notes_hands());
        assert_eq!(of(Watched::Nobody), (false, false));
        assert_eq!(of(Watched::Recording(signal.clone())), (true, false));
        assert_eq!(of(Watched::Task(signal)), (true, true));
    }
}
