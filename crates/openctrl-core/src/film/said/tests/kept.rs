//! What is said right after the end of a recording, when "it" can only be the video.

use super::*;
use crate::album::{self, Does, Which};
use crate::editor;
use crate::film::{Format, Size, Use};

fn each(all: &[&str], expected: &Wanted) {
    let other = |text: &&str| {
        let it = wanted(text);
        (it.as_ref() != Some(expected)).then(|| format!("{text}: {it:?}"))
    };
    let others: Vec<String> = all.iter().filter_map(other).collect();
    assert!(others.is_empty(), "not {expected:?}: {others:#?}");
}

#[test]
fn it_is_opened_to_be_cut() {
    each(
        &[
            "open it",
            "open the video",
            "open the recording",
            "cut it",
            "cut this",
            "cut",
            "trim it",
            "trim the video",
            "cut the recording",
            "edit it",
            "edit the video",
            "Could you edit it, please?",
            "show it to me",
            "show me the video",
            "show the recording",
            "इसे खोलो",
            "इसे काटो",
            "इसे काट दो",
            "वीडियो काटो",
            "इसे ट्रिम करो",
            "इसे एडिट करो",
            "वीडियो एडिट करो",
            "वीडियो दिखाओ",
            "ise edit karo",
            "இதை திற",
            "இதை வெட்டு",
            "வீடியோவை வெட்டு",
            "இதை கட் பண்ணு",
            "கட் பண்ணு",
            "இதை எடிட் பண்ணு",
            "வீடியோவை காட்டு",
            "उसे खोलो",
            "उसको काटो",
            "वो वीडियो खोलो",
            "அதை திற",
            "அதை கட் பண்ணு",
        ],
        &Wanted::Open,
    );
}

#[test]
fn it_is_deleted_as_a_whole() {
    each(
        &[
            "delete it",
            "delete this",
            "delete",
            "delete the video",
            "delete the recording",
            "throw it away",
            "हटाओ",
            "हटा दो",
            "इसे हटाओ",
            "वीडियो हटाओ",
            "इसे डिलीट करो",
            "இதை அழி",
            "அழி",
            "இதை நீக்கு",
            "வீடியோவை அழி",
            "उसे मिटा दो",
            "उसे हटाओ",
            "उसको डिलीट करो",
            "அதை நீக்கு",
            "அத அழி",
        ],
        &Wanted::ThrowAway,
    );
}

#[test]
fn it_is_used_without_being_opened() {
    each(
        &[
            "copy it",
            "copy the video",
            "copy",
            "कॉपी करो",
            "इसे कॉपी करो",
            "நகலெடு",
            "இதை காப்பி பண்ணு",
            "उसे कॉपी करो",
            "அதை காப்பி பண்ணு",
        ],
        &Wanted::Use(Use::Copy),
    );
    each(
        &[
            "save it",
            "save the video",
            "सेव करो",
            "इसे सेव करो",
            "उसे सेव करो",
            "சேமி",
            "அதை சேவ் பண்ணு",
        ],
        &Wanted::Use(Use::Save(Format::Mp4, Size::Usual)),
    );
    each(
        &["save it as a gif", "इसे gif बनाओ"],
        &Wanted::Use(Use::Save(Format::Gif, Size::Usual)),
    );
    each(
        &[
            "insert it",
            "insert the video",
            "paste it",
            "paste the video",
        ],
        &Wanted::Use(Use::Insert),
    );
    each(
        &[
            "send it to Mara",
            "send the video to Mara",
            "send the recording to Mara",
            "save it and send it to Mara",
            "मारा को भेजो",
            "இதை மாராவுக்கு அனுப்பு",
            "மாராவுக்கு அனுப்பு",
            "उसे मारा को भेजो",
            "அதை மாராவுக்கு அனுப்பு",
        ],
        &Wanted::Send,
    );
    let shows = Wanted::InLibrary(Does::ShowFile(Which::It));
    each(&["show it in the folder"], &shows);
    let prints = Does::Use(editor::Use::Print, Which::It);
    each(&["print it", "print"], &Wanted::InLibrary(prints));
}

