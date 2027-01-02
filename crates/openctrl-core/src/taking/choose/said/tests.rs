mod sound;

use super::changes::Side;
use super::*;
use crate::film::Source;
use crate::taking::choose::{Change, Much};

fn only(text: &str) -> Option<Order> {
    let mut all = read(text)?;
    let first = all.pop();
    all.is_empty().then_some(first)?
}

fn part(left: f32, top: f32, width: f32, height: f32) -> Order {
    let part = Part {
        left,
        top,
        width,
        height,
    };
    Order::Part(part, Of::Here)
}

fn moved(right: f32, down: f32, much: Much) -> Order {
    Order::Change(Change::moved(right, down, much))
}

fn grown(width: f32, height: f32, much: Much) -> Order {
    Order::Change(Change::grown(width, height, much))
}

fn at(side: Side, by: f32, much: Much) -> Order {
    Order::Change(Change {
        sides: side.out(by),
        much,
    })
}

/// All of these in one language or another mean this one thing.
fn all_mean(expected: &[Order], texts: &str) {
    for text in texts.split('|').map(str::trim) {
        assert_eq!(read(text).as_deref(), Some(expected), "{text}");
    }
}

#[test]
fn a_window_a_screen_and_a_part_of_it_can_be_said() {
    all_mean(
        &[Order::Kind(Kind::Area)],
        "Area|an area|draw an area|choose an area",
    );
    all_mean(
        &[Order::Kind(Kind::Window)],
        "Window.|the window|show the windows|this window",
    );
    all_mean(
        &[Order::Kind(Kind::Screen)],
        "the whole screen|Whole screen|everything|the full screen|all screens",
    );
    all_mean(
        &[Order::Kind(Kind::LongPage)],
        "a long page|Long page|the whole page|this whole page",
    );
    all_mean(
        &[Order::Kind(Kind::Words)],
        "only the words|Words|just the text|the words",
    );
    all_mean(
        &[Order::Window(3)],
        "window three|Window 3.|the third window|window number three|three|number 3|the 3rd window",
    );
    all_mean(
        &[Order::Window(2)],
        "the second window|window two|the second one",
    );
    all_mean(
        &[Order::Windows(1, 3)],
        "from the first to the third window|window one to window three|from window 1 to 3|windows one and three",
    );
    all_mean(
        &[Order::Display(Some(2))],
        "screen two|the second screen|the other screen",
    );
    all_mean(&[Order::Display(None)], "this screen");
    all_mean(
        &[part(0.0, 0.0, 0.5, 1.0)],
        "the left half|left half|the left side",
    );
    all_mean(
        &[part(0.0, 0.5, 1.0, 0.5)],
        "the lower half|the bottom half",
    );
    all_mean(
        &[part(0.5, 0.0, 0.5, 0.5)],
        "top right corner|the top right corner|the upper right quarter|top right",
    );
    all_mean(&[part(0.25, 0.25, 0.5, 0.5)], "the middle");
    all_mean(
        &[Order::Named("calculator".into())],
        "the calculator window|the window of the calculator",
    );
    all_mean(
        &[Order::Last],
        "the last area|the same area again|same as last time",
    );
    let Some(Order::Part(_, of)) = only("the left half of window two") else {
        panic!();
    };
    assert_eq!(of, Of::Window(2));
    let Some(Order::Part(_, of)) = only("the left half of it") else {
        panic!();
    };
    assert_eq!(of, Of::It);
}

#[test]
fn an_area_is_changed_by_voice() {
    all_mean(
        &[grown(1.0, 1.0, Much::ONE)],
        "bigger|make it bigger|larger",
    );
    all_mean(
        &[grown(-1.0, -1.0, Much::LITTLE)],
        "a little smaller|make it a bit smaller",
    );
    all_mean(&[grown(1.0, 0.0, Much::ONE)], "wider|make it wider");
    all_mean(
        &[grown(1.0, 0.0, Much::Pixels(50.0))],
        "50 pixels wider|wider by fifty pixels",
    );
    all_mean(
        &[moved(0.0, 1.0, Much::LITTLE)],
        "a little lower|a little bit down|move it down a little",
    );
    all_mean(
        &[moved(-1.0, 0.0, Much::ONE)],
        "left|to the left|move it to the left",
    );
    all_mean(
        &[moved(1.0, 0.0, Much::FAR)],
        "much further to the right|far to the right",
    );
    all_mean(&[moved(0.0, -1.0, Much::ONE)], "up|higher|move it up");
    all_mean(
        &[at(Side::Left, 1.0, Much::ONE)],
        "more on the left|bigger on the left|the left edge to the left",
    );
    all_mean(
        &[at(Side::Bottom, -1.0, Much::LITTLE)],
        "a little less at the bottom|the bottom edge up a little",
    );
    all_mean(&[Order::More(Much::ONE)], "more|even more");
    all_mean(&[Order::More(Much::LITTLE)], "a little more");
    all_mean(
        &[Order::Size(800.0, 600.0)],
        "800 by 600|make it 800 by 600 pixels|eight hundred by six hundred",
    );
    all_mean(&[Order::Back], "undo|undo that|go back");
    all_mean(
        &[grown(1.0, 1.0, Much::ONE), moved(0.0, 1.0, Much::LITTLE)],
        "bigger and a little lower|bigger, a little lower",
    );
}

