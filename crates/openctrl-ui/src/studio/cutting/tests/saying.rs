//! What the person says to the video, and what is done only after something else.

use super::*;
use openctrl_core::Progress;
use openctrl_core::editor::Area;
use openctrl_core::film::Part;
use openctrl_picture::{Thing, ThingKind};

/// A made-up mail address and a price, as they stand in every picture of the video.
pub fn something_to_read(desk: &Desk) {
    let word = |name: &str, y| Thing {
        name: name.into(),
        kind: ThingKind::Word { first: true },
        area: Area {
            x: 200.0,
            y,
            width: 180.0,
            height: 24.0,
        },
    };
    let address = concat!("mara", "@", "example.org");
    *desk.films.things.lock().unwrap() = vec![word(address, 100.0), word("Price", 300.0)];
}

pub fn hidden(desk: &Desk) -> Vec<Part> {
    let played = desk.films.played.lock();
    let changes = played.changes.as_ref();
    let hidden = changes.into_iter().flat_map(|it| it.hidden.iter());
    hidden.map(|it| it.during).collect()
}

fn sent(desk: &Desk) -> Vec<AboutVideo> {
    desk.engine.videos.take()
}

#[gpui::test]
fn the_ai_is_asked_about_the_moment_in_which_they_spoke(cx: &mut TestAppContext) {
    let desk = opened(cx);
    desk.films.played.lock().time = Millis(12_000);
    desk.hears("make the boring part before this shorter somehow", cx);
    let asked = sent(&desk);
    let [AboutVideo::Orders(asked)] = &asked[..] else {
        panic!("{asked:?}");
    };
    assert_eq!(asked.seen.here.0, 12_000);
    desk.films.played.lock().time = Millis(30_000);
    let orders = ForStudio::OrdersForVideo("cut out from 2 seconds before here to here".into());
    desk.engine_shows(Scene::Studio(orders), cx);
    let played = desk.films.played.lock();
    let cuts = &played.changes.as_ref().unwrap().cuts;
    assert_eq!(cuts[0].part, Part::between(Millis(10_000), Millis(12_000)));
}

/// "Number 2" could be another cut by then.
#[gpui::test]
fn an_answer_about_the_video_from_before_counts_for_nothing(cx: &mut TestAppContext) {
    let desk = opened(cx);
    desk.hears("make the boring part before this shorter somehow", cx);
    desk.hears("cut from 12 to 18 seconds", cx);
    did(&desk);
    let orders = ForStudio::OrdersForVideo("cut out from 0:20 to 0:30".into());
    desk.studio
        .update(cx, |studio, cx| studio.opens(orders, cx));
    cx.run_until_parked();
    assert!(desk.line(cx).contains("has changed in the meantime"));
    assert!(did(&desk).is_empty());
}

/// Nobody saves what still shows the address, however fast they speak.
#[gpui::test]
fn something_is_hidden_by_its_name_before_anything_else_happens(cx: &mut TestAppContext) {
    let desk = opened(cx);
    something_to_read(&desk);
    desk.films.played.lock().time = Millis(5_000);
    let all = ["hide the mail address from here to the end", "save it"];
    let can_stop = desk.hears_at_once(&all, cx);
    assert_eq!(can_stop, [true, true], "it waits for the picture");
    assert!(desk.films.read.lock().unwrap().contains(&Millis(5_000)));
    assert_eq!(
        hidden(&desk),
        [Part::between(Millis(5_000), Millis(48_000))]
    );
    assert_eq!(did(&desk), ["keep 0 cuts", "save"]);
}

/// Its words stand at another place there.
#[gpui::test]
fn the_picture_is_read_to_which_they_go_first(cx: &mut TestAppContext) {
    let desk = opened(cx);
    something_to_read(&desk);
    desk.hears("go to 20 seconds and hide the price", cx);
    assert!(desk.films.read.lock().unwrap().contains(&Millis(20_000)));
    assert_eq!(hidden(&desk).len(), 1);
    assert_eq!(desk.films.played.lock().time, Millis(20_000));
}

