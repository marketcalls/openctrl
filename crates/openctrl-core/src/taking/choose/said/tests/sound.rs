//! No picture at all, only what can be heard.

use super::*;

const ONLY_SOUND: Order = Order::Kind(Kind::OnlySound);

fn only_voice() -> [Order; 3] {
    [
        ONLY_SOUND,
        with(Source::Voice, true),
        with(Source::Computer, false),
    ]
}

fn only_computer() -> [Order; 3] {
    [
        ONLY_SOUND,
        with(Source::Voice, false),
        with(Source::Computer, true),
    ]
}

/// It keeps the switches, so nothing is said about them.
#[test]
fn the_name_on_the_button_is_the_word_to_say() {
    all_mean(
        &[ONLY_SOUND],
        "Only sound|only sound please|only the sound|just the sound|just sound|sound only|only audio|the sound only|without a picture|\
         without any picture|without picture|sound without a picture|make it only sound|switch to only sound|choose only sound|\
         only sound instead|I want only sound|I only want the sound|no picture, only sound|only sound, no picture|no picture just sound|\
         not a picture but only sound|take only the sound",
    );
}

#[test]
fn a_sound_that_is_named_sets_the_switches() {
    all_mean(
        &only_voice(),
        "only my voice|just my voice|my voice only|my voice without a picture|only the microphone|only my voice without a picture|\
         make it only my voice|I only want my voice|take only my voice",
    );
    all_mean(
        &only_computer(),
        "only the sound of the computer|just the computer sound|only the system sound|the sound of the computer without a picture",
    );
    all_mean(
        &[
            ONLY_SOUND,
            with(Source::Voice, true),
            with(Source::Computer, true),
        ],
        "only my voice and the sound of the computer|my voice and the sound of the computer without a picture",
    );
}

/// The same sentences begin a recording while no bar is open.
#[test]
fn who_says_record_wants_it_to_begin() {
    all_mean(
        &[ONLY_SOUND, Order::Take],
        "record only sound|record only the sound|start recording only the sound|record without a picture",
    );
    let begins = |sounds: [Order; 3]| [&sounds[..], &[Order::Take]].concat();
    all_mean(
        &begins(only_voice()),
        "record only my voice|record just my voice|Record my voice without a picture.|start recording only my voice|\
         make a recording of only my voice|only record my voice",
    );
    all_mean(
        &begins(only_computer()),
        "record only the sound of the computer",
    );
    let later = [
        &only_voice()[..],
        &[
            Order::Wait(Duration::from_secs(10)),
            Order::Then(Then::Save),
            Order::Take,
        ],
    ];
    all_mean(
        &later.concat(),
        "record only my voice in ten seconds and save it|record only my voice, in ten seconds, then save it",
    );
}

/// With a comma or without one, as whoever writes down the words happens to hear it.
#[test]
fn what_comes_with_it_is_said_in_the_same_breath() {
    let off = |source| with(source, false);
    let no_camera = [&only_voice()[..], &[off(Source::Camera)]].concat();
    all_mean(
        &no_camera,
        "only my voice, without the camera|only my voice without the camera|only my voice and no camera",
    );
    let twice = [&only_voice()[..], &[off(Source::Computer)]].concat();
    all_mean(
        &twice,
        "only my voice, no computer sound|only my voice without the sound of the computer",
    );
    all_mean(
        &[ONLY_SOUND, with(Source::Voice, true)],
        "only sound, with my voice|only sound with my voice|without a picture but with my voice",
    );
    // It has none, and the bar says so.
    all_mean(
        &[ONLY_SOUND, with(Source::Camera, true)],
        "only sound, with the camera|only sound with the camera",
    );
    all_mean(
        &[ONLY_SOUND, Order::Then(Then::Save)],
        "only sound, then save it",
    );
}

/// "Only" belongs to the sound there, and not to the picture.
#[test]
fn a_picture_with_only_one_sound_stays_a_picture() {
    let voice = [with(Source::Voice, true), with(Source::Computer, false)];
    let window = [&[Order::Window(1)][..], &voice].concat();
    all_mean(
        &window,
        "window one with only my voice|window one and only my voice|window one, only my voice",
    );
    all_mean(&voice, "with only my voice|with my voice only");
    all_mean(
        &[
            voice[0].clone(),
            voice[1].clone(),
            with(Source::Camera, true),
        ],
        "only my voice and the camera|only my voice with the camera",
    );
}

#[test]
fn only_something_else_means_what_it_meant_before() {
    all_mean(&[Order::Kind(Kind::Words)], "only the words|just the text");
    all_mean(&[Order::Window(1)], "only window one|just window one");
    all_mean(&[Order::Pointer(None)], "only the pointer");
    all_mean(&[with(Source::Camera, true)], "only the camera");
    all_mean(&[with(Source::Voice, true)], "my voice|record my voice");
    all_mean(&[with(Source::Computer, true)], "the sound");
    all_mean(&[Order::Take], "just start");
    all_mean(&[Order::Leave], "no picture|not a picture|cancel");
    all_mean(&[ONLY_SOUND, Order::Leave], "only sound, cancel");
    all_mean(&[Order::Video(true)], "not a picture but a video");
    all_mean(&[Order::Video(false)], "not a video but a picture");
    for text in [
        "only",
        "just",
        "only me",
        "only the sound of music",
        "only the sound of Mara",
        "without a picture of Mara",
        "without",
        "not a video",
    ] {
        assert_eq!(read(text), None, "{text}");
    }
}

#[test]
fn it_works_in_hindi_and_tamil() {
    all_mean(
        &[ONLY_SOUND],
        "सिर्फ आवाज़|सिर्फ़ साउंड|केवल आवाज़|sirf awaaz|sirf sound|sirf sound karo|सिर्फ ऑडियो चाहिए|சத்தம் மட்டும்|ஒலி மட்டும்|சவுண்ட் மட்டும்|sattham mattum|\
         sound mattum|சத்தம் மட்டும் எடு|बिना तस्वीर के|bina picture ke|படம் இல்லாமல்|padam illama",
    );
    all_mean(
        &only_voice(),
        "सिर्फ मेरी आवाज़|sirf meri awaaz|केवल मेरी आवाज़|என் குரல் மட்டும்|en kural mattum|என் குரலை மட்டும்",
    );
    all_mean(
        &only_computer(),
        "सिर्फ कंप्यूटर की आवाज़|sirf computer ki awaaz|கம்ப்யூட்டர் சத்தம் மட்டும்",
    );
    let begins = [&only_voice()[..], &[Order::Take]].concat();
    all_mean(
        &begins,
        "सिर्फ मेरी आवाज़ रिकॉर्ड करो|sirf meri awaaz record karo|என் குரலை மட்டும் ரெக்கார்ட் பண்ணு",
    );
}
