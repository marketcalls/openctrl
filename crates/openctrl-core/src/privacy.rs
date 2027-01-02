//! Nothing leaves this computer before it went through here.

mod find;
mod in_picture;
mod keys;
mod labels;
mod link;
mod numbers;
mod picture;
mod placeholder;
mod plain;
mod reader;
mod tables;
mod words;

use crate::screen::{Below, Picture, Place};
use find::{Found, Kind, Known};
use placeholder::Lookalike;
use plain::Plain;
pub(crate) use plain::digit;
use reader::Reader;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use tables::Column;

/// Text that may leave the computer. Only this file can make one, so nobody can forget to mask:
///
/// ```compile_fail
/// let text = openctrl_core::privacy::Masked("4111 1111 1111 1111".into());
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct Masked(String);

impl Masked {
    /// Words that are part of openctrl itself.
    pub fn fixed(text: &'static str) -> Masked {
        Masked(text.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Only the size, because this ends up in logs, and they never hold what was typed or shown.
impl fmt::Debug for Masked {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Masked({} bytes)", self.0.len())
    }
}

/// Something private that stands in what openctrl keeps, such as a presentation. What it is, only the words of the person said, and the
/// next task does not know them. So whoever keeps it gives it to the next [`Masker`].
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Private {
    kind: Kind,
    value: String,
}

impl Private {
    pub(crate) fn stands_in(&self, text: &str) -> bool {
        text.contains(&self.value)
    }
}

/// Without the value, because this can end up in a log.
impl fmt::Debug for Private {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Private({})", self.kind.name())
    }
}

/// What all placeholders of a task have in common, and nobody else knows.
#[derive(Clone)]
pub struct Mark(String);

/// Hides what is private in one task, and remembers it for that task only.
///
/// Give it whole lines with everything around a value: a number is a one-time code because the word next to it says so.
pub struct Masker {
    /// Part of every placeholder of this task.
    mark: Mark,
    /// Everything that the person wrote.
    words: Vec<String>,
    /// A placeholder names its place in here, counted from one.
    hidden: Vec<Hidden>,
    /// The place of every value in `hidden`.
    places: HashMap<String, usize>,
    known: Known,
}

struct Hidden {
    kind: Kind,
    value: String,
    /// As the person wrote it, or else as it stood on the screen.
    written: String,
    is_own: bool,
}

/// So often a text is searched again, because something hidden can show that there is more. Two times are usual.
const ROUNDS: usize = 20;

impl Masker {
    /// With the person's own words. Only what stands in them is ever filled in again.
    pub fn new(words: Option<&str>) -> Masker {
        let mut masker = Masker {
            mark: Mark(placeholder::new_mark()),
            words: Vec::new(),
            hidden: Vec::new(),
            places: HashMap::new(),
            known: Known::default(),
        };
        if let Some(words) = words {
            masker.person_said(words);
        }
        masker
    }

    pub fn mark(&self) -> Mark {
        self.mark.clone()
    }

    /// For the same words once more, so that what is hidden is called the same in both. Not after the first text was hidden.
    pub fn marks_with(&mut self, mark: Mark) {
        self.mark = mark;
    }

    /// The same value always gets the same placeholder, so that the AI can still tell two of them apart.
    pub fn mask(&mut self, text: &str) -> Masked {
        self.hide(text, false)
    }

    /// For things that stand below each other on the screen, none of them with a line break. What one is, often only the one
    /// before it tells, and a number can go on in the next one. Every line stays a line.
    /// `titles`: which of them are titles of windows and pages, in order.
    pub fn mask_lines(&mut self, lines: &[String], titles: &[usize]) -> Vec<Masked> {
        let text = lines.join("\n");
        let masked = self.hide_in(&text, false, Some(titles));
        let masked: Vec<_> = masked
            .0
            .split('\n')
            .map(|line| Masked(line.into()))
            .collect();
        if masked.len() == lines.len() {
            return masked;
        }
        let hide = |line: &String| Masked(self.placeholder(Kind::Text, line, line.clone(), false));
        lines.iter().map(hide).collect()
    }

