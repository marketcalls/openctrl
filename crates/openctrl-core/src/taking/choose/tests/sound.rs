//! Only sound: no picture, and what becomes of everything else meanwhile.

use super::video::{for_video, recorded, refused};
use super::*;
use crate::film::{self, Source, With};

const LEFT: Place = at(0.0, 0.0, 720.0, 900.0);

/// My voice, and the sound of the computer.
fn sounds(choice: &Choice) -> (bool, bool) {
    (choice.with().my_voice, choice.with().computer)
}

fn has_no_picture(choice: &Choice) -> bool {
    choice.is_video()
        && choice.is_only_sound()
        && choice.kind() == Kind::OnlySound
        && choice.area().is_none()
        && choice.frames().is_empty()
        && choice.with_grips().is_none()
        && choice.pixels().is_none()
        && choice.numbers().is_empty()
        && !choice.with().camera
        && !choice.pointer()
}

fn is_silent() -> Choice {
    let mut choice = for_video();
    said(&mut choice, "without sound");
    assert_eq!(sounds(&choice), (false, false));
    choice
}

#[test]
fn only_a_video_has_the_button_and_it_records_no_picture() {
    let mut choice = Choice::new(vec![mac()], 0, &[], &by_hand());
    assert!(!choice.kinds().contains(&Kind::OnlySound));
    said(&mut choice, "make it a video");
    let all = [Kind::Area, Kind::Window, Kind::Screen, Kind::OnlySound];
    assert_eq!(choice.kinds(), all);
    assert_eq!(Kind::OnlySound.name(), "Only sound");
    assert_eq!(said(&mut choice, "only sound"), Done::Yes);
    assert!(has_no_picture(&choice), "{choice:?}");
    assert_eq!(said(&mut choice, "start"), Done::Takes);
    let record = choice.record().unwrap();
    assert_eq!(record.what, film::What::OnlySound);
    assert_eq!(
        (record.wait, record.then),
        (film::COUNTDOWN, film::Then::Keep)
    );
    let only_computer = With {
        my_voice: false,
        computer: true,
        camera: false,
        pointer: false,
    };
    assert_eq!(record.with, only_computer);
}

#[test]
fn the_switches_stay_and_without_any_both_go_on() {
    for (before, after) in [
        ("with my voice", (true, true)),
        ("with my voice, no computer sound", (true, false)),
        ("without my voice", (false, true)),
        ("without sound", (true, true)),
    ] {
        let mut choice = for_video();
        said(&mut choice, before);
        said(&mut choice, "only sound");
        assert_eq!(sounds(&choice), after, "{before}");
    }
    let mut choice = for_video();
    said(&mut choice, "only my voice");
    assert_eq!(sounds(&choice), (true, false));
    said(&mut choice, "only the sound of the computer");
    assert_eq!(sounds(&choice), (false, true));
    said(&mut choice, "my voice");
    assert_eq!(sounds(&choice), (true, true));
}

/// A microphone that went on only because nothing else was on does not stay on in a video.
#[test]
fn what_went_on_only_for_it_goes_off_with_it() {
    for leaves in ["window one", "the left half", "the whole screen", "undo"] {
        let mut choice = is_silent();
        said(&mut choice, "only sound");
        assert_eq!(sounds(&choice), (true, true));
        said(&mut choice, leaves);
        assert_eq!(sounds(&choice), (false, false), "{leaves}");
    }
    // And it is back with it.
    let mut choice = is_silent();
    said(&mut choice, "only sound");
    said(&mut choice, "window one");
    said(&mut choice, "undo");
    assert!(has_no_picture(&choice));
    assert_eq!(sounds(&choice), (true, true));
    said(&mut choice, "without the camera");
    said(&mut choice, "window two");
    assert_eq!(sounds(&choice), (false, false), "that was no sound");
    said(&mut choice, "undo");
    // What the person has said themselves stays.
    said(&mut choice, "without the sound of the computer");
    assert_eq!(sounds(&choice), (true, false));
    said(&mut choice, "window one");
    assert_eq!(sounds(&choice), (true, false));
}

