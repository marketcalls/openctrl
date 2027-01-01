//! Tests that openctrl understands every sentence in the tables of the guide about pictures and videos, each in the place where the
//! page says it: on the screen that gets darker, in an editor, in the library or while it records.

use super::page;
use crate::command::{Meaning, understand};
use crate::film::{self, Millis};
use crate::preset::{Presets, Way, What};
use crate::taking::choose;
use crate::{album, editor, preset, taking};

const LANGUAGES: &str = "| Hindi | Tamil |";

/// What is between the quotes in the cells of a row that hold what one says.
fn quoted(row: &str, cells: usize) -> Vec<String> {
    let cells = row.trim_matches('|').split('|').take(cells);
    let said = cells.flat_map(|cell| cell.split('"').skip(1).step_by(2));
    said.map(ToOwned::to_owned).collect()
}

/// Each sentence with the heading above its table.
fn sentences(text: &str) -> Vec<(String, String)> {
    let mut heading = "";
    let mut cells = None;
    let mut all = Vec::new();
    for line in text.lines() {
        if let Some(words) = line.strip_prefix('#') {
            heading = words.trim_start_matches('#').trim();
        }
        cells = match cells {
            _ if !line.starts_with('|') => None,
            Some(cells) => Some(cells),
            None if line.starts_with("| You ") => Some(1),
            None if line.starts_with(LANGUAGES) => Some(2),
            None => Some(0),
        };
        let said = quoted(line, cells.unwrap_or(0));
        all.extend(said.into_iter().map(|it| (heading.to_owned(), it)));
    }
    all
}

fn presets() -> Presets {
    let mut presets = Presets::default();
    for (name, what) in [
        ("report picture", What::Window),
        ("lesson video", What::VideoOfWindow),
    ] {
        let way = Way {
            what,
            ..Way::default()
        };
        presets.keep(name, way).unwrap();
    }
    presets
}

fn takes(text: &str) -> bool {
    // "Take a picture of this window. Put a red arrow on Save."
    let goes_on = || taking::read_with_more(text).is_some();
    matches!(understand(text, &[]), Meaning::Take(_)) || goes_on()
}

fn records(text: &str) -> bool {
    let preset = || matches!(preset::read(text, &presets()), Some(preset::Said::Take(_)));
    matches!(understand(text, &[]), Meaning::Record(_)) || preset()
}

/// Five marks, and one of them is chosen.
fn edits(text: &str) -> bool {
    let seen = editor::Seen {
        marks: 5,
        is_chosen: true,
        styles: vec!["red".into()],
        ..editor::Seen::default()
    };
    matches!(editor::understand(text, &seen), editor::Said::Orders(_))
}

fn cuts(text: &str) -> bool {
    let seen = film::Seen {
        length: Millis::of_seconds(48),
        here: Millis::of_seconds(21),
        marks: 2,
        hidden: 2,
        ..film::Seen::default()
    };
    matches!(film::understand(text, &seen), film::Said::Orders(_))
}

fn sends(text: &str) -> bool {
    editor::sends(text).is_some()
}

fn finds(text: &str) -> bool {
    album::read(text).is_some()
}

fn is_understood(heading: &str, text: &str) -> bool {
    match heading {
        "Take a picture" => takes(text),
        "Choose an area" => choose::read(text).is_some(),
        "Put something on it" | "Change it" | "Change the whole picture" => edits(text),
        "Find it again" => finds(text) || edits(text),
        "Ways with a name" => preset::read(text, &presets()).is_some(),
        "Start a recording" => records(text),
        "While it records" => film::during(text).is_some(),
        "Go somewhere" | "Cut something out, and bring it back" | "Sound, camera and pointer" => {
            cuts(text)
        }
        "Save it and give it to somebody" => cuts(text) || sends(text),
        "In Hindi and Tamil" => records(text) || cuts(text),
        "Use it" => edits(text) || sends(text),
        _ => panic!("{heading:?} has a table with sentences that nobody tries"),
    }
}

fn check(name: &str, hides: fn(&str) -> bool) {
    let all = sentences(&page(name));
    assert!(all.len() > 80, "{}", all.len());
    let wrong = all.into_iter().filter(|(heading, text)| {
        !match heading.as_str() {
            // Both pages have this part.
            "Hide something" => hides(text),
            heading => is_understood(heading, text),
        }
    });
    let wrong: Vec<_> = wrong.collect();
    assert_eq!(wrong, []);
}

#[test]
fn every_sentence_about_pictures_is_understood_where_the_page_says_it() {
    check("guide/pictures.md", edits);
}

#[test]
fn every_sentence_about_videos_is_understood_where_the_page_says_it() {
    check("guide/videos.md", cuts);
}
