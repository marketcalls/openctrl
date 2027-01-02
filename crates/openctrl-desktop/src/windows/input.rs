//! Keys and clicks, one input at a time, and the question before each of them whether it may still go out.
//!
//! Windows gives an input to whatever is in front at that moment. So everything is checked again directly before each one, and
//! an input is short enough that nobody can get in between.

pub mod letters;

use super::keys::{ESCAPE, Piece, RETURN, TAB, is_extended};
use openctrl_core::action::Keys;
use openctrl_core::screen::{Signal, Trouble};
use std::process;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Key {
        code: u16,
        extended: bool,
        down: bool,
    },
    /// One half of a character, whatever the keyboard.
    Letter { unit: u16, down: bool },
    /// To this pixel.
    Move { x: i32, y: i32 },
    /// At this pixel. The place belongs to the button itself, and not only to a movement before it. Otherwise a movement of the
    /// person in between would take the button along. Even so it happens on Windows 10, see `post::Pinned`.
    Mouse {
        button: Button,
        down: bool,
        at: (i32, i32),
    },
    /// Turns of the wheel at this pixel, 120 for a notch.
    Wheel {
        down: i32,
        right: i32,
        at: (i32, i32),
    },
}

/// Events that belong together, such as a key that goes down and up again. Windows takes them all at once, so no key stays down.
/// Whoever watches the keyboard or the mouse, as openctrl does during a task, is told of each event before the next one, and what the
/// person does may come in then. So none of them relies on the one before it.
pub type Input = Vec<Event>;

const SHIFT: u16 = 0x10;
const CONTROL: u16 = 0x11;
const ALT: u16 = 0x12;
const WINDOWS: u16 = 0x5b;

fn press(code: u16, down: bool) -> Event {
    Event::Key {
        code,
        extended: is_extended(code),
        down,
    }
}

pub fn key(code: u16) -> Input {
    vec![press(code, true), press(code, false)]
}

/// A key while others are held.
pub fn chord(keys: &Keys, code: u16, needs_shift: bool) -> Input {
    let held = [
        (keys.main, CONTROL),
        (keys.other, WINDOWS),
        (keys.alt, ALT),
        (keys.shift || needs_shift, SHIFT),
    ];
    let held: Vec<u16> = held.iter().filter(|it| it.0).map(|it| it.1).collect();
    let mut input: Input = held.iter().map(|&it| press(it, true)).collect();
    input.extend(key(code));
    input.extend(held.iter().rev().map(|&it| press(it, false)));
    input
}

/// Every letter is an input of its own, because all that goes out at once ends up in the same place.
pub fn typing(pieces: &[Piece]) -> Vec<Input> {
    let mut inputs = Vec::new();
    for piece in pieces {
        match piece {
            Piece::Text(text) => inputs.extend(text.chars().map(letter)),
            Piece::Return => inputs.push(key(RETURN)),
            Piece::Tab => inputs.push(key(TAB)),
        }
    }
    inputs
}

fn letter(letter: char) -> Input {
    let mut halves = [0; 2];
    let halves = letter.encode_utf16(&mut halves).iter();
    let events = halves.flat_map(|&unit| [true, false].map(|down| Event::Letter { unit, down }));
    events.collect()
}

/// All of it is one input, because two clicks that are too far apart are no double click.
pub fn clicks(button: Button, at: (i32, i32), times: usize) -> Input {
    let (x, y) = at;
    let click = [true, false].map(|down| Event::Mouse { button, down, at });
    let mut input = vec![Event::Move { x, y }];
    input.extend(std::iter::repeat_n(click, times).flatten());
    input
}

/// The wheel turns whatever is under the pointer, so each turn goes there itself. `turns` are down and right.
pub fn wheel(at: (i32, i32), turns: Vec<(i32, i32)>) -> Vec<Input> {
    let there = Event::Move { x: at.0, y: at.1 };
    let turn = |(down, right)| vec![there, Event::Wheel { down, right, at }];
    turns.into_iter().map(turn).collect()
}

