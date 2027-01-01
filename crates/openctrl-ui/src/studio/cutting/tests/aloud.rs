//! While the video plays, the microphone hears it as well.

use super::*;
use crate::studio::Plays;
use crate::voice::{Aside, Open};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// It plays, and is at this moment.
fn plays_at(desk: &Desk, seconds: u64, cx: &mut TestAppContext) {
    desk.hears("play it", cx);
    desk.films.played.lock().time = Millis(seconds * 1000);
}

fn is_silent(desk: &Desk) -> bool {
    !desk.films.played.lock().plays
}

fn at(desk: &Desk) -> f64 {
    desk.films.played.lock().time.0 as f64 / 1000.0
}

/// The microphone is on without a key, and this is what the ears make of what they heard beside the video.
fn hears_beside(desk: &Desk, ago: f64, stops: bool, cx: &mut TestAppContext) {
    let open = Open {
        plays: true,
        own: true,
        level: 0.6,
        ..Open::default()
    };
    desk.hear(Moment::Open(open), cx);
    let since = Instant::now() - Duration::from_secs_f64(ago);
    desk.hear(Moment::Aside(Aside::Silent { since, stops }), cx);
}

#[gpui::test]
fn a_short_word_only_makes_it_silent_and_here_is_where_the_word_began(cx: &mut TestAppContext) {
    let desk = opened(cx);
    plays_at(&desk, 20, cx);
    hears_beside(&desk, 2.0, true, cx);
    assert!(is_silent(&desk));
    assert!((at(&desk) - 18.0).abs() < 0.5, "{}", at(&desk));
    assert!(did(&desk).is_empty());
    assert!(desk.engine.submitted.borrow().is_empty() && desk.engine.added.borrow().is_empty());
    desk.hears_by_itself("cut off everything before here", cx);
    assert_eq!(did(&desk).len(), 1, "it is kept");
    let start = desk.films.played.lock().changes.as_ref().unwrap().start;
    assert!(start.0.abs_diff(18_000) < 500, "{start:?}");
}

/// Its own voice would end it after the first word.
#[gpui::test]
fn the_sound_of_the_video_alone_does_not_end_it(cx: &mut TestAppContext) {
    let desk = opened(cx);
    plays_at(&desk, 5, cx);
    for level in [0.2, 0.0, 0.8] {
        let open = Open {
            plays: true,
            own: true,
            level,
            ..Open::default()
        };
        desk.hear(Moment::Open(open), cx);
        assert!(!is_silent(&desk), "{level}");
    }
}

/// Somebody says "stop" in the video. It goes back to that word, and it would never come any further.
#[gpui::test]
fn what_the_video_says_itself_stops_it_only_once(cx: &mut TestAppContext) {
    let desk = opened(cx);
    plays_at(&desk, 20, cx);
    hears_beside(&desk, 1.0, true, cx);
    assert!(is_silent(&desk));
    for _ in 0..2 {
        plays_at(&desk, 20, cx);
        hears_beside(&desk, 1.0, true, cx);
        assert!(!is_silent(&desk), "it says that there");
    }
    plays_at(&desk, 26, cx);
    hears_beside(&desk, 1.0, true, cx);
    assert!(is_silent(&desk), "somewhere else it is another word");
}

/// Keys and the name are never the video.
#[gpui::test]
fn whoever_calls_or_holds_the_keys_is_heard_at_once(cx: &mut TestAppContext) {
    let desk = opened(cx);
    for moment in [Moment::Starting, Moment::Called(Instant::now())] {
        plays_at(&desk, 20, cx);
        desk.hear(moment, cx);
        assert!(is_silent(&desk));
        desk.hear(Moment::Over(Default::default()), cx);
        assert!(is_silent(&desk), "it plays on when they say so");
        plays_at(&desk, 30, cx);
        desk.hears("stop", cx);
        assert!(is_silent(&desk));
    }
}

/// A "stop" ends a task as well, whoever said it.
#[gpui::test]
fn a_stop_beside_the_video_is_also_for_a_task(cx: &mut TestAppContext) {
    let desk = opened(cx);
    plays_at(&desk, 20, cx);
    desk.engine.works.set(true);
    hears_beside(&desk, 1.0, false, cx);
    assert!(desk.engine.added.borrow().is_empty(), "“here”");
    plays_at(&desk, 30, cx);
    hears_beside(&desk, 1.0, true, cx);
    assert_eq!(*desk.engine.added.borrow(), ["stop"]);
    assert!(is_silent(&desk));
}

/// The ears send only a plain "stop" then.
#[gpui::test]
fn a_stop_during_a_call_makes_it_silent(cx: &mut TestAppContext) {
    let desk = opened(cx);
    plays_at(&desk, 20, cx);
    let open = Open {
        taken: true,
        ..Open::default()
    };
    desk.hear(Moment::Open(open), cx);
    desk.hear(Moment::Aside(Aside::Stop), cx);
    assert!(is_silent(&desk));
}

/// Or they would take its voice for the person.
#[gpui::test]
fn the_ears_hear_when_it_plays(cx: &mut TestAppContext) {
    let desk = opened(cx);
    let told = Rc::new(RefCell::new(Vec::new()));
    let hears = told.clone();
    cx.update(|cx| {
        cx.subscribe(&desk.studio, move |_, Plays(now), _| {
            hears.borrow_mut().push(*now);
        })
        .detach();
    });
    desk.hears("play it", cx);
    assert_eq!(told.take(), [true]);
    desk.hears("stop", cx);
    assert_eq!(told.take(), [false]);
    desk.hears("play it", cx);
    // It comes to its end by itself.
    desk.films.played.lock().plays = false;
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert_eq!(told.take(), [true, false]);
    desk.hears("play it", cx);
    desk.hears("close it", cx);
    assert_eq!(told.take(), [true, false]);
}
