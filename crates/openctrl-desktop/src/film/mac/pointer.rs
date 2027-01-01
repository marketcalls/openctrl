//! Where the pointer is, what it looks like, and its clicks. All of that are questions that the system answers to every app: nobody
//! listens to what is pressed, and no question is about a key.

use super::lookout::begin;
use crate::film::Trouble;
use crate::film::pieces::{Piece, Pieces};
use crate::film::source::Opened;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::Sel;
use objc2::{ClassType, msg_send, sel};
use objc2_app_kit::{NSCursor, NSImage};
use objc2_core_graphics::{CGEvent, CGEventSource, CGEventSourceStateID, CGEventType};
use openctrl_core::film::{Button, Pointed, Shape};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// So often the system is asked. More nobody sees, and the pointer is moved on between two places when it is drawn.
const EVERY: Duration = Duration::from_nanos(1_000_000_000 / 60);
/// What it looks like takes the system longer, and changes seldom.
const SHAPE_EVERY: Duration = Duration::from_millis(100);

pub(super) fn open(pieces: &Pieces) -> Result<Opened, Trouble> {
    let (end, ended) = channel::<()>();
    let pieces = pieces.clone();
    begin("recording pointer", move || follow(&pieces, &ended))?;
    Ok(Box::new(end))
}

/// Until nobody wants it any more. `ended` only closes, and nothing is ever sent there.
fn follow(pieces: &Pieces, ended: &Receiver<()>) {
    let clock = pieces.clock();
    let known = autoreleasepool(|_| known());
    let mut follows = Follows::default();
    let (mut shape, mut next) = (Shape::Arrow, Instant::now());
    loop {
        let new = autoreleasepool(|_| {
            if Instant::now() >= next {
                next = Instant::now() + SHAPE_EVERY;
                shape = look().map_or(Shape::Arrow, |it| self::shape(it, &known));
            }
            let (x, y) = place();
            let buttons = BUTTONS.map(pushed);
            let at = clock.now();
            let asked = Asked {
                at,
                x,
                y,
                shape,
                buttons,
            };
            follows
                .next(asked)
                .into_iter()
                .map(move |(at, what)| Piece::Pointer { at, x, y, what })
        });
        new.for_each(|it| pieces.give(it));
        if ended.recv_timeout(EVERY) != Err(RecvTimeoutError::Timeout) {
            return;
        }
    }
}

/// In points from the top left of the main display, as everything else here. A new event that nobody posts says where the pointer is:
/// https://developer.apple.com/documentation/coregraphics/cgeventgetlocation(_:)
fn place() -> (f32, f32) {
    let event = CGEvent::new(None);
    match event {
        Some(event) => {
            let place = CGEvent::location(Some(&event));
            (place.x as f32, place.y as f32)
        }
        None => (f32::NAN, f32::NAN),
    }
}

/// How often the button was pressed, whoever did it. The system only counts here, so nobody has to allow openctrl to listen.
fn pushed(button: Button) -> Pushed {
    let (down, up) = match button {
        Button::Left => (CGEventType::LeftMouseDown, CGEventType::LeftMouseUp),
        Button::Right => (CGEventType::RightMouseDown, CGEventType::RightMouseUp),
        Button::Other => (CGEventType::OtherMouseDown, CGEventType::OtherMouseUp),
    };
    let state = CGEventSourceStateID::CombinedSessionState;
    let count = |kind| CGEventSource::counter_for_event_type(state, kind);
    let since = |kind| {
        let seconds = CGEventSource::seconds_since_last_event_type(state, kind);
        Duration::try_from_secs_f64(seconds).unwrap_or_default()
    };
    Pushed {
        down: count(down),
        up: count(up),
        since_down: since(down),
        since_up: since(up),
    }
}

/// What the pointer looks like now, in whichever app it is. Nothing else tells it, and the manual says that a later system may answer
/// nothing here. Then it is an arrow.
fn look() -> Option<Look> {
    look_of(sel!(currentSystemCursor))
}

/// Those that every app gets from the system. The ones for edges have other names since macOS 15, which macOS 14 does not know.
fn known() -> Vec<(Look, Shape)> {
    let all = [
        (sel!(arrowCursor), Shape::Arrow),
        (sel!(pointingHandCursor), Shape::Hand),
        (sel!(IBeamCursor), Shape::Text),
        (sel!(crosshairCursor), Shape::Cross),
        (sel!(resizeLeftRightCursor), Shape::Across),
        (sel!(resizeLeftCursor), Shape::Across),
        (sel!(resizeRightCursor), Shape::Across),
        (sel!(resizeUpDownCursor), Shape::Down),
        (sel!(resizeUpCursor), Shape::Down),
        (sel!(resizeDownCursor), Shape::Down),
    ];
    let all = all.into_iter();
    all.filter_map(|(name, shape)| Some((look_of(name)?, shape)))
        .collect()
}

