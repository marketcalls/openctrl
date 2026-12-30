//! "Replace five with six", "delete the word maybe": changes what stands in the field with the caret, and nothing else.

use super::signs::{self, Stands};
use super::text::{goes_on, is_often_a_field, perhaps_in_field, without_asking};
use super::typed::content;
use super::{Stroke, Touched, Typed, keys::Wanted, names, spelled};
use crate::action::{Action, Keys};
use crate::answer::{self, one_number};
use crate::local;
use crate::passage::{NotOne, only_place};
use crate::safety::Told;
use crate::screen::{Control, Look, Trouble, without_sign};
use crate::spoken::{plain_words, words_with_places};
use crate::task::{Hands, Outcome, System};
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    /// The words, and what comes in their place. Only the text itself tells where the first ones end: "replace come with me
    /// with go with me".
    Replace(Vec<(String, String)>),
    /// The words, and what comes in front of them or behind them.
    Insert(Vec<(String, String, Side)>),
    Delete(String),
    Select(String),
    Capitalize(String),
    /// What was typed for the person a moment ago.
    DeleteTyped,
    /// What is selected. If nothing is, the same as the one before.
    DeleteThat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Before,
    Behind,
}

pub(super) fn read(text: &str) -> Option<Edit> {
    let text = without_asking(text.trim()).trim_end_matches(['.', '\u{964}']);
    if goes_on(text) {
        return None;
    }
    let said = plain_words(text);
    let said: Vec<_> = said.iter().map(String::as_str).collect();
    match said[..] {
        ["scratch", "that"] => return Some(Edit::DeleteTyped),
        ["delete" | "remove", "that"] => return Some(Edit::DeleteThat),
        _ => {}
    }
    let (verb, rest) = text.split_once(char::is_whitespace)?;
    let rest = rest.trim();
    // Otherwise it can be a file, a menu or a mail that is meant.
    let word = without_the_word(rest);
    let named = word.unwrap_or(rest);
    let edit = match plain_words(verb).first()?.as_str() {
        "replace" => Edit::Replace(replaced_by(ways(named, &[" with ", " by "]))),
        "change" => Edit::Replace(replaced_by(ways(word?, &[" to ", " into "]))),
        "insert" => {
            let sides = [
                (" before ", Side::Before),
                (" after ", Side::Behind),
                (" behind ", Side::Behind),
            ];
            let ways = sides.iter().flat_map(|(between, side)| {
                let ways = ways(named, &[between]).into_iter();
                ways.filter_map(|(new, at)| {
                    let new = match word {
                        Some(_) => new,
                        None => new_words(&new, describes_what_to_insert)?,
                    };
                    Some((without_the_word(&at).unwrap_or(&at).into(), new, *side))
                })
            });
            Edit::Insert(ways.collect())
        }
        "delete" | "remove" => Edit::Delete(word?.into()),
        "select" => Edit::Select(word?.into()),
        "capitalize" | "capitalise" => Edit::Capitalize(named.into()),
        _ => return None,
    };
    let is_something = match &edit {
        Edit::Replace(ways) => !ways.is_empty(),
        Edit::Insert(ways) => !ways.is_empty(),
        Edit::Capitalize(words) => !is_pointed_at(words),
        _ => true,
    };
    is_something.then_some(edit)
}

fn replaced_by(ways: Vec<(String, String)>) -> Vec<(String, String)> {
    let ways = ways.into_iter();
    ways.filter_map(|(old, new)| Some((old, new_words(&new, describes_better_words)?)))
        .collect()
}

/// What to write if somebody says this. Nothing if they only describe it, because then somebody has to think of the words.
fn new_words(said: &str, describes: fn(&[&str]) -> bool) -> Option<String> {
    // Whoever says "the word comma" wants the word.
    if let Some(word) = without_the_word(said) {
        return Some(word.into());
    }
    // Its first letter can be an "a".
    if spelled::joined(said).is_some() {
        return Some(said.into());
    }
    let words = plain_words(said);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    if let Some(sign) = signs::sign(without_article(&words)) {
        return Some(sign.into());
    }
    (!describes(&words)).then(|| said.into())
}

