//! What sounds like a command and is a question, or is about something in front of them and not about an app.

use super::*;
use crate::local::Playing;
use crate::touch::Wanted;

fn apps() -> Vec<App> {
    [
        "Work Store",
        "Books",
        "Calculator",
        "Contacts",
        "Font Book",
        "Image Viewer",
        "Key Access",
        "Mail",
        "Maps",
        "Music",
        "Pages",
        "Photos",
        "Reminders",
        "Screenshot",
        "Shortcuts",
        "Time Keeper",
        "Work Teams",
    ]
    .map(|name| App {
        name: name.into(),
        path: PathBuf::from(format!("/Apps/{name}.app")),
    })
    .to_vec()
}

fn is_for_the_ai(text: &str, english: Option<&str>) {
    let meaning = meant(&Wish::spoken(text, english), &apps());
    assert_eq!(meaning, Meaning::Unknown, "{text}");
}

fn opens(text: &str, name: &str) {
    let meaning = understand(text, &apps());
    assert!(
        matches!(&meaning, Meaning::Open(app) if app.name == name),
        "{text}: {meaning:?}"
    );
}

/// "Can I close this?" wants an answer, and what is closed or deleted may be gone.
#[test]
fn whoever_asks_whether_they_may_gets_an_answer() {
    for text in [
        "Can I close this?",
        "Can I close this page?",
        "Can we close the window?",
        "Can I please close this?",
        "So can I close this now?",
        "Can I delete that?",
        "Can I quit mail?",
        "Can I print this?",
        "Can I undo that?",
        "Can I save this?",
        "Can I force quit mail?",
    ] {
        is_for_the_ai(text, None);
    }
    is_for_the_ai("இதை மூடலாமா?", Some("Can we close this?"));
    is_for_the_ai("क्या मैं ये पेज बंद कर सकता हूँ?", Some("Can I close this page?"));
    // Their own words can be read as an order, and the translation says that they ask.
    is_for_the_ai("mail band kar sakte hai kya", Some("Can I close Mail?"));
}

#[test]
fn whoever_asks_openctrl_to_do_it_or_loses_nothing_gets_it_done() {
    for text in ["Can you close this?", "could you please close this"] {
        let close = Meaning::Touch(Touch::Keys(
            crate::touch::Stroke::Wanted(Wanted::CloseThis),
            1,
        ));
        assert_eq!(understand(text, &apps()), close, "{text}");
    }
    opens("Can I open the calculator?", "Calculator");
    for text in [
        "Can we stop the music?",
        "can we go back?",
        "can I scroll down",
    ] {
        assert_ne!(understand(text, &apps()), Meaning::Unknown, "{text}");
    }
}

/// Their own words can sound like the order that the translation turns round.
#[test]
fn a_translation_that_says_not_to_do_it_counts() {
    for (words, english) in [
        ("mail close karo", "Don't close Mail."),
        ("mail close karo", "Please do not close Mail."),
        ("tab close karo", "No, never close the tab."),
    ] {
        is_for_the_ai(words, Some(english));
    }
}

/// The same words must not do two things: "music off" stops the song, wherever it plays.
#[test]
fn music_is_what_plays_and_the_app_only_if_they_open_it() {
    for (texts, playing) in [
        (
            "close the music|close music|Close the song.|music बंद करो|music band karo|music close pannu|म्यूज़िक बंद करो",
            Playing::Stops,
        ),
        (
            "start the music|start music|Start the song, please.",
            Playing::GoesOn,
        ),
    ] {
        for text in texts.split('|') {
            let meaning = understand(text, &apps());
            assert_eq!(meaning, Meaning::Do(Local::Playing(playing)), "{text}");
        }
    }
    for text in [
        "open music",
        "open the music app",
        "launch music",
        "music kholo",
    ] {
        opens(text, "Music");
    }
    for text in ["close the music app", "quit music", "force quit music"] {
        let meaning = understand(text, &apps());
        let is_it = matches!(&meaning, Meaning::Do(Local::Close(app) | Local::End(app)) if app.name == "Music");
        assert!(is_it, "{text}: {meaning:?}");
    }
}