    /// What tables on the screen have below their headings. A row is one text, and in there nothing tells what is private.
    pub fn stand_below<'a>(&mut self, cells: impl Iterator<Item = &'a Below>) {
        for cell in cells {
            let (heading, text) = (Plain::new(&cell.heading), Plain::new(&cell.text));
            let beside = Plain::new(&cell.beside);
            let column = Column::new(heading.text(), || beside.text().split(" | ").collect());
            if let Some(kind) = column.and_then(|column| column.kind(text.text())) {
                self.known.learn_below(kind, text.text().trim());
            }
        }
        self.known.get_ready();
    }

    /// Words that the person added while the task runs. They count like the first ones.
    pub fn person_said(&mut self, words: &str) -> Masked {
        self.words.push(words.into());
        self.hide(words, true)
    }

    /// The person's answer to a question from the AI. It counts like their other words. Often the question holds the only word
    /// that tells what it is: "What is the password?"
    pub fn person_answered(&mut self, question: &str, answer: &str) -> Masked {
        let (asked, written) = (Plain::new(question), answer.trim());
        let seen = Plain::new(written);
        let Some(kind) = words::answers(Reader::new(asked.text()), seen.text()) else {
            return self.person_said(answer);
        };
        self.words.push(answer.into());
        let own = as_typed(kind, seen.text(), written);
        let masked = Masked(self.placeholder(kind, seen.text(), own, true));
        self.known.get_ready();
        masked
    }

    fn hide(&mut self, text: &str, own: bool) -> Masked {
        self.hide_in(text, own, None)
    }

    /// `titles`: every line is a text of its own, and these are titles. What comes after something that went over several lines
    /// stays on its line.
    fn hide_in(&mut self, text: &str, own: bool, titles: Option<&[usize]>) -> Masked {
        let mut text = Cow::Borrowed(text);
        for _ in 0..ROUNDS {
            let plain = Plain::new(&text);
            let mut in_tables = tables::find(plain.text(), titles.unwrap_or_default());
            in_tables.retain(|one| !plain.text()[one.place.clone()].contains(&self.mark.0));
            for one in &in_tables {
                self.known
                    .learn_below(one.kind, &plain.text()[one.place.clone()]);
            }
            self.known.get_ready();
            let found = find::all(plain.text(), &self.known, &self.mark.0, in_tables);
            if found.is_empty() {
                return Masked(text.into_owned());
            }
            let mut masked = String::with_capacity(text.len());
            let mut end = 0;
            for Found { place, kind } in found {
                let written = plain.as_written(&place);
                masked.push_str(&text[end..written.start]);
                end = written.end;
                let seen = &plain.text()[place];
                let typed = as_typed(kind, seen, &text[written.clone()]);
                masked.push_str(&self.placeholder(kind, seen, typed, own));
                if titles.is_some() {
                    let breaks = text[written].matches('\n').count();
                    masked.extend(std::iter::repeat_n('\n', breaks));
                }
            }
            masked.push_str(&text[end..]);
            self.known.get_ready();
            text = Cow::Owned(masked);
        }
        // Nobody writes like that. Better no text than one that is not finished.
        Masked(self.placeholder(Kind::Text, &text, text.to_string(), false))
    }

    fn placeholder(&mut self, kind: Kind, seen: &str, written: String, is_own: bool) -> String {
        self.known.learn(kind, seen, is_own);
        let value = find::value(kind, seen);
        let place = *self.places.entry(value.clone()).or_insert_with(|| {
            self.hidden.push(Hidden {
                kind,
                value,
                written: written.clone(),
                is_own,
            });
            self.hidden.len()
        });
        let hidden = &mut self.hidden[place - 1];
        if is_own && !hidden.is_own {
            (hidden.written, hidden.is_own) = (written, true);
        }
        placeholder::write(hidden.kind, place, &self.mark.0)
    }