/// "Without my voice" and "only sound" in one breath: the microphone would go on in the sentence that turns it off.
#[test]
fn what_the_same_sentence_turns_off_stays_off() {
    for (text, expected) in [
        ("without my voice, only sound", (false, true)),
        ("no microphone, only sound", (false, true)),
        ("only sound, no microphone", (false, true)),
        ("without my voice, only sound, start", (false, true)),
        (
            "without the sound of the computer, only sound",
            (true, false),
        ),
        ("without sound, only sound", (false, false)),
    ] {
        let mut choice = is_silent();
        said(&mut choice, text);
        assert!(has_no_picture(&choice), "{text}");
        assert_eq!(sounds(&choice), expected, "{text}");
    }
    let why = refused(&mut is_silent(), "without sound, only sound, start");
    assert!(why.contains("“my voice”"), "{why}");
}

/// The bar shows the switch, but whoever works by voice may not look.
#[test]
fn undo_turns_nothing_on_that_the_person_has_turned_off() {
    for (sentences, expected) in [
        (&["window one", "without my voice"][..], (false, true)),
        (&["window one, without my voice"], (false, true)),
        (&["without my voice, window one"], (false, true)),
        (
            &[
                "window one",
                "turn off my voice",
                "with the sound of the computer",
            ],
            (false, true),
        ),
        (&["make it a picture", "without my voice"], (false, true)),
        (&["window one", "without sound"], (false, false)),
        (&["window one", "with the camera"], (true, true)),
    ] {
        let mut choice = is_silent();
        said(&mut choice, "only sound");
        assert_eq!(sounds(&choice), (true, true));
        for text in sentences {
            said(&mut choice, text);
        }
        said(&mut choice, "undo");
        assert!(has_no_picture(&choice), "{sentences:?}");
        assert_eq!(sounds(&choice), expected, "{sentences:?}");
        // And choosing it once more changes nothing that is on.
        if expected != (false, false) {
            said(&mut choice, "only sound");
            assert_eq!(sounds(&choice), expected, "{sentences:?}");
        }
    }
    // Also while the hand draws.
    let mut choice = is_silent();
    said(&mut choice, "only sound");
    choice.press((20.0, 700.0), 1);
    choice.drag((80.0, 880.0), true);
    said(&mut choice, "without my voice");
    choice.release((80.0, 880.0));
    said(&mut choice, "undo");
    assert!(has_no_picture(&choice));
    assert_eq!(sounds(&choice), (false, true));
}

/// A picture has no switch for the voice, so nobody would see that it is still on for the next video.
#[test]
fn what_is_turned_off_at_a_picture_is_off_in_the_next_video() {
    let mut choice = for_video();
    said(&mut choice, "window one with my voice");
    said(&mut choice, "make it a picture");
    said(&mut choice, "without my voice");
    assert!(!choice.is_video(), "that asks for no video");
    said(&mut choice, "make it a video");
    assert_eq!(sounds(&choice), (false, true));
}

/// As without the bar: the bar is gone before anybody could see that the microphone is off.
#[test]
fn what_begins_at_once_records_both() {
    for text in [
        "record only sound",
        "record without a picture",
        "only sound, start",
    ] {
        let mut choice = for_video();
        said(&mut choice, "window one");
        assert_eq!(said(&mut choice, text), Done::Takes, "{text}");
        assert_eq!(recorded(&choice), film::What::OnlySound);
        assert_eq!(sounds(&choice), (true, true), "{text}");
    }
    // Not against what the person has said or seen.
    for (before, text, expected) in [
        ("without my voice", "record only sound", (false, true)),
        (
            "without the sound of the computer",
            "record only sound",
            (true, false),
        ),
        // Without any it would record nothing.
        ("without sound", "record only sound", (true, true)),
        (
            "window one",
            "without my voice, only sound, start",
            (false, true),
        ),
        (
            "window one",
            "only sound, no microphone, start",
            (false, true),
        ),
        (
            "with my voice, no computer sound",
            "record only sound",
            (true, false),
        ),
        ("window one", "record only my voice", (true, false)),
        ("only sound", "record only sound", (false, true)),
        ("only sound", "start", (false, true)),
    ] {
        let mut choice = for_video();
        said(&mut choice, before);
        assert_eq!(said(&mut choice, text), Done::Takes, "{before}, {text}");
        assert_eq!(sounds(&choice), expected, "{before}, {text}");
    }
}