/// The app is called after many of them, and "the photo" is one that they see.
#[test]
fn one_thing_in_front_is_not_the_app_that_is_called_after_many() {
    for text in [
        "open the photo",
        "photo kholo",
        "फोटो बंद करो",
        "close the photo",
        "photo band karo",
        "open the contact",
        "open this book",
        "open the map",
        "open the reminder",
        "open that shortcut",
        "open the team",
        "contact kholo",
    ] {
        is_for_the_ai(text, None);
    }
    for (text, name) in [
        ("open photos", "Photos"),
        ("open the photos", "Photos"),
        ("open photo", "Photos"),
        ("photos kholo", "Photos"),
        ("open the photo app", "Photos"),
        ("open my contacts", "Contacts"),
        ("open books", "Books"),
        ("open the maps", "Maps"),
        ("open teams", "Work Teams"),
        ("photo app kholo", "Photos"),
    ] {
        opens(text, name);
    }
}

#[test]
fn a_word_that_many_things_have_opens_no_app() {
    for text in [
        "go to page",
        "start page",
        "open image",
        "open time",
        "open access",
        "go to the store",
        "open apps",
        "open my apps",
    ] {
        is_for_the_ai(text, None);
    }
    // They want to see the pictures, and not what takes them.
    for text in ["open the screenshots", "open screenshots"] {
        let meaning = understand(text, &apps());
        let is_app = matches!(&meaning, Meaning::Open(_));
        assert!(!is_app, "{text}: {meaning:?}");
    }
    for (text, name) in [
        ("open pages", "Pages"),
        ("open image viewer", "Image Viewer"),
        ("open time keeper", "Time Keeper"),
        ("open the work store", "Work Store"),
        ("open the screenshot app", "Screenshot"),
    ] {
        opens(text, name);
    }
}

/// "Koro na" says not to do it, and "karo na" only asks nicely.
#[test]
fn na_behind_a_bengali_verb_turns_the_order_round() {
    for text in "tab close koro na|calculator close koro na|mail close koro na|window close koro na|calculator open koro na|\
        mute koro na|close this koro na|save koro na|print koro na|paste koro na|reload koro na|next tab koro na|\
        zoom in koro na|stop the music koro na|volume full koro na|window minimize koro na|mail close korun na|\
        mail close koro naa.|scroll down koro na|screenshot nao na"
        .split('|')
    {
        is_for_the_ai(text, None);
    }
    for (text, same) in [
        ("mail close karo na", "close mail"),
        ("tab close karo na", "close tab"),
        ("mute karo na", "mute"),
        ("mail close koro", "close mail"),
        ("calculator kholo na", "open calculator"),
        ("mail close pannu na", "close mail"),
    ] {
        assert_eq!(
            understand(text, &apps()),
            understand(same, &apps()),
            "{text}"
        );
        assert_ne!(understand(same, &apps()), Meaning::Unknown, "{same}");
    }
}

#[test]
fn whether_it_has_to_be_done_is_a_question() {
    for text in [
        "क्या calculator बंद करना है",
        "kya calculator band karna hai",
        "calculator band karna hai kya?",
        "kya calculator kholna hai",
        "kya ye tab band karna hai",
        "kya mujhe mail band karna hai",
        "kya mute karna hai",
    ] {
        is_for_the_ai(text, None);
    }
    for (text, same) in [
        ("calculator band karna hai", "close calculator"),
        ("mujhe calculator kholna hai", "open calculator"),
        ("kya tum calculator khol sakte ho", "open calculator"),
        ("kya calculator band kar sakte ho", "close calculator"),
    ] {
        assert_eq!(
            understand(text, &apps()),
            understand(same, &apps()),
            "{text}"
        );
    }
}

/// As in English, where "mute me" is no order for the loudspeaker.
#[test]
fn mute_me_is_about_the_person_in_hindi_as_well() {
    for text in [
        "मुझे mute करो",
        "mujhe mute karo",
        "mujhe unmute kar do",
        "मुझे म्यूट कर दो",
    ] {
        is_for_the_ai(text, None);
        assert!(touch::in_a_call(text, vec![]).is_some(), "{text}");
    }
    let mutes = understand("mute", &apps());
    for text in ["mute karo", "mujhe mute karna hai", "please mute kar do"] {
        assert_eq!(understand(text, &apps()), mutes, "{text}");
    }
}

/// Words that mean the page before this one in a list look for its button first, in every language.
#[test]
fn the_previous_page_is_not_the_way_back() {
    let (before, back) = ("previous page", "go back");
    for text in [
        "previous page pannu",
        "previous page करो",
        "पिछले पेज पर जाओ",
        "முந்தின பக்கம் போ",
    ] {
        assert_eq!(understand(text, &[]), understand(before, &[]), "{text}");
    }
    for text in ["back jao", "वापस जाओ"] {
        assert_eq!(understand(text, &[]), understand(back, &[]), "{text}");
    }
}
