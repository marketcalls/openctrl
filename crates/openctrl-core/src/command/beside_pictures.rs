//! Pictures of the screen came later than all other commands. Nothing that had a meaning before them has another one now, apart from
//! the few sentences that say "take a picture".

use super::*;
use crate::taking::{Then, What};

/// The files whose tests are full of sentences that people say.
pub(super) const WITH_SENTENCES: [&str; 8] = [
    include_str!("../local.rs"),
    include_str!("../touch.rs"),
    include_str!("../command.rs"),
    include_str!("../itself.rs"),
    include_str!("../early.rs"),
    include_str!("../spoken.rs"),
    include_str!("../spoken/site.rs"),
    include_str!("../wish.rs"),
];

pub(super) fn apps() -> Vec<App> {
    let names = "Calculator, Calendar, Mail, Big Mail, Photo Studio, Sound Studio, Text Editor, Notes, Terminal, Chat, \
                 Weather, Camera, Music, Preview, Files, Settings, Screenshot, Photos, Pictures, Browser, Photo, Library";
    let app = |name: &str| App {
        name: name.into(),
        path: format!("/Applications/{name}.app").into(),
    };
    names.split(", ").map(app).collect()
}

/// Everything that stands in quotation marks in the tests of a file, and its parts, because several sentences often share a text. Some
/// files are nothing but tests.
pub(super) fn sentences(file: &str) -> Vec<String> {
    let tests = file.find("mod tests {").map_or(file, |at| &file[at..]);
    let (mut all, mut now) = (Vec::new(), None::<String>);
    let mut signs = tests.chars().peekable();
    while let Some(sign) = signs.next() {
        match (sign, &mut now) {
            // The sign itself as a letter, and not the beginning of a text.
            ('\'', None) if signs.peek() == Some(&'"') => {
                signs.next();
            }
            ('"', None) => now = Some(String::new()),
            ('"', Some(_)) => all.extend(now.take()),
            ('\\', Some(text)) => match signs.next() {
                Some('n') => text.push('\n'),
                Some('\n') => while signs.next_if(|it| it.is_whitespace()).is_some() {},
                other => text.extend(other),
            },
            (sign, Some(text)) => text.push(sign),
            (_, None) => {}
        }
    }
    let parts: Vec<_> = all.iter().flat_map(|it| it.split(", ")).collect();
    let parts: Vec<String> = parts.into_iter().map(str::to_owned).collect();
    all.into_iter().chain(parts).collect()
}

#[test]
fn every_command_from_before_means_the_same() {
    let apps = apps();
    let mut known = 0;
    for sentence in WITH_SENTENCES.into_iter().flat_map(sentences) {
        let before = without_pictures(&sentence, &apps);
        if before == Meaning::Unknown {
            continue;
        }
        known += 1;
        if sentence == "take a picture of the screen" {
            continue;
        }
        assert_eq!(understand(&sentence, &apps), before, "{sentence}");
    }
    assert!(known > 1_000, "only {known} sentences were found");
}

/// The comment of `taking::read` names them, and `taking` tests the other ways to say it.
#[test]
fn only_these_sentences_changed() {
    let apps = apps();
    for (said, what) in [
        ("take a picture of this window", What::Front),
        ("take a picture of the whole screen", What::Screen),
        (
            "take a picture of the mail window",
            What::App("mail".into()),
        ),
    ] {
        let before = without_pictures(said, &apps);
        assert!(matches!(before, Meaning::Do(_)), "{said}");
        assert_eq!(understand(said, &apps), Meaning::Take(Take::of(what)));
    }
}

#[test]
fn pictures_are_taken_in_the_language_of_the_person() {
    for (said, what) in [
        ("Take a picture", What::Front),
        (
            "Can you take a picture of an area, please?",
            What::AreaByHand,
        ),
        ("capture this page from top to bottom", What::LongPage),
        ("पूरी screen की photo लो", What::Screen),
        ("முழு screen-ஐயும் படம் எடு", What::Screen),
    ] {
        assert_eq!(
            understand(said, &apps()),
            Meaning::Take(Take::of(what)),
            "{said}"
        );
    }
    let page = Wish::spoken("पूरे पेज की फोटो लो", Some("Take a photo of the entire page."));
    assert_eq!(meant(&page, &[]), Meaning::Take(Take::of(What::LongPage)));
    let copied = understand("take a picture of this window and copy it", &apps());
    let Meaning::Take(Take { then, .. }) = copied else {
        panic!("{copied:?}");
    };
    assert_eq!(then, Then::Copy);
    // These are saved at once, as ever.
    for said in [
        "take a screenshot",
        "take a screenshot of the whole screen",
        "screenshot लो",
    ] {
        let Meaning::Do(_) = understand(said, &apps()) else {
            panic!("{said}");
        };
    }
}

#[test]
fn the_pictures_that_there_are_can_be_found_from_everywhere() {
    for said in [
        "show my last pictures",
        "show the picture with the invoice from last week",
    ] {
        assert!(matches!(understand(said, &[]), Meaning::Find(_)), "{said}");
    }
    // These are about the window in front, whatever it is.
    for said in [
        "delete it",
        "open the second one",
        "only those from yesterday",
        "copy it",
    ] {
        assert!(!matches!(understand(said, &[]), Meaning::Find(_)), "{said}");
    }
}
