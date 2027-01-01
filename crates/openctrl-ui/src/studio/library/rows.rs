//! Where everything stands in the library, in points from the top. All of it is known beforehand, so with ten thousand pictures
//! only those that can be seen have to be drawn. Knows nothing but numbers.

use crate::thumb;
use std::ops::Range;

/// A small picture with its frame and its words, as the design shows it.
pub const WIDTH: f32 = 196.0;
pub const HEIGHT: f32 = 108.0;
const CARD: f32 = WIDTH + 2.0 * thumb::AROUND;
const CARD_HEIGHT: f32 = HEIGHT + 2.0 * thumb::AROUND + thumb::GAP + 2.0 * thumb::LINE;
/// From one to the next in a row.
pub const BETWEEN: f32 = 22.0;

pub const TITLE: f32 = 24.0;
const BELOW_TITLE: f32 = 10.0;
pub const NOTE: f32 = 20.0;
/// From one section to the next, and from one row to the next.
const APART: f32 = 15.0;
/// The line below what was found, and the room after it.
const LINE: f32 = 1.0;
const AFTER_LINE: f32 = 14.0;
/// Before the first section, and after the last one.
const EDGE: f32 = 16.0;

/// Cards with a title above them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Section {
    pub cards: usize,
    /// A sentence stands below the title.
    pub has_note: bool,
    /// What comes next is about something else.
    pub ends_with_line: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// Of the section with this number, from 0.
    Title(usize),
    Note(usize),
    Line,
    /// These of all cards, counted through all sections from 0.
    Cards(Range<usize>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub top: f32,
    pub height: f32,
    pub part: Part,
}

impl Row {
    fn bottom(&self) -> f32 {
        self.top + self.height
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrow {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Default)]
pub struct Rows {
    rows: Vec<Row>,
    /// Which of the rows hold cards, and which cards.
    with_cards: Vec<(usize, Range<usize>)>,
    cards: usize,
}

/// How many cards fit beside each other. At least one does.
pub fn columns(room: f32) -> usize {
    let fit = ((room + BETWEEN) / (CARD + BETWEEN)).floor();
    fit.max(1.0) as usize
}

impl Rows {
    pub fn new(sections: &[Section], columns: usize) -> Rows {
        let mut all = Rows::default();
        let mut top = EDGE;
        let mut put = |rows: &mut Vec<Row>, height: f32, below: f32, part: Part| {
            rows.push(Row { top, height, part });
            top += height + below;
        };
        for (number, section) in sections.iter().enumerate() {
            let rows = &mut all.rows;
            let is_empty = section.cards == 0;
            let below_title = if is_empty && !section.has_note {
                APART
            } else {
                BELOW_TITLE
            };
            put(rows, TITLE, below_title, Part::Title(number));
            if section.has_note {
                let below = if is_empty { APART } else { BELOW_TITLE };
                put(rows, NOTE, below, Part::Note(number));
            }
            let end = all.cards + section.cards;
            while all.cards < end {
                let row = all.cards..end.min(all.cards + columns.max(1));
                all.cards = row.end;
                all.with_cards.push((rows.len(), row.clone()));
                put(rows, CARD_HEIGHT, APART, Part::Cards(row));
            }
            if section.ends_with_line {
                put(rows, LINE, AFTER_LINE, Part::Line);
            }
        }
        all
    }

    /// Of everything together, with the room at the end.
    pub fn height(&self) -> f32 {
        self.rows.last().map_or(0.0, |row| row.bottom() + EDGE)
    }

    /// All that lies between these two heights, also if only a part of it does.
    pub fn between(&self, from: f32, to: f32) -> &[Row] {
        let first = self.rows.partition_point(|row| row.bottom() <= from);
        let end = self.rows.partition_point(|row| row.top < to);
        self.rows.get(first..end).unwrap_or_default()
    }

    /// The row in which this card stands.
    pub fn of(&self, card: usize) -> Option<&Row> {
        let (row, _) = self.with_cards.get(self.place_of(card))?;
        self.rows.get(*row)
    }

    /// Among the rows with cards.
    fn place_of(&self, card: usize) -> usize {
        self.with_cards
            .partition_point(|(_, cards)| cards.end <= card)
    }

