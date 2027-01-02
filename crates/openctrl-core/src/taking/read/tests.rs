use super::*;
use crate::command::{App, Meaning, understand, without_pictures};

fn apps() -> Vec<App> {
    ["Mail", "Notes", "Calendar", "Text Editor", "Photo Studio"]
        .map(|name| App {
            name: name.into(),
            path: format!("/Apps/{name}.app").into(),
        })
        .to_vec()
}

/// In short words, so that a list of sentences can be read at once.
fn said(text: &str) -> String {
    let Some(take) = read(text) else {
        return "nothing".into();
    };
    described(&take)
}

fn described(take: &Take) -> String {
    let what = match &take.what {
        What::Front => "front".into(),
        What::App(name) => format!("app {name}"),
        What::Screen => "screen".into(),
        What::Display(number) => format!("display {number}"),
        What::Area(_) => "a place".into(),
        What::AreaByHand => "by hand".into(),
        What::Control(name) => format!("control {name}"),
        What::LongPage => "long".into(),
        What::LastArea => "last".into(),
    };
    let then = match take.then {
        Then::Edit => "",
        Then::Save => ", save",
        Then::Copy => ", copy",
        Then::Words => ", words",
    };
    let pointer = if take.pointer { ", pointer" } else { "" };
    let wait = match take.wait.as_secs() {
        0 => String::new(),
        seconds => format!(", after {seconds}"),
    };
    format!("{what}{pointer}{wait}{then}")
}

fn all(pairs: &[(&str, &str)]) {
    for (text, expected) in pairs {
        assert_eq!(said(text), *expected, "{text}");
    }
}

#[test]
fn a_picture_of_what_is_on_the_screen() {
    all(&[
        ("take a picture of this window", "front"),
        ("Take a picture of this window.", "front"),
        (
            "Can you please take a picture of the current window?",
            "front",
        ),
        ("take a photo of this window", "front"),
        ("take a picture", "front"),
        ("capture this", "front"),
        ("capture this page", "front"),
        ("take a picture of this app", "front"),
        ("take a photo of the screen", "screen"),
        ("take a photo of everything on my screen", "screen"),
        ("take a picture of all displays", "screen"),
        ("take a picture of the second display", "display 2"),
        ("take a picture of display two", "display 2"),
        ("capture the main screen", "display 1"),
        ("take a picture of the mail app", "app mail"),
        ("take a photo of the text editor window", "app text editor"),
        ("take a picture of the window of mail", "app mail"),
        ("take a picture of an area", "by hand"),
        ("capture a part of the screen", "by hand"),
        ("take a picture of the area that I draw", "by hand"),
        ("take a picture of the last area", "last"),
        ("take a picture of the same area again", "last"),
        ("take the same picture again", "last"),
    ]);
}

#[test]
fn a_picture_of_one_control() {
    all(&[
        ("take a picture of the save button", "control save button"),
        ("capture the search field", "control search field"),
        ("take a picture of the sidebar", "control sidebar"),
        ("take a photo of the file menu", "control file menu"),
        (
            "take a picture of the button called save",
            "control button called save",
        ),
    ]);
}

#[test]
fn a_page_that_is_longer_than_its_window() {
    all(&[
        ("capture this page from top to bottom", "long"),
        ("capture the whole page", "long"),
        ("take a picture of the entire website", "long"),
        ("take a long picture of this page", "long"),
        ("take a scrolling picture", "long"),
        ("take a picture of this window from top to bottom", "long"),
        ("capture this article to the end and save it", "long, save"),
        // A button does not go on below the window.
        (
            "take a picture of the save button from top to bottom",
            "nothing",
        ),
    ]);
}

#[test]
fn waiting_the_pointer_and_what_happens_then() {
    all(&[
        (
            "take a picture of the whole screen in five seconds",
            "screen, after 5",
        ),
        (
            "In 10 seconds, take a picture of this window",
            "front, after 10",
        ),
        (
            "wait three seconds and then take a picture of this window",
            "front, after 3",
        ),
        (
            "take a picture of this window after twenty seconds",
            "front, after 20",
        ),
        ("take a picture with a delay of 5 seconds", "front, after 5"),
        (
            "take a picture of the screen in half an hour",
            "nothing", // too long, and nobody says it so
        ),
        ("take a picture in one minute", "front, after 60"),
        ("take a picture in 11 minutes", "nothing"),
        ("take a picture in 4000000000 seconds", "nothing"),
        ("take a picture with the pointer", "front, pointer"),
        (
            "take a picture of this window with the mouse pointer in 5 seconds and copy it",
            "front, pointer, after 5, copy",
        ),
        // That is so without these words, too. But whoever says them wants a picture, and no AI.
        ("take a picture without the pointer", "front"),
        (
            "take a picture of this window without the mouse pointer in five seconds",
            "front, after 5",
        ),
        (
            "take a picture of the screen without my mouse in it",
            "screen",
        ),
        ("take a picture of this page with no cursor", "front"),
        ("take a picture of an area and save it", "by hand, save"),
        (
            "take a picture of this window and copy it to the clipboard",
            "front, copy",
        ),
        ("copy a picture of this window", "front, copy"),
        (
            "take a picture of this window and open it in the editor",
            "front",
        ),
    ]);
}

