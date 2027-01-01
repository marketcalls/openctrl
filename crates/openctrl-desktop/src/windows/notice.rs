//! What the watcher of the stop keys makes of a key or a movement.

use super::keys::{ESCAPE, TAB};
use crate::person::{Hand, Reached};
use crate::press::Press;
use std::time::Duration;

/// F24, which no keyboard sold today has, so no app reacts to it.
pub const TEST_KEY: u16 = 0x87;

/// The longest time that a person can set between two repetitions of a held key is one second. If it was longer, the release
/// got lost, for example because an app that runs as administrator was in front.
const REPEATS: Duration = Duration::from_millis(1200);

pub enum Event {
    Down(u32),
    Up(u32),
    /// The mouse, to this pixel.
    Moved((i32, i32)),
    /// Its wheel.
    Turned,
    /// One of its buttons goes down or up at this pixel.
    Button((i32, i32)),
    Other,
}

#[derive(Debug, PartialEq)]
pub enum Seen {
    /// openctrl's own proof that keys are passed on.
    Test,
    Key {
        escape: bool,
    },
    Nothing,
}

/// The keys that are down, and when that was last said. Windows does not say to a watcher whether a key repeats itself.
#[derive(Default)]
pub struct Held(Vec<(u32, Duration)>);

impl Held {
    /// `ours` is whether openctrl made the event itself, and `now` the time since the watching began.
    pub fn read(&mut self, event: &Event, ours: bool, now: Duration) -> Seen {
        match *event {
            Event::Up(key) if ours && key == u32::from(TEST_KEY) => Seen::Test,
            _ if ours => Seen::Nothing,
            Event::Moved(_) | Event::Turned | Event::Button(_) | Event::Other => Seen::Nothing,
            Event::Up(key) => {
                self.0.retain(|it| it.0 != key);
                Seen::Nothing
            }
            Event::Down(key) => {
                let last = self.0.iter().find(|it| it.0 == key).map(|it| it.1);
                self.0.retain(|it| it.0 != key);
                self.0.push((key, now));
                match last {
                    Some(last) if now.saturating_sub(last) < REPEATS => Seen::Nothing,
                    _ => Seen::Key {
                        escape: key == u32::from(ESCAPE),
                    },
                }
            }
        }
    }

    /// What the hands of the person do with an event that openctrl did not make, after [`Held::read`]. `reached` asks what lies under a
    /// click.
    pub fn hand(&self, event: &Event, reached: impl FnOnce((i32, i32)) -> Reached) -> Option<Hand> {
        Some(match *event {
            Event::Moved(place) => Hand::Moves(place),
            Event::Turned => Hand::Turns,
            Event::Button(place) => Hand::Clicks(reached(place)),
            Event::Down(key) => Hand::Types {
                switches: self.leads_elsewhere(key),
            },
            Event::Up(_) | Event::Other => return None,
        })
    }

    /// Alt and Tab or Alt and Escape, and everything with the Windows key: the next window, a number in the task bar, the desktop.
    fn leads_elsewhere(&self, key: u32) -> bool {
        const ALT: [u32; 3] = [0x12, 0xa4, 0xa5];
        const WINDOWS: [u32; 2] = [0x5b, 0x5c];
        let holds = |keys: &[u32]| self.0.iter().any(|it| keys.contains(&it.0));
        let is_next = [u32::from(TAB), u32::from(ESCAPE)].contains(&key);
        is_next && holds(&ALT) || !WINDOWS.contains(&key) && holds(&WINDOWS)
    }
}