/// Takes something, moves it over there and lets go. In steps, because apps notice only a movement that takes a moment.
pub fn drag(from: (i32, i32), to: (i32, i32)) -> Vec<Input> {
    let part = |part: i32| Event::Move {
        x: from.0 + (to.0 - from.0) * part / 4,
        y: from.1 + (to.1 - from.1) * part / 4,
    };
    let mut inputs = vec![vec![part(0), left(true, from)]];
    // Less than this counts as a click with a trembling hand.
    let first = Event::Move {
        x: from.0 + 12,
        y: from.1 + 12,
    };
    inputs.push(vec![first]);
    inputs.extend((1..=4).map(|it| vec![part(it)]));
    let last = Event::Move {
        x: to.0 + 1,
        y: to.1,
    };
    inputs.push(vec![last]);
    inputs.push(vec![part(4), left(false, to)]);
    inputs
}

/// A line without letting go of the button. Every movement is an input of its own, so that Stop does not have to wait for the end.
pub fn stroke(line: &[(i32, i32)]) -> Vec<Input> {
    let (Some(&(x, y)), Some(&end)) = (line.first(), line.last()) else {
        return Vec::new();
    };
    let mut inputs = vec![vec![Event::Move { x, y }, left(true, (x, y))]];
    let ways = line.windows(2).filter(|two| two[0] != two[1]);
    inputs.extend(ways.map(|two| {
        let (x, y) = two[1];
        vec![Event::Move { x, y }]
    }));
    inputs.push(up(end));
    inputs
}

fn left(down: bool, at: (i32, i32)) -> Event {
    Event::Mouse {
        button: Button::Left,
        down,
        at,
    }
}

/// Lets go of the button there.
pub fn up(at: (i32, i32)) -> Input {
    vec![Event::Move { x: at.0, y: at.1 }, left(false, at)]
}

/// Gives up a drag that has begun: Escape, and then the thing goes back to where it was. In another window Escape could close
/// something, so it is left out if this one is not `in_front`.
pub fn undo_drag(from: (i32, i32), in_front: bool) -> Vec<Input> {
    let escape = in_front.then(|| key(ESCAPE));
    escape.into_iter().chain([up(from)]).collect()
}

/// The button that openctrl holds down along a way. Windows knows only one, so a click of the person lets go of it, too. Then the
/// thing has dropped there, and the rest of the way would move nothing.
#[derive(Default)]
pub struct Grip {
    was_held: bool,
}

impl Grip {
    /// Before every part of the way after the first. `is_held` is what Windows says about the button now. Only if it once said yes,
    /// a no means that somebody let go.
    pub fn still_holds(&mut self, is_held: bool) -> Result<(), Trouble> {
        self.was_held |= is_held;
        if self.was_held && !is_held {
            return Err(Trouble::Unclear);
        }
        Ok(())
    }
}

/// Lets go of everything that is down after these events, the last one first.
pub fn left_down(events: &[Event]) -> Vec<Event> {
    let mut down: Vec<Event> = Vec::new();
    for event in events {
        let up = match *event {
            Event::Key { code, extended, .. } => Event::Key {
                code,
                extended,
                down: false,
            },
            Event::Letter { unit, .. } => Event::Letter { unit, down: false },
            Event::Mouse { button, at, .. } => Event::Mouse {
                button,
                down: false,
                at,
            },
            Event::Move { .. } | Event::Wheel { .. } => continue,
        };
        // A button can go up somewhere else.
        let is_the_same = |it: &Event| match (it, &up) {
            (Event::Mouse { button, .. }, Event::Mouse { button: this, .. }) => button == this,
            _ => *it == up,
        };
        down.retain(|it| !is_the_same(it));
        if up != *event {
            down.insert(0, up);
        }
    }
    down
}

/// Whether the focus may be somewhere else after this. A message is sent with Return, and Tab goes on to the next field.
pub fn can_move_focus(input: &Input) -> bool {
    let moves = |event: &Event| {
        matches!(
            event,
            Event::Key {
                code: RETURN | TAB,
                ..
            }
        )
    };
    input.iter().any(moves)
}

/// Everywhere that the mouse goes on the way.
pub fn places(inputs: &[Input]) -> Vec<(i32, i32)> {
    let place = |event: &Event| match *event {
        Event::Move { x, y } => Some((x, y)),
        _ => None,
    };
    inputs.iter().flatten().filter_map(place).collect()
}

