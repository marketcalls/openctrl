//! Types a text letter by letter, and never gets far ahead of the app.
//!
//! An app takes a key when it has time for it. Until then the key waits, and then it goes to whatever has the focus by that
//! time: the next field, or a question that came up, where a letter can press a button. Nobody can call it back, not even with
//! Stop. So the next letter goes out only when the app has taken the one before.

use super::super::keys::Piece;
use super::{Input, can_move_focus, half_done, send, typing};
use crate::seen::shown::{Wanted, settle, until_shown, words};
use openctrl_core::screen::{Signal, Trouble};
use std::cell::Cell;
use std::time::Duration;

/// So many letters may be on their way to a field at any moment. After Stop no more than these arrive.
///
/// The window that gets the keys never has more than one waiting. Only that one can still go astray, if another window of the
/// app comes to the front before the app takes it. But some apps hand each letter on to another part of theirs, as browsers
/// do, and that part can be behind without the window being so. So after this many letters openctrl waits until the field
/// shows them.
pub const MOST_ON_THE_WAY: usize = 20;
/// The same for a field that does not say what is in it, where openctrl can only wait for a change of any kind.
pub const MOST_UNSEEN: usize = 4;

/// What openctrl says where nothing would show in which field a key arrives.
pub const NO_KEY: &str = "This app does not say where the keyboard is, so openctrl presses no key here. Use a button instead, or type \
    a text and the line break behind it in one step.";
/// The same for a text.
pub const NO_TYPING: &str = "This app does not say where the keyboard is, so openctrl cannot tell whether a text would arrive in this \
    field, and types nothing.";
/// The same for a text that goes on after a key.
pub const ONE_LINE: &str = "This app does not say where the keyboard is, so nothing can follow a line break or a tab here. Type one \
    line in each step.";

/// How openctrl learns that letters have arrived.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    /// Each letter goes to the field itself, which has it before the next one goes out.
    Certain,
    /// The field says what is in it.
    Content,
    /// The same, but nobody would say if the focus moved to another field of the page. So only few letters go out before the field
    /// has to show them, a key only goes out directly behind letters that were seen there, and nothing after that.
    OnlyContent,
    /// It says nothing, such as one for a password.
    Change,
}

/// The field, as the typing sees it. In the tests an app that only pretends.
pub trait Field {
    /// Whether the next key would arrive in the field that was judged. Asks the app, which takes a moment.
    fn has_keys(&self) -> Result<(), Trouble>;
    /// Whether nothing has changed about that since, as far as the system knows. Takes no time.
    fn still_has_keys(&self) -> Result<(), Trouble>;
    /// Sends it, and comes back when the app has taken it.
    fn send(&self, input: &Input) -> Result<(), Trouble>;
    /// Nothing if it does not say what is in it.
    fn content(&self) -> Result<Option<String>, Trouble>;
    /// Until something changes in the app, and at most this long. Whether something did.
    fn wait(&self, limit: Duration) -> bool;
}

/// Types this text. `replaced` is how much of the old one is selected, because the first letter replaces that.
pub fn type_into(
    field: &impl Field,
    pieces: &[Piece],
    sign: Sign,
    mut replaced: usize,
    signal: &Signal,
) -> Result<(), Trouble> {
    if sign == Sign::OnlyContent {
        can_be_followed(pieces)?;
    }
    let (mut begun, mut moved, mut shown) = (false, false, false);
    for part in parts(pieces, sign) {
        let is_key = !matches!(part, Piece::Text(_));
        if is_key && !shown && sign == Sign::OnlyContent {
            return Err(Trouble::Unclear);
        }
        if moved && sign != Sign::Certain {
            // A page moves the focus some time after it got the key.
            settle(|limit| field.wait(limit));
        }
        // Letters that go to the field itself cannot arrive anywhere else, so only a key makes a new question necessary.
        let ask = !begun || moved || sign != Sign::Certain;
        let done = type_part(field, &part, sign, replaced, ask, signal);
        shown = done.map_err(|trouble| half_done(begun, trouble))?;
        moved = typing(std::slice::from_ref(&part))
            .iter()
            .any(can_move_focus);
        (begun, replaced) = (true, 0);
    }
    Ok(())
}

