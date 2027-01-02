//! Whole sentences, as people say them and as they arrive from a model for speech.

mod asking;
mod cutting;
mod indian;
mod kept;
mod odd;
mod starting;

use super::*;
use crate::film::{Back, Moment, Stretch};

/// A video of 48 seconds with two marked places and one hidden area.
fn seen() -> Seen {
    Seen {
        length: Millis(48_000),
        here: Millis(21_000),
        plays: false,
        is_chosen: false,
        marks: 2,
        hidden: 1,
        cuts: Vec::new(),
        can_redo: false,
    }
}

const START: Moment = Moment::AfterStart(Millis(0));
const END: Moment = Moment::BeforeEnd(Millis(0));

fn at(seconds: u64) -> Moment {
    Moment::At(Millis::of_seconds(seconds))
}

fn from_to(from: u64, to: u64) -> Stretch {
    Stretch::Between(at(from), at(to))
}

fn says(text: &str, expected: &[Order]) {
    let said = understand(text, &seen());
    assert_eq!(said, Said::Orders(expected.to_vec()), "{text}");
}

fn all(pairs: &[(&str, &[Order])]) {
    for (text, expected) in pairs {
        says(text, expected);
    }
}