#[test]
fn what_only_its_window_can_do_is_done_there() {
    each(
        &[
            "cut off the first second",
            "cut off the last ten seconds",
            "cut out from 0:12 to 0:18",
            "play it",
            "play the video",
            "make the video shorter",
            "cut out the pauses in the recording",
            "इसे चलाओ",
            "இதை ப்ளே பண்ணு",
            "पहले 5 सेकंड काटो",
            "hide the mail address",
            "hide the address",
            "blur my name",
            "hide the password from 0:05 to 0:20",
            "एड्रेस छुपाओ",
            "मेरा नाम छुपाओ",
            "அட்ரஸ் மறை",
            "என் பெயரை மறை",
            "पासवर्ड छुपाओ",
            "விலையை மறை",
        ],
        &Wanted::InItsWindow,
    );
    each(
        &[
            "undo",
            "undo it",
            "undo that",
            "redo",
            "वापस लो",
            "वापस लाओ",
            "வாபஸ் எடு",
        ],
        &Wanted::Undo,
    );
}

/// The video is the last thing that openctrl spoke of, and still most sentences are about something else.
#[test]
fn everything_else_has_nothing_to_do_with_it() {
    let all = [
        "",
        "stop",
        "pause",
        "go on",
        "never mind",
        "yes",
        "open the calculator",
        "open notes",
        "open my pictures",
        "take a screenshot",
        "take a picture",
        "record the screen",
        "record this window again",
        "go back",
        "go forward",
        "back",
        "next page",
        "scroll down",
        "zoom in",
        "louder",
        "mute",
        "play some music",
        "play",
        "what is in it",
        "how long is it",
        "delete the second line",
        "delete the picture",
        "the second one",
        "make it shorter",
        "make it louder",
        "hide the sidebar",
        "hide the bookmarks",
        "close it",
        "hide it",
        "write a letter to Mara",
        "send a mail to Mara",
        "copy the first line",
        "copy the text",
        "save the document",
        "कैलकुलेटर खोलो",
        "நோட்ஸ் திற",
    ];
    let found = all.iter().filter_map(|text| Some((text, wanted(text)?)));
    let found: Vec<_> = found.collect();
    assert!(found.is_empty(), "{found:#?}");
}

/// The AI pastes it into the presentation, as it does for a chat. A presentation alone has nothing to do with the video.
#[test]
fn it_goes_onto_a_slide() {
    each(
        &[
            "put it on slide 2",
            "put this video on slide 2",
            "add it to the presentation",
            "add a slide with this video",
            "cut off the first second and put it on slide 2",
            "इसे दूसरी स्लाइड पर लगाओ",
            "இதை ரெண்டாவது ஸ்லைடுல போடு",
            "इसे प्रेजेंटेशन में जोड़ो",
            "இதை ப்ரெசென்டேஷனில் சேர்",
        ],
        &Wanted::Send,
    );
    for text in [
        "make a presentation about tea",
        "add a slide about rain",
        "delete slide 4",
        "make the title on slide 1 shorter",
        "पानी पर एक प्रेजेंटेशन बनाओ",
        "தண்ணீர் பத்தி ஒரு ppt பண்ணு",
        "என் கடைசி படத்தோடு ஒரு ஸ்லைடு சேர்",
    ] {
        assert_eq!(wanted(text), None, "{text}");
    }
}

#[test]
fn another_one_of_the_library_is_not_this_one() {
    for text in ["delete number 2", "open number 3", "copy the second one"] {
        assert_eq!(wanted(text), None, "{text}");
        assert!(album::read(text).is_some(), "{text}");
    }
}