/// Three seconds of counting are short for somebody who has just said that they do not want it.
#[test]
fn nothing_begins_that_is_taken_back_in_the_same_breath() {
    for text in [
        "record only my voice, cancel",
        "record only my voice and stop",
        "record only sound, stop",
        "record only my voice. Forget it.",
        "record only my voice, close",
        "just record my voice and stop",
        "only my voice, start, cancel",
        "record this, cancel",
        "window two, start, never mind",
        "stop, now",
        "cancel, okay",
    ] {
        let mut choice = for_video();
        said(&mut choice, "window one");
        assert_eq!(said(&mut choice, text), Done::Leaves, "{text}");
    }
    for text in ["stop, record only my voice", "record only my voice, undo"] {
        let mut choice = for_video();
        said(&mut choice, "window one");
        assert_eq!(said(&mut choice, text), Done::Yes, "{text}");
    }
    let mut choice = for_video();
    assert_eq!(said(&mut choice, "start, cancel"), Done::Leaves);
}

#[test]
fn nothing_at_all_is_never_recorded() {
    let mut choice = for_video();
    said(&mut choice, "only sound");
    said(&mut choice, "without sound");
    assert!(has_no_picture(&choice), "the choice stays");
    for text in ["start", "record it"] {
        let why = refused(&mut choice, text);
        assert!(why.contains("“my voice”"), "{why}");
    }
    assert!(choice.record().is_err());
    assert!(choice.way_to_keep().is_err(), "nobody could use it");
    // Choosing it again is what somebody does who does not see why nothing happens.
    said(&mut choice, "only sound");
    assert_eq!(sounds(&choice), (true, true));
    assert_eq!(said(&mut choice, "start"), Done::Takes);
}

#[test]
fn the_camera_and_the_pointer_are_refused_with_what_helps() {
    let mut choice = for_video();
    said(&mut choice, "only my voice");
    for (text, name) in [
        ("camera", "camera"),
        ("with the camera", "camera"),
        ("with me", "camera"),
        ("with the pointer", "pointer"),
        ("pointer", "pointer"),
        ("with the sound of the computer and the camera", "camera"),
    ] {
        let why = refused(&mut choice, text);
        let helps = format!("“the whole screen with the {name}”");
        assert!(why.contains(&helps), "{text}: {why}");
        assert!(has_no_picture(&choice), "{text}");
        assert_eq!(sounds(&choice), (true, false), "{text}");
        let mut helped = choice.clone();
        said(&mut helped, helps.trim_matches(['“', '”']));
        assert!(!helped.is_only_sound() && helped.area().is_some(), "{text}");
        assert!(helped.with().has(match name {
            "camera" => Source::Camera,
            _ => Source::Pointer,
        }));
    }
    // It has none already, so nobody has to hear of it.
    assert_eq!(said(&mut choice, "without the camera"), Done::Yes);
    // The words for it can come first.
    assert_eq!(said(&mut choice, "with the camera, window one"), Done::Yes);
    assert!(choice.with().camera && !choice.is_only_sound());
}

#[test]
fn a_picture_brings_back_the_camera_and_the_pointer() {
    for (text, kind) in [
        ("window one", Kind::Window),
        ("a window", Kind::Window),
        ("the whole screen", Kind::Screen),
        ("screen one", Kind::Screen),
        ("the left half", Kind::Area),
        ("the browser window", Kind::Window),
    ] {
        let mut choice = for_video();
        said(&mut choice, "with the camera");
        said(&mut choice, "only sound");
        assert!(!choice.with().camera && !choice.pointer());
        said(&mut choice, text);
        assert_eq!(choice.kind(), kind, "{text}");
        assert!(choice.is_video(), "{text}");
        assert!(choice.with().camera && choice.pointer(), "{text}");
    }
}

#[test]
fn what_changes_an_area_says_that_there_is_none() {
    let mut choice = for_video();
    said(&mut choice, "only sound");
    for text in ["bigger", "a little lower", "more", "800 by 600"] {
        let why = refused(&mut choice, text);
        assert!(!why.contains("Nothing is chosen"), "{text}: {why}");
        assert!(why.contains("“window one”"), "{text}: {why}");
        assert!(has_no_picture(&choice));
    }
}

