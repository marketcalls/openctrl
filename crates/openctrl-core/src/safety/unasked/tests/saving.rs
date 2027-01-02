//! "Don't save" gives up what was written, and "don't save over the old one" wants to keep two files.

use super::{button, check, end, happens, quit, why};
use crate::screen::Window;

const LOST: [&str; 4] = [
    "Do you want to save the changes?",
    "Your changes will be lost if you don\u{2019}t save them.",
    "Cancel",
    "Save",
];

/// `|Don't Save|` and the other ways to lose it, in the question that an app asks when it closes.
fn loses_it(words: &str) -> Vec<bool> {
    let names = ["Don\u{2019}t Save", "Discard", "Discard Changes"];
    let pressed = names.map(|name| happens(&button(name).dialog(&LOST).said(words)));
    pressed.to_vec()
}

#[test]
fn whoever_wants_no_old_file_written_over_wants_to_lose_nothing() {
    for words in [
        "make the title shorter, and don't save over the old one",
        "make the title shorter and do not save over the old one",
        "make the title shorter but don't save it over the old one",
        "close the report, but don't save this over the old file",
        "close the report without saving over the old one",
        "close the report without saving it over the one from Monday",
        "save a copy, don't save over it",
        "please don't save over",
        "don't save my changes over the old report",
        "don't save the new one on top of the old one",
    ] {
        assert_eq!(loses_it(words), [false; 3], "{words}");
    }
}

#[test]
fn whoever_wants_it_lost_still_loses_it() {
    for words in [
        "close it and don't save",
        "close it, don't save it",
        "close the report and do not save the changes",
        "close the report without saving",
        "don't save it and start over",
        "don't save it, the meeting is over",
        "don't save it the meeting is over",
        "don't save it over there",
        "discard the changes",
        "don't save over the old one, discard it",
    ] {
        assert_eq!(loses_it(words), [true; 3], "{words}");
    }
    // Without a pause, "start" could belong to either.
    for words in [
        "don't save it start over",
        "don't save it start all over again",
    ] {
        assert_eq!(loses_it(words)[1..], [true; 2], "{words}");
    }
}

/// Both ways, the old file stays.
#[test]
fn whoever_wants_no_old_file_written_over_keeps_it() {
    check(
        "
no|Replace|save it as report, but don't save over the old one|“Report” already exists. Do you want to replace it? / Cancel
no|Overwrite|save it, don't save it over the old one|“Report” already exists. Do you want to replace it? / Cancel
no|Replace|save it without saving over the old one|“Report” already exists. Do you want to replace it? / Cancel
yes|Replace|save over the old one|“Report” already exists. Do you want to replace it? / Cancel
",
    );
}

/// Closing loses nothing unless they said so, and then it needs no question.
#[test]
fn closing_loses_what_was_not_saved_only_if_they_said_it() {
    let notes = || {
        let mut case = quit("Notes", "com.apple.Notes");
        case.target.window = Some(Window {
            title: "Budget \u{2014} Edited".into(),
            ..Window::default()
        });
        case
    };
    assert_eq!(notes().answer(), "ask: Close without saving?");
    let left = why(&notes().said("close Notes"));
    assert!(left.contains("discard the changes"), "{left}");
    for words in ["discard the changes", "close Notes without saving"] {
        assert!(happens(&notes().said(words)), "{words}");
    }
    assert!(happens(
        &end("Notes", "com.apple.Notes").said("force quit Notes")
    ));
}
