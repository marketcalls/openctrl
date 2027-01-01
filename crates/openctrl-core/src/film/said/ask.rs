//! For a wish that has to be thought about: what an AI gets, and what may come back. It answers in the same plain English that a
//! person speaks, so its orders go the same way.
//!
//! It gets the words of the person and how long the video is, and never anything out of it: no picture, no sound, no name of an app.

use super::{Seen, understand};
use crate::editor::said::ask::{MOST_ORDERS, NOT_UNDERSTOOD, clean, clean_wish, without_bullet};
use crate::film::{Cut, Order, Said};

/// Each line is understood as it stands here. A test makes sure of that.
pub(super) const EXAMPLES: [&str; 23] = [
    "cut out from 0:12 to 0:18",
    "cut out the last ten seconds",
    "cut off everything before 0:05",
    "cut off everything after 1:20",
    "keep only from 0:30 to 0:45",
    "start at marker 2",
    "my voice to 150 percent",
    "my voice a little louder",
    "the computer to 40 percent",
    "mute my voice",
    "mute the computer",
    "no sound at all",
    "without the camera",
    "the camera small, bottom left",
    "the camera round",
    "without the pointer",
    "hide the top right corner from 0:05 to 0:20",
    "hide \"Price\"",
    "hide everything private",
    "go to 0:30",
    "play from 0:12 to 0:18",
    "choose from 0:12 to 0:18",
    "this moment as a picture",
];

const NOT_POSSIBLE: &str = "I cannot do that with the video. Say it in smaller steps, such as \u{201c}cut out from 0:12 to 0:18\u{201d}.";
const ONLY_YOU: &str =
    "Only you decide what happens with the video and what can be seen again. Say that yourself.";
const NO_ORDER: &str = "I cannot do that with a video.";
/// An AI sees no more of the cuts than this.
const MOST_CUTS: usize = 200;

/// What an AI is asked. The words of the person must be masked already, like everything that leaves the computer.
pub fn request(text: &str, seen: &Seen) -> String {
    let mut all = String::from(
        "A person cuts a video and has said what they want. Answer with orders for the program, one in each line, in the plain \
         English of these examples. Write nothing else.\n\n",
    );
    all.push_str(&EXAMPLES.join("\n"));
    all.push_str(
        "\n\nRules:\n\
         - Times are those of the recording as the timeline shows them, such as 1:20. What was cut out does not move them.\n\
         - You do not see or hear the video. If the wish needs that, answer only: nothing\n\
         - Use as few orders as the wish needs.\n\
         - Never save, copy, insert, close, undo, bring back what was cut out or show what is hidden. The person does that.\n\
         - If these orders cannot do it, or if it is not about the video, answer only: nothing\n",
    );
    all.push_str(&format!(
        "\nThe recording is {} long, and the person is at {}.\n",
        seen.length, seen.here
    ));
    all.push_str(&format!(
        "Places that they marked: {}. Hidden areas: {}.\n",
        seen.marks, seen.hidden
    ));
    if !seen.cuts.is_empty() {
        all.push_str(&cuts(&seen.cuts));
    }
    if seen.is_chosen {
        all.push_str("They have chosen a part, which is called \"this part\".\n");
    }
    all.push_str(&format!("\nThe person said: \"{}\"\n", clean_wish(text)));
    all
}

/// "1. 0:12 to 0:18", and whether it was brought back.
fn cuts(all: &[Cut]) -> String {
    let mut text = String::from("What was cut out so far, by its number:\n");
    for (place, cut) in all.iter().take(MOST_CUTS).enumerate() {
        let back = if cut.is_out() { "" } else { ", brought back" };
        let (from, to) = (cut.part.from, cut.part.to);
        text.push_str(&format!("{}. {from} to {to}{back}\n", place + 1));
    }
    text
}

/// The orders in an answer. Nothing of it counts if one line is no order, because half of an explanation is none. Then the error names
/// that line and the reason.
pub fn answer(text: &str, seen: &Seen) -> Result<Vec<Order>, String> {
    let lines = text.lines().map(without_bullet);
    let lines: Vec<_> = lines.filter(|line| !line.is_empty()).collect();
    if lines.is_empty() || lines.len() > MOST_ORDERS {
        return Err(NOT_UNDERSTOOD.into());
    }
    let is_nothing = |line: &str| line.trim_end_matches('.').eq_ignore_ascii_case("nothing");
    if lines.iter().any(|line| is_nothing(line)) {
        return Err(NOT_POSSIBLE.into());
    }
    let mut all = Vec::new();
    for line in lines {
        let not = |why: &str| {
            let line = clean(line);
            format!("I changed nothing. The AI wanted \u{201c}{line}\u{201d}. {why}")
        };
        let Said::Orders(orders) = understand(line, seen) else {
            return Err(not(NO_ORDER));
        };
        if orders.iter().any(is_for_the_person) {
            return Err(not(ONLY_YOU));
        }
        all.extend(orders);
    }
    Ok(all)
}

fn is_for_the_person(order: &Order) -> bool {
    matches!(
        order,
        Order::Use(_)
            | Order::BringBack(_)
            | Order::ShowAgain(_)
            | Order::Undo(_)
            | Order::Redo(_)
            | Order::Original
    )
}
