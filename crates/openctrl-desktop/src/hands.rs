//! How openctrl goes on beside the hands of the person where it needs the one pointer that both of them have.
//!
//! Typing needs none of this, and neither does a press on a Mac, which goes to the app alone. What is left is a press with the real
//! pointer, which jumps away under the hand, a movement that takes a while, and a button that the person holds down themselves.

#[cfg(target_os = "macos")]
use crate::mac::person::{holds_anything, is_button_held as is_held, pointer};
#[cfg(target_os = "macos")]
use crate::mac::watch::listen;
use crate::person::{did, has_moved, is_watched};
#[cfg(target_os = "windows")]
use crate::windows::post::{holds_anything, is_anything_held as is_held, pointer};
#[cfg(target_os = "windows")]
use crate::windows::watch::listen;
use openctrl_core::hands::wait_until_still;
use openctrl_core::screen::{Signal, Trouble};
use std::cell::Cell;
use std::time::{Duration, Instant};

/// A hand that did not move the mouse for so long has come to rest.
const REST: Duration = Duration::from_millis(300);
/// Then a step goes on in any case, so that nobody can hold it up by moving the mouse.
const LONGEST: Duration = Duration::from_secs(2);
/// Whoever moves a file or marks a text needs a moment for it.
const DRAGS: Duration = Duration::from_secs(4);
/// After so long without a key or a click, nobody is in the middle of a word.
const GAP: Duration = Duration::from_millis(500);
/// So often a step looks again because the hand went on meanwhile.
const LOOKS: usize = 3;

/// How long one step still waits for the hand, in all. Otherwise a drawing of a hundred lines would wait before each of them.
pub(crate) struct Patience(Duration);

impl Patience {
    /// Before the pointer goes along a line, or to where it has to stay. A movement of the person would bend the line, or take it away
    /// again.
    pub(crate) fn for_a_way() -> Patience {
        Patience(LONGEST)
    }

    /// Before a press with the real pointer. It would jump away under the hand, and what the person clicks next would be something
    /// else. Where nobody watches the hands, only to look whether they rest would take longer than that is worth.
    #[cfg(target_os = "windows")]
    pub(crate) fn for_a_press() -> Patience {
        Patience(if is_watched() {
            LONGEST
        } else {
            Duration::ZERO
        })
    }

    /// Waits for the hand, and then `look` finds out whether everything is as it should be, and where. That takes a moment. If the
    /// hand is at it again after that, all of this begins anew.
    ///
    /// What the person holds with a button would drop where openctrl presses, and nobody could take that back. So while they do, it
    /// does not go on in any case, as it does beside a mere movement.
    pub(crate) fn beside_the_hand<T>(
        &mut self,
        signal: &Signal,
        look: impl FnMut() -> Result<T, Trouble>,
    ) -> Result<T, Trouble> {
        self.beside(&pointer, &is_held, signal, look)
    }

    fn beside<T>(
        &mut self,
        pointer: &dyn Fn() -> Option<(i32, i32)>,
        is_held: &dyn Fn() -> bool,
        signal: &Signal,
        mut look: impl FnMut() -> Result<T, Trouble>,
    ) -> Result<T, Trouble> {
        for look_again in (0..LOOKS).rev() {
            // The button first, because whoever lets go of something may still be on the way.
            let began = Instant::now();
            until_released(is_held, DRAGS, signal)?;
            let released = began.elapsed();
            self.until_it_rests(pointer, signal)?;
            let rested = began.elapsed();
            let seen = look();
            if cfg!(target_os = "windows") {
                eprintln!(
                    "TRY released after {released:?}, rested after {rested:?}, looked after {:?}, left {:?}",
                    began.elapsed(),
                    self.0
                );
            }
            let seen = seen?;
            let may_wait = look_again > 0 && !self.0.is_zero();
            let moves = || did().moved.is_some_and(|it| it.elapsed() < REST);
            if !is_held() && !(may_wait && moves()) {
                return Ok(seen);
            }
        }
        Err(Trouble::Held)
    }