/// The library says that there always is one, and would end openctrl if not. But a program without windows gets none.
fn look_of(name: Sel) -> Option<Look> {
    let class = NSCursor::class();
    if !class.metaclass().responds_to(name) {
        return None;
    }
    // SAFETY: each of these names stands for a method of the class that takes nothing and gives a cursor or nothing. Both are kept,
    // and a cursor always has a picture, or nothing.
    unsafe {
        let cursor: Option<Retained<NSCursor>> = msg_send![class, performSelector: name];
        let cursor = cursor?;
        let image: Option<Retained<NSImage>> = msg_send![&*cursor, image];
        let (size, tip) = (image?.size(), cursor.hotSpot());
        Some([size.width, size.height, tip.x, tip.y].map(|it| it.round() as i32))
    }
}

/// The buttons that are asked for.
const BUTTONS: [Button; 3] = [Button::Left, Button::Right, Button::Other];

/// What the system says about one button.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pushed {
    /// How often it went down and up since the computer was started, and how long ago the last time was.
    down: u32,
    up: u32,
    since_down: Duration,
    since_up: Duration,
}

/// What the system says about the pointer at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Asked {
    at: Duration,
    x: f32,
    y: f32,
    shape: Shape,
    buttons: [Pushed; 3],
}

/// Finds out what happened between two questions.
#[derive(Default)]
struct Follows {
    last: Option<Asked>,
}

impl Follows {
    /// Everything that is new, in the order of its time. The first time it is where the pointer is.
    fn next(&mut self, now: Asked) -> Vec<(Duration, Pointed)> {
        if !now.x.is_finite() || !now.y.is_finite() {
            return Vec::new();
        }
        let last = self.last.replace(now);
        let mut new = Vec::new();
        if let Some(last) = last {
            let since = last.at + Duration::from_millis(1);
            for ((button, before), after) in BUTTONS.into_iter().zip(last.buttons).zip(now.buttons)
            {
                new.extend(clicks(button, &before, &after, since, now.at.max(since)));
            }
            new.sort_by_key(|it| it.0);
        }
        let look = |it: &Asked| (it.x, it.y, it.shape);
        if last.as_ref().map(look) != Some(look(&now)) {
            new.push((now.at, Pointed::Moved(now.shape)));
        }
        new
    }
}

/// More cannot happen between two questions. Then the system has begun to count anew.
const MOST_CLICKS: u32 = 20;

/// What one button did between two questions, in the order of time. Of the last time in each direction the system tells when it was,
/// and those before it were shortly before.
fn clicks(
    button: Button,
    before: &Pushed,
    after: &Pushed,
    since: Duration,
    now: Duration,
) -> Vec<(Duration, Pointed)> {
    let more = |before: u32, after: u32| {
        let more = after.wrapping_sub(before);
        if more > MOST_CLICKS { 0 } else { more }
    };
    let (down, up) = (Pointed::Pressed(button), Pointed::Released(button));
    let at = |ago| now.saturating_sub(ago);
    let mut left = [
        (down, more(before.down, after.down), at(after.since_down)),
        (up, more(before.up, after.up), at(after.since_up)),
    ];
    // From the end to the beginning, because a button goes up and down in turns.
    let mut turn = usize::from(after.since_up <= after.since_down);
    let mut next = now;
    let mut found = Vec::new();
    while left.iter().any(|it| it.1 > 0) {
        if left[turn].1 > 0 {
            left[turn].1 -= 1;
            next = left[turn].2.min(next).max(since);
            found.push((next, left[turn].0));
            left[turn].2 = now; // nobody knows when the one before was
        }
        turn = 1 - turn;
    }
    found.reverse();
    found
}

/// A picture of the pointer, as far as somebody can tell it from another one: its size, and where its tip is.
type Look = [i32; 4];

