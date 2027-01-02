//! Somebody can order a presentation while the editor is in front, and the picture in it can go onto one of the slides.

use super::*;
use crate::editor::{has_consequences, sends, sends_video};
use crate::film;

const FOR_SLIDES_WITH_THE_PICTURE: [&str; 26] = [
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
    "इसे प्रेजेंटेशन में डालो",
    "इस तस्वीर को मेरी प्रेजेंटेशन में जोड़ दो",
    "ise presentation mein daalo",
    "இந்த படத்தை இரண்டாவது ஸ்லைடில் போடு",
    "இந்த படத்த வச்சு ஒரு ppt பண்ணு",
    "இதை ரெண்டாவது ஸ்லைடுல போடு",
    "இதை ப்ரெசென்டேஷன்ல போடு",
    "இந்த படத்தை ப்ரெசென்டேஷனில் சேர்",
    "idha presentation-la podu",
    "put this picture on slide 2 and make the title shorter",
];
const FOR_SLIDES_ALONE: [&str; 13] = [
    "make a presentation about tea",
    "make a ppt with eight slides about tea",
    "write a presentation about tea",
    "make a presentation about circles and lines",
    "delete slide 4",
    "make the heading on slide 3 larger",
    "add a slide with a picture of a river",
    "पानी पर एक प्रेजेंटेशन बनाओ",
    "पानी की तस्वीर के साथ एक स्लाइड जोड़ो",
    "मेरी आखिरी तस्वीर को प्रेजेंटेशन में डालो",
    "என் கடைசி படத்தோடு ஒரு ஸ்லைடு சேர்",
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
        "इस वीडियो को प्रेजेंटेशन में डालो",
        "இந்த வீடியோவை இரண்டாவது ஸ்லைடில் போடு",
        "இந்த வீடியோவை ப்ரெசென்டேஷன்ல போடு",
        "இதை ரெண்டாவது ஸ்லைடுல போடு",
        // People call it by what they have just done.
        "put the recording on slide 2",
        "put my recording on slide 2",
        "put the recording into the presentation",
        "insert the recording into the presentation",
        "add the recording to the presentation",
        "put the film on slide 2",
        "add this film to the presentation",
        // There is only one in front of them, so nobody says which.
        "वीडियो को स्लाइड 2 पर लगाओ",
        "वीडियो स्लाइड 2 पर डालो",
        "रिकॉर्डिंग को स्लाइड 2 पर लगाओ",
        "रिकॉर्डिंग प्रेजेंटेशन में डालो",
        "video ko slide 2 par lagao",
        "வீடியோவை ஸ்லைடு 2 ல போடு",
        "ரெக்கார்டிங்கை ஸ்லைடு 2 ல போடு",
        "வீடியோவை ப்ரெசென்டேஷன்ல போடு",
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
    for text in [
        "make a recording of the slides",
        "record the presentation",
        "स्लाइड 2 पर एक वीडियो लगाओ",
    ] {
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

/// Whoever tells at length what they want speaks of pictures and of videos in it, too.
#[test]
fn a_long_order_stays_one_order() {
    let trip = "make a presentation about our trip to the lake for the whole family it should have eight slides and the first one has a \
        title with the name of the lake then tell about the boat and the people on it and then about the video that we made there and how \
        long it took which was about ten minutes and then one with a table of what everybody brought and what we ate in the evening and \
        then one about the way back and how the face of my brother looked when he saw the bill for the boat and in the end one with a big \
        number that says how many hours we slept and thank everybody who was there and say that we will come back next year";
    let more = " and then one with a picture of the lake and a few words under it that say how cold the water was";
    let story = "write a very long story about a boat and the people on it who cross a lake at night and then tell what they want and let \
        it end in the morning when the picture on the wall is gone";
    for text in [
        trip.into(),
        trip.to_owned() + more + more + more,
        story.into(),
        story.to_owned() + &more.repeat(8),
    ] {
        assert_eq!(
            understand(&text, &marked()),
            Said::NotForTheEditor,
            "{text}"
        );
        let seen = film::Seen {
            length: film::Millis::of_seconds(48),
            ..film::Seen::default()
        };
        assert_eq!(
            film::understand(&text, &seen),
            film::Said::NotForTheVideo,
            "{text}"
        );
        assert_eq!(film::wanted(&text), None, "{text}");
        assert_eq!(sends(&text), None, "{text}");
    }
}