fn without_article<'a>(words: &'a [&'a str]) -> &'a [&'a str] {
    match words {
        ["a" | "an", rest @ ..] => rest,
        _ => words,
    }
}

/// "A short apology", "my address". A new line is no text either: in a chat it can send the message.
fn describes_what_to_insert(words: &[&str]) -> bool {
    const BEGINS: [&str; 7] = ["a", "an", "some", "another", "something", "my", "the"];
    matches!(
        words,
        ["new", "line" | "paragraph"] | ["newline" | "space"] | ["line", "break"]
    ) || matches!(words, [first, _, ..] if BEGINS.contains(first))
        || counts_what_to_insert(words)
}

/// "Two rows", "3 columns", "page break". Whoever wants these words themselves says "the words two rows".
fn counts_what_to_insert(words: &[&str]) -> bool {
    const ALONE: [&str; 6] = ["row", "rows", "column", "columns", "cell", "cells"];
    const THINGS: [&str; 12] = [
        "line",
        "lines",
        "table",
        "page",
        "pages",
        "break",
        "picture",
        "image",
        "chart",
        "link",
        "paragraph",
        "paragraphs",
    ];
    const HOW: [&str; 5] = ["new", "empty", "blank", "more", "page"];
    let Some((last, before)) = words.split_last() else {
        return false;
    };
    let is_known = |word: &&str| HOW.contains(word) || one_number(word).is_some();
    let is_alone = before.is_empty();
    ALONE.contains(last) && before.iter().all(is_known)
        || THINGS.contains(last) && !is_alone && before.iter().all(is_known)
}

/// "A better word", "something shorter". But "a bike" can be just what belongs there.
fn describes_better_words(words: &[&str]) -> bool {
    match words {
        ["something" | "another", _, ..] => true,
        ["a" | "an", .., last] => {
            matches!(*last, "word" | "words" | "phrase" | "sentence" | "name")
        }
        _ => false,
    }
}

/// "The word five", "the words at five".
fn without_the_word(text: &str) -> Option<&str> {
    let rest = ["the words ", "the word "].iter().find_map(|begin| {
        let is_so = text.get(..begin.len())?.eq_ignore_ascii_case(begin);
        is_so.then(|| text[begin.len()..].trim())
    });
    rest.filter(|it| !plain_words(it).is_empty())
}

/// Nobody can tell from the words alone what this is.
fn is_pointed_at(words: &str) -> bool {
    let words = plain_words(words);
    matches!(
        words.iter().map(String::as_str).collect::<Vec<_>>()[..],
        [] | ["it" | "this" | "that" | "them" | "everything" | "all"]
    )
}

/// Every way to split it at one of these.
fn ways(text: &str, between: &[&str]) -> Vec<(String, String)> {
    let lower = text.to_ascii_lowercase();
    let splits = between.iter().flat_map(|between| {
        let places = lower.match_indices(between);
        places.map(|(at, it)| (text[..at].trim(), text[at + it.len()..].trim()))
    });
    let is_clear =
        |(old, new): &(&str, &str)| !is_pointed_at(old) && !new.is_empty() && !is_pointed_at(new);
    let splits = splits.filter(is_clear);
    splits.map(|(a, b)| (a.into(), b.into())).collect()
}

impl Edit {
    pub(super) fn carry_out(
        &self,
        look: &Look,
        told: &Told,
        system: Option<System>,
        hands: &mut Hands,
        last: &mut Option<Typed>,
    ) -> Touched {
        let is_meant = |it: &&Control| it.focused && it.enabled && names::takes_text(it.role);
        let mut fields = look.controls.iter().filter(is_meant);
        let (Some(field), None) = (fields.next(), fields.next()) else {
            return Touched::Nothing;
        };
        if self.names_a_field(&look.controls) {
            return Touched::Nothing;
        }
        if *self == Edit::DeleteThat {
            if let Some(selected) = &look.selection {
                return delete_selected(selected, field, look, told, hands, last);
            }
            if has_selected(look, last) {
                return Touched::Over(Outcome::Said(NOT_SEEN.into()));
            }
        }
        // A list shows only the beginning of a long text.
        let text = match content(field) {
            Some(text) => text.to_owned(),
            None => match local::step(&Action::ReadText(field.id), look, told, hands) {
                Ok(Some(text)) => match without_sign(&text) {
                    (_, None) => text,
                    // "The last word" is not where the reading ended.
                    _ => return Touched::Nothing,
                },
                Ok(None) | Err(Outcome::Stuck(Trouble::Failed(_))) => return Touched::Nothing,
                Err(end) => return Touched::Over(end),
            },
        };
        let typed = last.as_ref().filter(|it| it.field(look).is_some());
        let typed = typed.filter(|it| !it.is_followed && !it.text.is_empty());
        let typed = typed.map(|it| it.text.as_str());
        let (place, new) = match self.change(&text, typed) {
            Ok(change) => change,
            Err(NotOne::Nowhere) => return Touched::Nothing,
            Err(NotOne::Several) => {
                let why =
                    "These words are there more than once.\nSay some of the words around them too.";
                return Touched::Over(Outcome::Said(why.into()));
            }
        };
        let old = text[place.clone()].to_owned();
        let control = field.id;
        let Some(new) = new else {
            let selected = local::step(&Action::Select(control, old), look, told, hands);
            super::leave(last);
            if let Some(last) = last {
                last.has_selected = true;
            }
            let selected = selected.map(|_| Outcome::Done("Selected it".into()));
            return Touched::Over(selected.unwrap_or_else(|end| end));
        };
        let (old, new) = (&old, &new);
        if old == new {
            return Touched::Over(Outcome::Said(self.why_the_same(old)));
        }
        let action = Action::Replace {
            control,
            old: old.clone(),
            new: new.clone(),
        };
        let is_back = match local::step(&action, look, told, hands) {
            Ok(back) => back.is_some(),
            Err(end) => {
                super::leave(last);
                return Touched::Over(end);
            }
        };
        let rest = typed.and_then(|typed| rest(&text, typed, place, new));
        if let Some(before) = last.take()
            && let Some((rest, is_last)) = rest
        {
            // The next words belong behind the text, and not where something was changed.
            let is_behind =
                is_back && !before.is_left || is_last && to_the_end(told, system, hands);
            *last = before.changed(rest, old, new).filter(|_| is_behind);
        }
        let done = match new.is_empty() {
            true => "Took it out",
            false => "Changed it",
        };
        Touched::Over(Outcome::Done(done.into()))
    }

    /// The words are there already as they were heard.
    fn why_the_same(&self, old: &str) -> String {
        match self {
            Edit::Replace(_) if old.contains(char::is_alphanumeric) => format!(
                "I heard the same word again.\nSay it letter by letter, such as \u{201c}replace {old} with S A R A\u{201d}."
            ),
            _ => "It is written like that already.".into(),
        }
    }

    /// Whether it names words and changes them.
    pub(super) fn changes_words(&self) -> bool {
        !matches!(self, Edit::Select(_) | Edit::DeleteTyped | Edit::DeleteThat)
    }

    pub(super) fn finds_its_words(&self, text: &str) -> bool {
        !matches!(self.change(text, None), Err(NotOne::Nowhere))
    }

    /// "Replace five with six in the subject".
    pub(super) fn names_a_field(&self, controls: &[Control]) -> bool {
        let is_field = |text: &str| {
            perhaps_in_field(text).is_some_and(|(_, name)| {
                is_often_a_field(&name) || !matches!(names::named(&name, controls), Ok(None))
            })
        };
        matches!(self, Edit::Replace(ways) if ways.iter().any(|(_, new)| is_field(new)))
    }

    /// The place of the words, and what comes there. Nothing if they are only to be selected.
    fn change(
        &self,
        text: &str,
        typed: Option<&str>,
    ) -> Result<(Range<usize>, Option<String>), NotOne> {
        match self {
            Edit::Select(words) => Ok((heard_in(text, words)?, None)),
            Edit::Delete(words) => Ok((with_gap(text, heard_in(text, words)?), Some("".into()))),
            Edit::DeleteTyped | Edit::DeleteThat => {
                let typed = typed.ok_or(NotOne::Nowhere)?;
                let place = match text.rfind(typed) {
                    Some(at) => at..at + typed.len(),
                    None => heard_in(text, typed)?,
                };
                Ok((with_gap(text, place), Some("".into())))
            }
            Edit::Capitalize(words) => {
                let place = heard_in(text, words)?;
                let new = capitalized(&text[place.clone()]);
                Ok((place, Some(new)))
            }
            Edit::Replace(ways) => {
                let ways = ways.iter().map(|(old, new)| (old, (old, new)));
                let (place, (said, new)) = longest(text, ways)?;
                if let Some(stands) = signs::stands(new) {
                    return with_sign(text, place, signs::as_typed(new), stands, None);
                }
                let there = &text[place.clone()];
                let new = match spelled::joined(new) {
                    Some(word) => spelled_like(there, &word),
                    None => as_large(there, said, &written_like(there, new)),
                };
                Ok((place, Some(new)))
            }
            Edit::Insert(ways) => {
                let ways = ways.iter().map(|(at, new, side)| (at, (new, side)));
                let (place, (new, side)) = longest(text, ways)?;
                if let Some(stands) = signs::stands(new) {
                    return with_sign(text, place, signs::as_typed(new), stands, Some(*side));
                }
                let there = &text[place.clone()];
                let new = spelled::joined(new).unwrap_or_else(|| new.clone());
                let new = match side {
                    Side::Before => format!("{new} {there}"),
                    Side::Behind => format!("{there} {new}"),
                };
                Ok((place, Some(new)))
            }
        }
    }
}

const NOT_SEEN: &str = "I cannot see what is selected here.\nSay \u{201c}press backspace\u{201d} to take that out, \
     or \u{201c}scratch that\u{201d} for all that I typed last.";

/// Whether "select the words …" was the last command in this text.
fn has_selected(look: &Look, last: &Option<Typed>) -> bool {
    let last = last.as_ref().filter(|it| it.field(look).is_some());
    last.is_some_and(|it| it.has_selected)
}

/// The caret stays there, as if the person had pressed the key.
fn delete_selected(
    selected: &str,
    field: &Control,
    look: &Look,
    told: &Told,
    hands: &mut Hands,
    last: &mut Option<Typed>,
) -> Touched {
    let backspace = Keys {
        key: "backspace".into(),
        ..Keys::default()
    };
    let deleted = local::step(&Action::Key(field.id, backspace), look, told, hands);
    let typed = last.as_ref().filter(|it| it.field(look).is_some());
    let rest = typed.zip(content(field)).and_then(|(typed, text)| {
        let place = only_place(text, selected).ok()?;
        rest(text, &typed.text, place, "")
    });
    if deleted.is_ok()
        && let Some((rest, _)) = rest
    {
        *last = last.take().and_then(|it| it.changed(rest, selected, ""));
    }
    super::leave(last);
    Touched::Over(deleted.map_or_else(|end| end, |_| Outcome::Done("Took it out".into())))
}

/// The only place where somebody would hear these words. Speech has no capital letters and few signs.
fn heard_in(text: &str, words: &str) -> Result<Range<usize>, NotOne> {
    let wanted = plain_words(words);
    let there = words_with_places(text);
    if wanted.is_empty() {
        return Err(NotOne::Nowhere);
    }
    let mut found = there.windows(wanted.len()).filter(|there| {
        let words = there.iter().map(|(_, word)| word);
        words.zip(&wanted).all(|(one, other)| is_same(one, other))
    });
    match (found.next(), found.next()) {
        (Some(words), None) => Ok(words[0].0.start..words[words.len() - 1].0.end),
        (None, _) => Err(NotOne::Nowhere),
        _ => Err(NotOne::Several),
    }
}

/// Speech to text writes "5" or "five", and nobody can hear which.
fn is_same(one: &str, other: &str) -> bool {
    let number = answer::one_number;
    one == other || number(one).is_some_and(|it| number(other) == Some(it))
}

/// "Six" where a "five" stood, and "6" where a "5" did.
fn written_like(there: &str, new: &str) -> String {
    let number = |word: &str| answer::one_number(&word.to_lowercase());
    let (Some(_), Some(number)) = (number(there), number(new)) else {
        return new.into();
    };
    let has_digits = |text: &str| text.contains(char::is_numeric);
    match (has_digits(there), has_digits(new)) {
        (true, false) => number.to_string(),
        (false, true) => answer::in_one_word(number).unwrap_or(new).into(),
        _ => new.into(),
    }
}

/// Of all ways to understand it, the one with the most words that are really there.
fn longest<'a, T>(
    text: &str,
    ways: impl Iterator<Item = (&'a String, T)>,
) -> Result<(Range<usize>, T), NotOne> {
    let mut best: Result<(Range<usize>, T), NotOne> = Err(NotOne::Nowhere);
    let mut most = 0;
    for (words, way) in ways {
        let found = heard_in(text, words);
        if found != Err(NotOne::Nowhere) && plain_words(words).len() > most {
            most = plain_words(words).len();
            best = found.map(|place| (place, way));
        }
    }
    best
}

/// Puts a sign beside the words at this place, or instead of them. It takes the spaces that do not belong around it.
fn with_sign(
    text: &str,
    place: Range<usize>,
    sign: &str,
    stands: Stands,
    side: Option<Side>,
) -> Result<(Range<usize>, Option<String>), NotOne> {
    let there = &text[place.clone()];
    let start = text[..place.start].trim_end_matches(' ').len();
    let end = text.len() - text[place.end..].trim_start_matches(' ').len();
    let (place, new) = match (stands, side) {
        (Stands::Ends, None) => (
            behind_word_before(text, place.start)?..place.end,
            sign.into(),
        ),
        (Stands::Ends, Some(Side::Before)) => {
            let place = behind_word_before(text, place.start)?..place.end;
            (place, format!("{sign} {there}"))
        }
        (Stands::Ends, Some(Side::Behind)) => {
            // Another sign is there already, such as the dot of a question.
            let is_there = text[place.end..].starts_with(ENDS);
            let place = place.start..place.end + usize::from(is_there);
            (place, format!("{there}{sign}"))
        }
        (Stands::Closes, None) => (start..place.end, sign.into()),
        (Stands::Closes, Some(Side::Before)) => (start..place.end, format!("{sign} {there}")),
        (Stands::Opens, None) => (place.start..end, sign.into()),
        (Stands::Opens, Some(Side::Behind)) => (place.start..end, format!("{there} {sign}")),
        (Stands::Joins, None) => (start..end, sign.into()),
        (Stands::Joins, Some(Side::Behind)) => (place.start..end, format!("{there}{sign}")),
        // "@Kim" is a word of its own.
        (Stands::Joins, Some(Side::Before)) if sign != "@" => {
            (start..place.end, format!("{sign}{there}"))
        }
        (Stands::Opens | Stands::Joins, Some(Side::Before)) => (place, format!("{sign}{there}")),
        (Stands::Closes, Some(Side::Behind)) => (place, format!("{there}{sign}")),
    };
    Ok((place, Some(new)))
}

/// The signs of which only one stands behind a word.
const ENDS: [char; 6] = [',', '.', '?', '!', ':', ';'];

/// Where a sign goes that belongs in front of this place. Instead of the one that is there, if there is any.
fn behind_word_before(text: &str, place: usize) -> Result<usize, NotOne> {
    let before = text[..place].trim_end_matches(' ');
    let end = before.strip_suffix(ENDS).unwrap_or(before).len();
    (end > 0).then_some(end).ok_or(NotOne::Nowhere)
}

/// With one of the spaces around it, and with one of two commas. Otherwise both would stay side by side.
fn with_gap(text: &str, place: Range<usize>) -> Range<usize> {
    let (before, after) = (&text[..place.start], &text[place.end..]);
    let trimmed = before.trim_end_matches(' ');
    if after.starts_with(',') && trimmed.ends_with(',') {
        return trimmed.len() - 1..place.end;
    }
    if before.ends_with(' ') {
        return place.start - 1..place.end;
    }
    place.start..place.end + usize::from(after.starts_with(' '))
}

/// "Maybe" at the beginning of a sentence becomes "Perhaps", also if only small letters were heard.
fn as_large(there: &str, said: &str, new: &str) -> String {
    let is_large = |text: &str| text.chars().next().is_some_and(char::is_uppercase);
    match is_large(there) && !is_large(said) {
        true => large(new),
        false => new.into(),
    }
}

/// Nobody says whether the first letter is a large one. The word before tells, and otherwise it is taken for a name.
fn spelled_like(there: &str, word: &str) -> String {
    let is_small = there.chars().next().is_some_and(char::is_lowercase);
    let is_code = word.contains(char::is_numeric);
    let first = word.chars().next().filter(|_| is_small && !is_code);
    match first {
        Some(first) => first.to_lowercase().to_string() + &word[first.len_utf8()..],
        None => word.into(),
    }
}

fn capitalized(text: &str) -> String {
    text.split_inclusive(char::is_whitespace)
        .map(large)
        .collect()
}

pub(super) fn large(word: &str) -> String {
    let mut letters = word.chars();
    let first = letters.next().map(|it| it.to_uppercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}

/// What has become of the text that was typed a moment ago, and whether nothing stands below it.
fn rest(text: &str, typed: &str, place: Range<usize>, new: &str) -> Option<(String, bool)> {
    let start = text.rfind(typed)?;
    let end = start + typed.len();
    let is_last = text[end..].trim().is_empty();
    if place.end <= start || place.start >= end {
        return Some((typed.into(), is_last));
    }
    let (before, after) = (start.min(place.start), end.max(place.end));
    let rest = [&text[before..place.start], new, &text[place.end..after]].concat();
    Some((rest.trim().into(), is_last))
}

/// Whether it worked.
fn to_the_end(told: &Told, system: Option<System>, hands: &mut Hands) -> bool {
    let Ok(look) = hands.desktop.look_at_front(false) else {
        return false;
    };
    let field = look
        .controls
        .iter()
        .find(|it| it.focused && names::takes_text(it.role));
    let keys = Stroke::Wanted(Wanted::Bottom).keys(system);
    let Some((field, keys)) = field.zip(keys) else {
        return false;
    };
    local::step(&Action::Key(field.id, keys), &look, told, hands).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text after it. Nothing if the words are not there.
    fn after(said: &str, text: &str) -> Option<String> {
        let edit = read(said).unwrap_or_else(|| panic!("{said}"));
        let (place, new) = edit.change(text, None).ok()?;
        let new = new.unwrap_or_else(|| format!("[{}]", &text[place.clone()]));
        Some([&text[..place.start], &new, &text[place.end..]].concat())
    }

    #[test]
    fn a_text_is_changed_where_somebody_would_hear_the_words() {
        const TEXT: &str = "Hi Kim, maybe we meet at five. Come with me, it\u{2019}s fun.";
        for (said, there, wanted) in [
            ("replace five with six", "at five.", "at six."),
            ("Replace Five by six.", "at five.", "at six."),
            (
                "please replace the word five with half past six",
                "at five.",
                "at half past six.",
            ),
            ("Change the word five to six.", "at five.", "at six."),
            (
                "change the words we meet into I see you",
                "we meet",
                "I see you",
            ),
            ("replace kim with sam", "Hi Kim", "Hi Sam"),
            ("replace Kim with sam", "Hi Kim", "Hi sam"),
            (
                "replace its fun with it is fun",
                "it\u{2019}s fun",
                "it is fun",
            ),
            (
                "replace come with me with go with me",
                "Come with me",
                "Go with me",
            ),
            ("insert just before we meet", "we meet", "just we meet"),
            (
                "insert tomorrow after the word meet",
                "meet at",
                "meet tomorrow at",
            ),
            ("insert Miller behind Kim", "Kim,", "Kim Miller,"),
            ("insert page behind Kim", "Kim,", "Kim page,"),
            ("insert broken link behind Kim", "Kim,", "Kim broken link,"),
            ("insert spare row behind Kim", "Kim,", "Kim spare row,"),
            ("delete the word maybe", "maybe we", "we"),
            ("Remove the words at five.", "meet at five.", "meet."),
            ("delete the word hi", "Hi Kim", "Kim"),
            ("select the words we meet", "we meet", "[we meet]"),
            ("capitalize we meet", "we meet", "We Meet"),
        ] {
            assert!(TEXT.contains(there), "{there}");
            assert_eq!(
                after(said, TEXT),
                Some(TEXT.replace(there, wanted)),
                "{said}"
            );
        }
        assert_eq!(
            after(
                "replace five with six",
                "at \u{2018}five\u{2019} o\u{2019}clock"
            ),
            Some("at \u{2018}six\u{2019} o\u{2019}clock".into())
        );
        assert_eq!(
            after("delete the word maybe", "yes, maybe, Kim"),
            Some("yes, Kim".into())
        );
        assert_eq!(
            after("delete the word maybe", "yes\nmaybe\nno"),
            Some("yes\n\nno".into())
        );
        assert_eq!(
            after(
                "replace \u{b90}\u{ba8}\u{bcd}\u{ba4}\u{bc1} with six",
                "\u{b90}\u{ba8}\u{bcd}\u{ba4}\u{bc1}!"
            ),
            Some("six!".into())
        );
    }

    /// Speech to text chooses which of the two it writes, and nobody can hear the difference.
    #[test]
    fn a_number_is_the_same_in_letters_and_in_digits() {
        for (said, text, now) in [
            ("replace five with six", "See you at 5.", "See you at 6."),
            ("Replace 5 with 6.", "See you at five.", "See you at six."),
            ("replace 5 with 6", "Five of us", "Six of us"),
            ("replace fifteen with twenty", "15 people", "20 people"),
            ("replace 15 with 20", "fifteen people", "twenty people"),
            // Nobody writes this one in a single word.
            ("replace 5 with 25", "five people", "25 people"),
            (
                "replace five with half past six",
                "at 5",
                "at half past six",
            ),
            ("replace five with noon", "at 5", "at noon"),
            ("delete the word five", "at 5 today", "at today"),
            ("insert people after five", "5 came", "5 people came"),
            (
                "select the words five people",
                "5 people came",
                "[5 people] came",
            ),
        ] {
            assert_eq!(after(said, text).as_deref(), Some(now), "{said}: {text}");
        }
        let both = read("replace five with six").unwrap();
        for text in ["five people at 5", "5 or five"] {
            assert_eq!(
                both.change(text, None).err(),
                Some(NotOne::Several),
                "{text}"
            );
        }
        assert_eq!(both.change("at 15", None).err(), Some(NotOne::Nowhere));
    }

    /// Many names sound the same, and nobody can say which letters are in one but the person.
    #[test]
    fn a_word_that_is_spelled_becomes_one_word() {
        const TEXT: &str = "Dear Shrinivas, see you there at 5.";
        for (said, there, wanted) in [
            (
                "Replace Shrinivas with S R I N I V A S.",
                "Shrinivas",
                "Srinivas",
            ),
            (
                "replace shrinivas with S-R-I-N-I-V-A-S",
                "Shrinivas",
                "Srinivas",
            ),
            ("replace Shrinivas with s, a, r, a", "Shrinivas", "Sara"),
            (
                "replace Shrinivas with S A R A Miller",
                "Shrinivas",
                "Sara Miller",
            ),
            (
                "change the word Shrinivas to the word S A R A",
                "Shrinivas",
                "Sara",
            ),
            // As large as the word before.
            ("replace there with T H E I R", "there", "their"),
            ("replace 5 with K I M", "5", "Kim"),
            ("replace 5 with A B C 1 2", "5", "ABC12"),
            // It begins with a letter that is also a word.
            ("insert A M I T after Dear", "Dear", "Dear Amit"),
            ("insert A M I T before see", "see", "Amit see"),
            // These are no letters of one word.
            ("replace 5 with 1 2 3", "5", "1 2 3"),
            ("replace 5 with plan A B", "5", "plan A B"),
        ] {
            let now = Some(TEXT.replace(there, wanted));
            assert_eq!(after(said, TEXT), now, "{said}");
        }
    }

    #[test]
    fn words_that_are_not_there_or_more_than_once_change_nothing() {
        let change = |said: &str, text: &str| read(said).unwrap().change(text, None).err();
        assert_eq!(
            change("replace five with six", "at fiveteen"),
            Some(NotOne::Nowhere)
        );
        assert_eq!(change("replace five with six", ""), Some(NotOne::Nowhere));
        assert_eq!(
            change("replace five with six", "Five or five"),
            Some(NotOne::Several)
        );
        assert_eq!(heard_in("Hi!", "!"), Err(NotOne::Nowhere));
        assert_eq!(change("scratch that", "Hi Kim"), Some(NotOne::Nowhere));
    }

    /// The most usual correction of a dictated text.
    #[test]
    fn a_sign_is_written_as_the_sign() {
        for (said, text, now) in [
            (
                "insert a comma after Kim",
                "Hi Kim we meet at five",
                "Hi Kim, we meet at five",
            ),
            (
                "insert comma before we",
                "Hi Kim we meet at five",
                "Hi Kim, we meet at five",
            ),
            (
                "Insert a question mark after five.",
                "Is it at five. Bye",
                "Is it at five? Bye",
            ),
            (
                "insert a full stop before we",
                "Hi Kim, we meet",
                "Hi Kim. we meet",
            ),
            ("insert an exclamation mark after Kim", "Hi Kim", "Hi Kim!"),
            (
                "insert a dash after Kim",
                "Hi Kim we meet",
                "Hi Kim - we meet",
            ),
            ("replace and with a comma", "Kim and Sam", "Kim, Sam"),
            (
                "replace the word and with a semicolon",
                "Kim and Sam",
                "Kim; Sam",
            ),
            ("insert open bracket before Sam", "Kim Sam", "Kim (Sam"),
            ("insert an open bracket after Kim", "Kim Sam", "Kim (Sam"),
            (
                "insert a close bracket after Sam",
                "(Sam. Bye",
                "(Sam). Bye",
            ),
            (
                "insert close bracket before and",
                "(Sam and Kim",
                "(Sam) and Kim",
            ),
            (
                "insert open quote before hello",
                "he said hello to me",
                "he said \"hello to me",
            ),
            (
                "insert a close quote after hello",
                "he said \"hello to me",
                "he said \"hello\" to me",
            ),
            ("replace at with at sign", "sam at example", "sam@example"),
            ("insert an at sign before Kim", "ask Kim", "ask @Kim"),
            (
                "insert a slash after and",
                "Kim and or Sam",
                "Kim and/or Sam",
            ),
            (
                "insert a slash before or",
                "Kim and or Sam",
                "Kim and/or Sam",
            ),
            ("replace space with underscore", "my space plan", "my_plan"),
            ("replace and with open bracket", "Kim and Sam", "Kim (Sam"),
            (
                "replace and with close bracket",
                "(Kim, and Sam",
                "(Kim,) Sam",
            ),
            // Whoever wants the word says so.
            (
                "insert the word comma after the",
                "the means a pause",
                "the comma means a pause",
            ),
            ("replace sign with the word comma", "the sign", "the comma"),
            // Words with an article can be just what belongs there.
            ("replace the car with a bike", "by the car", "by a bike"),
            ("insert a after with", "with friend", "with a friend"),
        ] {
            let change = read(said)
                .unwrap_or_else(|| panic!("{said}"))
                .change(text, None);
            let changed = change.ok().map(|(place, new)| {
                [&text[..place.start], &new.unwrap(), &text[place.end..]].concat()
            });
            assert_eq!(changed.as_deref(), Some(now), "{said}");
        }
        let first = read("insert a comma before Hi").unwrap();
        assert_eq!(first.change("Hi Kim", None).err(), Some(NotOne::Nowhere));
    }

    #[test]
    fn what_can_mean_something_else_is_left_to_the_ai() {
        for said in [
            "delete the old version",
            "delete the file",
            "delete it",
            "delete the word",
            "delete words",
            "select all",
            "select the second line",
            "change the title to Report",
            "change it to six",
            "replace it with six",
            "replace five",
            "replace ! with ?",
            "replace with six",
            "replace five with it",
            "replace five with six and send it",
            "insert a picture",
            "insert a table",
            "insert a short apology before Best regards",
            "insert the date after Hi",
            "insert my address after at",
            "insert a new line after Kim",
            "insert two rows after March",
            "insert 3 columns before Price",
            "insert page break before Chapter two",
            "insert row after March",
            "insert two more empty lines after Kim",
            "insert new page behind Kim",
            "insert new paragraph after Kim",
            "insert a space before five",
            "replace five with a better word",
            "replace five with something shorter",
            "capitalize it",
            "capitalize",
            "how do I replace five with six",
        ] {
            assert_eq!(read(said), None, "{said}");
        }
    }
}
