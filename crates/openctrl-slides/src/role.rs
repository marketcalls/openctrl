//! What a text on a slide is, and how it looks because of that. The numbers come from [`look`].

use crate::measure::Face;
use openctrl_core::slides::look::{self, Letters, others};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    FirstTitle,
    FirstUnder,
    Title,
    Under,
    Points,
    /// Beside a picture, without dashes.
    Text,
    ColumnHead,
    ColumnPoints,
    Number,
    About,
    TableHead,
    Cell,
    /// Of the presentation, at the bottom.
    Name,
    SlideNumber,
}

/// Which color of the look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Text,
    Quiet,
    Strong,
    OnStrong,
}

/// Where a text stands in a box that is higher than it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Top,
    Middle,
    Bottom,
}

impl Role {
    /// The letters, and the room between two paragraphs. `step` says how many times larger or smaller than usual.
    pub fn letters(self, stands_higher: bool, step: i32) -> (Letters, f32) {
        let (latin, other) = match self {
            Role::FirstTitle => (look::FIRST_TITLE, others::FIRST_TITLE),
            Role::FirstUnder => (look::FIRST_UNDER, others::FIRST_UNDER),
            Role::Title => (look::TITLE, others::TITLE),
            Role::Number => (look::NUMBER, others::NUMBER),
            Role::TableHead | Role::Cell => (look::CELL, others::CELL),
            Role::Name | Role::SlideNumber => (look::FOOT, others::FOOT),
            Role::Under
            | Role::Points
            | Role::Text
            | Role::ColumnHead
            | Role::ColumnPoints
            | Role::About => (look::TEXT, others::TEXT),
        };
        let between = match self {
            Role::Points | Role::Text if stands_higher => others::BETWEEN_POINTS,
            Role::Points | Role::Text => look::BETWEEN_POINTS,
            Role::ColumnPoints => look::BETWEEN_POINTS_IN_COLUMNS,
            _ => 0.0,
        };
        let usual = if stands_higher { other } else { latin };
        let letters = resized(usual, step);
        (letters, between * letters.size / usual.size)
    }

    pub fn face(self) -> Face {
        Face {
            is_of_titles: matches!(self, Role::FirstTitle | Role::Title | Role::Number),
            is_bold: matches!(self, Role::ColumnHead | Role::TableHead),
        }
    }

    pub fn ink(self) -> Ink {
        match self {
            Role::FirstTitle | Role::FirstUnder => Ink::OnStrong,
            Role::ColumnHead | Role::Number | Role::TableHead => Ink::Strong,
            Role::Under | Role::Name | Role::SlideNumber => Ink::Quiet,
            Role::Title
            | Role::Points
            | Role::Text
            | Role::ColumnPoints
            | Role::About
            | Role::Cell => Ink::Text,
        }
    }

    pub fn anchor(self) -> Anchor {
        match self {
            Role::Points | Role::Text => Anchor::Middle,
            Role::FirstUnder
            | Role::ColumnHead
            | Role::Number
            | Role::About
            | Role::Name
            | Role::SlideNumber => Anchor::Bottom,
            _ => Anchor::Top,
        }
    }

    /// How far the text stands behind the beginning of its box, because a dash comes before it.
    pub fn indent(self) -> f32 {
        match self {
            Role::Points => look::DASH_WIDTH + look::BEHIND_DASH,
            _ => 0.0,
        }
    }
}

/// Whole points for the letters, because that is what people see in the app. So the line grows or shrinks as much as they really do.
fn resized(letters: Letters, step: i32) -> Letters {
    if step == 0 {
        return letters;
    }
    let points = letters.size * look::POINTS * look::STEP.powi(step);
    let size = points.round().max(1.0) / look::POINTS;
    Letters {
        size,
        line: letters.line * size / letters.size,
        spacing: letters.spacing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_smaller_text_keeps_its_proportions() {
        for role in [Role::Title, Role::Points, Role::Cell, Role::FirstTitle] {
            for stands_higher in [false, true] {
                let (usual, between) = role.letters(stands_higher, 0);
                let mut last = usual.size;
                for step in (-6..0).rev() {
                    let (letters, closer) = role.letters(stands_higher, step);
                    assert!(letters.size < last, "{role:?} {step}");
                    last = letters.size;
                    let points = letters.size * look::POINTS;
                    assert!((points - points.round()).abs() < 0.001, "{points}");
                    let share = letters.line / letters.size;
                    assert!((share - usual.line / usual.size).abs() < 0.001);
                    assert!(closer <= between);
                }
                assert!(role.letters(stands_higher, 1).0.size > usual.size);
            }
        }
    }
}
