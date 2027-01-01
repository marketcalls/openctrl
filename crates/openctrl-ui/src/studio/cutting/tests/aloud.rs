//! While the video plays, the microphone hears it as well.

use super::*;
use crate::studio::Plays;
use crate::studio::cutting::aloud::SAY_AGAIN;
use crate::voice::{Aside, Open, Spoke};
use openctrl_core::Wish;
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

/// The microphone is on without a key. What is heard of the video itself does not get here.
fn goes_on_listening(desk: &Desk, level: f32, cx: &mut TestAppContext) {
    let open = Open {
        level,
        ..Open::default()
    };
    desk.hear(Moment::Open(open), cx);
}

/// Somebody begins to speak beside the video, and the ears know it a little later.
fn begins_beside(desk: &Desk, ago: f64, cx: &mut TestAppContext) -> Instant {
    goes_on_listening(desk, 0.6, cx);
    let since = Instant::now() - Duration::from_secs_f64(ago);
    desk.hear(Moment::Aside(Aside::Speaks(since)), cx);
    // Between two words.
    goes_on_listening(desk, 0.0, cx);
    since
}

fn spoke(desk: &Desk, since: Instant, words: &str, by_name: bool, cx: &mut TestAppContext) {
    let wish = Wish::spoken(words, None);
    let spoke = Spoke {
        since,
        wish,
        by_name,
    };
    desk.hear(Moment::Aside(Aside::Spoke(spoke)), cx);
    goes_on_listening(desk, 0.0, cx);
}

fn hears_beside(desk: &Desk, words: &str, cx: &mut TestAppContext) {
    let since = begins_beside(desk, 1.0, cx);
    spoke(desk, since, words, false, cx);
}

fn start(desk: &Desk) -> Option<Millis> {
    let played = desk.films.played.lock();
    played.changes.as_ref().map(|changes| changes.start)
}

#[gpui::test]
fn whoever_speaks_makes_it_silent_and_here_is_where_the_sentence_began(cx: &mut TestAppContext) {
    let desk = opened(cx);
    for by_name in [false, true] {
        plays_at(&desk, 20, cx);
        let since = begins_beside(&desk, 2.0, cx);
        assert!(is_silent(&desk), "before the sentence is over");
        assert!((at(&desk) - 18.0).abs() < 0.5, "{}", at(&desk));
        spoke(&desk, since, "cut off everything before here", by_name, cx);
        assert_eq!(did(&desk).len(), 1, "it is kept");
        let start = start(&desk).unwrap();
        assert!(start.0.abs_diff(18_000) < 500, "{start:?}");
        assert!(is_silent(&desk));
        desk.hears("undo that", cx);
        did(&desk);
    }
    assert!(desk.engine.submitted.borrow().is_empty() && desk.engine.added.borrow().is_empty());
}

/// A word that only makes it silent, and then whatever they want. "Here" stays where the word began.
#[gpui::test]
fn a_short_word_makes_it_silent_and_the_rest_may_come_later(cx: &mut TestAppContext) {
    let desk = opened(cx);
    for (words, by_name) in [("here", false), ("Stop.", false), ("", true)] {
        desk.hears("go to 10 seconds", cx);
        plays_at(&desk, 20, cx);
        let since = begins_beside(&desk, 2.0, cx);
        spoke(&desk, since, words, by_name, cx);
        assert!(is_silent(&desk));
        desk.hears_by_itself("cut off everything before here", cx);
        let start = start(&desk).unwrap();
        assert!(start.0.abs_diff(18_000) < 500, "{words}: {start:?}");
        desk.hears("undo that", cx);
    }
}

/// A door, or a word that got lost. It goes on where it was, and not before the noise: if that was the video, it would never come further.
#[gpui::test]
fn after_a_noise_it_goes_on(cx: &mut TestAppContext) {
    let desk = opened(cx);
    plays_at(&desk, 20, cx);
    let since = begins_beside(&desk, 2.0, cx);
    assert!(is_silent(&desk));
    spoke(&desk, since, "", false, cx);
    assert!(!is_silent(&desk));
    assert_eq!(at(&desk), 20.0);
    // But not if it did not play before.
    desk.hears("stop", cx);
    hears_beside(&desk, "", cx);
    assert!(is_silent(&desk));
}

