//! What openctrl does instead of pressing the keys that usually stand for it.

use super::keys::{Stroke, Wanted};
use super::{ASKS, Touched, asks_first};
use crate::action::{Action, Direction};
use crate::local;
use crate::safety::Told;
use crate::screen::{Control, Look, Role, Trouble};
use crate::task::{Hands, Outcome};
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
        Wanted::CloseWindow => by_its_button(look, told, hands),
        _ => None,
    }
}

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
        let now = match hands.desktop.look(false) {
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
        Some(Role::TextField | Role::PasswordField) => "This field has only one line.",
        _ => "The caret is in no text.\nPut it where the new line belongs, and say it again.",
    };
    Some(Touched::Over(Outcome::Said(why.into())))
}

/// The button in the corner closes all of it. In many apps the keys close only a tab.
fn by_its_button(look: &Look, told: &Told, hands: &mut Hands) -> Option<Touched> {
    let is_it = |it: &&Control| it.role == Role::Button && it.enabled && it.name == "Close window";
    let button = look.controls.iter().find(is_it)?;
    let pressed = local::step(&Action::Press(button.id), look, told, hands);
    Some(Touched::Over(match pressed {
        Err(end) => end,
        Ok(_) if asks_first(look, hands) => Outcome::Said(ASKS.into()),
        Ok(_) => Outcome::Done(Wanted::CloseWindow.done().into()),
    }))
}
