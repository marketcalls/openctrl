//! The sentences that begin a recording, and those that only sound like it. A recording that nobody wanted is the worst that can
//! happen here, so the second list is as important as the first one.

use super::*;
use crate::film::{COUNTDOWN, During, Record, Then, What, With};
use std::time::Duration;

/// In short words, so that a list of sentences can be read at once.
fn described(record: &Record) -> String {
    let With {
        my_voice,
        computer,
        camera,
        pointer,
    } = record.with;
    let mut all = match &record.what {
        What::Front => "front".to_string(),
        What::App(name) => format!("app {name}"),
        What::Window(number) => format!("window {number}"),
        What::Screen => "screen".into(),
        What::Display(number) => format!("display {number}"),
        What::Area(_) => "a place".into(),
        What::AreaByHand => "by hand".into(),
        What::OnlySound => "sound".into(),
    };
    for (is_on, name) in [
        (my_voice, "voice"),
        (computer, "computer"),
        (camera, "camera"),
        (pointer, "pointer"),
    ] {
        if is_on {
            all.push_str(&format!(" +{name}"));
        }
    }
    if record.wait != COUNTDOWN {
        all.push_str(&format!(" in {}", record.wait.as_secs()));
    }
    match record.then {
        Then::Keep => {}
        then => all.push_str(&format!(" {then:?}")),
    }
    all
}

#[test]
fn a_recording_is_asked_for() {
    for (text, expected) in [
        ("record this window", "front +computer +pointer"),
        ("Record this window.", "front +computer +pointer"),
        (
            "Can you please record this window?",
            "front +computer +pointer",
        ),
        (
            "record the screen with my voice",
            "screen +voice +computer +pointer",
        ),
        (
            "record the whole screen with the sound of the computer and the camera in the corner",
            "screen +computer +camera +pointer",
        ),
        ("record an area", "by hand +computer +pointer"),
        ("record a part of the screen", "by hand +computer +pointer"),
        ("record only my voice", "sound +voice"),
        ("record my voice", "sound +voice"),
        ("record just my voice only", "sound +voice"),
        (
            "record my voice and the sound of the computer",
            "sound +voice +computer",
        ),
        ("record only the sound of the computer", "sound +computer"),
        ("make a video of this page", "front +computer +pointer"),
        (
            "start recording in ten seconds",
            "front +computer +pointer in 10",
        ),
        ("start recording", "front +computer +pointer"),
        (
            "In 10 seconds, start recording the screen",
            "screen +computer +pointer in 10",
        ),
        ("record my screen", "screen +computer +pointer"),
        ("record the second display", "display 2 +computer +pointer"),
        ("record the notes app", "app notes +computer +pointer"),
        ("record the screen without sound", "screen +pointer"),
        (
            "record the screen with my voice but without the sound of the computer",
            "screen +voice +pointer",
        ),
        (
            "record this window with my voice and my face",
            "front +voice +computer +camera +pointer",
        ),
        (
            "record this window with only my voice",
            "front +voice +pointer",
        ),
        ("record this window without the pointer", "front +computer"),
        (
            "record the screen and my voice",
            "screen +voice +computer +pointer",
        ),
        (
            "record my voice and the screen",
            "screen +voice +computer +pointer",
        ),
        (
            "Record the screen with my voice, the sound of the computer and the camera.",
            "screen +voice +computer +camera +pointer",
        ),
        ("record this window with no sound", "front +pointer"),
        ("record this window without any sound", "front +pointer"),
        (
            "record this window without the pointer and the clicks",
            "front +computer",
        ),
        ("start a screen recording", "front +computer +pointer"),
        ("record what I do", "screen +computer +pointer"),
        (
            "record this window and save it",
            "front +computer +pointer Save",
        ),
        (
            "make a video of this window with my voice and open it",
            "front +voice +computer +pointer Edit",
        ),
        ("record a video of this window", "front +computer +pointer"),
        (
            "start a recording of the screen",
            "screen +computer +pointer",
        ),
        ("I want to record the screen", "screen +computer +pointer"),
    ] {
        let record = read(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(described(&record), expected, "{text}");
        assert_eq!(crate::local::read(text), None, "{text}");
        assert!(crate::touch::read(text).is_none(), "{text}");
    }
}

#[test]
fn record_has_other_meanings() {
    for text in [
        "",
        "record",
        "record this song",
        "record a song",
        "record this call",
        "record the call with Sam",
        "record the meeting",
        "record this macro",
        "record a macro",
        "record my steps",
        "record my lesson video",
        "record my lesson",
        "record a voice message",
        "record the temperature",
        "record the score in the sheet",
        "record me",
        "record my face",
        "record an album",
        "set a new record",
        "the world record",
        "show me the last recording",
        "open the recording",
        "delete the recording",
        "stop recording",
        "stop the recording",
        "don't record this window",
        "do not record the screen",
        "never record my voice",
        "record nothing",
        "take a picture of this window",
        "take a screenshot",
        "make a video of a cat on a table",
        "make a video about dogs",
        "make a film about Chennai",
        "play the recording",
        "film",
        "record the button",
        "record this window with my brother",
        "record this window with my voice my brother",
        "record this window in 11 minutes",
        "how do I record my screen",
        "did you record this window",
        "he said record this window",
        "start recording the sales in the sheet",
        "record this window and send it to Sam",
        "record this window every day",
        "record this window and delete the mails",
    ] {
        assert_eq!(read(text), None, "{text}");
    }
}

#[test]
fn a_longer_countdown_counts_and_a_shorter_one_does_not() {
    let wait = |text: &str| read(text).map(|it| it.wait);
    assert_eq!(wait("record this window in one second"), Some(COUNTDOWN));
    assert_eq!(
        wait("record this window in one minute"),
        Some(Duration::from_secs(60))
    );
}

#[test]
fn a_recording_can_be_steered_while_it_runs() {
    for (text, meant) in [
        ("Stop.", Some(During::Stop)),
        ("stop it", Some(During::Stop)),
        ("stop recording", Some(During::Stop)),
        ("Stop the recording, please.", Some(During::Stop)),
        ("that is all", Some(During::Stop)),
        ("That's all.", Some(During::Stop)),
        ("रुको", Some(During::Stop)),
        ("Wait.", Some(During::Pause)),
        ("Pause", Some(During::Pause)),
        ("please pause", Some(During::Pause)),
        ("hold on", Some(During::Pause)),
        ("pause the recording", Some(During::Pause)),
        ("Go on.", Some(During::GoOn)),
        ("continue", Some(During::GoOn)),
        ("resume recording", Some(During::GoOn)),
        ("throw it away", Some(During::ThrowAway)),
        ("delete the recording", Some(During::ThrowAway)),
        ("mark this", Some(During::Mark)),
        ("Mark this place, please.", Some(During::Mark)),
        ("remember this moment", Some(During::Mark)),
        // What a person says in their video
        ("then we stop the machine", None),
        ("a short pause is good for you", None),
        ("one second", None),
        ("never mind", None),
        ("leave it", None),
        ("no, don't do that", None),
        // Who names the task means only that.
        ("stop the task", None),
        ("cancel the task", None),
        ("stop working", None),
        ("try again", None),
        ("do it", None),
        ("that is all you need to know", None),
        ("throw the dough away", None),
        ("delete the video", None),
        ("mark the page", None),
        ("thanks", None),
        ("", None),
    ] {
        assert_eq!(during(text), meant, "{text}");
    }
}
