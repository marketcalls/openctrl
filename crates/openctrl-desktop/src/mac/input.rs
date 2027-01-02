//! Sends keys and clicks, one input at a time, and asks before each of them whether it may still go out.
//!
//! Every event goes to one process and one window, never to whatever is in front. So it cannot land anywhere else, even if a
//! window comes to the front at that very moment. Only for pointing at something the pointer itself moves, which presses nothing.

use super::keys::Piece;
use super::system::Listed;
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
use objc2_core_foundation::{CFRetained, CGPoint};
use objc2_core_graphics::{
    CGDisplayBounds, CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID,
    CGEventTapLocation, CGEventType, CGMainDisplayID, CGMouseButton,
};
use objc2_foundation::NSPoint;
use openctrl_core::action::Keys;
use openctrl_core::screen::{Signal, Trouble};
use std::process;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

const RETURN: u16 = 36;
const TAB: u16 = 48;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub main: bool,
    pub shift: bool,
    pub alt: bool,
    pub other: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Key {
        code: u16,
        held: Held,
        /// Typed instead of what the key gives on this keyboard.
        text: Option<String>,
        down: bool,
    },
    /// On the screen, in points. `count` is 2 for the second click of a double click.
    Mouse {
        button: Button,
        x: f32,
        y: f32,
        count: u8,
        down: bool,
        /// With Command held, which adds to what is selected.
        adds: bool,
    },
    /// To this point, with no button held down.
    Move { x: f32, y: f32 },
    /// The same with the left button held down.
    Drag { x: f32, y: f32 },
    /// How far the content moves, in points.
    Wheel {
        x: f32,
        y: f32,
        down: i32,
        right: i32,
    },
}

/// Events that belong together, such as a key that goes down and up again. Never stopped in the middle, or it would stay down.
pub type Input = Vec<Event>;

pub fn key(code: u16, held: Held, text: Option<&str>) -> Input {
    let event = |down| Event::Key {
        code,
        held,
        text: text.map(String::from),
        down,
    };
    vec![event(true), event(false)]
}

pub fn held(keys: &Keys, needs_shift: bool) -> Held {
    Held {
        main: keys.main,
        shift: keys.shift || needs_shift,
        alt: keys.alt,
        other: keys.other,
    }
}

pub fn typing(pieces: &[Piece]) -> Vec<Input> {
    let inputs = pieces.iter().map(|piece| match piece {
        Piece::Text(text) => key(0, Held::default(), Some(text)),
        Piece::Return => key(RETURN, Held::default(), None),
        Piece::Tab => key(TAB, Held::default(), None),
    });
    inputs.collect()
}

pub fn clicks(button: Button, x: f32, y: f32, times: u8) -> Vec<Input> {
    let click = |count| {
        let event = |down| Event::Mouse {
            button,
            x,
            y,
            count,
            down,
            adds: false,
        };
        vec![event(true), event(false)]
    };
    (1..=times).map(click).collect()
}

/// A click with Command held.
pub fn click_that_adds(x: f32, y: f32) -> Input {
    let event = |down| Event::Mouse {
        button: Button::Left,
        x,
        y,
        count: 1,
        down,
        adds: true,
    };
    vec![event(true), event(false)]
}

/// A line without letting go of the button. Every movement is an input of its own, so that Stop does not have to wait for the end.
pub fn stroke(line: &[(f32, f32)]) -> Vec<Input> {
    let (Some(&(x, y)), Some(&end)) = (line.first(), line.last()) else {
        return Vec::new();
    };
    let down = Event::Mouse {
        button: Button::Left,
        x,
        y,
        count: 1,
        down: true,
        adds: false,
    };
    let ways = line.windows(2).filter(|two| two[0] != two[1]);
    let moves = ways.map(|two| Event::Drag {
        x: two[1].0,
        y: two[1].1,
    });
    let events = std::iter::once(down).chain(moves).chain([up(end.0, end.1)]);
    events.map(|event| vec![event]).collect()
}

pub fn up(x: f32, y: f32) -> Event {
    Event::Mouse {
        button: Button::Left,
        x,
        y,
        count: 1,
        down: false,
        adds: false,
    }
}