#[test]
fn how_it_is_taken_can_be_said_and_then_that_it_is() {
    all_mean(
        &[Order::Take],
        "take it|Take it now.|ok|done|that's it|now|start|begin|start now",
    );
    all_mean(
        &[Order::Leave],
        "cancel|never mind|stop|don't take it|no picture|close it",
    );
    all_mean(
        &[Order::Wait(Duration::from_secs(5))],
        "in five seconds|wait five seconds|after 5 seconds|five seconds|in a few seconds",
    );
    all_mean(&[Order::Wait(Duration::ZERO)], "no wait|don't wait|at once");
    all_mean(
        &[Order::Pointer(Some(true))],
        "with the pointer|show the pointer|pointer on|with the mouse pointer",
    );
    all_mean(
        &[Order::Pointer(Some(false))],
        "without the pointer|no pointer|turn off the pointer",
    );
    all_mean(&[Order::Pointer(None)], "pointer");
    all_mean(&[Order::Then(Then::Copy)], "then copy it|then copy");
    all_mean(&[Order::Then(Then::Edit)], "then open the editor");
    all_mean(
        &[Order::Then(Then::Copy), Order::Take],
        "copy it|copy|and copy it",
    );
    all_mean(&[Order::Then(Then::Words), Order::Take], "copy the words");
    all_mean(
        &[Order::Wait(Duration::from_secs(5)), Order::Take],
        "take it in five seconds|in five seconds take it",
    );
    all_mean(
        &[Order::Window(3), Order::Pointer(Some(true)), Order::Take],
        "take window three with the pointer",
    );
    all_mean(
        &[
            Order::Kind(Kind::Screen),
            Order::Wait(Duration::from_secs(3)),
            Order::Then(Then::Copy),
            Order::Take,
        ],
        "take the whole screen in three seconds and copy it",
    );
    all_mean(
        &[
            part(0.0, 0.0, 0.5, 1.0),
            Order::Pointer(Some(true)),
            Order::Take,
        ],
        "the left half, with the pointer, take it",
    );
}

/// Whoever says both wants nothing to begin, whichever of them comes first.
#[test]
fn a_sentence_that_takes_it_back_takes_nothing() {
    all_mean(
        &[Order::Leave],
        "take it, cancel|stop, now|cancel, okay|start and stop",
    );
    all_mean(
        &[Order::Window(3), Order::Leave],
        "take window three, never mind|take window three, don't take it",
    );
    all_mean(
        &[Order::Video(true), Order::Window(3), Order::Leave],
        "record window three, cancel|record window three and stop",
    );
    all_mean(&[Order::Window(3), Order::Back], "take window three, undo");
    // These say first what they do not want, and then what they want.
    all_mean(
        &[Order::Back, Order::Take],
        "undo and take it|undo, take it",
    );
    all_mean(&[Order::Video(true)], "no picture, a video");
    all_mean(
        &[Order::Video(true), Order::Window(3), Order::Take],
        "no picture, record window three",
    );
}

