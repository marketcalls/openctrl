//! Sentences that are no orders for the picture, but belong to it: who gets it, and where something goes that has no name.

use super::*;
use crate::editor::{Spot, place, sends, shows_numbers};

/// What is done before, what is sent with, and whether somebody gets it.
#[track_caller]
fn sent(text: &str) -> Option<(&str, &str, bool)> {
    sends(text).map(|it| (it.before, it.words, it.to_somebody))
}

#[test]
fn the_picture_goes_to_somebody() {
    for text in [
        "send it to Mara",
        "Send this to Mara.",
        "please send it to Mara",
        "can you send the picture to Mara",
        "send Mara the picture",
        "send Mara this picture",
        "send Mara this",
        "send to Mara",
        "share it with Mara",
        "forward this picture to Mara",
        "email it to Mara",
        "mail this to Mara with a friendly greeting",
        "send the screenshot to the group our cabin",
        "isko Mara ko bhejo",
        "Mara ko bhejo",
        "Mara ko photo bhej do",
        "इसे Mara को भेज दो",
        "idha Mara-kku anuppu",
        "இதை Mara-க்கு அனுப்பு",
    ] {
        assert_eq!(sent(text), Some(("", text, true)), "{text}");
    }
}

#[test]
fn what_is_said_before_is_for_the_picture() {
    assert_eq!(
        sent("hide the mail address and send it to Mara"),
        Some(("hide the mail address", "send it to Mara", true))
    );
    assert_eq!(
        sent("Put an arrow on Save, blur the name, and then send it to Mara."),
        Some((
            "Put an arrow on Save, blur the name",
            "send it to Mara.",
            true
        ))
    );
    assert_eq!(
        sent("mail address chhupao aur Mara ko bhejo"),
        Some(("mail address chhupao", "Mara ko bhejo", true))
    );
}

/// As the button does it. It goes into the app that was used before, and nobody gets it yet.
#[test]
fn without_a_name_it_goes_where_the_button_puts_it() {
    for text in [
        "send",
        "send it",
        "Send it now.",
        "send the picture",
        "bhejo",
        "isko bhej do",
        "அனுப்பு",
    ] {
        assert_eq!(sent(text), Some(("", text, false)), "{text}");
    }
    assert_eq!(
        sent("hide the price and send it"),
        Some(("hide the price", "send it", false))
    );
}

#[test]
fn other_things_are_sent_by_the_rest_of_openctrl() {
    for text in [
        "send Mara a message",
        "send a mail to Mara",
        "send Mara a mail that I am late",
        "send the file to Mara",
        "send it to the back",
        "send the arrow to the front",
        "send the arrow to the back",
        "mail Mara",
        "text Mara that I am late",
        "share the folder",
        "put an arrow on Send",
        "write send it to Mara next to Save",
        "hide the button Send",
        "do not send it to Mara",
        "don't send it",
        "Mara ko mail bhejo",
        "mat bhejo",
        "Mara ko mat bhejo",
        "open the calculator",
        "",
    ] {
        assert_eq!(sent(text), None, "{text}");
    }
}

#[test]
fn numbers_are_asked_for() {
    for text in [
        "show the numbers",
        "Show numbers.",
        "numbers",
        "show me the numbers",
        "number dikhao",
        "नंबर दिखाओ",
        "எண்களை காட்டு",
        "number kaattu",
    ] {
        assert!(shows_numbers(text), "{text}");
    }
    for text in ["number the boxes", "show the price", "hide the numbers", ""] {
        assert!(!shows_numbers(text), "{text}");
    }
}

/// After "say where it should go".
#[test]
fn a_place_can_stand_alone() {
    let named = |name: &str| At::Named(name.into());
    for (text, at) in [
        ("on Book", named("Book")),
        (
            "next to Book",
            At::Beside(Box::new(named("Book")), Side::Right),
        ),
        ("in the top left corner", At::Spot(Spot::TopLeft)),
        ("at the bottom", At::Spot(Spot::Bottom)),
    ] {
        assert_eq!(place(text, &fresh()), Some(at), "{text}");
    }
    for text in ["Book", "make it blue", "on Book and copy it", "", "undo"] {
        assert_eq!(place(text, &fresh()), None, "{text}");
    }
}