    fn until_it_rests(
        &mut self,
        pointer: &dyn Fn() -> Option<(i32, i32)>,
        signal: &Signal,
    ) -> Result<(), Trouble> {
        let (began, limit) = (Instant::now(), (REST, self.0));
        let rests = if is_watched() {
            wait_until_still(|| did().moved, limit, signal, listen)
        } else {
            // Nobody watches the hands for a command that needs no AI. Then only the pointer tells, and that takes a moment.
            let seen = Cell::new((pointer(), began));
            let moved = || {
                let now = pointer();
                let (before, _) = seen.get();
                let has_moved = now.zip(before).is_some_and(|(now, it)| has_moved(it, now));
                if has_moved || now.is_some() != before.is_some() {
                    seen.set((now, Instant::now()));
                }
                now.map(|_| seen.get().1)
            };
            wait_until_still(moved, limit, signal, listen)
        };
        self.0 = self.0.saturating_sub(began.elapsed());
        rests
    }
}

fn until_released(
    is_held: &dyn Fn() -> bool,
    limit: Duration,
    signal: &Signal,
) -> Result<(), Trouble> {
    let held_now = || is_held().then(Instant::now);
    wait_until_still(held_now, (Duration::from_millis(1), limit), signal, listen)?;
    (!is_held()).then_some(()).ok_or(Trouble::Held)
}

/// Before an app comes in front of a window of openctrl itself, such as the one for cutting a video. What the person types, clicks or
/// pulls there at this moment would go on in the app. If they make no pause, it does not come in front, and nothing was done.
pub(crate) fn until_they_pause(signal: &Signal) -> Result<(), Trouble> {
    until_a_gap(&holds_anything, LONGEST, signal)
}