/// Sends one input after the other. Before each, the person must not have stopped it, and `check` must say that the target
/// still has the focus.
pub fn send(
    inputs: &[Input],
    signal: &Signal,
    mut check: impl FnMut() -> Result<(), Trouble>,
    mut post: impl FnMut(&Event) -> Result<(), Trouble>,
) -> Result<(), Trouble> {
    for (sent, input) in inputs.iter().enumerate() {
        let allowed = signal.check().and_then(|()| check());
        // The check takes a moment, and stop must win against everything.
        let allowed = allowed.and_then(|()| signal.check());
        allowed.map_err(|trouble| half_done(sent > 0, trouble))?;
        for (part, event) in input.iter().enumerate() {
            let posted = post(event);
            if posted.is_err() && sent + part > 0 {
                return Err(Trouble::Unclear);
            }
            posted?;
        }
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
pub fn marker() -> i64 {
    static MARKER: OnceLock<i64> = OnceLock::new();
    *MARKER.get_or_init(|| {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos() as u64);
        let mixed = nanos ^ (u64::from(process::id()) << 32);
        ((mixed >> 1) | 1).cast_signed()
    })
}

/// Sends an event to this process and, if it is one of the mouse, to this window.
pub fn post(event: &Event, pid: u32, window: Option<&Listed>) -> Result<(), Trouble> {
    #[cfg(test)]
    if super::fake::post(event, pid).is_some() {
        return Ok(());
    }
    let made = match event {
        Event::Key {
            code,
            held,
            text,
            down,
        } => key_event(*code, *held, text.as_deref(), *down),
        Event::Mouse {
            button,
            x,
            y,
            count,
            down,
            adds,
        } => window.and_then(|window| {
            let kind = match (button, down) {
                (Button::Left, true) => NSEventType::LeftMouseDown,
                (Button::Left, false) => NSEventType::LeftMouseUp,
                (Button::Right, true) => NSEventType::RightMouseDown,
                (Button::Right, false) => NSEventType::RightMouseUp,
            };
            let event = mouse_event(kind, *x, *y, *count, window)?;
            if *adds {
                CGEvent::set_flags(Some(&event), CGEventFlags::MaskCommand);
            }
            Some(event)
        }),
        Event::Move { x, y } => return move_pointer(*x, *y),
        Event::Drag { x, y } => {
            let kind = NSEventType::LeftMouseDragged;
            window.and_then(|window| mouse_event(kind, *x, *y, 1, window))
        }
        Event::Wheel { x, y, down, right } => {
            window.and_then(|window| wheel_event(*x, *y, *down, *right, window))
        }
    };
    CGEvent::post_to_pid(pid.cast_signed(), Some(&*marked(made)?));
    Ok(())
}

fn marked(made: Option<CFRetained<CGEvent>>) -> Result<CFRetained<CGEvent>, Trouble> {
    let made = made.ok_or_else(|| Trouble::Failed("macOS did not make the event.".into()))?;
    let field = CGEventField::EventSourceUserData;
    CGEvent::set_integer_value_field(Some(&made), field, marker());
    Ok(made)
}

/// Neither an app nor a page shows a menu or a hint for a movement that only its process gets, so the pointer itself goes there.
fn move_pointer(x: f32, y: f32) -> Result<(), Trouble> {
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    let to = CGPoint::new(x.into(), y.into());
    let (kind, button) = (CGEventType::MouseMoved, CGMouseButton::Left);
    let made = CGEvent::new_mouse_event(source.as_deref(), kind, to, button);
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&*marked(made)?));
    Ok(())
}

fn key_event(code: u16, held: Held, text: Option<&str>, down: bool) -> Option<CFRetained<CGEvent>> {
    // Its own source, so that a key that the person holds down at this moment changes nothing.
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    let event = CGEvent::new_keyboard_event(source.as_deref(), code, down)?;
    if let Some(text) = text {
        let units: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: the pointer and the length describe the same list.
        unsafe {
            CGEvent::keyboard_set_unicode_string(Some(&event), units.len() as _, units.as_ptr());
        }
    }
    let mut flags = CGEventFlags::empty();
    flags.set(CGEventFlags::MaskCommand, held.main);
    flags.set(CGEventFlags::MaskShift, held.shift);
    flags.set(CGEventFlags::MaskAlternate, held.alt);
    flags.set(CGEventFlags::MaskControl, held.other);
    CGEvent::set_flags(Some(&event), flags);
    Some(event)
}

/// An event that knows its window. One that only knows its place on the screen would be thrown away by the app, because it did
/// not come through the system.
fn mouse_event(
    kind: NSEventType,
    x: f32,
    y: f32,
    count: u8,
    window: &Listed,
) -> Option<CFRetained<CGEvent>> {
    // The window belongs to another process, so the system takes this place as it is and only turns it upside down by the height of
    // the first display. So this is the place inside the window, turned upside down once before.
    let height = CGDisplayBounds(CGMainDisplayID()).size.height;
    let inside = NSPoint::new(
        f64::from(x - window.place.x),
        height - f64::from(y - window.place.y),
    );
    let event =
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind,
            inside,
            NSEventModifierFlags::empty(),
            0.0,
            window.number as isize,
            None,
            0,
            isize::from(count),
            1.0,
        )?;
    event.CGEvent().map(Into::into)
}

