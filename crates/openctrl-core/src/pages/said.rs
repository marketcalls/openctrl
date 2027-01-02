//! Tests that openctrl understands every sentence in the tables about pictures and videos, each in the place where the page says it: on
//! the screen that gets darker, in an editor, in the library or while it records.

use super::page;
use crate::command::{Meaning, understand};
use crate::film::{self, Millis};
use crate::preset::{Presets, Way, What};
use crate::taking::choose;
use crate::{album, editor, preset, taking};

/// Above the cells of a table that hold what one says.
const SAID: [&str; 4] = ["You say", "You add", "Hindi", "Tamil"];

fn cells(row: &str) -> impl Iterator<Item = &str> {
    row.trim_matches('|').split('|').map(str::trim)
}

/// Each sentence with the heading above its table.
fn sentences(text: &str) -> Vec<(String, String)> {
    let mut heading = "";
    let mut table: Option<Vec<bool>> = None;
    let mut all = Vec::new();
    for line in text.lines() {
        if let Some(words) = line.strip_prefix('#') {
            heading = words.trim_start_matches('#').trim();
        }
        if !line.starts_with('|') {
            table = None;
            continue;
        }
        let is_said =
            table.get_or_insert_with(|| cells(line).map(|it| SAID.contains(&it)).collect());
        let said = cells(line).zip(is_said).filter(|(_, is_said)| **is_said);
        let quoted = said.flat_map(|(cell, _)| cell.split('"').skip(1).step_by(2));
        all.extend(quoted.map(|it| (heading.to_owned(), it.to_owned())));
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
        "Take a picture" | "To take one" => takes(text),
        "Choose an area" | "On the darker screen" => choose::read(text).is_some(),
        "Put something on it" | "Change it" | "Change the whole picture" | "In the editor" => {
            edits(text)
        }
        "Find it again" | "In the library" => finds(text) || edits(text),
        "Ways with a name" => preset::read(text, &presets()).is_some(),
        "Start a recording" | "To begin a recording" => records(text),
        "While it records" | "While a recording runs" => {
            film::during(text).is_some() || film::ends_and(text).is_some()
        }
        "Go somewhere"
        | "Cut something out, and bring it back"
        | "Sound, camera and pointer"
        | "To cut a video" => cuts(text),
        "Save it and give it to somebody" => cuts(text) || sends(text),
        "In Hindi and Tamil" => records(text) || cuts(text),
        "Use it" => edits(text) || sends(text),
        _ => panic!("{heading:?} has a table with sentences that nobody tries"),
    }
}

fn check(text: &str, hides: fn(&str) -> bool) {
    let all = sentences(text);
    assert!(all.len() > 80, "{}", all.len());
    let wrong = all.into_iter().filter(|(heading, text)| {
        !match heading.as_str() {
            // Both pages of the guide have this part.
            "Hide something" => hides(text),
            heading => is_understood(heading, text),
        }
    });
    let wrong: Vec<_> = wrong.collect();
    assert_eq!(wrong, []);
}

#[test]
fn every_sentence_about_pictures_is_understood_where_the_page_says_it() {
    check(&page("guide/pictures.md"), edits);
}

#[test]
fn every_sentence_about_videos_is_understood_where_the_page_says_it() {
    check(&page("guide/videos.md"), cuts);
}

#[test]
fn every_sentence_about_both_in_the_list_of_commands_is_understood() {
    let text = page("reference/commands.md");
    let (_, text) = text.split_once("\n## Pictures\n").unwrap();
    let (text, _) = text.split_once("\n## Windows and displays\n").unwrap();
    check(text, edits);
}
