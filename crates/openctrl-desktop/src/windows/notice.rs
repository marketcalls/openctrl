//! What the watcher of the stop keys makes of a key or a movement.

use super::keys::ESCAPE;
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
    /// By how many points.
    Moved(f32),
    /// Of the mouse, down or up.
    Button,
    Other,
}

#[derive(Debug, PartialEq)]
pub enum Seen {
    /// openctrl's own proof that keys are passed on.
    Test,
    Key {
        escape: bool,
    },
    Mouse(f32),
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
            Event::Moved(way) => Seen::Mouse(way),
            Event::Button | Event::Other => Seen::Nothing,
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
}

/// Whether something is pressed with this event, and by whom. `seen` is what [`Held::read`] made of it, and `made` whether a
/// program made it.
///
/// A mouse button counts also when it is let go, because a click does something only then.
pub fn press(event: &Event, seen: &Seen, made: bool) -> Option<Press> {
    match event {
        Event::Down(_) | Event::Button if made => Some(Press::Program),
        Event::Button => Some(Press::Person),
        // A key that the person has held since before says nothing about now.
        Event::Down(_) => matches!(seen, Seen::Key { .. }).then_some(Press::Person),
        Event::Up(_) | Event::Moved(_) | Event::Other => None,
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
        assert_eq!(
            held.read(&Event::Moved(7.5), false, at(2)),
            Seen::Mouse(7.5)
        );
    }

    #[test]
    fn a_press_of_a_program_is_told_from_one_of_a_device() {
        let mut held = Held::default();
        let mut pressed = |event: &Event, made| {
            let seen = held.read(event, false, at(0));
            press(event, &seen, made)
        };
        assert_eq!(pressed(&Event::Button, false), Some(Press::Person));
        assert_eq!(pressed(&Event::Button, true), Some(Press::Program));
        assert_eq!(pressed(&ESCAPE, false), Some(Press::Person));
        assert_eq!(pressed(&ESCAPE, false), None, "held since before");
        assert_eq!(pressed(&ESCAPE, true), Some(Press::Program));
        for event in [LET_GO, Event::Moved(7.5), Event::Other] {
            assert_eq!(pressed(&event, false), None);
            assert_eq!(pressed(&event, true), None);
        }
    }

    /// Otherwise openctrl would stop itself as soon as it presses Escape twice, and pause itself when it moves the pointer.
    #[test]
    fn what_openctrl_does_itself_is_not_the_person() {
        let mut held = Held::default();
        assert_eq!(held.read(&ESCAPE, true, at(0)), Seen::Nothing);
        assert_eq!(held.read(&Event::Moved(7.5), true, at(0)), Seen::Nothing);
        assert_eq!(
            held.read(&ESCAPE, false, at(1)),
            PRESSED,
            "a person at the same moment"
        );
    }
}
