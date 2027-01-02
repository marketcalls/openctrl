//! Finds everything private in a text.

use super::reader::{Reader, is_mixed, is_wordy};
use super::{keys, numbers, placeholder, words};
use aho_corasick::{AhoCorasick, MatchKind};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Key,
    Password,
    Card,
    Account,
    Id,
    Code,
    /// Only looks like a placeholder.
    Text,
}

impl Kind {
    const ALL: [Kind; 7] = [
        Kind::Key,
        Kind::Password,
        Kind::Card,
        Kind::Account,
        Kind::Id,
        Kind::Code,
        Kind::Text,
    ];

    /// Tells the AI what kind of thing is hidden.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Key => "KEY",
            Kind::Password => "PASSWORD",
            Kind::Card => "CARD",
            Kind::Account => "ACCOUNT",
            Kind::Id => "ID",
            Kind::Code => "CODE",
            Kind::Text => "TEXT",
        }
    }

    /// For a text in which nobody could tell any more what a placeholder stands for.
    pub fn in_words(self) -> &'static str {
        match self {
            Kind::Key => "(a key)",
            Kind::Password => "(a password)",
            Kind::Card => "(a card number)",
            Kind::Account => "(an account number)",
            Kind::Id => "(an ID)",
            Kind::Code => "(a code)",
            Kind::Text => "(something private)",
        }
    }

    pub fn named(name: &[u8]) -> Option<Kind> {
        Kind::ALL
            .into_iter()
            .find(|kind| kind.name().as_bytes().eq_ignore_ascii_case(name))
    }
}

pub struct Found {
    pub place: Range<usize>,
    pub kind: Kind,
}

/// Every private part, from the first to the last, none inside another. The placeholders of this task are left alone. `found` is
/// what is known to be private already.
pub fn all(text: &str, known: &Known, mark: &str, mut found: Vec<Found>) -> Vec<Found> {
    let r = Reader::new(text);
    let mut ours = Vec::new();
    for lookalike in placeholder::all(text, mark) {
        match lookalike.number {
            Some(_) => ours.push(lookalike.place),
            None => found.push(Found {
                place: lookalike.place,
                kind: Kind::Text,
            }),
        }
    }
    known.find(r, &mut found);
    keys::find(r, &mut found);
    let mentioned = words::find(r, &mut found);
    numbers::find(r, known, &mentioned, &mut found);
    for one in &mut found {
        one.place =
            text.floor_char_boundary(one.place.start)..text.ceil_char_boundary(one.place.end);
    }
    merge(found, &ours)
}

/// What overlaps is hidden as one, under the name of the longer part.
fn merge(mut found: Vec<Found>, ours: &[Range<usize>]) -> Vec<Found> {
    found.sort_by_key(|one| (one.place.start, std::cmp::Reverse(one.place.end)));
    let mut ours = ours.iter().peekable();
    let mut merged: Vec<Found> = Vec::new();
    for one in found {
        while ours.next_if(|place| place.end <= one.place.start).is_some() {}
        if one.place.is_empty() || ours.peek().is_some_and(|place| place.start < one.place.end) {
            continue;
        }
        match merged
            .last_mut()
            .filter(|last| one.place.start < last.place.end)
        {
            Some(last) => {
                if one.place.len() > last.place.len() {
                    last.kind = one.kind;
                }
                last.place.end = last.place.end.max(one.place.end);
            }
            None => merged.push(one),
        }
    }
    merged
}

/// What makes two of them the same: not the spaces, dashes and line breaks between the characters.
pub fn value(kind: Kind, text: &str) -> String {
    let is_name = text.contains('@');
    match kind {
        Kind::Password | Kind::Text => text.into(),
        Kind::Key => text.split_whitespace().collect(),
        _ if is_name => text.into(),
        _ => text
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_uppercase())
            .collect(),
    }
}

/// Values that were found once are found again without the word that gave them away.
#[derive(Default)]
pub struct Known {
    numbers: HashMap<(usize, u64), Kind>,
    texts: HashSet<String>,
    /// The kinds of the texts in `finder`.
    kinds: Vec<(String, Kind)>,
    finder: Option<AhoCorasick>,
}

/// From pages, which could be made to fill the memory. What the person wrote always counts.
const MOST_TEXTS: usize = 2_000;

impl Known {
    /// `text` as it stands there, `own` if the person wrote it. Too short or too common, it would hide half of the screen.
    pub fn learn(&mut self, kind: Kind, text: &str, own: bool) {
        let value = value(kind, text);
        if value.bytes().all(|b| b.is_ascii_digit()) {
            let least = if own { 4 } else { 6 };
            if (least..=numbers::LONGEST).contains(&value.len())
                && let Ok(number) = value.parse()
            {
                self.numbers.entry((value.len(), number)).or_insert(kind);
            }
            return;
        }
        // `WIN32_ERROR` is a name in a program, even if it stood after "password".
        let is_name = text.contains(['_', '-', '.', '/']) && is_wordy(text);
        let strange =
            text.len() >= 6 && is_mixed(text) && !is_name && self.texts.len() < MOST_TEXTS;
        // Alone in a field, openctrl writes it without its spaces, and the second time without its dashes.
        if own && matches!(kind, Kind::Id | Kind::Account | Kind::Card | Kind::Code) {
            let is_kept = |it: char| !it.is_whitespace();
            for shorter in [
                text.replace(|it| !is_kept(it), ""),
                text.replace(|it| !is_kept(it) || it == '-', ""),
            ] {
                if shorter != text {
                    self.learn(kind, &shorter, own);
                }
            }
        }
        let clear = if own { text.len() >= 4 } else { strange };
        if clear && text.len() <= 200 && kind != Kind::Text && self.texts.insert(text.into()) {
            self.kinds.push((text.into(), kind));
            self.finder = None;
        }
    }

    /// What stands below a heading such as "Password". Also if it is short or a common word, because nothing else tells what it is.
    pub fn learn_below(&mut self, kind: Kind, text: &str) {
        let is_check = text.len() == 3 && text.bytes().all(|b| b.is_ascii_digit());
        match text.parse().ok().filter(|_| is_check) {
            Some(number) => {
                self.numbers.entry((text.len(), number)).or_insert(kind);
            }
            None if self.texts.len() < MOST_TEXTS => self.learn(kind, text, true),
            None => {}
        }
    }

    /// After something was learned and before the next search.
    pub fn get_ready(&mut self) {
        if self.finder.is_none() && !self.kinds.is_empty() {
            let texts = self.kinds.iter().map(|(text, _)| text);
            // Fails only for more text than fits here.
            self.finder = AhoCorasick::builder()
                .match_kind(MatchKind::LeftmostLongest)
                .build(texts)
                .ok();
        }
    }

    pub fn number(&self, length: usize, number: u64) -> Option<Kind> {
        self.numbers.get(&(length, number)).copied()
    }

    fn find(&self, r: Reader, found: &mut Vec<Found>) {
        for one in self
            .finder
            .iter()
            .flat_map(|finder| finder.find_iter(r.text))
        {
            let (text, kind) = &self.kinds[one.pattern().as_usize()];
            let text = Reader::new(text);
            let (starts, ends) = (!text.ends_word(0), !text.ends_word(text.bytes.len() - 1));
            if (!starts || r.begins_word(one.start())) && (!ends || r.ends_word(one.end())) {
                found.push(Found {
                    place: one.range(),
                    kind: *kind,
                });
            }
        }
    }
}
