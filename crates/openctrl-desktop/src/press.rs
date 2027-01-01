//! Whether the last click or key came from a person's device, so that no program answers a question of openctrl, and when their hand
//! was last at the mouse.
//!
//! The watcher of the stop keys tells this. Which key it was is neither passed on nor kept.

#[cfg(any(target_os = "macos", target_os = "windows"))]
use openctrl_core::hands::PersonDid;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// An older press has nothing to do with what happens now.
const RECENT: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// A keyboard, a mouse or a touchpad.
    Person,
    /// Also openctrl itself.
    Program,
    /// Nothing was pressed within a second, or nobody watched.
    Unknown,
}

/// Who pressed a key or a mouse button last. Known only while a task runs.
///
/// If both did within a second, it was the program. The person may just be typing something else while a program answers.
pub fn last_press() -> Press {
    presses().last(Instant::now())
}

/// What the hands of the person did last. Known only while a task runs, so without one nobody is waited for.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn person_did() -> PersonDid {
    #[cfg(test)]
    if let Some(did) = tests::pretended() {
        return did;
    }
    let now = presses();
    PersonDid {
        moved: now.moved,
        pressed: now.person,
    }
}

/// Whether anybody would know what the person does.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn is_watched() -> bool {
    #[cfg(test)]
    if tests::pretended().is_some() {
        return true;
    }
    presses().is_watched
}

#[derive(Default)]
struct Presses {
    is_watched: bool,
    person: Option<Instant>,
    program: Option<Instant>,
    /// Only by the person.
    moved: Option<Instant>,
}

static PRESSES: Mutex<Presses> = Mutex::new(Presses {
    is_watched: false,
    person: None,
    program: None,
    moved: None,
});

fn presses() -> MutexGuard<'static, Presses> {
    PRESSES.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Presses {
    fn last(&self, now: Instant) -> Press {
        let is_recent =
            |at: Option<Instant>| at.is_some_and(|at| now.saturating_duration_since(at) <= RECENT);
        match (is_recent(self.program), is_recent(self.person)) {
            (true, _) => Press::Program,
            (false, true) => Press::Person,
            (false, false) => Press::Unknown,
        }
    }

    #[cfg(any(target_os = "macos", target_os = "windows", test))]
    fn note(&mut self, press: Press, now: Instant) {
        match press {
            Press::Person => self.person = Some(now),
            Press::Program => self.program = Some(now),
            Press::Unknown => {}
        }
    }
}

/// While this lives, somebody notes every press, and every movement of the mouse.
#[cfg(any(target_os = "macos", target_os = "windows", test))]
pub(crate) struct Watching(());

#[cfg(any(target_os = "macos", target_os = "windows", test))]
impl Watching {
    pub(crate) fn begin() -> Watching {
        presses().is_watched = true;
        Watching(())
    }

    pub(crate) fn note(&self, press: Press) {
        presses().note(press, Instant::now());
    }

    /// The hand of the person is at the mouse: it moves, or its wheel turns.
    pub(crate) fn hand_moves(&self) {
        presses().moved = Some(Instant::now());
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
impl Drop for Watching {
    /// From now on nobody would see what a program does.
    fn drop(&mut self) {
        *presses() = Presses::default();
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        static PRETENDED: Cell<Option<PersonDid>> = const { Cell::new(None) };
    }

    pub(super) fn pretended() -> Option<PersonDid> {
        PRETENDED.get()
    }

    /// Until this is dropped, and only on this thread, the person did that.
    pub(crate) fn pretend(did: PersonDid) -> impl Drop {
        struct Pretends;
        impl Drop for Pretends {
            fn drop(&mut self) {
                PRETENDED.set(None);
            }
        }
        PRETENDED.set(Some(did));
        Pretends
    }

    const LATER: Duration = Duration::from_millis(1100);

    #[test]
    fn a_press_is_known_for_a_second() {
        let start = Instant::now();
        for press in [Press::Person, Press::Program] {
            let mut presses = Presses::default();
            assert_eq!(presses.last(start), Press::Unknown);
            presses.note(press, start);
            assert_eq!(presses.last(start), press);
            assert_eq!(presses.last(start + RECENT), press);
            assert_eq!(presses.last(start + LATER), Press::Unknown);
        }
    }

    #[test]
    fn a_program_cannot_hide_behind_a_person_who_types_at_the_same_time() {
        let start = Instant::now();
        let soon = start + Duration::from_millis(100);
        for (first, second) in [
            (Press::Person, Press::Program),
            (Press::Program, Press::Person),
        ] {
            let mut presses = Presses::default();
            presses.note(first, start);
            presses.note(second, soon);
            assert_eq!(presses.last(soon), Press::Program);
        }
    }

    #[test]
    fn a_person_can_answer_a_moment_after_a_program_pressed_something() {
        let start = Instant::now();
        let mut presses = Presses::default();
        presses.note(Press::Program, start);
        presses.note(Press::Person, start + LATER);
        assert_eq!(presses.last(start + LATER), Press::Person);
    }

    #[test]
    fn nobody_knows_who_pressed_once_the_watching_is_over() {
        assert!(!is_watched());
        let watching = Watching::begin();
        assert!(is_watched());
        watching.note(Press::Person);
        watching.hand_moves();
        assert_eq!(last_press(), Press::Person);
        let did = person_did();
        assert!(did.pressed.is_some() && did.moved.is_some());
        drop(watching);
        assert_eq!(last_press(), Press::Unknown);
        assert_eq!(person_did(), PersonDid::default());
        assert!(!is_watched());
    }
}