    /// The real values instead of the placeholders, in a text that openctrl types on this computer. Nothing if there is a
    /// placeholder in it whose value the person did not write, or one that was not repeated exactly.
    ///
    /// In a field of its own, an ID or the number of an account loses its spaces. People say such a number in groups, and pages
    /// want it in one piece.
    pub fn fill_in(&self, text: &str) -> Option<String> {
        let own = |hidden: &Hidden| self.own(hidden);
        self.filled(text, own, |hidden, own, is_alone| {
            let in_one = is_alone && matches!(hidden, Kind::Id | Kind::Account);
            match in_one {
                true => own.split_whitespace().collect(),
                false => own,
            }
        })
    }

    /// The same for a text that goes back to where `there` stands. What was there before may stay there, whoever wrote it.
    pub fn fill_in_again(&self, text: &str, there: &str) -> Option<String> {
        let own = |hidden: &Hidden| {
            let was_there = || {
                there
                    .contains(&hidden.written)
                    .then(|| hidden.written.clone())
            };
            self.own(hidden).or_else(was_there)
        };
        self.filled(text, own, |_, own, _| own)
    }

    /// The same for a field that did not take all of it: numbers without spaces and dashes. A password stays as it is.
    pub fn fill_in_shorter(&self, text: &str) -> Option<String> {
        let is_gap = |it: char| it.is_whitespace() || it == '-';
        let own = |hidden: &Hidden| self.own(hidden);
        self.filled(text, own, |kind, own, _| match kind {
            Kind::Card | Kind::Code | Kind::Id | Kind::Account => own.replace(is_gap, ""),
            Kind::Password | Kind::Key | Kind::Text => own,
        })
    }

    /// What is hidden behind the placeholders in this text, for whoever keeps the text with the values in it.
    pub(crate) fn private_in(&self, text: &str) -> Vec<Private> {
        let all = placeholder::all(text, &self.mark.0).into_iter();
        let hidden = all.filter_map(|it| self.hidden.get(it.number?.1.checked_sub(1)?));
        hidden
            .map(|it| Private {
                kind: it.kind,
                value: self.own(it).unwrap_or_else(|| it.written.clone()),
            })
            .collect()
    }

    /// From now on it is hidden wherever it stands, also alone and if it is a common word. Nothing of it is ever typed for that.
    pub(crate) fn knows(&mut self, all: &[Private]) {
        for private in all {
            let seen = Plain::new(&private.value);
            self.known.learn(private.kind, seen.text(), true);
        }
        self.known.get_ready();
    }

    /// `own` gives the value, if it may be filled in. `write` gets each of them, and whether nothing else stands in the text.
    fn filled(
        &self,
        text: &str,
        own: impl Fn(&Hidden) -> Option<String>,
        write: impl Fn(Kind, String, bool) -> String,
    ) -> Option<String> {
        let mut filled = String::with_capacity(text.len());
        let mut others = String::with_capacity(text.len());
        let mut end = 0;
        for Lookalike { place, number } in placeholder::all(text, &self.mark.0) {
            let (kind, number) = number?;
            let hidden = self.hidden.get(number.checked_sub(1)?)?;
            if hidden.kind != kind {
                return None;
            }
            let between = &text[end..place.start];
            filled.push_str(between);
            let is_alone = text.trim() == &text[place.clone()];
            filled.push_str(&write(kind, own(hidden)?, is_alone));
            others.push_str(between);
            others.push(' ');
            end = place.end;
        }
        filled.push_str(&text[end..]);
        others.push_str(&text[end..]);
        (!placeholder::is_broken(Plain::new(&others).text(), &self.mark.0)).then_some(filled)
    }

    /// What the person reads on their own screen: with every value as it stands there or as they wrote it. Never type or send it.
    pub fn for_the_person(&self, text: &str) -> String {
        self.replaced(text, |kind, hidden| {
            let hidden = hidden.filter(|hidden| Some(hidden.kind) == kind)?;
            Some(&hidden.written)
        })
    }

    /// What may be kept after this task, for the next one. Nobody knows the placeholders any more then.
    pub fn in_plain_words(&self, text: &str) -> String {
        self.replaced(text, |kind, _| Some(kind.unwrap_or(Kind::Text).in_words()))
    }

