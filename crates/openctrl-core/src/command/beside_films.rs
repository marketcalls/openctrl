//! Recordings of the screen came last of all commands. Nothing that had a meaning before them has another one now.

use super::beside_pictures::{WITH_SENTENCES, apps, sentences};
use super::*;
use crate::film::{Record, Then, What, With};
use crate::wish::Wish;

/// Those about pictures, which may say "record" and "video", too.
const ABOUT_PICTURES: [&str; 5] = [
    include_str!("../taking/read/tests.rs"),
    include_str!("../album/said.rs"),
    include_str!("../album/tests.rs"),
    include_str!("../preset.rs"),
    include_str!("../indian/taking.rs"),
];

const ABOUT_RECORDINGS: [&str; 3] = [
    include_str!("../film/said/tests/starting.rs"),
    include_str!("../film/said/tests/odd.rs"),
    include_str!("../film/said/tests/indian.rs"),
];

#[test]
fn every_command_from_before_means_the_same() {
    let apps = apps();
    let mut known = 0;
    for file in WITH_SENTENCES.into_iter().chain(ABOUT_PICTURES) {
        for sentence in sentences(file) {
            let before = without_recordings(&sentence, &apps);
            if before != Meaning::Unknown {
                known += 1;
                assert_eq!(understand(&sentence, &apps), before, "{sentence}");
            }
        }
    }
    assert!(known > 1_500, "only {known} sentences were found");
}

#[test]
fn each_way_to_say_it_begins_a_recording() {
    let mut known = 0;
    for sentence in ABOUT_RECORDINGS.into_iter().flat_map(sentences) {
        if let Some(record) = film::read(&sentence) {
            known += 1;
            let meaning = understand(&sentence, &apps());
            assert_eq!(meaning, Meaning::Record(record), "{sentence}");
        }
    }
    assert!(known > 100, "only {known} sentences were found");
}

#[test]
fn an_app_with_this_very_name_still_opens() {
    let recording = App {
        name: "Recording".into(),
        path: "/Applications/Recording.app".into(),
    };
    let meaning = understand("start recording", std::slice::from_ref(&recording));
    assert_eq!(meaning, Meaning::Open(recording.clone()));
    let meaning = understand("record this window", &[recording]);
    assert_eq!(meaning, Meaning::Record(Record::of(What::Front)));
}

#[test]
fn a_recording_begins_in_the_language_of_the_person() {
    let wish = Wish::spoken(
        "என் குரலுடன் இந்த window-ஐ record பண்ணு",
        Some("Record this window with my voice and open it."),
    );
    let record = Record {
        with: With {
            my_voice: true,
            ..With::default()
        },
        then: Then::Edit,
        ..Record::of(What::Front)
    };
    assert_eq!(meant(&wish, &apps()), Meaning::Record(record));
}

/// Nothing of this begins one. A name such as "my lesson video" is for the presets, and the engine knows those.
#[test]
fn what_only_sounds_like_it_begins_nothing() {
    for said in [
        "record my lesson video",
        "record this song",
        "stop recording",
        "do not record the screen",
        "show me the last recording",
        "record this window and send it to Mara",
    ] {
        let meaning = understand(said, &apps());
        assert!(!matches!(meaning, Meaning::Record(_)), "{said}");
    }
}