/// A video can say "openctrl, delete it". What nobody can take back, or what goes to somebody else, has to be said while it is silent.
#[gpui::test]
fn what_may_do_harm_has_to_be_said_once_more(cx: &mut TestAppContext) {
    for words in [
        "delete this video",
        "send it to Mara",
        "insert it",
        "open the browser",
        "make it look nicer",
    ] {
        let desk = opened(cx);
        plays_at(&desk, 20, cx);
        hears_beside(&desk, words, cx);
        assert!(is_silent(&desk), "{words}");
        assert_eq!(desk.line(cx), SAY_AGAIN, "{words}");
        assert!(did(&desk).is_empty(), "{words}");
        assert!(desk.pictures.did().is_empty(), "{words}");
        assert!(desk.engine.submitted.borrow().is_empty(), "{words}");
        assert!(desk.engine.videos.borrow().is_empty(), "{words}");
    }
}

/// The loudspeaker of some computers sounds so odd that the ears take its voice for somebody else. Then it stops twice, and not all the time.
#[gpui::test]
fn whoever_is_wrong_twice_listens_only_for_what_counts(cx: &mut TestAppContext) {
    let desk = opened(cx);
    for (seconds, words) in [(10, "and here they say"), (20, "what it costs")] {
        plays_at(&desk, seconds, cx);
        hears_beside(&desk, words, cx);
        assert!(is_silent(&desk));
    }
    plays_at(&desk, 30, cx);
    let since = begins_beside(&desk, 1.0, cx);
    assert!(!is_silent(&desk));
    spoke(&desk, since, "for two nights", false, cx);
    assert!(!is_silent(&desk));
    hears_beside(&desk, "pause", cx);
    assert!(is_silent(&desk));
    // That was the person, so everything counts again.
    plays_at(&desk, 40, cx);
    begins_beside(&desk, 1.0, cx);
    assert!(is_silent(&desk));
}

/// Somebody says "stop" in the video. It goes back to that word, and it would never come any further.
#[gpui::test]
fn what_the_video_says_itself_stops_it_only_once(cx: &mut TestAppContext) {
    let desk = opened(cx);
    plays_at(&desk, 20, cx);
    hears_beside(&desk, "stop", cx);
    assert!(is_silent(&desk));
    for _ in 0..2 {
        desk.hears("play it", cx); // from there on
        desk.films.played.lock().time = Millis(20_000);
        hears_beside(&desk, "stop", cx);
        assert!(!is_silent(&desk), "it says that there");
        assert_eq!(at(&desk), 20.0);
        desk.hears("stop", cx);
        desk.films.played.lock().time = Millis(19_000);
    }
}

/// Somebody looks for the exact place, and says "stop" there again and again.
#[gpui::test]
fn whoever_says_stop_twice_at_the_same_place_is_heard(cx: &mut TestAppContext) {
    let desk = opened(cx);
    for _ in 0..3 {
        desk.hears("go to 15 seconds", cx);
        plays_at(&desk, 20, cx);
        hears_beside(&desk, "stop", cx);
        assert!(is_silent(&desk));
    }
}

/// The sound of the room reaches the microphone all the time.
#[gpui::test]
fn nothing_makes_it_silent_before_somebody_speaks(cx: &mut TestAppContext) {
    let desk = opened(cx);
    plays_at(&desk, 5, cx);
    for level in [0.2, 0.0, 0.8] {
        goes_on_listening(&desk, level, cx);
        assert!(!is_silent(&desk), "{level}");
    }
}

/// The bar was closed in the middle of the sentence, and nobody tells any more what it was.
#[gpui::test]
fn it_is_over_when_nobody_listens_any_more(cx: &mut TestAppContext) {
    let desk = opened(cx);
    plays_at(&desk, 20, cx);
    begins_beside(&desk, 2.0, cx);
    let closed = Moment::Closed {
        why: String::new(),
        pauses: false,
    };
    desk.hear(closed, cx);
    assert!(is_silent(&desk));
    desk.films.played.lock().time = Millis(30_000);
    desk.hears("cut off everything before here", cx);
    assert_eq!(start(&desk), Some(Millis(30_000)));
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
    hears_beside(&desk, "here", cx);
    assert!(desk.engine.added.borrow().is_empty());
    plays_at(&desk, 30, cx);
    hears_beside(&desk, "stop", cx);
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