#[test]
fn the_most_common_sentences_work_in_hindi_and_tamil() {
    all_mean(
        &[Order::Window(3)],
        "तीसरी विंडो|window teen|teesri window|விண்டோ மூணு|மூணாவது விண்டோ|moonavathu window|konjam window moonu",
    );
    all_mean(
        &[Order::Kind(Kind::Screen)],
        "पूरी स्क्रीन|poori screen|முழு ஸ்கிரீன்|muzhu screen",
    );
    all_mean(
        &[Order::Kind(Kind::LongPage)],
        "पूरा पेज|lamba page|நீளமான பக்கம்|முழு பக்கம்",
    );
    all_mean(
        &[Order::Kind(Kind::Words)],
        "सिर्फ टेक्स्ट|sirf text|எழுத்து மட்டும்|text mattum",
    );
    all_mean(
        &[part(0.0, 0.0, 0.5, 1.0)],
        "बायाँ आधा|aadha left|இடது பாதி|left paathi",
    );
    all_mean(
        &[part(0.5, 0.0, 0.5, 0.5)],
        "ऊपर दायाँ कोना|upar right corner|மேல் வலது மூலை",
    );
    all_mean(
        &[Order::Windows(1, 3)],
        "पहली से तीसरी विंडो तक|pehli window se teesri window tak|முதல் விண்டோல இருந்து மூணாவது விண்டோ வரை",
    );
    all_mean(
        &[grown(1.0, 1.0, Much::ONE)],
        "बड़ा करो|bada karo|பெருசாக்கு|perusa pannu",
    );
    all_mean(
        &[grown(1.0, 0.0, Much::ONE)],
        "चौड़ा करो|chauda karo|அகலமாக்கு",
    );
    all_mean(
        &[moved(0.0, 1.0, Much::LITTLE)],
        "थोड़ा नीचे|thoda neeche karo|கொஞ்சம் கீழே|konjam keezhe",
    );
    all_mean(
        &[moved(-1.0, 0.0, Much::ONE)],
        "बाईं तरफ|left karo|இடது பக்கமா",
    );
    all_mean(
        &[Order::Pointer(Some(true))],
        "पॉइंटर के साथ|pointer ke saath|pointer ஓட|பாயிண்டர் உடன்",
    );
    all_mean(
        &[Order::Wait(Duration::from_secs(5))],
        "पाँच सेकंड में|paanch second mein|அஞ்சு நொடியில்|5 seconds la",
    );
    all_mean(&[Order::Take], "ले लो|le lo|ठीक है|எடு|edu|photo lo");
    all_mean(
        &[Order::Leave],
        "रहने दो|cancel karo|रद्द करो|வேண்டாம்|vendam|விடு|cancel பண்ணு",
    );
    all_mean(
        &[Order::Window(2), Order::Take],
        "दूसरी विंडो लो|rendavathu window edu",
    );
    all_mean(
        &[Order::Wait(Duration::from_secs(5)), Order::Take],
        "पाँच सेकंड बाद लो|anju nodila edu",
    );
}

#[test]
fn a_size_has_the_same_sign_as_a_sum() {
    all_mean(
        &[Order::Size(12.0, 12.0)],
        "12 by 12|12 x 12|twelve by twelve",
    );
    all_mean(&[Order::Window(3)], "3|3.|window 3|number 3");
}

/// These are for somebody else, and the area stays as it is.
#[test]
fn what_means_something_else_is_left_alone() {
    for text in [
        "",
        "...",
        "open the calculator",
        "write a message to Mara",
        "what is the weather like",
        "send it to Mara",
        "scroll down",
        "turn the volume up",
        "window or screen",
        "bigger smaller",
        "the left edge down",
        "window zero",
        "in five hours",
        "wait 20 minutes",
        "not bigger",
        "take it to the bank",
        // Sums, and without their signs they would be numbers of windows.
        "8 + 3",
        "1+1",
        "2 * 4",
        "3.5",
        "12 times 12",
        "what is 1 + 1",
        "कैलकुलेटर खोलो",
        "கால்குலேட்டர் திற",
    ] {
        assert_eq!(read(text), None, "{text}");
    }
}

fn with(source: Source, is_on: bool) -> Order {
    Order::With(source, Some(is_on))
}

#[test]
fn it_can_be_a_video_or_a_picture() {
    all_mean(
        &[Order::Video(true)],
        "Video|make it a video|a video instead|as a video|switch to video|record a video|make a video|not a picture but a video",
    );
    all_mean(
        &[Order::Video(false)],
        "Picture|make it a picture|a picture instead|a screenshot|switch to picture|make it a photo",
    );
    // A picture is never a recording, whatever stands in the bar, and the other way round.
    all_mean(
        &[Order::Video(false), Order::Take],
        "take a picture|take the picture|take a photo now",
    );
    all_mean(
        &[Order::Video(false), Order::Window(3), Order::Take],
        "take a picture of window three",
    );
    all_mean(
        &[Order::Video(true), Order::Take],
        "record|record it|record this now|start recording|start the recording|start to record|film it|start the video",
    );
    all_mean(
        &[Order::Video(true), Order::Window(3), Order::Take],
        "record window three|film the third window|make a video of window three",
    );
}

