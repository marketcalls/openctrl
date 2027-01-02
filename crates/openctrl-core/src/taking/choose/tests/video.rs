//! The same area, for a video.

use super::*;
use crate::film::{self, Record, Source, With};

/// As the desktop tells them: each window has a number of its own.
fn numbered() -> Vec<ShownWindow> {
    let all = shown().windows.into_iter().enumerate();
    all.map(|(at, it)| ShownWindow {
        number: 70 + at as u64,
        ..it
    })
    .collect()
}

pub(super) fn for_video() -> Choice {
    let record = Record::of(film::What::AreaByHand);
    Choice::of_video(vec![mac()], 0, &numbered(), &record)
}

pub(super) fn recorded(choice: &Choice) -> film::What {
    choice.record().unwrap().what
}

pub(super) fn refused(choice: &mut Choice, text: &str) -> String {
    match said(choice, text) {
        Done::No(why) => why,
        done => panic!("{text}: {done:?}"),
    }
}

#[test]
fn a_video_shows_what_was_chosen() {
    let mut choice = for_video();
    assert!(choice.is_video());
    assert!(refused(&mut choice, "start").contains("Nothing is chosen"));
    assert!(choice.record().is_err());
    for (text, what) in [
        // It goes along when its window moves, so it is no area.
        ("window two", film::What::Window(72)),
        ("the browser window", film::What::Window(73)),
        ("a window", film::What::Window(71)),
        ("the whole screen", film::What::Display(1)),
        (
            "the left half",
            film::What::Area(at(0.0, 0.0, 720.0, 900.0)),
        ),
    ] {
        assert_eq!(said(&mut choice, text), Done::Yes, "{text}");
        assert_eq!(recorded(&choice), what, "{text}");
    }
    assert_eq!(said(&mut choice, "start"), Done::Takes);
    // What a click chooses is a window, too.
    said(&mut choice, "a window");
    choice.press((900.0, 600.0), 1);
    choice.release((900.0, 600.0));
    assert_eq!(recorded(&choice), film::What::Window(72));
    // And once it is pulled at, it is an area.
    said(&mut choice, "a little lower");
    assert!(matches!(recorded(&choice), film::What::Area(_)));
}

#[test]
fn what_is_recorded_with_it_can_be_said() {
    let mut choice = for_video();
    assert_eq!(choice.with(), With::default());
    said(
        &mut choice,
        "the left half with my voice and the camera, without the pointer",
    );
    let all = With {
        my_voice: true,
        computer: true,
        camera: true,
        pointer: false,
    };
    assert_eq!(choice.with(), all);
    assert!(!choice.pointer());
    said(&mut choice, "no camera");
    said(&mut choice, "pointer");
    choice.give(&[Order::With(Source::Computer, None)]);
    let record = choice.record().unwrap();
    assert_eq!(
        record.with,
        With {
            my_voice: true,
            computer: false,
            camera: false,
            pointer: true,
        }
    );
    // Half a sentence changes nothing here either.
    refused(&mut choice, "with the camera, window nine");
    assert_eq!(choice.with(), record.with);
}

/// The countdown is there so that nobody records what they did not want to.
#[test]
fn it_counts_down_and_is_kept_unless_they_say_more() {
    let mut choice = for_video();
    said(&mut choice, "the left half");
    let record = choice.record().unwrap();
    assert_eq!(
        (record.wait, record.then),
        (film::COUNTDOWN, film::Then::Keep)
    );
    said(&mut choice, "no wait, then save it");
    let record = choice.record().unwrap();
    assert_eq!(
        (record.wait, record.then),
        (film::COUNTDOWN, film::Then::Save)
    );
    said(&mut choice, "in ten seconds, then edit it");
    let record = choice.record().unwrap();
    assert_eq!(
        (record.wait, record.then),
        (Duration::from_secs(10), film::Then::Edit)
    );
    // What they have said before the screen became dark counts as well.
    let before = Record {
        with: With {
            my_voice: true,
            ..With::default()
        },
        then: film::Then::Copy,
        wait: Duration::from_secs(20),
        ..Record::of(film::What::AreaByHand)
    };
    let mut choice = Choice::of_video(vec![mac()], 0, &numbered(), &before);
    said(&mut choice, "window one");
    let what = film::What::Window(71);
    assert_eq!(choice.record().unwrap(), Record { what, ..before });
}