/// Sends one input after the other. Before each, the person must not have stopped it, and `check` must say that the target
/// still has the focus.
pub fn send(
    inputs: &[Input],
    signal: &Signal,
    mut check: impl FnMut() -> Result<(), Trouble>,
    mut post: impl FnMut(&Input) -> Result<(), Trouble>,
) -> Result<(), Trouble> {
    for (sent, input) in inputs.iter().enumerate() {
        // The check takes a moment, and stop must win against everything.
        let allowed = signal.check().and_then(|()| check());
        let allowed = allowed.and_then(|()| signal.check());
        let done = allowed.and_then(|()| post(input));
        done.map_err(|trouble| half_done(sent > 0, trouble))?;
    }
    Ok(())
}

/// Once a part of it is there, trying again would do that part twice.
pub fn half_done(begun: bool, trouble: Trouble) -> Trouble {
    if begun && trouble != Trouble::Stopped {
        Trouble::Unclear
    } else {
        trouble
    }
}

/// Every event of openctrl carries this, so that the watcher for the stop keys can tell it from a person's. Different for every
/// run, and never 0, which is what a real key has.
pub fn marker() -> usize {
    static MARKER: OnceLock<usize> = OnceLock::new();
    *MARKER.get_or_init(|| {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos() as usize);
        (nanos ^ (process::id() as usize).rotate_left(24)) >> 1 | 1
    })
}

#[cfg(test)]
mod tests {
    use super::super::keys::pieces;
    use super::super::keys::tests::keys;
    use super::*;
    use std::cell::{Cell, RefCell};

    #[test]
    fn the_mouse_is_everywhere_on_its_way() {
        let line = drag((10, 10), (410, 210));
        let places = places(&line);
        for place in [(10, 10), (210, 110), (410, 210)] {
            assert!(places.contains(&place), "{place:?} in {places:?}");
        }
        assert_eq!(super::places(&[key(RETURN)]), []);
    }

    /// Types `text` while `check` is asked before every input. Gives back the result and what went out.
    fn type_with(
        text: &str,
        signal: &Signal,
        check: impl FnMut() -> Result<(), Trouble>,
    ) -> (Result<(), Trouble>, Vec<Event>) {
        let out = RefCell::new(Vec::new());
        let result = send(&typing(&pieces(text)), signal, check, |input| {
            out.borrow_mut().extend(input.clone());
            Ok(())
        });
        (result, out.into_inner())
    }

    fn typed(events: &[Event]) -> String {
        let units = events.iter().filter_map(|event| match event {
            Event::Letter { unit, down: true } => Some(*unit),
            _ => None,
        });
        String::from_utf16(&units.collect::<Vec<_>>()).unwrap()
    }

    /// Whether everything that went down went up again.
    fn all_up(events: &[Event]) -> bool {
        let mut down = Vec::new();
        for event in events {
            let (what, goes_down) = match *event {
                Event::Key { code, down, .. } => ((0, code), down),
                Event::Letter { unit, down } => ((1, unit), down),
                Event::Mouse { button, down, .. } => ((2, button as u16), down),
                _ => continue,
            };
            if goes_down {
                down.push(what);
            } else {
                down.retain(|it| *it != what);
            }
        }
        down.is_empty()
    }

    const LONG: &str =
        "This text is long enough for several inputs, so that something can happen in between.";

    #[test]
    fn all_of_it_goes_out_if_nothing_happens() {
        let text = format!("{LONG} 👋🏽 größer");
        let (result, out) = type_with(&text, &Signal::default(), || Ok(()));
        assert_eq!(result, Ok(()));
        assert_eq!(typed(&out), text);
        assert!(all_up(&out));
    }

    #[test]
    fn nothing_goes_out_if_something_else_has_the_focus() {
        let stolen = || Err(Trouble::LostFocus("Mail".into()));
        let (result, out) = type_with(LONG, &Signal::default(), stolen);
        assert_eq!(result, Err(Trouble::LostFocus("Mail".into())));
        assert_eq!(out, []);
    }

    /// Runs `then` at the question before input number `at`.
    fn interrupted(
        at: usize,
        signal: &Signal,
        mut then: impl FnMut() -> Result<(), Trouble>,
    ) -> (Result<(), Trouble>, Vec<Event>) {
        let asked = Cell::new(0);
        type_with(LONG, signal, || {
            asked.set(asked.get() + 1);
            if asked.get() == at { then() } else { Ok(()) }
        })
    }

