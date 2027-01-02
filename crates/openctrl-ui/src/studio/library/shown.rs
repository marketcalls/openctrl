//! What there is to see in the library: those that were found, and below them all others by day. Every card has a place, counted
//! through both from 0. The numbers that a person says are another thing, see [`Shown::number`].

use super::rows::Section;
use super::words;
use crate::studio::{Card, Counts};
use openctrl_core::album::{Search, Time};

#[derive(Default)]
pub struct Shown {
    /// Of the whole library. Nothing until it was looked at for the first time.
    pub counts: Option<Counts>,
    pub now: Time,
    /// Why the words in the pictures were not looked at, if this computer cannot read them.
    pub cannot_read: Option<String>,
    /// Why there is nothing to see, if the library could not be read.
    pub problem: Option<String>,
    /// All that belong to the choice at the side, the newest first.
    pub all: Vec<Card>,
    pub found: Option<Found>,
    /// Without the others below.
    pub only: bool,
}

pub struct Found {
    pub search: Search,
    pub cards: Vec<Card>,
}

/// Some cards with what stands above them.
pub struct Group {
    pub title: String,
    pub note: Option<String>,
    pub section: Section,
}

impl Shown {
    fn found(&self) -> &[Card] {
        self.found.as_ref().map_or(&[], |found| &found.cards)
    }

    fn below(&self) -> &[Card] {
        match self.only && self.found.is_some() {
            true => &[],
            false => &self.all,
        }
    }

    pub fn len(&self) -> usize {
        self.found().len() + self.below().len()
    }

    pub fn card(&self, place: usize) -> Option<&Card> {
        let found = self.found();
        match place.checked_sub(found.len()) {
            None => found.get(place),
            Some(place) => self.below().get(place),
        }
    }

    /// In the order of their places.
    pub fn cards(&self) -> impl Iterator<Item = &Card> {
        self.found().iter().chain(self.below())
    }

    pub fn is_found(&self, place: usize) -> bool {
        place < self.found().len()
    }

    /// Those that a person can name by a number: what was found, and everything if nobody looks for anything.
    pub fn numbered(&self) -> &[Card] {
        match &self.found {
            Some(found) => &found.cards,
            None => &self.all,
        }
    }

    /// The number on this one, from 1.
    pub fn number(&self, place: usize) -> Option<usize> {
        (place < self.numbered().len()).then_some(place + 1)
    }

    /// Whether the library itself is empty.
    pub fn is_nothing(&self) -> bool {
        let none = |counts: &Counts| counts.pictures + counts.videos + counts.moving == 0;
        self.counts.as_ref().is_some_and(none)
    }

    pub fn groups(&self) -> Vec<Group> {
        let below = self.below();
        let mut groups = Vec::new();
        if let Some(found) = &self.found {
            let words = !found.search.words.is_empty();
            let note = self.cannot_read.clone().filter(|_| words);
            groups.push(Group {
                title: words::found(&found.search, found.cards.len(), note.is_none()),
                section: Section {
                    cards: found.cards.len(),
                    has_note: note.is_some(),
                    ends_with_line: !below.is_empty(),
                },
                note,
            });
        }
        let is_same_day = |one: &Card, other: &Card| one.taken[..3] == other.taken[..3];
        let days = below.chunk_by(is_same_day).map(|cards| Group {
            title: words::day(&cards[0].taken, &self.now),
            note: None,
            section: Section {
                cards: cards.len(),
                ..Section::default()
            },
        });
        groups.extend(days);
        groups
    }
}