#[test]
fn undo_takes_it_back_and_brings_it_back() {
    let mut choice = for_video();
    said(&mut choice, "the left half");
    said(&mut choice, "only sound");
    // It is the same choice, and one step.
    said(&mut choice, "only my voice");
    said(&mut choice, "with the sound of the computer");
    said(&mut choice, "undo");
    assert_eq!(area(&choice), LEFT);
    assert_eq!(sounds(&choice), (true, true), "a switch is no step");
    said(&mut choice, "only sound");
    said(&mut choice, "window two");
    said(&mut choice, "undo");
    assert!(has_no_picture(&choice));
    said(&mut choice, "undo");
    assert_eq!(area(&choice), LEFT);
    said(&mut choice, "undo");
    assert_eq!(choice.area(), None);
    assert!(!choice.is_only_sound());
}

#[test]
fn a_picture_is_as_it_was_before() {
    let mut choice = for_video();
    said(&mut choice, "only sound");
    said(&mut choice, "make it a picture");
    assert!(!choice.is_video() && !choice.is_only_sound());
    assert_eq!((choice.kind(), choice.area()), (Kind::Area, None));
    assert!(refused(&mut choice, "take it").contains("Nothing is chosen"));
    // With everything that was set for it, also if they never pressed "Video".
    let mut choice = Choice::new(vec![mac()], 0, &[], &by_hand());
    said(&mut choice, "the left half, with the pointer");
    said(&mut choice, "only the words");
    said(&mut choice, "only my voice");
    assert!(has_no_picture(&choice));
    said(&mut choice, "make it a picture");
    assert_eq!((choice.kind(), area(&choice)), (Kind::Words, LEFT));
    assert!(choice.pointer());
    // "Undo" brings the sound back, and one more the picture.
    said(&mut choice, "undo");
    assert!(has_no_picture(&choice));
    said(&mut choice, "undo");
    assert!(!choice.is_video());
    assert_eq!((choice.kind(), area(&choice)), (Kind::Words, LEFT));
    // A picture that is taken at once is no recording.
    said(&mut choice, "only my voice");
    assert_eq!(said(&mut choice, "take a picture"), Done::Takes);
    assert_eq!(choice.take().unwrap().what, What::Area(LEFT));
}

/// "Area" is a picture, too. Who pressed the wrong button finds what they have drawn.
#[test]
fn the_button_for_an_area_finds_the_one_from_before() {
    let mut choice = for_video();
    said(&mut choice, "the left half");
    said(&mut choice, "only sound");
    said(&mut choice, "area");
    assert_eq!(area(&choice), LEFT);
    let mut choice = for_video();
    said(&mut choice, "only sound");
    said(&mut choice, "area");
    assert_eq!((choice.kind(), choice.area()), (Kind::Area, None));
}

#[test]
fn a_video_that_is_asked_for_again_stays_only_sound() {
    let mut choice = for_video();
    said(&mut choice, "only sound");
    said(&mut choice, "video");
    assert!(has_no_picture(&choice));
    for text in ["a long page", "only the words", "then copy the words"] {
        refused(&mut choice, text);
        assert!(has_no_picture(&choice), "{text}");
    }
    assert_eq!(said(&mut choice, "start recording"), Done::Takes);
    assert_eq!(recorded(&choice), film::What::OnlySound);
}

#[test]
fn the_mouse_goes_back_to_a_picture() {
    let mut choice = is_silent();
    said(&mut choice, "with the camera");
    said(&mut choice, "only sound");
    // A window below the mouse, as if nothing were chosen, also if the whole screen was before.
    let window = at(400.0, 300.0, 600.0, 400.0);
    assert_eq!(choice.under((900.0, 600.0)), Under::Window(window));
    assert_eq!(choice.press((20.0, 880.0), 1), Done::Yes);
    choice.release((20.0, 880.0));
    assert!(has_no_picture(&choice), "nothing is there");
    choice.press((900.0, 600.0), 1);
    choice.drag((901.0, 601.0), false);
    assert!(has_no_picture(&choice), "the hand was not quite still");
    choice.release((901.0, 601.0));
    assert_eq!(recorded(&choice), film::What::Window(72));
    assert!(choice.with().camera && choice.pointer());
    assert_eq!(sounds(&choice), (false, false));
    said(&mut choice, "undo");
    assert!(has_no_picture(&choice));
    choice.press((20.0, 700.0), 1);
    choice.drag((80.0, 880.0), true);
    assert!(!choice.is_only_sound(), "they see what they draw");
    choice.release((80.0, 880.0));
    assert_eq!(area(&choice), at(20.0, 700.0, 60.0, 180.0));
}