#[test]
fn what_is_recorded_with_a_video_can_be_said() {
    all_mean(
        &[with(Source::Voice, true)],
        "My voice|with my voice|my voice on|turn on my voice|turn the microphone on|record my voice|with the microphone",
    );
    all_mean(
        &[with(Source::Voice, false)],
        "without my voice|no microphone|my voice off|turn off my voice|mute the microphone|leave out my voice|don't record my voice",
    );
    all_mean(
        &[with(Source::Computer, true)],
        "Sound of the computer|with the sound of the computer|computer sound on|the system sound",
    );
    all_mean(
        &[with(Source::Camera, true)],
        "Camera|with the camera|camera on|show the camera|with me",
    );
    all_mean(
        &[with(Source::Camera, false)],
        "without the camera|no camera|turn the camera off|camera off",
    );
    all_mean(
        &[with(Source::Voice, false), with(Source::Computer, false)],
        "without sound|no sound",
    );
    all_mean(
        &[
            with(Source::Voice, true),
            with(Source::Camera, true),
            Order::Pointer(Some(false)),
        ],
        "with my voice and the camera but without the pointer|with my voice, the camera, no pointer",
    );
    all_mean(
        &[
            Order::Video(true),
            Order::Window(3),
            with(Source::Voice, true),
            Order::Wait(Duration::from_secs(10)),
            Order::Take,
        ],
        "record window three with my voice in ten seconds|record window three with my voice, in ten seconds",
    );
    all_mean(
        &[
            part(0.0, 0.0, 0.5, 1.0),
            with(Source::Voice, true),
            Order::Pointer(Some(true)),
            Order::Then(Then::Save),
        ],
        "the left half with my voice and the pointer, then save it",
    );
    all_mean(
        &[Order::Kind(Kind::Window), with(Source::Voice, true)],
        "a window with my voice|window with my voice|विंडो एक मेरी आवाज़ के साथ",
    );
    all_mean(&[Order::Named("camera".into())], "the camera window");
    for text in [
        "me",
        "everything in order",
        "with Mara",
        "no idea",
        "the sound of music",
        "mute the sound",
    ] {
        assert_eq!(read(text), None, "{text}");
    }
}

#[test]
fn a_video_works_in_hindi_and_tamil() {
    all_mean(
        &[Order::Video(true)],
        "वीडियो|वीडियो बनाओ|video banao|வீடியோ|வீடியோ எடு|வீடியோ ஆக்கு",
    );
    all_mean(&[Order::Video(false)], "फोटो बनाओ|படமா ஆக்கு|picture banao");
    all_mean(
        &[with(Source::Voice, true)],
        "मेरी आवाज़ के साथ|meri awaaz ke saath|मेरी आवाज़|என் குரலோட|என் குரலுடன்|என் குரல்",
    );
    all_mean(
        &[with(Source::Computer, true)],
        "कंप्यूटर की आवाज़ के साथ|computer ki awaaz|கம்ப்யூட்டர் சத்தம்",
    );
    all_mean(
        &[with(Source::Camera, false)],
        "बिना कैमरे के|कैमरा बंद करो|camera band karo|कैमरा नहीं चाहिए|கேமரா இல்லாம|கேமரா வேண்டாம்|camera vendam",
    );
    all_mean(
        &[with(Source::Camera, true)],
        "कैमरा चालू करो|camera on karo|कैमरे के साथ|கேமரா உடன்",
    );
    all_mean(
        &[Order::Take],
        "शुरू करो|शुरू|shuru karo|ஆரம்பி|ஸ்டார்ட் பண்ணு|thodangu",
    );
    all_mean(
        &[Order::Video(true), Order::Take],
        "रिकॉर्डिंग शुरू करो|रिकॉर्ड करो|recording shuru karo|ரெக்கார்டிங் ஆரம்பி|ரெக்கார்ட் பண்ணு",
    );
    all_mean(
        &[Order::Window(2), with(Source::Voice, true)],
        "दूसरी विंडो मेरी आवाज़ के साथ|ரெண்டாவது விண்டோ என் குரலோட",
    );
}