/// Whether the field can show where all of this goes. That has to be clear before the first letter, because whoever says the rest
/// again would say the beginning again too.
fn can_be_followed(pieces: &[Piece]) -> Result<(), Trouble> {
    let is_key = |it: &Piece| !matches!(it, Piece::Text(_));
    let why = match pieces.iter().position(is_key) {
        Some(0) => NO_KEY,
        Some(at) if at + 1 < pieces.len() => ONE_LINE,
        _ => return Ok(()),
    };
    Err(Trouble::Failed(why.into()))
}

/// Gives back whether the field shows something else than before. Only `OnlyContent` needs to know.
fn type_part(
    field: &impl Field,
    part: &Piece,
    sign: Sign,
    replaced: usize,
    ask: bool,
    signal: &Signal,
) -> Result<bool, Trouble> {
    let before = match (part, sign) {
        (Piece::Text(_), Sign::Content | Sign::OnlyContent) => field.content()?,
        _ => None,
    };
    let first = Cell::new(ask);
    let check = || match first.take() {
        true => field.has_keys(),
        false => field.still_has_keys(),
    };
    let inputs = typing(std::slice::from_ref(part));
    send(&inputs, signal, check, |input| field.send(input))?;
    match (part, sign, before) {
        (Piece::Text(text), Sign::Content | Sign::OnlyContent, Some(before)) => {
            let wanted = Wanted::new(&before, text, replaced);
            until_shown(
                &wanted,
                || field.content(),
                |limit| field.wait(limit),
                signal,
            )?;
            if sign == Sign::OnlyContent {
                // The letters are on their way, so a field that is gone now has not stayed as it was.
                let now = field.content().ok().flatten().ok_or(Trouble::Unclear)?;
                let has_come = has_all(&before, &now, text, replaced);
                return has_come.then_some(now != before).ok_or(Trouble::Unclear);
            }
            Ok(true)
        }
        (Piece::Text(_), Sign::OnlyContent, None) => Err(Trouble::Unclear),
        (Piece::Text(_), Sign::Content | Sign::Change, _) => {
            settle(|limit| field.wait(limit));
            Ok(true)
        }
        _ => Ok(true),
    }
}

/// Whether all of these letters are in the field. If only some have come, the others went somewhere else. They come one after the
/// other, so if the last one is there, all of them are, and the field may write the signs between them in its own way.
fn has_all(before: &str, now: &str, text: &str, replaced: usize) -> bool {
    // A page may drop a space at the end.
    let text = text.trim_end();
    if text.is_empty() {
        return true;
    }
    // An empty field of some pages has a line break in it, which goes away with the first letter.
    let length = |text: &str| text.trim_end_matches(['\r', '\n']).chars().count();
    let letters = |text: &str| words(text).chars().count();
    let has_more =
        |count: &dyn Fn(&str) -> usize| count(now) + replaced >= count(before) + count(text);
    let ends_with_letter = text.ends_with(char::is_alphanumeric);
    // A letter in the place of the same one changes nothing. What is typed behind it does.
    let may_stay = replaced == 1 && before.contains(text);
    (now != before || may_stay) && has_more(&letters) && (ends_with_letter || has_more(&length))
}

/// What goes out before openctrl looks again. Where letters could go astray without a sign, the first one goes alone: a page
/// can move the focus after it, and an app can say that this text must not be changed.
fn parts(pieces: &[Piece], sign: Sign) -> Vec<Piece> {
    let most = match sign {
        Sign::Certain => return pieces.to_vec(),
        Sign::Content => MOST_ON_THE_WAY,
        Sign::OnlyContent | Sign::Change => MOST_UNSEEN,
    };
    let mut parts = Vec::new();
    let mut alone = true;
    for piece in pieces {
        let Piece::Text(text) = piece else {
            parts.push(piece.clone());
            alone = true;
            continue;
        };
        let mut part = String::new();
        for letter in text.chars() {
            part.push(letter);
            if alone || part.encode_utf16().count() >= most {
                parts.push(Piece::Text(std::mem::take(&mut part)));
                alone = false;
            }
        }
        if !part.is_empty() {
            parts.push(Piece::Text(part));
        }
    }
    parts
}

#[cfg(test)]
mod tests;
