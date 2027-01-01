//! How openctrl goes on beside the hands of the person where it needs the one pointer that both of them have.
//!
//! Most of what it does needs none of this, because a press carries its own place and nothing gets in between. What is left is a
//! movement that takes a while or has to stay where it went, and a button that the person holds down themselves.

#[cfg(target_os = "macos")]
use crate::mac::watch::listen;
use crate::press::{is_watched, person_did};
#[cfg(target_os = "windows")]
use crate::windows::watch::listen;
use openctrl_core::hands::wait_until_still;
use openctrl_core::screen::{Signal, Trouble};
use std::cell::Cell;
use std::time::{Duration, Instant};

/// A hand that did not move the mouse for so long has come to rest.
const REST: Duration = Duration::from_millis(300);
/// Then it goes on in any case, so that nobody can hold it up by moving the mouse.
const LONGEST: Duration = Duration::from_secs(2);
/// Whoever moves a file or marks a text needs a moment for it.
const DRAGS: Duration = Duration::from_secs(4);

const HOLDS: &str = "Someone holds a button of the mouse, and a click would let go of what they move. Nothing was done. Try it again in \
    a moment.";

/// Before openctrl moves the pointer along a line, or to where it has to stay. A movement of the person would bend the line, or take
/// the pointer away again.
pub(crate) fn until_the_mouse_rests(
    pointer: impl Fn() -> Option<(i32, i32)>,
    signal: &Signal,
) -> Result<(), Trouble> {
    until_it_rests(is_watched(), pointer, signal)
}

fn until_it_rests(
    is_watched: bool,
    pointer: impl Fn() -> Option<(i32, i32)>,
    signal: &Signal,
) -> Result<(), Trouble> {
    if is_watched {
        return wait_until_still(|| person_did().moved, (REST, LONGEST), signal, listen);
    }
    // Nobody watches the hands for a command that needs no AI. Then only the pointer tells, and that takes a moment.
    let seen = Cell::new((pointer(), Instant::now()));
    let moved = || {
        let now = pointer();
        if now != seen.get().0 {
            seen.set((now, Instant::now()));
        }
        now.map(|_| seen.get().1)
    };
    wait_until_still(moved, (REST, LONGEST), signal, listen)
}

/// Before openctrl presses, turns or moves anything with the pointer itself. What the person moves at this moment would drop where
/// openctrl clicks. Here it does not go on in any case, because nobody could take that back.
pub(crate) fn until_no_button_is_held(
    is_held: impl Fn() -> bool,
    signal: &Signal,
) -> Result<(), Trouble> {
    until_released(is_held, DRAGS, signal)
}

fn until_released(
    is_held: impl Fn() -> bool,
    limit: Duration,
    signal: &Signal,
) -> Result<(), Trouble> {
    let held_now = || is_held().then(Instant::now);
    wait_until_still(held_now, (Duration::from_millis(1), limit), signal, listen)?;
    match is_held() {
        true => Err(Trouble::Failed(HOLDS.into())),
        false => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::press::tests::pretend;
    use openctrl_core::hands::PersonDid;

    #[test]
    fn a_line_begins_only_after_the_hand_has_come_to_rest() {
        let moved = Instant::now();
        let _hand = pretend(PersonDid {
            moved: Some(moved),
            ..PersonDid::default()
        });
        let never = || panic!("whoever is watched needs no other sign");
        assert_eq!(until_the_mouse_rests(never, &Signal::default()), Ok(()));
        assert!(moved.elapsed() >= REST, "{:?}", moved.elapsed());
    }

    #[test]
    fn where_nobody_watches_the_pointer_itself_tells() {
        let (began, asked) = (Instant::now(), Cell::new(0));
        let last = Cell::new(began);
        let pointer = || {
            asked.set(asked.get() + 1);
            if asked.get() < 5 {
                last.set(Instant::now());
            }
            Some((asked.get().min(5), 0))
        };
        assert_eq!(until_it_rests(false, pointer, &Signal::default()), Ok(()));
        assert!(last.get().elapsed() >= REST, "{:?}", last.get().elapsed());
        // Nobody can tell where it is, so nobody waits for it.
        let asked = Cell::new(0);
        let nowhere = || {
            asked.set(asked.get() + 1);
            None
        };
        assert_eq!(until_it_rests(false, nowhere, &Signal::default()), Ok(()));
        assert_eq!(asked.get(), 2, "once to begin with, and once more");
    }

    /// Typing does not move the pointer.
    #[test]
    fn a_key_of_the_person_holds_up_no_line() {
        let now = Instant::now();
        let _hand = pretend(PersonDid {
            pressed: Some(now + DRAGS),
            ..PersonDid::default()
        });
        assert_eq!(until_the_mouse_rests(|| None, &Signal::default()), Ok(()));
        assert!(now.elapsed() < LONGEST);
    }

    #[test]
    fn what_the_person_holds_is_not_dropped_by_a_click() {
        let asked = Cell::new(0);
        let for_a_while = || {
            asked.set(asked.get() + 1);
            asked.get() < 5
        };
        let signal = Signal::default();
        assert_eq!(until_no_button_is_held(for_a_while, &signal), Ok(()));
        assert!(asked.get() >= 5, "it waited until the button was up");
        let limit = Duration::from_millis(60);
        let for_ever = until_released(|| true, limit, &signal);
        assert_eq!(for_ever, Err(Trouble::Failed(HOLDS.into())));
        signal.stop();
        assert_eq!(
            until_no_button_is_held(|| true, &signal),
            Err(Trouble::Stopped)
        );
    }
}