#[test]
fn only_the_text_of_it() {
    all(&[
        ("copy the text in this area", "by hand, words"),
        ("copy the text from a part of the screen", "by hand, words"),
        ("copy the words on the screen", "screen, words"),
        ("copy the text in this window", "front, words"),
        // That is for the editor, which has the picture.
        ("copy the text in this picture", "nothing"),
        ("copy the text", "nothing"),
    ]);
}

#[test]
fn hindi_and_tamil() {
    all(&[
        ("इस window की picture लो", "front"),
        ("इस विंडो की तस्वीर लो", "front"),
        ("is window ki photo lo", "front"),
        ("इस पेज की फोटो खींचो", "front"),
        ("पूरी screen की photo लो", "screen"),
        ("पूरी स्क्रीन की तस्वीर लीजिए।", "screen"),
        ("पाँच सेकंड में पूरी स्क्रीन की फोटो लो", "screen, after 5"),
        ("पूरे पेज की फोटो लो", "long"),
        ("एक हिस्से की तस्वीर लो", "by hand"),
        ("save button की photo लो", "control save button"),
        ("इस हिस्से का text copy करो", "by hand, words"),
        ("pointer के साथ picture लो", "front, pointer"),
        ("pointer के बिना picture लो", "front"),
        ("बिना पॉइंटर के पूरी स्क्रीन की फोटो लो", "screen"),
        ("இந்த window-ஐ படம் எடு", "front"),
        ("இந்த விண்டோவை படம் எடுங்க", "front"),
        ("indha window photo edu", "front"),
        ("pointer இல்லாமல் இந்த window-ஐ படம் எடு", "front"),
        ("முழு screen-ஐயும் படம் எடு", "screen"),
        ("முழு ஸ்கிரீனை போட்டோ எடு", "screen"),
        ("ஐந்து நொடியில் screen-ஐ படம் எடு", "screen, after 5"),
        ("இந்த பக்கம் முழுவதையும் படம் எடு", "long"),
        ("ஒரு பகுதியை படம் எடு", "by hand"),
        ("save button-ஐ படம் எடு", "control save button"),
        ("இந்த பகுதியில் உள்ள text-ஐ copy பண்ணு", "by hand, words"),
        ("pointer-உடன் படம் எடு", "front, pointer"),
        ("एक फोटो लो", "front"),
        ("एक फोटो ले लो", "front"),
        ("இந்த விண்டோவை ஒரு படம் எடு", "front"),
        ("ஒரு படம் எடு", "front"),
        ("ஒரு போட்டோ எடு", "front"),
        ("ஒரு படம் எடுத்துக்கோ", "front"),
        ("oru photo edu", "front"),
        ("முழு ஸ்கிரீனையும் படம் எடு", "screen"),
        ("முழு திரையையும் போட்டோ எடு", "screen"),
    ]);
}

#[test]
fn hindi_and_tamil_say_what_happens_with_it() {
    all(&[
        ("இந்த விண்டோவை படம் எடுத்து சேவ் பண்ணு", "front, save"),
        ("ஒரு படம் எடுத்து சேமி", "front, save"),
        ("முழு ஸ்கிரீனை படம் எடுத்து காப்பி பண்ணு", "screen, copy"),
        ("इस विंडो की फोटो लेकर सेव करो", "front, save"),
        ("इस विंडो की फोटो लो और सेव करो", "front, save"),
        ("पूरी स्क्रीन की फोटो ले कर कॉपी कर दो", "screen, copy"),
    ]);
}