#[test]
fn a_picture_becomes_a_video_and_a_picture_again() {
    let mut choice = Choice::new(vec![mac()], 0, &numbered(), &by_hand());
    assert!(!choice.is_video());
    assert_eq!(choice.kinds(), Kind::OF_PICTURE);
    said(&mut choice, "window two, then copy it");
    said(&mut choice, "make it a video");
    assert!(choice.is_video());
    assert_eq!(choice.kinds(), Kind::OF_VIDEO);
    assert_eq!(recorded(&choice), film::What::Window(72), "still this one");
    assert_eq!(choice.record().unwrap().then, film::Then::Keep);
    assert!(choice.pointer(), "a video has it, and a picture has not");
    said(&mut choice, "make it a picture");
    assert!(!choice.pointer());
    assert_eq!(choice.take().unwrap().then, Then::Copy);
    // Only a video has a voice.
    said(&mut choice, "with my voice");
    assert!(choice.is_video() && choice.with().my_voice);
    // A picture is never a recording.
    assert_eq!(said(&mut choice, "take a picture"), Done::Takes);
    assert!(!choice.is_video());
    assert_eq!(said(&mut choice, "record it"), Done::Takes);
    assert!(choice.is_video());
}

#[test]
fn what_only_a_picture_has_is_refused_with_what_helps() {
    let mut choice = for_video();
    for text in ["a long page", "only the words", "then copy the words"] {
        let why = refused(&mut choice, text);
        assert!(why.contains("“make it a picture”"), "{why}");
    }
    // And what was chosen for a picture becomes what comes next to it.
    let mut choice = Choice::new(vec![mac()], 0, &numbered(), &by_hand());
    said(&mut choice, "a long page");
    said(&mut choice, "make it a video");
    assert_eq!(recorded(&choice), film::What::Window(71));
    said(&mut choice, "make it a picture");
    said(&mut choice, "the left half");
    said(&mut choice, "only the words");
    said(&mut choice, "make it a video");
    assert_eq!(choice.kind(), Kind::Area);
}

/// Both systems record one display at a time.
#[test]
fn a_video_is_of_one_display() {
    let record = Record::of(film::What::AreaByHand);
    let mut choice = Choice::of_video(two(), 1, &[], &record);
    said(&mut choice, "the whole screen");
    assert_eq!(recorded(&choice), film::What::Display(2), "where they are");
    assert_eq!(choice.frames(), [two()[1].place]);
    choice.press((100.0, 100.0), 1);
    choice.release((100.0, 100.0));
    assert_eq!(recorded(&choice), film::What::Display(1));
    // An area ends at the edge of its display, and that can be seen before it begins.
    choice.press((-300.0, 100.0), 1);
    choice.drag((500.0, 400.0), true);
    choice.release((500.0, 400.0));
    assert_eq!(area(&choice), at(0.0, 100.0, 500.0, 300.0));
    assert_eq!(
        recorded(&choice),
        film::What::Area(at(0.0, 100.0, 500.0, 300.0))
    );
    let mut choice = Choice::new(two(), 0, &[], &by_hand());
    said(&mut choice, "all screens");
    assert_eq!(choice.frames().len(), 2);
    said(&mut choice, "make it a video");
    assert_eq!(choice.frames(), [two()[0].place]);
}

#[test]
fn an_own_way_of_recording_sets_everything_but_the_area() {
    let mut choice = Choice::new(vec![mac()], 0, &numbered(), &by_hand());
    let way = Way {
        what: preset::What::VideoOfWindow,
        pointer: true,
        my_voice: true,
        camera: true,
        wait_seconds: 10,
        then: preset::Then::Keep,
        ..Way::default()
    };
    let lesson = Preset {
        name: "lesson video".into(),
        way: way.clone(),
    };
    assert_eq!(choice.give(&[Order::Preset(lesson)]), Done::Yes);
    assert!(choice.is_video());
    assert_eq!(choice.preset(), Some("lesson video"));
    assert_eq!(choice.way(), way);
    let record = choice.record().unwrap();
    assert_eq!(record.what, film::What::Window(71));
    assert!(record.with.my_voice && record.with.camera && !record.with.computer);
    assert_eq!(record.wait, Duration::from_secs(10));
    said(&mut choice, "without my voice");
    assert_eq!(choice.preset(), None);
    // And one for a picture makes it a picture.
    let report = Preset {
        name: "report picture".into(),
        way: Way::default(),
    };
    choice.give(&[Order::Preset(report)]);
    assert!(!choice.is_video());
}

/// The way that the bar keeps under a name is the one that it finds again.
#[test]
fn every_way_of_recording_comes_back_as_it_was() {
    for kind in ["an area", "a window", "the whole screen"] {
        for more in [
            "with my voice",
            "without sound",
            "then edit it",
            "then copy it",
        ] {
            let mut choice = for_video();
            said(&mut choice, "the left half");
            said(&mut choice, kind);
            said(&mut choice, more);
            let way = choice.way();
            let kept = Preset {
                name: "lesson".into(),
                way: way.clone(),
            };
            let mut again = Choice::new(vec![mac()], 0, &numbered(), &by_hand());
            again.give(&[Order::Preset(kept)]);
            assert_eq!(again.way(), way, "{kind}, {more}");
            assert_eq!(again.with(), choice.with(), "{kind}, {more}");
        }
    }
}
