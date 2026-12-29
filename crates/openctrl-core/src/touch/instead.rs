//! What openctrl does instead of pressing the keys that usually stand for it.

use super::asks::{ASKS, asks_about_it, asks_first, in_dialog};
use super::keys::{Stroke, Wanted};
use super::{Touched, names};
use crate::action::{Action, Direction, Keys};
use crate::local;
use crate::safety::Told;
use crate::safety::typing::is_for_documents;
use crate::screen::{Control, Look, Role, Trouble};
use crate::spoken::plain_words;
use crate::task::{Hands, Outcome, System};
use std::time::Duration;

/// As far as one step may scroll.
const FAR: f32 = 50.0;
/// Some pages load more and more, and never end.
const MOST: u32 = 5;
/// At most this long for a page to come to rest.
const AT_REST: Duration = Duration::from_secs(1);

/// Nothing if the keys are right here.
pub(super) fn of_keys(
    stroke: &Stroke,
    look: &Look,
    told: &Told,
    hands: &mut Hands,
) -> Option<Touched> {
    let Stroke::Wanted(wanted) = stroke else {
        return None;
    };
    match wanted {
        Wanted::Top if !is_in_document(look) => Some(to_the_end(Direction::Up, look, told, hands)),
        Wanted::Bottom if !is_in_document(look) => {
            Some(to_the_end(Direction::Down, look, told, hands))
        }
        Wanted::NewLine | Wanted::NewParagraph => only_one_line(look),
        Wanted::AddressField if look.front.id == "explorer.exe" => {
            Some(Touched::Over(Outcome::Said(NOT_INTO_A_FOLDER.into())))
        }
        Wanted::CloseWindow => {
            let button = buttons(look).find(|it| it.name == "Close window")?;
            Some(by_its_button(button, *wanted, look, told, hands))
        }
        Wanted::Save => {
            let button = only_button("save", look)?;
            Some(by_its_button(button, *wanted, look, told, hands))
        }
        Wanted::Print => {
            let button = only_button("print", look)?;
            let pressed = local::step(&Action::Press(button.id), look, told, hands);
            Some(Touched::Over(match pressed {
                Err(end) => end,
                // The small window that shows how far it is asks nothing.
                Ok(_) if asks_about_it(look, hands) => Outcome::Said(ASKS.into()),
                Ok(_) => Outcome::Done("Printing".into()),
            }))
        }
        _ => None,
    }
}

/// Whatever is typed there can also start a program.
const NOT_INTO_A_FOLDER: &str = "I do not type there.\nSay \u{201c}click Downloads\u{201d} for a folder in the list on the left, or \
                                 \u{201c}double click\u{201d} and the name of a folder.";

fn focused(look: &Look) -> Option<&Control> {
    look.controls.iter().find(|it| it.focused)
}

/// Whether the caret is in a text that fills most of the window. A field for a message has several lines, too.
fn is_in_document(look: &Look) -> bool {
    let size = |place: crate::screen::Place| place.width * place.height;
    let window = look.window.as_ref().map(|it| size(it.place));
    let text = focused(look).filter(|it| it.role == Role::TextArea);
    let sizes = text.map(|it| size(it.place)).zip(window);
    sizes.is_some_and(|(text, window)| text * 2.0 > window)
}

/// Scrolls until nothing moves any more. In a list of files the keys for it open what is selected, and in a field they only move
/// the caret.
fn to_the_end(direction: Direction, look: &Look, told: &Told, hands: &mut Hands) -> Touched {
    let action = Action::Scroll {
        control: None,
        direction,
        pages: FAR,
    };
    let is_up = direction == Direction::Up;
    let shown = |look: &Look| -> Vec<_> {
        let window = look.window.as_ref().map(|it| it.id);
        let controls = look.controls.iter();
        controls
            .map(|it| (window, it.role, it.name.clone(), it.place))
            .collect()
    };
    let mut before = look.clone();
    let mut was_gone = false;
    for _ in 0..MOST {
        let gone = match local::step(&action, &before, told, hands) {
            // The page was still being built up.
            Err(Outcome::Stuck(Trouble::Gone)) if !was_gone => true,
            Err(end) => return Touched::Over(end),
            Ok(_) => false,
        };
        hands.desktop.settle(AT_REST);
        let now = match hands.desktop.look_at_front(false) {
            Ok(now) => now,
            Err(trouble) => return Touched::Over(local::stuck(trouble)),
        };
        if !gone && shown(&now) == shown(&before) {
            let done = if is_up {
                "This is the top"
            } else {
                "This is the end"
            };
            return Touched::Over(Outcome::Done(done.into()));
        }
        (before, was_gone) = (now, gone);
    }
    let done = if is_up {
        "Scrolled up"
    } else {
        "Scrolled down"
    };
    Touched::Over(Outcome::Done(done.into()))
}

/// Elsewhere the same keys send what is written, or press a button.
fn only_one_line(look: &Look) -> Option<Touched> {
    let why = match focused(look).map(|it| it.role) {
        Some(Role::TextArea) => return None,
        Some(Role::TextField | Role::PasswordField) => ONLY_ONE_LINE,
        _ => "The caret is in no text.\nPut it where the new line belongs, and say it again.",
    };
    Some(Touched::Over(Outcome::Said(why.into())))
}

pub(super) const ONLY_ONE_LINE: &str = "This field has only one line.";

/// The keys for it in this place. Return alone can send, but in a document Shift and Return would only break the line inside of a
/// paragraph, or of a point of a list.
pub(super) fn keys_in(
    control: &Control,
    look: &Look,
    stroke: &Stroke,
    system: Option<System>,
) -> Option<Keys> {
    let mut keys = stroke.keys(system)?;
    if stroke.begins_a_line() && is_document(control, look) {
        keys.shift = false;
    }
    Some(keys)
}

/// The rules let Return pass in these apps. So this has to leave out what can be a chat or a comment beside the document, and a
/// dialog, where Return presses a button.
fn is_document(control: &Control, look: &Look) -> bool {
    const CAN_SEND: [&str; 11] = [
        "message", "messages", "comment", "comments", "reply", "replies", "chat", "search", "find",
        "send", "ask",
    ];
    let name = plain_words(&control.name);
    let can_send = name.iter().any(|word| CAN_SEND.contains(&word.as_str()));
    let is_dialog = look.window.as_ref().is_none_or(|window| window.dialog);
    is_for_documents(&look.front.id) && !can_send && !is_dialog
}

fn buttons(look: &Look) -> impl Iterator<Item = &Control> {
    let is_button = |it: &&Control| it.role == Role::Button && it.enabled;
    look.controls.iter().filter(is_button)
}

/// A window that asks where to save something, or how to print it, does not know the keys for it. Nothing if it could be more
/// than one.
fn only_button<'a>(name: &str, look: &'a Look) -> Option<&'a Control> {
    let mut found = buttons(look).filter(|it| names::is_whole(name, it));
    let only = found.next().filter(|_| found.next().is_none());
    only.filter(|_| in_dialog(look))
}

/// The button in the corner of a window closes all of it. In many apps the keys close only a tab.
fn by_its_button(
    button: &Control,
    wanted: Wanted,
    look: &Look,
    told: &Told,
    hands: &mut Hands,
) -> Touched {
    let pressed = local::step(&Action::Press(button.id), look, told, hands);
    Touched::Over(match pressed {
        Err(end) => end,
        Ok(_) if asks_first(look, hands) => Outcome::Said(ASKS.into()),
        Ok(_) => Outcome::Done(wanted.done().into()),
    })
}
