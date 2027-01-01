//! Nothing that somebody says may end the app or keep it busy.

use super::*;
use std::time::{Duration, Instant};

const ODD: [&str; 22] = [
    "",
    " ",
    "...",
    "\u{201c}",
    "''",
    "\"\"",
    "\n\n",
    "?!",
    "0",
    "-5",
    "number 0",
    "number 99999999999999999999",
    "\u{0}",
    "\u{200d}",
    "ß",
    "İ",
    "\u{1f600}",
    "write \u{1f600}",
    "make it 1e39 points wide",
    "crop to 0 by 0",
    "width NaN",
    "turn it by infinity degrees",
];

#[test]
fn odd_input_is_read_without_harm() {
    for text in ODD {
        for seen in [fresh(), chosen(), with_part()] {
            let _ = understand(text, &seen);
            let _ = super::super::ask::answer(text, text, &seen);
        }
    }
    for text in ["", " ", "...", "?!", "\n\n"] {
        assert_eq!(understand(text, &chosen()), Said::NotForTheEditor);
    }
}

/// A number that was heard wrong does not become an order.
#[test]
fn impossible_numbers_are_no_orders() {
    for text in [
        "number 0",
        "crop to 0 by 0",
        "make it 1e39 points wide",
        "undo 0 times",
        "make the picture 0 pixels wide",
        "make it 200 percent smaller",
        "zoom to 0 percent",
        "zoom to minus 50 percent",
        "undo the last 5000 things",
        "save it as",
        "make the picture minus 800 wide",
    ] {
        for seen in [fresh(), chosen()] {
            let said = understand(text, &seen);
            assert!(!matches!(said, Said::Orders(_)), "{text}: {said:?}");
        }
    }
}

/// Words that the editor knows, thrown together. The same ones every time.
#[test]
fn any_row_of_words_ends_quickly() {
    const WORDS: &str = "put draw a the red arrow on save and then write click here next to it in white with shadow edge thick \
        little bigger hide from between below everything number two , . ' make move copy not that says circle around of at left \
        top corner percent 50 until is as style use my crop cut off strip spotlight border पर लगाओ ko karo போடு ஒரு";
    let known: Vec<_> = WORDS.split_whitespace().collect();
    let mut dice = 7_u32;
    let mut next = |below: usize| {
        dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (dice >> 8) as usize % below
    };
    let begin = Instant::now();
    for length in 0..600 {
        let words: Vec<_> = (0..length % 40).map(|_| known[next(known.len())]).collect();
        for seen in [fresh(), chosen(), with_part()] {
            let _ = understand(&words.join(" "), &seen);
        }
    }
    // Far more than it takes, because a busy computer is no fault of this.
    assert!(begin.elapsed() < Duration::from_secs(120));
}

/// Somebody reads a whole page to it.
#[test]
fn a_very_long_text_is_no_problem() {
    let begin = Instant::now();
    for text in [
        "put an arrow on save and ".repeat(2_000),
        "write hello and copy it ".repeat(30),
        "a ".repeat(100_000),
        "'".repeat(10_000),
        "make it red, ".repeat(70),
    ] {
        for seen in [fresh(), chosen()] {
            let _ = understand(&text, &seen);
        }
    }
    assert!(begin.elapsed() < Duration::from_secs(120));
}