#[gpui::test]
fn what_follows_something_that_does_not_work_is_not_done(cx: &mut TestAppContext) {
    let desk = opened(cx);
    something_to_read(&desk);
    desk.hears_at_once(&["hide the birthday", "save it", "send it to Mara"], cx);
    assert!(
        desk.line(cx).contains(said::NOR_THE_REST),
        "{}",
        desk.line(cx)
    );
    assert!(did(&desk).is_empty() && sent(&desk).is_empty());
    desk.hears("hide the birthday and send it to Mara", cx);
    assert!(desk.line(cx).contains("birthday"));
    assert!(sent(&desk).is_empty());
}

#[gpui::test]
fn stop_counts_as_long_as_the_picture_is_read(cx: &mut TestAppContext) {
    let desk = opened(cx);
    something_to_read(&desk);
    desk.hears_at_once(&["hide the price", "save it", "stop"], cx);
    assert!(hidden(&desk).is_empty() && did(&desk).is_empty());
    assert!(!desk.can_stop(cx));
    desk.hears("hide the price", cx);
    assert_eq!(hidden(&desk).len(), 1, "the next one counts again");
}

/// It is about what makes itself heard, and then about the file.
#[gpui::test]
fn stop_is_for_the_video_that_plays_and_then_for_the_file(cx: &mut TestAppContext) {
    let desk = opened(cx);
    desk.hears("save it", cx);
    let goes_on = |cx: &mut TestAppContext| {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
        desk.can_stop(cx)
    };
    desk.hears("play it", cx);
    desk.hears("stop", cx);
    assert!(!desk.films.played.lock().plays && goes_on(cx));
    desk.hears("stop", cx);
    assert!(!goes_on(cx));
    assert!(desk.engine.submitted.borrow().is_empty());
}

/// With all that was done to it, and only if all of that worked.
#[gpui::test]
fn somebody_gets_the_video_as_it_is_now(cx: &mut TestAppContext) {
    let desk = opened(cx);
    something_to_read(&desk);
    desk.hears("hide the mail address and send it to Mara", cx);
    assert_eq!(hidden(&desk).len(), 1);
    assert_eq!(did(&desk), ["keep 0 cuts"]);
    let send = |words: &str| AboutVideo::Send(words.into(), id());
    let [AboutVideo::Send(wish, of)] = &sent(&desk)[..] else {
        panic!("nothing was sent");
    };
    assert_eq!((wish.words.as_str(), of), ("send it to Mara", &id()));
    desk.hears("send it to Mara", cx);
    assert_eq!(
        format!("{:?}", sent(&desk)),
        format!("{:?}", [send("send it to Mara")])
    );
    desk.hears("put it on slide 2", cx);
    assert_eq!(
        format!("{:?}", sent(&desk)),
        format!("{:?}", [send("put it on slide 2")])
    );
    // An AI may have to think about the first half, and never about who gets it.
    desk.hears("make the boring part shorter and send it to Mara", cx);
    let [AboutVideo::Orders(asked)] = &sent(&desk)[..] else {
        panic!("nobody was asked");
    };
    assert_eq!(asked.words, "make the boring part shorter");
    let orders = ForStudio::OrdersForVideo("cut out from 0:12 to 0:18".into());
    desk.engine_shows(Scene::Studio(orders), cx);
    assert!(matches!(&sent(&desk)[..], [AboutVideo::Send(..)]));
}

#[gpui::test]
fn it_goes_into_the_app_from_before_and_once_more(cx: &mut TestAppContext) {
    let desk = opened(cx);
    desk.hears("insert it", cx);
    assert!(matches!(&sent(&desk)[..], [AboutVideo::Insert(it)] if *it == id()));
    desk.studio
        .update(cx, |studio, cx| studio.opens(ForStudio::InsertAgain, cx));
    cx.run_until_parked();
    assert!(matches!(&sent(&desk)[..], [AboutVideo::Insert(it)] if *it == id()));
}

