//! Whether the last click or key came from a person's device, so that no program answers a question of openctrl.
//!
//! The watcher of the stop keys tells this. Which key it was is neither passed on nor kept.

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

/// Who pressed a key or a mouse button last. Known only while somebody watches: while a task runs, while openctrl types what somebody
/// dictates, and between two calls of a coding agent.
///
/// If both did within a second, it was the program. The person may just be typing something else while a program answers.
pub fn last_press() -> Press {
    presses().last(Instant::now())
}

/// openctrl presses a button of the mouse itself. On Windows nobody watches the mouse at that moment, see `windows/hook.rs`.
#[cfg(target_os = "windows")]
pub(crate) fn note_ours() {
    presses().note_ours(Instant::now());
}

#[derive(Default)]
struct Presses {
    #[cfg(any(target_os = "macos", target_os = "windows", test))]
    watching: Watchers,
    person: Option<Instant>,
    program: Option<Instant>,
}

/// How many watch at the same time. What is known goes only when the last one ends.
#[cfg(any(target_os = "macos", target_os = "windows", test))]
#[derive(Default)]
pub(crate) struct Watchers(usize);

#[cfg(any(target_os = "macos", target_os = "windows", test))]
impl Watchers {
    pub(crate) fn one_more(&mut self) {
        self.0 += 1;
    }

    /// Whether nobody is left.
    pub(crate) fn one_less(&mut self) -> bool {
        self.0 = self.0.saturating_sub(1);
        !self.is_there()
    }

    pub(crate) fn is_there(&self) -> bool {
        self.0 > 0
    }
}

static PRESSES: Mutex<Presses> = Mutex::new(Presses {
    #[cfg(any(target_os = "macos", target_os = "windows", test))]
    watching: Watchers(0),
    person: None,
    program: None,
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

    /// Only while somebody watches. Nobody would forget it afterwards.
    #[cfg(any(target_os = "windows", test))]
    fn note_ours(&mut self, now: Instant) {
        if self.watching.is_there() {
            self.note(Press::Program, now);
        }
    }
}

/// While this lives, somebody notes every press.
#[cfg(any(target_os = "macos", target_os = "windows", test))]
pub(crate) struct Watching(());

#[cfg(any(target_os = "macos", target_os = "windows", test))]
impl Watching {
    pub(crate) fn begin() -> Watching {
        presses().watching.one_more();
        Watching(())
    }

    pub(crate) fn note(&self, press: Press) {
        presses().note(press, Instant::now());
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
impl Drop for Watching {
    /// From now on nobody would see what a program does.
    fn drop(&mut self) {
        let mut presses = presses();
        if presses.watching.one_less() {
            *presses = Presses::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_press_of_openctrl_itself_counts_only_while_somebody_watches() {
        let start = Instant::now();
        let mut presses = Presses::default();
        presses.note_ours(start);
        assert_eq!(presses.last(start), Press::Unknown);
        presses.watching.one_more();
        presses.note(Press::Person, start);
        presses.note_ours(start);
        assert_eq!(presses.last(start), Press::Program);
    }

    #[test]
    fn nobody_knows_who_pressed_once_the_watching_is_over() {
        let (watching, another) = (Watching::begin(), Watching::begin());
        watching.note(Press::Person);
        assert_eq!(last_press(), Press::Person);
        drop(watching);
        assert_eq!(last_press(), Press::Person, "the other one goes on");
        drop(another);
        assert_eq!(last_press(), Press::Unknown);
    }
}
