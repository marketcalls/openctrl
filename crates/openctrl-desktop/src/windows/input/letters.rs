//! Types a text letter by letter, and never gets far ahead of the app.
//!
//! An app takes a key when it has time for it. Until then the key waits, and then it goes to whatever has the focus by that
//! time: the next field, or a question that came up, where a space presses the button. Nobody can call it back, not even with
//! Stop. So the next letter goes out only when the app has taken the one before.

use super::super::keys::Piece;
use super::{Input, can_move_focus, half_done, send, typing};
use openctrl_core::screen::{Signal, Trouble};
use std::cell::Cell;
use std::time::{Duration, Instant};

/// So many letters may be on their way to a field at any moment. After Stop no more than these arrive.
///
/// The window that gets the keys never has more than one waiting. But some apps hand each letter on to another part of theirs,
/// as browsers do, and that part can be behind without the window being so. So after this many letters openctrl waits until the
/// field shows them.
pub const MOST_ON_THE_WAY: usize = 20;
/// The same for a field that does not say what is in it, where openctrl can only wait for a change of any kind.
pub const MOST_UNSEEN: usize = 4;

/// How long an app may take to show that something has changed. A person who holds a key gets about as many letters in this
/// time as openctrl sends into a field that says nothing, so every app keeps up with that.
const REACTION: Duration = Duration::from_millis(150);
/// After the last change there was, so much later there is no more.
const STILL: Duration = Duration::from_millis(20);
/// All words are there, but a sign or a space is missing or looks different.
const NEARLY: Duration = Duration::from_millis(50);
/// The field makes something else of what is typed. It is done with that after so long without a change.
const OTHERWISE: Duration = Duration::from_millis(300);
/// The field shows nothing at all of what was typed.
const NOTHING: Duration = Duration::from_millis(800);
/// How long an app may be busy.
const BUSY: Duration = Duration::from_secs(4);
/// How often to look. The app says when something changes, but not every one does.
const AGAIN: Duration = Duration::from_millis(5);

/// How openctrl learns that letters have arrived.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    /// Each letter goes to the field itself, which has it before the next one goes out.
    Certain,
    /// The field says what is in it.
    Content,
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
    let (mut begun, mut moved) = (false, false);
    for part in parts(pieces, sign) {
        if moved {
            // A page moves the focus some time after it got the key.
            settle(field);
        }
        let inputs = typing(std::slice::from_ref(&part));
        // Letters that go to the field itself cannot arrive anywhere else, so only a key makes a new question necessary.
        let ask = !begun || moved || sign != Sign::Certain;
        let done = type_part(field, &part, &inputs, sign, replaced, ask, signal);
        done.map_err(|trouble| half_done(begun, trouble))?;
        moved = inputs.iter().any(can_move_focus);
        (begun, replaced) = (true, 0);
    }
    Ok(())
}

fn type_part(
    field: &impl Field,
    part: &Piece,
    inputs: &[Input],
    sign: Sign,
    replaced: usize,
    ask: bool,
    signal: &Signal,
) -> Result<(), Trouble> {
    let before = match (part, sign) {
        (Piece::Text(_), Sign::Content) => field.content()?,
        _ => None,
    };
    let first = Cell::new(ask);
    let check = || match first.take() {
        true => field.has_keys(),
        false => field.still_has_keys(),
    };
    send(inputs, signal, check, |input| field.send(input))?;
    match (part, sign, before) {
        (Piece::Text(text), Sign::Content, Some(before)) => {
            until_shown(field, &Wanted::new(&before, text, replaced), signal)
        }
        (Piece::Text(_), Sign::Content | Sign::Change, _) => {
            settle(field);
            Ok(())
        }
        _ => Ok(()),
    }
}

/// What goes out before openctrl looks again. Where letters could go astray without a sign, the first one goes alone: a page
/// can move the focus after it, and an app can say that this text must not be changed.
fn parts(pieces: &[Piece], sign: Sign) -> Vec<Piece> {
    let most = match sign {
        Sign::Certain => return pieces.to_vec(),
        Sign::Content => MOST_ON_THE_WAY,
        Sign::Change => MOST_UNSEEN,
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

/// Until something has changed and nothing more does.
fn settle(field: &impl Field) {
    let end = Instant::now() + REACTION;
    let mut changed = field.wait(REACTION);
    while changed && Instant::now() < end {
        changed = field.wait(STILL);
    }
}

fn until_shown(field: &impl Field, wanted: &Wanted, signal: &Signal) -> Result<(), Trouble> {
    let start = Instant::now();
    let (mut last, mut since) = (wanted.before.clone(), start);
    while start.elapsed() < BUSY {
        match field.content() {
            Ok(Some(now)) => {
                if now != last {
                    (last, since) = (now, Instant::now());
                }
                if since.elapsed() >= wanted.patience(&last) {
                    let nothing = last == wanted.before && !wanted.words.is_empty();
                    return if nothing {
                        Err(Trouble::Unclear)
                    } else {
                        Ok(())
                    };
                }
            }
            // It is busy. What it shows is known only when it answers again.
            Ok(None) | Err(Trouble::NoAnswer) => since = Instant::now(),
            Err(_) => return Err(Trouble::Unclear),
        }
        if signal.check() == Err(Trouble::Stopped) {
            return Err(Trouble::Stopped);
        }
        field.wait(AGAIN);
    }
    Err(Trouble::Unclear)
}

/// Letters that have to appear in a field.
struct Wanted {
    before: String,
    letters: String,
    /// The same without anything that a field may write in its own way.
    words: String,
    replaced: usize,
}

impl Wanted {
    fn new(before: &str, letters: &str, replaced: usize) -> Wanted {
        Wanted {
            before: before.into(),
            letters: tidy(letters),
            words: words(letters),
            replaced,
        }
    }

    /// How long the field has to stay as it is now before the next letters may go out.
    fn patience(&self, now: &str) -> Duration {
        if now == self.before {
            return if self.words.is_empty() {
                OTHERWISE
            } else {
                NOTHING
            };
        }
        if self.has_come(&tidy(now), &tidy(&self.before), &self.letters) {
            return Duration::ZERO;
        }
        let has_words = !self.words.is_empty();
        if has_words && self.has_come(&words(now), &words(&self.before), &self.words) {
            return NEARLY;
        }
        OTHERWISE
    }

    /// If the same letters were there before, only the length tells whether they are there once more.
    fn has_come(&self, now: &str, before: &str, letters: &str) -> bool {
        let length = |text: &str| text.chars().count();
        match before.contains(letters) {
            true => length(now) + self.replaced >= length(before) + length(letters),
            false => now.contains(letters),
        }
    }
}

/// Web pages write some spaces in another way.
fn tidy(text: &str) -> String {
    text.replace('\r', "").replace('\u{a0}', " ")
}

fn words(text: &str) -> String {
    let letters = text.chars().filter(|it| it.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

/// Whether all letters and digits of `part` are in this text in the same order. A field may add something or write it its own
/// way.
pub fn holds(text: &str, part: &str) -> bool {
    let text = words(text);
    let mut there = text.chars();
    words(part).chars().all(|it| there.any(|other| other == it))
}

#[cfg(test)]
mod tests;