/// What has to do with pictures elsewhere, or with nothing on the screen.
#[test]
fn a_picture_of_something_else_is_not_meant() {
    for text in [
        "",
        " ",
        ".",
        "open my pictures",
        "open my photos",
        "take a picture with the camera",
        "take a picture of me",
        "take a photo with my webcam",
        "take a picture of my dog",
        "take a picture of mail",
        "take a picture of mail and calendar",
        "take pictures",
        "show me a picture of the sea",
        "picture",
        "capture",
        "capture the meeting",
        "capture audio",
        "delete the picture of this window",
        "send a picture of this window to Sam",
        "do not take a picture of this window",
        "take a picture of this window and send it to Sam",
        "make a picture of a cat on a table",
        "make a picture",
        "get the picture",
        "copy the picture",
        "save the picture",
        "इस window की picture मत लो",
        "मेरी photos खोलो",
        "இந்த window-ஐ படம் எடுக்காதே",
        "படம் பார்",
        "पिक्चर",
    ] {
        assert_eq!(said(text), "nothing", "{text}");
    }
    let long = "take a picture of ".repeat(5000);
    assert_eq!(read(&long), None);
}

/// "Take a picture" opens the editor, whatever it is a picture of. Only a screenshot is saved at once.
#[test]
fn a_picture_is_for_the_editor_and_a_screenshot_is_not() {
    for (text, what) in [
        ("take a picture of the screen", "screen"),
        ("please take a picture of the whole screen now", "screen"),
        ("make a picture of my screen", "screen"),
        ("take a picture of this window", "front"),
        ("grab a picture of the mail window", "app mail"),
    ] {
        assert_eq!(said(text), what, "{text}");
        let screenshot = text.replace("picture", "screenshot");
        assert_eq!(said(&screenshot), "nothing", "{screenshot}");
    }
}

/// All of these are saved at once today, and go on doing that.
#[test]
fn what_is_saved_at_once_stays_so() {
    for text in [
        "take a screenshot",
        "screenshot",
        "take a screenshot of this window",
        "take a screenshot of the whole screen",
        "take a screenshot of the mail window",
        "take a screenshot of the save button",
        "take a screen shot",
        "capture the screen",
        "capture this window",
        "capture the mail window",
        "save a picture of the screen",
        "save a picture of this window",
        "screenshot लो",
        "screenshot எடு",
        "Mail का screenshot लो",
    ] {
        assert_eq!(said(text), "nothing", "{text}");
        assert!(
            !matches!(understand(text, &apps()), Meaning::Unknown) || text.contains("save button"),
            "{text} is no longer known elsewhere"
        );
    }
}

/// Nothing that openctrl does today by itself is taken away from it, apart from "take a picture of this window" and the same with
/// the screen or an app.
#[test]
fn what_is_read_here_was_for_an_ai_so_far() {
    for text in [
        "take a picture",
        "capture this",
        "capture this page",
        "capture the whole page",
        "capture the search field",
        "capture a part of the screen",
        "take a picture of the mail app",
        "take a picture of an area",
        "take a picture of the save button",
        "take a picture of the whole screen in five seconds",
        "take a picture with the pointer",
        "copy the text in this area",
        "copy the words on the screen",
        "copy the text in this window",
        "copy a picture of an area",
        "capture this page from top to bottom",
    ] {
        assert!(read(text).is_some(), "{text}");
        assert_eq!(without_pictures(text, &apps()), Meaning::Unknown, "{text}");
    }
}

#[test]
fn what_follows_is_for_the_editor() {
    for (text, take, more) in [
        (
            "Take a picture of this window. Put a red arrow on Save.",
            "front",
            "Put a red arrow on Save.",
        ),
        (
            "take a picture of this window and put a red arrow on save and copy it",
            "front",
            "put a red arrow on save and copy it",
        ),
        (
            "take a picture of this window and copy it, then blur my name",
            "front, copy",
            "blur my name",
        ),
        // On its own this is saved at once. With more behind it, no more than the editor can do it.
        (
            "take a picture of the screen and then crop it",
            "screen",
            "crop it",
        ),
        (
            "capture this page from top to bottom, and number the steps",
            "long",
            "number the steps",
        ),
        ("इस window की picture लो और नाम छिपाओ", "front", "नाम छिपाओ"),
    ] {
        let (found, rest) = read_with_more(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!((described(&found).as_str(), rest), (take, more), "{text}");
    }
    for text in [
        "take a picture of this window",
        "take a picture of this window.",
        "take a picture of this window ... ",
        "open mail and take a picture of it",
        "take a screenshot. Put an arrow on Save.",
        "",
        "और",
    ] {
        assert_eq!(read_with_more(text), None, "{text}");
    }
}
