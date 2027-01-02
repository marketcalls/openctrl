//! Sentences that are no orders for the picture, but belong to it: who gets it, and where something goes that has no name.

use super::*;
use crate::editor::{Spot, answered_number, place, sends, sends_video, shows_numbers};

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

/// The price would go to Mara.
#[test]
fn in_hindi_and_tamil_it_does_not_go_out_before_that_is_done() {
    for (text, before, words) in [
        ("कीमत छुपाओ और मारा को भेजो", "कीमत छुपाओ", "मारा को भेजो"),
        (
            "कीमत छुपा दो और इसे मारा को भेज दो",
            "कीमत छुपा दो",
            "इसे मारा को भेज दो",
        ),
        (
            "keemat chhupao aur Mara ko bhejo",
            "keemat chhupao",
            "Mara ko bhejo",
        ),
        ("விலையை மறை, மாராவுக்கு அனுப்பு", "விலையை மறை", "மாராவுக்கு அனுப்பு"),
    ] {
        assert_eq!(sent(text), Some((before, words, true)), "{text}");
    }
    // Nothing stands between the two, so nobody can tell which words are for the picture.
    for text in [
        "विलेज का नाम छुपाकर मारा को भेजो",
        "விலையை மறைச்சு மாராவுக்கு அனுப்பு",
    ] {
        assert_eq!(sent(text), None, "{text}");
    }
    for text in [
        "इसे मारा और सैम को भेजो",
        "इसे मार्को और सैम को भेजो",
        "फोटो मारा को भेजो",
        "दिनकर को भेजो",
        "isko Marco aur Sam ko bhejo",
        "நாளை மாராவுக்கு அனுப்பு",
    ] {
        assert_eq!(sent(text), Some(("", text, true)), "{text}");
    }
}

/// "It" is that then, and not the picture that happens to be open.
#[test]
fn what_is_made_elsewhere_is_not_the_picture() {
    for text in [
        "make a presentation about boats and send it to Mara",
        "make a PPT about water, and then send it to Mara",
        "write a story about a boat and send it to Mara",
        "write a very long story about a boat and send it to Mara",
        "write a mail to Sam and send it",
        "open the calculator and send it to Mara",
        "take a screenshot of the browser and send it to Mara",
        "नावों के बारे में प्रेजेंटेशन बनाओ और मारा को भेजो",
        "नाव के बारे में कहानी लिखो और मारा को भेजो",
        "नाव के बारे में एक स्टोरी लिखो और मारा को भेजो",
        "படகு பத்தி ஒரு கதை எழுதி மாராவுக்கு அனுப்பு",
        "படகு பத்தி ப்ரெசென்டேஷன் பண்ணி மாராவுக்கு அனுப்பு",
    ] {
        assert_eq!(sent(text), None, "{text}");
        assert_eq!(sends_video(text), None, "{text}");
    }
    for text in [
        "okay great, send it to Mara",
        "yes, send it to Mara",
        "make it clear where to click and send it to Mara",
        "write Draft on it and send it to Mara",
    ] {
        assert!(sent(text).is_some(), "{text}");
    }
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

/// While numbers stand on the picture.
#[test]
fn one_of_the_numbers_is_meant() {
    let asked = Seen {
        marks: 7,
        numbers: 3,
        ..Seen::default()
    };
    for (texts, expected) in [
        (
            "2|two|number two|2.|the second one|second|the second|take the second",
            2,
        ),
        (
            "I mean number two|click 2|choose number 2|the second one please",
            2,
        ),
        ("दूसरा|दूसरा वाला|dusra|do|दो|नंबर 2|dusra wala", 2),
        ("இரண்டாவது|இரண்டு|rendu|நம்பர் 2|rendavadhu", 2),
        ("1|one|the first|first one|एक|ek|पहला|ஒன்று|onnu|முதல்", 1),
        ("the last one|the last|last", 3),
        ("7|number seven", 7), // there is none, and the person has to hear that
    ] {
        for text in texts.split('|') {
            assert_eq!(answered_number(text, &asked), Some(expected), "{text}");
        }
    }
    for text in
        "|none|undo|the arrow|delete number 2|2 and 3|make it 2 points wide|hide the price|cancel|\
         1 + 1|1+1|one plus one|2.5|3 - 1"
            .split('|')
    {
        assert_eq!(answered_number(text, &asked), None, "{text}");
    }
    assert_eq!(answered_number("2", &fresh()), None, "nobody has asked");
}