    #[test]
    fn after_return_and_tab_the_focus_can_be_elsewhere() {
        let moves: Vec<_> = typing(&pieces("Hi\tyou\n"))
            .iter()
            .map(can_move_focus)
            .collect();
        let wanted = [false, false, true, false, false, false, true];
        assert_eq!(moves, wanted);
    }

    #[test]
    fn typing_ends_when_the_focus_is_lost_and_does_not_count_as_undone() {
        let lost = || Err(Trouble::LostFocus("Mail".into()));
        let (result, out) = interrupted(3, &Signal::default(), lost);
        // Half of it is there. Trying again would type it twice.
        assert_eq!(result, Err(Trouble::Unclear));
        assert_eq!(typed(&out), &LONG[..2]);
    }

    #[test]
    fn stop_ends_it_before_the_next_input_and_no_key_stays_down() {
        let signal = Signal::default();
        // While the app is being asked about its focus.
        let (result, out) = interrupted(2, &signal, || {
            signal.stop();
            Ok(())
        });
        assert_eq!(result, Err(Trouble::Stopped));
        assert_eq!(typed(&out), &LONG[..1]);
        assert!(all_up(&out));
    }

    #[test]
    fn a_pause_before_the_first_input_can_be_tried_again_but_not_one_in_the_middle() {
        let signal = Signal::default();
        for (at, wanted, sent) in [(1, Trouble::Paused, 0), (2, Trouble::Unclear, 1)] {
            let (result, out) = interrupted(at, &signal, || {
                signal.pause();
                Ok(())
            });
            assert_eq!((result, typed(&out).len()), (Err(wanted), sent));
            signal.resume();
        }
    }

    #[test]
    fn an_input_that_windows_does_not_take_in_the_middle_is_unclear() {
        let count = Cell::new(0);
        let refused = || Trouble::NotPermitted("locked".into());
        let try_from = |first: usize| {
            count.set(first);
            let inputs = typing(&pieces(LONG));
            send(
                &inputs,
                &Signal::default(),
                || Ok(()),
                |_| {
                    count.set(count.get() + 1);
                    if count.get() > 1 {
                        Err(refused())
                    } else {
                        Ok(())
                    }
                },
            )
        };
        assert_eq!(try_from(1), Err(refused()));
        assert_eq!(try_from(0), Err(Trouble::Unclear));
    }

    #[test]
    fn held_keys_go_down_before_the_key_and_up_after_it() {
        let input = chord(&keys("main+shift+s"), 0x53, false);
        let order: Vec<_> = input
            .iter()
            .map(|event| match event {
                Event::Key { code, down, .. } => (*code, *down),
                other => panic!("{other:?}"),
            })
            .collect();
        let wanted = [
            (CONTROL, true),
            (SHIFT, true),
            (0x53, true),
            (0x53, false),
            (SHIFT, false),
            (CONTROL, false),
        ];
        assert_eq!(order, wanted);
        // Asked for Shift only once, although both the person's words and the keyboard want it.
        assert_eq!(chord(&keys("shift+?"), 0xdb, true).len(), 4);
    }

    #[test]
    fn no_key_stays_down_if_windows_took_only_a_part() {
        let input = chord(&keys("main+shift+s"), 0x53, false);
        for taken in 0..=input.len() {
            let mut out = input[..taken].to_vec();
            let release = left_down(&out);
            assert_eq!(release.is_empty(), all_up(&out), "{taken}");
            out.extend(release);
            assert!(all_up(&out), "{taken}");
        }
        // The key first, and then what is held.
        let codes = left_down(&input[..3]);
        assert!(matches!(codes[0], Event::Key { code: 0x53, .. }));
        assert_eq!(left_down(&clicks(Button::Left, (5, 6), 1)[..2]).len(), 1);
    }

    #[test]
    fn a_double_click_is_two_clicks_in_one_input() {
        let input = clicks(Button::Left, (5, 6), 2);
        assert_eq!(input[0], Event::Move { x: 5, y: 6 });
        assert_eq!(input.len(), 5);
        assert!(all_up(&input));
    }