fn wheel_event(
    x: f32,
    y: f32,
    down: i32,
    right: i32,
    window: &Listed,
) -> Option<CFRetained<CGEvent>> {
    let event = mouse_event(NSEventType::MouseMoved, x, y, 0, window)?;
    CGEvent::set_type(Some(&event), CGEventType::ScrollWheel);
    let set = |field, value| CGEvent::set_integer_value_field(Some(&event), field, value);
    set(CGEventField::ScrollWheelEventIsContinuous, 1);
    // Up and left are the positive directions of a wheel.
    set(
        CGEventField::ScrollWheelEventPointDeltaAxis1,
        i64::from(-down),
    );
    set(
        CGEventField::ScrollWheelEventPointDeltaAxis2,
        i64::from(-right),
    );
    Some(event)
}

#[cfg(test)]
mod tests {
    use super::super::keys::pieces;
    use super::*;
    use std::cell::{Cell, RefCell};

    /// Types `text` while `check` is asked before every input. Gives back the result and what went out.
    fn type_with(
        text: &str,
        signal: &Signal,
        check: impl FnMut() -> Result<(), Trouble>,
    ) -> (Result<(), Trouble>, Vec<Event>) {
        let out = RefCell::new(Vec::new());
        let result = send(&typing(&pieces(text)), signal, check, |event| {
            out.borrow_mut().push(event.clone());
            Ok(())
        });
        (result, out.into_inner())
    }

    fn typed(events: &[Event]) -> String {
        let text = events.iter().filter_map(|event| match event {
            Event::Key {
                text: Some(text),
                down: true,
                ..
            } => Some(text.as_str()),
            _ => None,
        });
        text.collect()
    }

    const LONG: &str =
        "This text is long enough for several events, so that something can happen in between.";

    #[test]
    fn all_of_it_goes_out_if_nothing_happens() {
        let (result, out) = type_with(LONG, &Signal::default(), || Ok(()));
        assert_eq!(result, Ok(()));
        assert_eq!(typed(&out), LONG);
    }

    #[test]
    fn nothing_goes_out_if_something_else_has_the_focus() {
        let stolen = || Err(Trouble::LostFocus("Mail".into()));
        let (result, out) = type_with(LONG, &Signal::default(), stolen);
        assert_eq!(result, Err(Trouble::LostFocus("Mail".into())));
        assert_eq!(out, []);
    }

    #[test]
    fn typing_ends_when_the_focus_is_lost_and_does_not_count_as_undone() {
        let asked = Cell::new(0);
        let (result, out) = type_with(LONG, &Signal::default(), || {
            asked.set(asked.get() + 1);
            if asked.get() == 3 {
                return Err(Trouble::LostFocus("Mail".into()));
            }
            Ok(())
        });
        // Half of it is there. Trying again would type it twice.
        assert_eq!(result, Err(Trouble::Unclear));
        assert_eq!(typed(&out), &LONG[..40]);
    }

    #[test]
    fn stop_ends_it_before_the_next_input_and_no_key_stays_down() {
        let signal = Signal::default();
        let asked = Cell::new(0);
        let (result, out) = type_with(LONG, &signal, || {
            asked.set(asked.get() + 1);
            if asked.get() == 2 {
                // While the app is being asked about its focus.
                signal.stop();
            }
            Ok(())
        });
        assert_eq!(result, Err(Trouble::Stopped));
        assert_eq!(typed(&out), &LONG[..20]);
        let down = out
            .iter()
            .filter(|event| matches!(event, Event::Key { down: true, .. }));
        assert_eq!(down.count() * 2, out.len());
    }

    #[test]
    fn a_pause_before_the_first_input_can_be_tried_again_but_not_one_in_the_middle() {
        let signal = Signal::default();
        signal.pause();
        let (result, out) = type_with(LONG, &signal, || Ok(()));
        assert_eq!((result, out.len()), (Err(Trouble::Paused), 0));
        signal.resume();
        let (result, _) = type_with(LONG, &signal, || {
            signal.pause();
            Ok(())
        });
        assert_eq!(result, Err(Trouble::Paused));
        signal.resume();
        let asked = Cell::new(0);
        let (result, _) = type_with(LONG, &signal, || {
            asked.set(asked.get() + 1);
            if asked.get() == 2 {
                signal.pause();
            }
            Ok(())
        });
        assert_eq!(result, Err(Trouble::Unclear));
    }

    #[test]
    fn a_double_click_is_two_clicks_that_count() {
        let counts: Vec<_> = clicks(Button::Left, 5.0, 6.0, 2)
            .concat()
            .into_iter()
            .map(|event| match event {
                Event::Mouse { count, down, .. } => (count, down),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(counts, [(1, true), (1, false), (2, true), (2, false)]);
    }

    #[test]
    fn our_own_events_can_be_told_from_those_of_a_person() {
        assert_ne!(marker(), 0);
        assert_eq!(marker(), marker());
        let event = key_event(0, Held::default(), Some("a"), true).unwrap();
        let field = CGEventField::EventSourceUserData;
        CGEvent::set_integer_value_field(Some(&event), field, marker());
        assert_eq!(CGEvent::integer_value_field(Some(&event), field), marker());
    }
}