fn until_a_gap(
    is_held: &dyn Fn() -> bool,
    limit: Duration,
    signal: &Signal,
) -> Result<(), Trouble> {
    let pressed = || is_held().then(Instant::now).max(did().pressed());
    wait_until_still(pressed, (GAP, limit), signal, listen)?;
    match pressed().is_some_and(|last| last.elapsed() < GAP) {
        true => Err(Trouble::LostFocus("openctrl".into())),
        false => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::person::tests::{asked, pretend};
    use openctrl_core::hands::PersonDid;

    fn moved(moved: Instant) -> PersonDid {
        PersonDid {
            moved: Some(moved),
            ..PersonDid::default()
        }
    }

    /// Nobody holds anything, and how often it looked is counted.
    fn line(patience: &mut Patience, pointer: &dyn Fn() -> Option<(i32, i32)>) -> usize {
        let looks = Cell::new(0);
        let look = || {
            looks.set(looks.get() + 1);
            Ok(())
        };
        let signal = Signal::default();
        assert_eq!(patience.beside(pointer, &|| false, &signal, look), Ok(()));
        looks.get()
    }

    #[test]
    fn a_line_begins_only_after_the_hand_has_come_to_rest() {
        let start = Instant::now();
        let _hand = pretend(moved(start));
        let never = || panic!("whoever is watched needs no other sign");
        assert_eq!(line(&mut Patience::for_a_way(), &never), 1);
        assert!(start.elapsed() >= REST, "{:?}", start.elapsed());
    }

    /// Somebody who moves the mouse all the time would otherwise wait two seconds for each line of a drawing.
    #[test]
    fn all_lines_of_a_drawing_together_wait_only_once() {
        let start = Instant::now();
        let _hand = pretend(moved(start + Duration::from_secs(3600)));
        let limit = Duration::from_millis(100);
        let mut patience = Patience(limit);
        line(&mut patience, &|| None);
        assert!(start.elapsed() >= limit);
        assert_eq!(patience.0, Duration::ZERO);
        asked();
        for _ in 0..30 {
            assert_eq!(line(&mut patience, &|| None), 1);
            assert_eq!(asked(), 1, "it goes on at once");
        }
    }

    #[test]
    fn whoever_moves_the_mouse_during_the_look_is_waited_for_again() {
        let (signal, looks) = (Signal::default(), Cell::new(0));
        let _hand = pretend(PersonDid::default());
        let look = || {
            looks.set(looks.get() + 1);
            if looks.get() == 1 {
                std::mem::forget(pretend(moved(Instant::now())));
            }
            Ok(looks.get())
        };
        // On a slow computer the hand may have come to rest before anybody asks, but not before that time is over.
        let start = Instant::now();
        let seen = Patience::for_a_way().beside(&|| None, &|| false, &signal, look);
        let seen = seen.unwrap();
        assert!(seen == 2 || start.elapsed() >= REST, "{seen}");
        // A mere movement is never a reason to give up.
        let each_time = || {
            std::mem::forget(pretend(moved(Instant::now())));
            Ok(())
        };
        let done = Patience::for_a_way().beside(&|| None, &|| false, &signal, each_time);
        assert_eq!(done, Ok(()));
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
            Some((asked.get().min(5) * 20, 0))
        };
        line(&mut Patience::for_a_way(), &pointer);
        assert!(last.get().elapsed() >= REST, "{:?}", last.get().elapsed());
        // Nobody can tell where it is, so nobody waits for it.
        let asked = Cell::new(0);
        let nowhere = || {
            asked.set(asked.get() + 1);
            None
        };
        line(&mut Patience::for_a_way(), &nowhere);
        assert_eq!(asked.get(), 2, "once to begin with, and once more");
    }

    /// Typing does not move the pointer.
    #[test]
    fn a_key_of_the_person_holds_up_no_line() {
        let _hand = pretend(PersonDid {
            typed: Some(Instant::now() + DRAGS),
            ..PersonDid::default()
        });
        let mut patience = Patience::for_a_way();
        asked();
        line(&mut patience, &|| None);
        assert_eq!(asked(), 2, "once before the look and once after it");
    }

    #[test]
    fn what_the_person_holds_is_not_dropped_by_a_click() {
        let asked = Cell::new(0);
        let for_a_while = || {
            asked.set(asked.get() + 1);
            asked.get() < 5
        };
        let (signal, mut patience) = (Signal::default(), Patience(Duration::ZERO));
        assert_eq!(
            patience.beside(&|| None, &for_a_while, &signal, || Ok(())),
            Ok(())
        );
        assert!(asked.get() >= 5, "it waited until the button was up");
        let limit = Duration::from_millis(60);
        assert_eq!(until_released(&|| true, limit, &signal), Err(Trouble::Held));
        signal.stop();
        assert_eq!(
            patience.beside(&|| None, &|| true, &signal, || Ok(())),
            Err(Trouble::Stopped)
        );
    }

    /// They write a text on a picture while a task works in a chat. The rest of it would be in the chat.
    #[test]
    fn no_app_comes_in_front_of_a_window_of_openctrl_while_somebody_types_there() {
        let signal = Signal::default();
        let typed = |ago: Duration| {
            pretend(PersonDid {
                typed: Instant::now().checked_sub(ago),
                ..PersonDid::default()
            })
        };
        let start = Instant::now();
        let hand = typed(Duration::ZERO);
        assert_eq!(until_a_gap(&|| false, LONGEST, &signal), Ok(()));
        assert!(start.elapsed() >= GAP, "{:?}", start.elapsed());
        drop(hand);
        let hand = typed(GAP);
        asked();
        assert_eq!(until_a_gap(&|| false, LONGEST, &signal), Ok(()));
        assert!(asked() <= 2, "nobody is waited for");
        drop(hand);
        // They pull a part of the video along, or write without a pause. Then whoever works decides what to do.
        let lost = Err(Trouble::LostFocus("openctrl".into()));
        let limit = Duration::from_millis(60);
        assert_eq!(until_a_gap(&|| true, limit, &signal), lost);
        signal.stop();
        let stopped = Err(Trouble::Stopped);
        assert_eq!(until_a_gap(&|| true, LONGEST, &signal), stopped);
    }

    /// The look takes a moment, and they can begin to mark a text just then.
    #[test]
    fn whoever_presses_a_button_during_the_look_is_not_disturbed() {
        let (signal, held) = (Signal::default(), Cell::new(false));
        let (looks, asked) = (Cell::new(0), Cell::new(0));
        let is_held = || {
            asked.set(asked.get() + 1);
            // They let go of it while openctrl waits.
            held.replace(false)
        };
        let mut patience = Patience(Duration::ZERO);
        let once = || {
            looks.set(looks.get() + 1);
            held.set(looks.get() == 1);
            Ok(())
        };
        assert_eq!(patience.beside(&|| None, &is_held, &signal, once), Ok(()));
        assert_eq!(looks.get(), 2);
        // Whoever does that each time is told to the AI, and nothing is pressed.
        let each_time = || {
            held.set(true);
            Ok(())
        };
        assert_eq!(
            patience.beside(&|| None, &is_held, &signal, each_time),
            Err(Trouble::Held)
        );
    }
}