/// The screen is not dark with only sound, so nobody sees yet that the first click of the two has chosen a window.
#[test]
fn a_double_click_only_brings_the_picture_back() {
    let on_notes = (900.0, 600.0);
    let mut choice = for_video();
    said(&mut choice, "only sound");
    choice.press(on_notes, 1);
    choice.release(on_notes);
    assert_eq!(choice.press(on_notes, 2), Done::Yes);
    choice.release(on_notes);
    assert_eq!(recorded(&choice), film::What::Window(72));
    // Now they see it, and it begins as always.
    choice.press(on_notes, 1);
    choice.release(on_notes);
    assert_eq!(choice.press(on_notes, 2), Done::Takes);
}

/// The hand still holds the button when the voice says that there is no picture.
#[test]
fn it_counts_in_the_middle_of_drawing() {
    let mut choice = for_video();
    said(&mut choice, "window one");
    choice.press((20.0, 700.0), 1);
    choice.drag((80.0, 880.0), true);
    said(&mut choice, "only sound");
    assert!(has_no_picture(&choice) && !choice.is_pulled());
    choice.drag((85.0, 885.0), true);
    choice.release((85.0, 885.0));
    assert!(has_no_picture(&choice), "the hand has come too late");
    said(&mut choice, "undo");
    assert_eq!(area(&choice), at(20.0, 700.0, 60.0, 180.0));
    said(&mut choice, "undo");
    assert_eq!(recorded(&choice), film::What::Window(71));
    // A press that has not drawn anything yet.
    said(&mut choice, "only sound");
    choice.press((900.0, 600.0), 1);
    said(&mut choice, "only my voice");
    choice.release((900.0, 600.0));
    assert!(has_no_picture(&choice));
    // A sentence that changes nothing does not take the area out of the hand.
    said(&mut choice, "window one");
    choice.press((20.0, 700.0), 1);
    choice.drag((80.0, 880.0), true);
    refused(&mut choice, "only sound, window nine");
    assert!(choice.is_pulled());
    choice.release((90.0, 890.0));
    assert_eq!(choice.kind(), Kind::Area);
}

#[test]
fn a_way_with_a_name_brings_back_its_sounds() {
    for (words, expected) in [
        ("only my voice", (true, false)),
        ("only the sound of the computer", (false, true)),
        ("only my voice and the sound of the computer", (true, true)),
    ] {
        let mut choice = for_video();
        said(&mut choice, words);
        said(&mut choice, "in ten seconds, then save it");
        let way = choice.way_to_keep().unwrap();
        let note = Preset {
            name: "voice note".into(),
            way: way.clone(),
        };
        let mut again = for_video();
        said(&mut again, "the left half with the camera");
        let use_it = Order::Preset(note);
        assert_eq!(again.give(std::slice::from_ref(&use_it)), Done::Yes);
        assert!(has_no_picture(&again), "{words}");
        assert_eq!(again.preset(), Some("voice note"));
        assert_eq!(sounds(&again), expected, "{words}");
        assert_eq!(again.way(), way, "{words}");
        let record = again.record().unwrap();
        assert_eq!(record.wait, Duration::from_secs(10));
        assert_eq!(record.then, film::Then::Save);
        // It says nothing about the camera and the pointer.
        said(&mut again, "undo");
        assert_eq!(area(&again), LEFT);
        assert!(again.with().camera && again.pointer());
        // And another one leaves it.
        again.give(&[use_it]);
        let report = Preset {
            name: "report picture".into(),
            way: Way::default(),
        };
        again.give(&[Order::Preset(report)]);
        assert!(!again.is_video() && !again.is_only_sound());
    }
}