/// Which of the known ones this is. Whatever else an app draws counts as an arrow.
fn shape(look: Look, known: &[(Look, Shape)]) -> Shape {
    let same = known.iter().find(|it| it.0 == look);
    same.map_or(Shape::Arrow, |it| it.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    fn asked(at: u64, x: f32, left: Pushed) -> Asked {
        Asked {
            at: MILLI(at),
            x,
            y: 5.0,
            shape: Shape::Arrow,
            buttons: [left, Pushed::default(), Pushed::default()],
        }
    }

    fn pushed(down: u32, up: u32, since_down: u64, since_up: u64) -> Pushed {
        Pushed {
            down,
            up,
            since_down: MILLI(since_down),
            since_up: MILLI(since_up),
        }
    }

    const PRESSED: Pointed = Pointed::Pressed(Button::Left);
    const RELEASED: Pointed = Pointed::Released(Button::Left);
    const MOVED: Pointed = Pointed::Moved(Shape::Arrow);

    #[test]
    fn the_first_answer_says_where_it_is_and_later_ones_only_what_is_new() {
        let mut follows = Follows::default();
        let before = pushed(900, 900, 5_000, 4_900);
        assert_eq!(follows.next(asked(10, 1.0, before)), [(MILLI(10), MOVED)]);
        assert_eq!(follows.next(asked(26, 1.0, before)), []);
        assert_eq!(follows.next(asked(42, 2.0, before)), [(MILLI(42), MOVED)]);
        let hand = Asked {
            shape: Shape::Hand,
            ..asked(58, 2.0, before)
        };
        let is_hand = [(MILLI(58), Pointed::Moved(Shape::Hand))];
        assert_eq!(follows.next(hand), is_hand);
    }

    #[test]
    fn a_click_has_the_time_at_which_it_happened() {
        let mut follows = Follows::default();
        follows.next(asked(100, 1.0, pushed(7, 7, 9_000, 8_900)));
        let down = follows.next(asked(116, 1.0, pushed(8, 7, 10, 9_000)));
        assert_eq!(down, [(MILLI(106), PRESSED)]);
        let up = follows.next(asked(196, 1.0, pushed(8, 8, 90, 4)));
        assert_eq!(up, [(MILLI(192), RELEASED)]);
    }

    /// A touch on the trackpad can be shorter than the time between two questions.
    #[test]
    fn a_click_between_two_questions_is_not_lost() {
        let mut follows = Follows::default();
        follows.next(asked(100, 1.0, pushed(7, 7, 9_000, 8_900)));
        let both = follows.next(asked(116, 3.0, pushed(8, 8, 12, 5)));
        let wanted = [(MILLI(104), PRESSED), (MILLI(111), RELEASED)];
        assert_eq!(both[..2], wanted);
        assert_eq!(both[2], (MILLI(116), MOVED));
        // Up and down again while something is dragged.
        follows.next(asked(132, 3.0, pushed(9, 8, 2, 20)));
        let again = follows.next(asked(148, 3.0, pushed(10, 9, 3, 9)));
        assert_eq!(again, [(MILLI(139), RELEASED), (MILLI(145), PRESSED)]);
        // Two whole clicks. Of the first one nobody knows the time.
        let two = follows.next(asked(164, 3.0, pushed(12, 12, 4, 1)));
        let pressed = two.iter().filter(|it| it.1 == PRESSED).count();
        let released = two.iter().filter(|it| it.1 == RELEASED).count();
        assert_eq!((pressed, released), (2, 3), "{two:?}");
        assert!(two.is_sorted_by_key(|it| it.0), "{two:?}");
        assert!(two.iter().all(|it| it.0 > MILLI(148) && it.0 <= MILLI(164)));
    }

    /// The numbers only grow until they begin again, and the system can say nonsense about the time.
    #[test]
    fn odd_numbers_break_nothing() {
        let mut follows = Follows::default();
        follows.next(asked(100, 1.0, pushed(u32::MAX, 3, 0, 0)));
        let down = follows.next(asked(116, 1.0, pushed(0, 3, 90_000, 0)));
        assert_eq!(
            down,
            [(MILLI(101), PRESSED)],
            "not before the last question"
        );
        // Counted anew, as after somebody else has signed in.
        let odd = follows.next(asked(132, 1.0, pushed(900_000, 0, 1, 1)));
        assert!(odd.len() < 10, "{}", odd.len());
        let nowhere = Asked {
            x: f32::NAN,
            ..asked(148, 1.0, pushed(900_000, 0, 1, 1))
        };
        assert_eq!(follows.next(nowhere), []);
    }

    /// Only asks. Where the pointer is and what somebody does with it meanwhile is not for a test to say.
    #[test]
    fn the_system_says_where_the_pointer_is() {
        let pieces = Pieces::new(crate::film::clock::Clock::start());
        let pointer = open(&pieces).unwrap();
        let first = pieces.next(Duration::from_secs(30));
        drop(pointer);
        let Some(Piece::Pointer { at, x, y, what }) = first else {
            panic!("the first piece has to come at once");
        };
        assert!(at <= pieces.clock().now());
        assert!(x.is_finite() && y.is_finite());
        assert!(matches!(what, Pointed::Moved(_)), "{what:?}");
    }

    /// A test has no windows, so the system gives it only some of them.
    #[test]
    fn the_usual_pointers_can_be_told_apart() {
        let known = known();
        println!("the system gives {} of 10 pointers", known.len());
        for (look, wanted) in &known {
            assert_eq!(shape(*look, &known), *wanted, "{known:?}");
        }
    }

    #[test]
    fn a_pointer_that_nobody_knows_is_an_arrow() {
        let known = [([17, 23, 4, 4], Shape::Arrow), ([9, 18, 4, 9], Shape::Text)];
        assert_eq!(shape([9, 18, 4, 9], &known), Shape::Text);
        assert_eq!(shape([64, 64, 1, 1], &known), Shape::Arrow);
        assert_eq!(shape([64, 64, 1, 1], &[]), Shape::Arrow);
    }
}