    /// The card that an arrow key leads to. At an end it is the same one.
    pub fn next(&self, card: usize, arrow: Arrow) -> usize {
        let last = self.cards.saturating_sub(1);
        let card = card.min(last);
        let place = self.place_of(card);
        let other = match arrow {
            Arrow::Left => return card.saturating_sub(1),
            Arrow::Right => return (card + 1).min(last),
            Arrow::Up => place.checked_sub(1),
            Arrow::Down => Some(place + 1),
        };
        let row = |place: usize| self.with_cards.get(place).map(|(_, cards)| cards);
        match (row(place), other.and_then(row)) {
            (Some(own), Some(other)) => (other.start + card - own.start).min(other.end - 1),
            _ => card,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(cards: usize) -> Section {
        Section {
            cards,
            ..Section::default()
        }
    }

    /// Three that were found, then today and yesterday.
    fn as_designed() -> Rows {
        let found = Section {
            ends_with_line: true,
            ..section(3)
        };
        Rows::new(&[found, section(3), section(7)], 5)
    }

    #[test]
    fn everything_stands_where_the_design_has_it() {
        assert_eq!(columns(1440.0 - 232.0 - 60.0), 5);
        assert_eq!(columns(900.0 - 232.0 - 60.0), 2);
        assert_eq!(columns(10.0), 1);
        let rows = as_designed();
        let tops: Vec<_> = rows.rows.iter().map(|row| (row.top, &row.part)).collect();
        assert_eq!(
            tops,
            [
                (16.0, &Part::Title(0)),
                (50.0, &Part::Cards(0..3)),
                (218.0, &Part::Line),
                (233.0, &Part::Title(1)),
                (267.0, &Part::Cards(3..6)),
                (435.0, &Part::Title(2)),
                (469.0, &Part::Cards(6..11)),
                (637.0, &Part::Cards(11..13)),
            ]
        );
        assert_eq!(rows.height(), 637.0 + CARD_HEIGHT + EDGE);
    }

    #[test]
    fn a_title_without_cards_has_its_sentence() {
        let nothing = Section {
            has_note: true,
            ends_with_line: true,
            ..section(0)
        };
        let rows = Rows::new(&[nothing, section(1)], 5);
        let parts: Vec<_> = rows.rows.iter().map(|row| row.part.clone()).collect();
        assert_eq!(
            parts,
            [
                Part::Title(0),
                Part::Note(0),
                Part::Line,
                Part::Title(1),
                Part::Cards(0..1)
            ]
        );
        assert_eq!(Rows::new(&[], 5).height(), 0.0);
        assert!(Rows::new(&[], 5).between(0.0, 900.0).is_empty());
    }

    #[test]
    fn only_what_can_be_seen_is_between_two_heights() {
        let days = vec![section(20); 500];
        let rows = Rows::new(&days, 5);
        for from in [0.0, 1_000.0, 200_000.0, rows.height() - 848.0] {
            let seen = rows.between(from, from + 848.0);
            assert!((4..=9).contains(&seen.len()), "{from}: {}", seen.len());
            assert!(seen[0].bottom() > from);
            assert!(seen[seen.len() - 1].top < from + 848.0);
        }
        assert!(rows.between(rows.height(), rows.height() + 10.0).is_empty());
        assert!(rows.between(500.0, 100.0).is_empty());
    }

    #[test]
    fn the_arrows_go_from_one_to_the_next() {
        let rows = as_designed();
        let goes = |card, arrow| rows.next(card, arrow);
        assert_eq!(goes(0, Arrow::Left), 0);
        assert_eq!(goes(2, Arrow::Right), 3, "into the next section");
        assert_eq!(goes(12, Arrow::Right), 12);
        assert_eq!(goes(1, Arrow::Up), 1);
        assert_eq!(goes(1, Arrow::Down), 4);
        assert_eq!(goes(10, Arrow::Up), 5, "the shorter row ends before");
        assert_eq!(goes(9, Arrow::Down), 12);
        assert_eq!(goes(12, Arrow::Down), 12);
        assert_eq!(goes(99, Arrow::Left), 11, "one that is gone");
        assert_eq!(Rows::new(&[], 5).next(0, Arrow::Down), 0);
        assert_eq!(rows.of(12).unwrap().top, 637.0);
        assert!(rows.of(13).is_none());
    }
}