/// What was there when the button went down was a recording, whatever they have said since.
#[test]
fn undo_after_a_pull_brings_back_a_recording() {
    let mut choice = for_video();
    said(&mut choice, "only sound");
    choice.press((20.0, 700.0), 1);
    choice.drag((80.0, 880.0), true);
    said(&mut choice, "make it a picture");
    choice.release((80.0, 880.0));
    assert!(!choice.is_video());
    said(&mut choice, "undo");
    assert!(has_no_picture(&choice));
}

/// Whatever comes after what, and in the middle of a pull: nothing silent is recorded, no picture that nobody sees, and no voice that
/// the person has turned off.
#[test]
fn no_order_of_words_and_clicks_breaks_it() {
    let words = [
        "only sound",
        "only my voice",
        "without sound",
        "my voice",
        "window one",
        "the left half",
        "the whole screen",
        "bigger",
        "undo",
        "make it a picture",
        "make it a video",
        "a long page",
        "only the words",
        "with the camera",
        "without the pointer",
        "area",
        "without my voice",
        "with the sound of the computer",
        "without my voice, only sound",
        "window one, without my voice",
    ];
    let points = [(20.0, 880.0), (900.0, 600.0), (300.0, 250.0), (1439.0, 5.0)];
    let mut next = 7_u32;
    let mut any = |count: usize| {
        next = next.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (next >> 16) as usize % count
    };
    for _ in 0..2_000 {
        let mut choice = for_video();
        let mut voice_is_off = false;
        for _ in 0..25 {
            match any(6) {
                0 => drop(choice.press(points[any(4)], 1)),
                1 => choice.drag(points[any(4)], true),
                2 => choice.release(points[any(4)]),
                _ => {
                    let text = words[any(words.len())];
                    if said(&mut choice, text) == Done::Yes {
                        let turns_on = ["only sound", "only my voice", "my voice"].contains(&text);
                        let turns_off =
                            text == "without sound" || text.contains("without my voice");
                        voice_is_off = !turns_on && (voice_is_off || turns_off);
                    }
                }
            }
            let what = format!("{choice:?}");
            assert!(!voice_is_off || !choice.with().my_voice, "{what}");
            let only_sound = choice.is_only_sound();
            assert_eq!(only_sound, choice.kind() == Kind::OnlySound, "{what}");
            if only_sound {
                assert!(has_no_picture(&choice), "{what}");
            }
            if let Ok(record) = choice.record()
                && choice.is_video()
            {
                let is_sound = record.what == film::What::OnlySound;
                assert_eq!(is_sound, only_sound, "{what}");
                let With {
                    my_voice, computer, ..
                } = record.with;
                assert!(!is_sound || my_voice || computer, "{what}");
            }
        }
    }
}

/// On both displays nothing is chosen, and the next choice is on the one where the person is.
#[test]
fn it_needs_no_display() {
    let record = film::Record::of(film::What::AreaByHand);
    let mut choice = Choice::of_video(two(), 1, &[], &record);
    said(&mut choice, "only sound");
    assert!(has_no_picture(&choice));
    said(&mut choice, "the whole screen");
    assert_eq!(recorded(&choice), film::What::Display(2));
    let mut choice = Choice::of_video(Vec::new(), 0, &[], &record);
    said(&mut choice, "only sound");
    assert_eq!(recorded(&choice), film::What::OnlySound);
}

/// The display with the bar is not always the one that they have worked on.
#[test]
fn a_picture_comes_back_on_the_display_where_it_was() {
    let record = film::Record::of(film::What::AreaByHand);
    for before in ["screen two", "the left half of screen two"] {
        let mut choice = Choice::of_video(two(), 0, &[], &record);
        said(&mut choice, before);
        said(&mut choice, "only sound");
        let mut whole = choice.clone();
        said(&mut whole, "the whole screen");
        assert_eq!(recorded(&whole), film::What::Display(2), "{before}");
        said(&mut choice, "the right half");
        assert!(area(&choice).x < 0.0, "{before}: {:?}", area(&choice));
    }
}