/// "Delete it" can be about a part of it, so that is for the AI.
#[gpui::test]
fn the_library_does_what_the_window_does_not_know(cx: &mut TestAppContext) {
    let desk = opened(cx);
    desk.hears("add the word lesson to this video", cx);
    let words = |desk: &Desk| desk.pictures.cards.lock().unwrap()[0].own_words.clone();
    assert_eq!(words(&desk), ["lesson"]);
    desk.hears("delete it", cx);
    assert!(is_open(&desk, cx));
    sent(&desk);
    desk.hears("delete this video", cx);
    assert!(!is_open(&desk, cx));
    assert_eq!(desk.films.played.lock().closed, 2);
    assert_eq!(desk.pictures.cards.lock().unwrap().len(), 1);
    assert!(press(&desk, Action::Undo, cx));
    assert_eq!(desk.pictures.cards.lock().unwrap().len(), 2);
    assert!(sent(&desk).is_empty());
}

/// Each of them works, or none.
#[gpui::test]
fn several_in_one_sentence_are_one_step(cx: &mut TestAppContext) {
    let desk = opened(cx);
    desk.hears("cut from 12 to 18 seconds and mute the computer", cx);
    desk.hears("undo", cx);
    assert_eq!(did(&desk), ["keep 1 cuts", "keep 0 cuts"]);
    desk.hears("cut from 12 to 18 seconds and hide the price", cx);
    let line = desk.line(cx);
    assert!(
        line.contains("changed nothing") && line.contains("price"),
        "{line}"
    );
    assert!(did(&desk).is_empty());
}

/// While a task runs, only what the window does by itself is for it.
#[gpui::test]
fn a_task_goes_on_meanwhile(cx: &mut TestAppContext) {
    let desk = opened(cx);
    let working = desk.works(cx);
    desk.studio.update(cx, |studio, cx| {
        studio.in_film_window(cx, |_, window, _| window.activate_window());
    });
    desk.hears("cut from 12 to 18 seconds", cx);
    assert_eq!(did(&desk), ["keep 1 cuts"]);
    assert_eq!(desk.shown(cx), Some(working.clone()));
    for words in ["send it to Mara", "insert it"] {
        desk.hears(words, cx);
        assert!(sent(&desk).is_empty(), "{words}");
        assert!(desk.engine.added.take().is_empty(), "{words}");
    }
    for words in [
        "hide the roadmap",
        "cut from 2 hours to 3 hours",
        "undo the last nine things",
    ] {
        desk.hears(words, cx);
        let told = desk.was_told(cx).unwrap_or_default();
        assert!(!told.is_empty(), "{words}");
        assert_eq!(desk.shown(cx), Some(working.clone()), "{words}");
    }
    // The task may be a letter, and only the AI can know.
    desk.hears("make the boring part shorter somehow", cx);
    assert_eq!(
        desk.engine.added.take(),
        ["make the boring part shorter somehow"]
    );
    desk.engine.works.set(false);
    desk.engine_shows(
        Scene::Done {
            progress: Progress::default(),
            text: "Done".into(),
            undo: None,
        },
        cx,
    );
    for _ in 0..40 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(500));
        cx.run_until_parked();
    }
    let all = sent(&desk);
    assert!(
        matches!(&all[..], [AboutVideo::Send(..), AboutVideo::Insert(_)]),
        "{all:?}"
    );
}

/// "Pause" is for the video that they hear, and nothing else has to wait for that.
#[gpui::test]
fn a_pause_of_the_video_is_none_of_the_task(cx: &mut TestAppContext) {
    let desk = opened(cx);
    desk.works(cx);
    desk.studio.update(cx, |studio, cx| {
        studio.in_film_window(cx, |_, window, _| window.activate_window());
    });
    for pause in ["pause", "pause it", "hold on"] {
        desk.hears("play it", cx);
        assert!(desk.films.played.lock().plays);
        desk.engine.pressed.take();
        desk.hears(pause, cx);
        assert!(!desk.films.played.lock().plays, "{pause}");
        let pressed = desk.engine.pressed.take();
        assert_eq!(pressed, [Action::Resume], "it waited only for the words");
    }
    desk.hears("pause", cx);
    assert!(desk.engine.pressed.take().is_empty(), "nothing plays");
}
