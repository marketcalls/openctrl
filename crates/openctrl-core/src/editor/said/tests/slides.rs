//! Somebody can order a presentation while the editor is in front, and the picture in it can go onto one of the slides.

use super::*;
use crate::editor::{has_consequences, sends, sends_video};

const FOR_SLIDES_WITH_THE_PICTURE: [&str; 20] = [
    "put this picture on slide 2",
    "Please put this picture on slide 2.",
    "put it on slide 2",
    "insert it on slide 2",
    "add this to the presentation",
    "add this picture to my presentation",
    "add a slide with this picture",
    "add a slide with this",
    "make a presentation with this picture",
    "make a presentation about this screenshot with eight slides",
    "make a presentation about tea and put this picture on slide 2",
    "add a slide about tea and coffee with this picture",
    "इस तस्वीर को दूसरी स्लाइड पर लगाओ",
    "इसे दूसरी स्लाइड पर लगाओ",
    "इस फोटो से एक प्रेजेंटेशन बनाओ",
    "ye picture slide 2 par lagao",
    "இந்த படத்தை இரண்டாவது ஸ்லைடில் போடு",
    "இந்த படத்த வச்சு ஒரு ppt பண்ணு",
    "இதை ரெண்டாவது ஸ்லைடுல போடு",
    "put this picture on slide 2 and make the title shorter",
];
const FOR_SLIDES_ALONE: [&str; 11] = [
    "make a presentation about tea",
    "make a ppt with eight slides about tea",
    "write a presentation about tea",
    "make a presentation about circles and lines",
    "delete slide 4",
    "make the heading on slide 3 larger",
    "add a slide with a picture of a river",
    "पानी पर एक प्रेजेंटेशन बनाओ",
    "पानी की तस्वीर के साथ एक स्लाइड जोड़ो",
    "தண்ணீர் பத்தி ஒரு ppt பண்ணு",
    "make a presentation with eight slides and make it funny",
];

#[test]
fn a_presentation_is_none_of_the_orders_for_the_picture() {
    let chosen = Seen {
        marks: 2,
        is_chosen: true,
        ..fresh()
    };
    for text in FOR_SLIDES_WITH_THE_PICTURE.iter().chain(&FOR_SLIDES_ALONE) {
        for seen in [&fresh(), &chosen] {
            assert_eq!(understand(text, seen), Said::NotForTheEditor, "{text}");
        }
    }
}

#[test]
fn the_picture_goes_along_if_they_speak_of_it() {
    for text in FOR_SLIDES_WITH_THE_PICTURE {
        let sent = sends(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!((sent.before, sent.words), ("", text));
        assert!(sent.to_somebody && sent.for_slides && has_consequences(text));
    }
    for text in FOR_SLIDES_ALONE {
        assert_eq!(sends(text), None, "{text}");
    }
    assert!(!sends("send it to Mara").unwrap().for_slides);
}

#[test]
fn what_is_for_the_picture_comes_first() {
    for (text, before, words) in [
        (
            "crop it and put it on slide 2",
            "crop it",
            "put it on slide 2",
        ),
        (
            "make it brighter, and then add it to the presentation",
            "make it brighter",
            "add it to the presentation",
        ),
        (
            "hide the price and make a presentation with this picture",
            "hide the price",
            "make a presentation with this picture",
        ),
    ] {
        let sent = sends(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!((sent.before, sent.words), (before, words));
        assert!(sent.for_slides);
    }
}

/// In the window for cutting, in the library and right after a recording, where "it" is the video.
#[test]
fn a_video_goes_onto_a_slide_with_the_same_words() {
    for text in [
        "put this video on slide 2",
        "put it on slide 2",
        "add this to the presentation",
        "add a slide with this recording",
        "make a presentation about tea and put the video on slide 2",
        "इस वीडियो को दूसरी स्लाइड पर लगाओ",
        "इसे दूसरी स्लाइड पर लगाओ",
        "ye video slide 2 par lagao",
        "இந்த வீடியோவை இரண்டாவது ஸ்லைடில் போடு",
        "இதை ரெண்டாவது ஸ்லைடுல போடு",
    ] {
        let sent = sends_video(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!((sent.before, sent.words), ("", text));
        assert!(sent.to_somebody && sent.for_slides, "{text}");
    }
    let cut = sends_video("cut off the first second and put it on slide 2").unwrap();
    assert_eq!(cut.before, "cut off the first second");
    for text in FOR_SLIDES_ALONE {
        assert_eq!(sends_video(text), None, "{text}");
    }
    // Each word means only its own kind.
    assert_eq!(sends_video("put this picture on slide 2"), None);
    assert_eq!(sends("put this video on slide 2"), None);
}

/// A picture can show a presentation, and then somebody draws on that.
#[test]
fn a_mark_at_a_slide_in_the_picture_is_for_the_picture() {
    for text in [
        "write slide 2 at the top",
        "add the text slide 2",
        "add an arrow to slide 2",
        "put an arrow on slide 2",
        "hide slide 2",
        "circle the title of slide 2",
        "स्लाइड 2 पर तीर लगाओ",
    ] {
        let said = understand(text, &fresh());
        assert!(matches!(said, Said::Orders(_)), "{text}: {said:?}");
        assert_eq!(sends(text), None, "{text}");
    }
    let said = understand("remove the arrow from slide 2", &fresh());
    assert_eq!(said, Said::ForTheAi);
}
