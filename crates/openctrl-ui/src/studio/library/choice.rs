//! Which pictures are chosen. Mouse, keyboard and voice all choose here.

use super::shown::Shown;
use crate::studio::Card;
use openctrl_core::album::Id;
use std::collections::HashSet;

#[derive(Default)]
pub struct Choice {
    ids: HashSet<Id>,
    /// Where the keyboard is, as a place in [`Shown`]. It stays when a picture is deleted, so that the next one is not far.
    at: Option<usize>,
    /// Where a row of them begins that Shift makes longer or shorter.
    from: usize,
}

impl Choice {
    pub fn at(&self) -> Option<usize> {
        self.at
    }

    pub fn has(&self, id: &Id) -> bool {
        self.ids.contains(id)
    }

    pub fn is_nothing(&self) -> bool {
        self.ids.is_empty()
    }

    /// In the order in which they are shown, and each only once.
    pub fn cards(&self, shown: &Shown) -> Vec<Card> {
        let mut left = self.ids.clone();
        let chosen = shown.cards().filter(|card| left.remove(&card.id));
        chosen.cloned().collect()
    }

    pub fn let_go(&mut self) {
        self.ids.clear();
    }

    pub fn only(&mut self, place: usize, shown: &Shown) {
        self.ids.clear();
        self.ids
            .extend(shown.card(place).map(|card| card.id.clone()));
        (self.at, self.from) = (Some(place), place);
    }

    /// One more, or one less.
    pub fn change(&mut self, place: usize, shown: &Shown) {
        let Some(card) = shown.card(place) else {
            return;
        };
        if !self.ids.remove(&card.id) {
            self.ids.insert(card.id.clone());
        }
        (self.at, self.from) = (Some(place), place);
    }

    /// All from the last one that was chosen alone up to this one.
    pub fn up_to(&mut self, place: usize, shown: &Shown) {
        let (first, last) = (self.from.min(place), self.from.max(place));
        let row = shown.cards().skip(first).take(last - first + 1);
        self.ids = row.map(|card| card.id.clone()).collect();
        self.at = Some(place);
    }

    pub fn these(&mut self, ids: impl Iterator<Item = Id>, shown: &Shown) {
        self.ids = ids.collect();
        self.at = shown.cards().position(|card| self.ids.contains(&card.id));
        self.from = self.at.unwrap_or_default();
    }

    /// The library was looked at again, and some may be gone or stand elsewhere.
    pub fn follow(&mut self, shown: &Shown) {
        let there: HashSet<&Id> = shown.cards().map(|card| &card.id).collect();
        self.ids.retain(|id| there.contains(id));
        if self.ids.len() == 1 {
            self.at = shown.cards().position(|card| self.ids.contains(&card.id));
        }
        let last = shown.len().checked_sub(1);
        self.at = self.at.zip(last).map(|(at, last)| at.min(last));
        self.from = self.from.min(last.unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::library::shown::Found;
    use openctrl_core::album::{Kind, Search};

    /// So many, and the first `found` of them were found, so they stand there twice.
    fn shown(count: usize, found: usize) -> Shown {
        let card = |number: usize| Card {
            id: Id::read(&format!("20270101-104207-{number}")).unwrap(),
            kind: Kind::Picture,
            name: format!("Picture {number}"),
            app: "Browser".into(),
            taken: [2027, 1, 1, 10, 42, 7],
            own_words: Vec::new(),
            seconds: 0.0,
            is_saved: false,
            has_marks: true,
        };
        let found = Found {
            search: Search::default(),
            cards: (1..=found).map(card).collect(),
        };
        Shown {
            all: (1..=count).map(card).collect(),
            found: (!found.cards.is_empty()).then_some(found),
            ..Shown::default()
        }
    }

    fn names(choice: &Choice, shown: &Shown) -> Vec<String> {
        let cards = choice.cards(shown).into_iter();
        cards
            .map(|card| card.name.trim_start_matches("Picture ").into())
            .collect()
    }

    #[test]
    fn shift_chooses_a_row_of_them() {
        let (shown, mut choice) = (shown(9, 0), Choice::default());
        choice.only(3, &shown);
        choice.up_to(5, &shown);
        assert_eq!(names(&choice, &shown), ["4", "5", "6"]);
        choice.up_to(2, &shown);
        assert_eq!(names(&choice, &shown), ["3", "4"]);
        choice.change(8, &shown);
        choice.change(2, &shown);
        assert_eq!(names(&choice, &shown), ["4", "9"]);
        assert_eq!(choice.at(), Some(2));
    }

    #[test]
    fn one_that_stands_there_twice_is_chosen_once() {
        let (shown, mut choice) = (shown(3, 2), Choice::default());
        assert_eq!(shown.len(), 5);
        choice.up_to(4, &shown);
        assert_eq!(names(&choice, &shown), ["1", "2", "3"]);
        assert_eq!(shown.numbered().len(), 2, "only those have numbers");
        assert_eq!((shown.number(1), shown.number(2)), (Some(2), None));
    }

    #[test]
    fn what_is_gone_is_not_chosen_any_more() {
        let (before, mut choice) = (shown(5, 0), Choice::default());
        choice.only(4, &before);
        let after = shown(4, 0);
        choice.follow(&after);
        assert!(choice.is_nothing());
        assert_eq!(choice.at(), Some(3), "the arrows go on from there");
        choice.follow(&shown(0, 0));
        assert_eq!(choice.at(), None);
        choice.only(7, &after);
        assert!(choice.cards(&after).is_empty());
    }
}