    /// `instead` gets the kind and what is hidden there, if the placeholder is from this task. Without an answer it stays.
    fn replaced<'a>(
        &'a self,
        text: &str,
        instead: impl Fn(Option<Kind>, Option<&'a Hidden>) -> Option<&'a str>,
    ) -> String {
        let mut replaced = String::with_capacity(text.len());
        let mut end = 0;
        for Lookalike { place, number } in placeholder::all(text, &self.mark.0) {
            let hidden = number.and_then(|(_, number)| self.hidden.get(number.checked_sub(1)?));
            if let Some(instead) = instead(number.map(|(kind, _)| kind), hidden) {
                replaced.push_str(&text[end..place.start]);
                replaced.push_str(instead);
                end = place.end;
            }
        }
        replaced + &text[end..]
    }

    /// `value` is what a field made of `text`, which holds a placeholder. Half a card number looks like none.
    pub fn came_out_as(&mut self, text: &str, value: &str) {
        let found = placeholder::all(text, &self.mark.0).into_iter();
        let kind = found
            .filter_map(|it| it.number)
            .map(|(kind, _)| kind)
            .next();
        if let Some(kind) = kind {
            self.known
                .learn(kind, Plain::new(value.trim()).text(), true);
            self.known.get_ready();
        }
    }

    /// The value as the person wrote it. Perhaps only the screen showed that these words of theirs are private.
    fn own(&self, hidden: &Hidden) -> Option<String> {
        if hidden.is_own {
            return Some(hidden.written.clone());
        }
        self.words.iter().find_map(|words| {
            let plain = Plain::new(words);
            let found = find::all(plain.text(), &self.known, &self.mark.0, Vec::new());
            let same = found.into_iter().find(|one| {
                find::value(one.kind, &plain.text()[one.place.clone()]) == hidden.value
            })?;
            let written = &words[plain.as_written(&same.place)];
            Some(as_typed(same.kind, &plain.text()[same.place], written))
        })
    }

    /// Such a task is never saved.
    pub fn hid_something(&self) -> bool {
        !self.hidden.is_empty()
    }
}

/// What to type for a value. Without the line breaks that cut it in two, because typed they are the Return key.
fn as_typed(kind: Kind, seen: &str, written: &str) -> String {
    match kind {
        Kind::Password | Kind::Text => written.split(['\n', '\r']).collect::<Vec<_>>().join(" "),
        Kind::Key if !seen.starts_with('-') => seen.split_whitespace().collect(),
        Kind::Key => written.into(),
        _ if seen.contains('\n') => find::value(kind, seen),
        _ => seen.into(),
    }
}

/// Whether everything below such a heading of a table is private.
pub fn is_private_heading(text: &str) -> bool {
    tables::heading(Plain::new(text).text()).is_some()
}

impl Default for Masker {
    fn default() -> Masker {
        Masker::new(None)
    }
}

/// Only how much was hidden.
impl fmt::Debug for Masker {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Masker({} hidden)", self.hidden.len())
    }
}

/// How a picture is written in its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureKind {
    Png,
    Jpeg,
}

/// A picture on which everything private is covered.
#[derive(Clone, PartialEq)]
pub struct MaskedPicture {
    file: Vec<u8>,
    kind: PictureKind,
    size: (u32, u32),
}

impl MaskedPicture {
    /// Paints the places over. Like the place of the picture itself they are in points on the screen, so it does not matter how
    /// many pixels a point has. Nothing if the picture cannot be read or a place makes no sense.
    pub fn cover(picture: &Picture, places: &[Place]) -> Option<MaskedPicture> {
        picture::cover(&picture.png, picture.place, places)
    }

    pub fn file(&self) -> &[u8] {
        &self.file
    }

    pub fn kind(&self) -> PictureKind {
        self.kind
    }

    /// What lies between two corners, in its pixels, as a PNG file. What is covered stays covered. Nothing if there is nothing
    /// between them.
    pub(crate) fn part(&self, from: (f32, f32), to: (f32, f32)) -> Option<Vec<u8>> {
        picture::cut_out(self, from, to)
    }

    /// Width and height in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }
}

/// Only the size, like the text.
impl fmt::Debug for MaskedPicture {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "MaskedPicture({} bytes)", self.file.len())
    }
}

#[cfg(test)]
mod tests;