/// Whether something is pressed with this event, and by whom. `seen` is what [`Held::read`] made of it, and `made` whether a
/// program made it.
///
/// A mouse button counts also when it is let go, because a click does something only then.
pub fn press(event: &Event, seen: &Seen, made: bool) -> Option<Press> {
    match event {
        Event::Down(_) | Event::Button(_) if made => Some(Press::Program),
        Event::Button(_) => Some(Press::Person),
        // A key that the person has held since before says nothing about now.
        Event::Down(_) => matches!(seen, Seen::Key { .. }).then_some(Press::Person),
        Event::Up(_) | Event::Moved(_) | Event::Turned | Event::Other => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ESCAPE: Event = Event::Down(0x1b);
    const LET_GO: Event = Event::Up(0x1b);
    const PRESSED: Seen = Seen::Key { escape: true };

    fn at(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    #[test]
    fn only_our_own_test_event_counts() {
        let test = Event::Up(u32::from(TEST_KEY));
        assert_eq!(Held::default().read(&test, true, at(0)), Seen::Test);
        assert_eq!(Held::default().read(&test, false, at(0)), Seen::Nothing);
    }

    #[test]
    fn a_key_that_is_held_down_counts_once() {
        let mut held = Held::default();
        assert_eq!(held.read(&ESCAPE, false, at(0)), PRESSED);
        assert_eq!(held.read(&ESCAPE, false, at(1000)), Seen::Nothing);
        assert_eq!(held.read(&ESCAPE, false, at(1030)), Seen::Nothing);
        assert_eq!(held.read(&LET_GO, false, at(1050)), Seen::Nothing);
        assert_eq!(held.read(&ESCAPE, false, at(1100)), PRESSED);
    }

    /// Otherwise Escape would be dead for the rest of the task.
    #[test]
    fn escape_still_counts_after_its_release_got_lost() {
        let mut held = Held::default();
        assert_eq!(held.read(&ESCAPE, false, at(0)), PRESSED);
        assert_eq!(held.read(&ESCAPE, false, at(5000)), PRESSED);
    }

    #[test]
    fn other_keys_and_the_mouse_are_told_apart() {
        let mut held = Held::default();
        let letter = held.read(&Event::Down(0x41), false, at(0));
        assert_eq!(letter, Seen::Key { escape: false });
        assert_eq!(held.read(&ESCAPE, false, at(1)), PRESSED);
        for event in [Event::Moved((3, 4)), Event::Turned, Event::Button((3, 4))] {
            assert_eq!(held.read(&event, false, at(2)), Seen::Nothing);
        }
    }

    /// Without keeping which key it was.
    #[test]
    fn what_the_hands_do_is_told_in_few_words() {
        let held = Held::default();
        let hand = |event: Event| held.hand(&event, |_| unreachable!("this is no click"));
        assert!(matches!(
            hand(Event::Moved((3, 4))),
            Some(Hand::Moves((3, 4)))
        ));
        assert!(matches!(hand(Event::Turned), Some(Hand::Turns)));
        assert!(matches!(
            hand(ESCAPE),
            Some(Hand::Types { switches: false })
        ));
        assert!(hand(LET_GO).is_none() && hand(Event::Other).is_none());
        let reached = |pixel| {
            assert_eq!(pixel, (3, 4));
            Reached {
                windows: vec![7],
                switches: false,
            }
        };
        let click = held.hand(&Event::Button((3, 4)), reached);
        assert!(matches!(click, Some(Hand::Clicks(it)) if it.windows == [7]));
    }

    #[test]
    fn the_keys_that_lead_to_another_window_are_known() {
        /// Whether the last of these keys does, while all the others are down.
        fn leads(keys: &[u32]) -> bool {
            let mut held = Held::default();
            for key in keys {
                held.read(&Event::Down(*key), false, at(0));
            }
            let last = Event::Down(keys[keys.len() - 1]);
            let hand = held.hand(&last, |_| unreachable!("this is no click"));
            matches!(hand, Some(Hand::Types { switches: true }))
        }
        let (tab, alt, windows, letter) = (0x09, 0xa4, 0x5b, 0x44);
        for keys in [
            &[alt, tab][..],
            &[alt, 0xa0, tab],
            &[windows, letter],
            &[windows, tab],
        ] {
            assert!(leads(keys), "{keys:?}");
        }
        for keys in [
            &[tab][..],
            &[letter],
            &[alt, letter],
            &[alt],
            &[windows],
            &[0xa2, tab],
        ] {
            assert!(!leads(keys), "{keys:?}");
        }
    }

    #[test]
    fn a_press_of_a_program_is_told_from_one_of_a_device() {
        let mut held = Held::default();
        let mut pressed = |event: &Event, made| {
            let seen = held.read(event, false, at(0));
            press(event, &seen, made)
        };
        let button = Event::Button((3, 4));
        assert_eq!(pressed(&button, false), Some(Press::Person));
        assert_eq!(pressed(&button, true), Some(Press::Program));
        assert_eq!(pressed(&ESCAPE, false), Some(Press::Person));
        assert_eq!(pressed(&ESCAPE, false), None, "held since before");
        assert_eq!(pressed(&ESCAPE, true), Some(Press::Program));
        for event in [LET_GO, Event::Moved((3, 4)), Event::Turned, Event::Other] {
            assert_eq!(pressed(&event, false), None);
            assert_eq!(pressed(&event, true), None);
        }
    }

    /// Otherwise openctrl would stop itself as soon as it presses Escape twice.
    #[test]
    fn what_openctrl_does_itself_is_not_the_person() {
        let mut held = Held::default();
        assert_eq!(held.read(&ESCAPE, true, at(0)), Seen::Nothing);
        assert_eq!(
            held.read(&ESCAPE, false, at(1)),
            PRESSED,
            "a person at the same moment"
        );
    }
}