/// Nobody makes a pause between the two, so both have to be understood in one sentence.
#[test]
fn a_recording_ends_and_something_happens_with_it() {
    for (text, then, is_named) in [
        ("stop recording and save it", "save it", true),
        ("Stop recording and save it.", "save it.", true),
        ("stop the recording and save", "save", true),
        ("stop recording, and then open it", "open it", true),
        ("stop recording then copy it", "copy it", true),
        ("stop and send it to Mara", "send it to Mara", false),
        ("Stop. Save it as a gif.", "Save it as a gif.", false),
        ("stop recording and delete it", "delete it", true),
        (
            "stop recording and save it and send it to Mara",
            "save it and send it to Mara",
            true,
        ),
        (
            "stop recording and cut off the first second",
            "cut off the first second",
            true,
        ),
        ("रिकॉर्डिंग बंद करो और सेव करो", "सेव करो", true),
        ("रिकॉर्डिंग बंद करके इसे खोलो", "इसे खोलो", true),
        ("रिकॉर्डिंग रोको और उसे खोलो", "उसे खोलो", true),
        ("ரெக்கார்டிங்கை நிறுத்தி அதை திற", "அதை திற", true),
        (
            "stop recording and hide the address",
            "hide the address",
            true,
        ),
        (
            "stop recording and blur the sidebar",
            "blur the sidebar",
            true,
        ),
        ("रिकॉर्डिंग बंद करो और एड्रेस छुपाओ", "एड्रेस छुपाओ", true),
        ("recording band karo और save करो", "save करो", true),
        ("ரெக்கார்டிங்கை நிறுத்தி சேமி", "சேமி", true),
        (
            "பதிவை நிறுத்திட்டு இதை மாராவுக்கு அனுப்பு",
            "இதை மாராவுக்கு அனுப்பு",
            true,
        ),
    ] {
        assert_eq!(ends_and(text), Some(EndsAnd { then, is_named }), "{text}");
    }
}

/// They explain something, or it is for the task beside it.
#[test]
fn a_recording_goes_on_if_the_rest_is_about_something_else() {
    for text in [
        "stop recording",
        "stop",
        "stop and think about it",
        "stop here and open the calculator",
        "and now you stop it and then you press save",
        "save it",
        "never mind and save it",
        "the music stops and the lights go out",
        "pause and save it",
        "रिकॉर्डिंग बंद करो",
        "கதவை நிறுத்தி வை",
    ] {
        assert_eq!(ends_and(text), None, "{text}");
    }
}

/// Somebody who shows how a thing is done says "stop" as well, so only what nobody can explain is sure.
#[test]
fn a_recording_ends_and_something_else_begins() {
    for (text, then, is_sure) in [
        (
            "stop recording and make a presentation about water",
            "make a presentation about water",
            true,
        ),
        (
            "Stop recording. Make a presentation about water.",
            "Make a presentation about water.",
            true,
        ),
        (
            "stop the recording and open the calculator",
            "open the calculator",
            true,
        ),
        (
            "end the recording, then take a picture of this",
            "take a picture of this",
            true,
        ),
        (
            "रिकॉर्डिंग बंद करो और पानी पर एक प्रेजेंटेशन बनाओ",
            "पानी पर एक प्रेजेंटेशन बनाओ",
            true,
        ),
        ("रिकॉर्डिंग बंद करके कैलकुलेटर खोलो", "कैलकुलेटर खोलो", true),
        (
            "ரெக்கார்டிங்கை நிறுத்தி கால்குலேட்டரைத் திற",
            "கால்குலேட்டரைத் திற",
            true,
        ),
        (
            "stop recording and write to Sam that I am late",
            "write to Sam that I am late",
            false,
        ),
        (
            "stop recording and then you look at the list",
            "you look at the list",
            false,
        ),
        ("stop recording and thank you", "thank you", false),
    ] {
        let found = EndsBefore {
            then,
            is_named: true,
            is_sure,
        };
        assert_eq!(ends_before(text), Some(found), "{text}");
    }
    let found = EndsBefore {
        then: "open the calculator",
        is_named: false,
        is_sure: false,
    };
    assert_eq!(
        ends_before("stop here and open the calculator"),
        Some(found)
    );
    for text in [
        "stop recording",
        "stop recording, please",
        "stop recording and save it",
        "open the calculator and stop recording",
        "the music stops and the lights go out",
        "make a presentation about water",
    ] {
        assert_eq!(ends_before(text), None, "{text}");
    }
}