    /// Whatever the person does with the mouse meanwhile, each of these goes to its own place. Only what lies between the ends of a
    /// line can be bent.
    #[test]
    fn a_press_carries_its_own_place_and_goes_out_together_with_it() {
        let (here, there) = ((10, 10), (410, 210));
        let complete = [
            vec![clicks(Button::Left, here, 1), clicks(Button::Left, here, 2)],
            vec![clicks(Button::Right, here, 1)],
            wheel(here, vec![(240, 0), (0, -120)]),
        ]
        .concat();
        assert_eq!(complete.len(), 5);
        let place = |event: &Event| match *event {
            Event::Move { x, y } => (x, y),
            Event::Mouse { at, .. } | Event::Wheel { at, .. } => at,
            ref other => panic!("{other:?}"),
        };
        for input in &complete {
            assert!(all_up(input), "nothing stays down: {input:?}");
            assert!(input.iter().all(|it| place(it) == here), "{input:?}");
        }
        let turn = Event::Wheel {
            down: 240,
            right: 0,
            at: here,
        };
        assert_eq!(complete[3], [Event::Move { x: 10, y: 10 }, turn]);
        // The ends of a way as well.
        for line in [drag(here, there), stroke(&[here, (200, 90), there])] {
            let ends = [&line[0], &line[line.len() - 1]];
            for (input, end) in ends.into_iter().zip([here, there]) {
                assert_eq!(input.iter().map(place).collect::<Vec<_>>(), [end; 2]);
            }
        }
        assert!(undo_drag(here, true)[1].iter().all(|it| place(it) == here));
    }

    /// Otherwise a file drops in a folder on the way, and openctrl says that it is where it should be.
    #[test]
    fn a_way_that_the_person_has_ended_does_not_go_on() {
        let mut grip = Grip::default();
        for is_held in [true, true] {
            assert_eq!(grip.still_holds(is_held), Ok(()));
        }
        assert_eq!(grip.still_holds(false), Err(Trouble::Unclear));
        // Where Windows never says that it is held, nobody knows anything.
        let mut grip = Grip::default();
        for _ in 0..3 {
            assert_eq!(grip.still_holds(false), Ok(()));
        }
    }

    #[test]
    fn a_drag_ends_where_it_should_and_lets_go() {
        let inputs = drag((10, 10), (410, 210));
        let last = &inputs[inputs.len() - 1];
        assert_eq!(last[0], Event::Move { x: 410, y: 210 });
        assert!(all_up(&inputs.concat()));
        // Given up in the middle, it goes back to where it came from.
        let mut half = inputs[..3].concat();
        assert!(!all_up(&half));
        half.extend(undo_drag((10, 10), true).concat());
        assert!(all_up(&half));
        assert_eq!(half[half.len() - 2], Event::Move { x: 10, y: 10 });
        assert_eq!(undo_drag((10, 10), false), [up((10, 10))], "no Escape");
        // What Windows took only a part of goes up as well, wherever it went down.
        let inputs = inputs.concat();
        for taken in 0..=inputs.len() {
            let mut out = inputs[..taken].to_vec();
            out.extend(left_down(&inputs[..taken]));
            assert!(all_up(&out), "{taken}");
        }
    }

    #[test]
    fn a_line_is_drawn_in_one_go_and_lets_go() {
        let inputs = stroke(&[(5, 6), (9, 6), (9, 6), (9, 8)]);
        let moves = |input: &Input| match input[0] {
            Event::Move { x, y } => (x, y),
            other => panic!("{other:?}"),
        };
        let ways: Vec<_> = inputs.iter().map(moves).collect();
        assert_eq!(ways, [(5, 6), (9, 6), (9, 8), (9, 8)]);
        assert!(all_up(&inputs.concat()));
        for taken in 1..inputs.len() {
            assert!(!all_up(&inputs[..taken].concat()), "{taken}");
        }
        // A dot is a click.
        let dot = stroke(&[(5, 6), (5, 6)]).concat();
        assert_eq!(
            dot.iter()
                .filter(|it| matches!(it, Event::Mouse { .. }))
                .count(),
            2
        );
        assert!(stroke(&[]).is_empty());
    }

    #[test]
    fn our_own_events_can_be_told_from_those_of_a_person() {
        assert_ne!(marker(), 0);
        assert_eq!(marker(), marker());
    }
}
