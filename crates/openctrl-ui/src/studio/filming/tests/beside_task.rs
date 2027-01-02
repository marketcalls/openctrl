//! A recording that ends while a task works, or right after it.

use super::*;
use std::sync::atomic::Ordering;

pub fn after(seconds: u64, cx: &mut TestAppContext) {
    for _ in 0..seconds * 2 {
        cx.executor().advance_clock(Duration::from_millis(500));
        cx.run_until_parked();
    }
}

fn is_offered(desk: &Desk, cx: &mut TestAppContext) -> bool {
    matches!(desk.shown(cx), Some(Scene::Offer { .. }))
}

/// It ends beside the task, and after that the task does.
fn both_end(last: Scene, cx: &mut TestAppContext) -> Desk {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.works(cx);
    is_over(&film, kept(), cx);
    desk.engine_shows(last, cx);
    desk.engine.works.set(false);
    desk
}

fn done() -> Scene {
    Scene::Done {
        progress: Progress::default(),
        text: "The sum is 12".into(),
        undo: None,
    }
}

/// The person has waited for it, and nobody reads it in half a second.
#[gpui::test]
fn what_the_task_found_is_read_before_the_line_about_the_video(cx: &mut TestAppContext) {
    let desk = both_end(done(), cx);
    after(5, cx);
    assert_eq!(desk.shown(cx), Some(done()));
    after(3, cx);
    assert!(is_offered(&desk, cx));
}

/// The line about the video waits as well.
fn stays_until_there_is_an_answer(last: Scene, cx: &mut TestAppContext) {
    let desk = both_end(last.clone(), cx);
    after(120, cx);
    assert_eq!(desk.shown(cx), Some(last));
    let answered = desk
        .bar(cx)
        .update(cx, |bar, _, cx| bar.answered_elsewhere(cx));
    answered.unwrap();
    after(1, cx);
    assert!(is_offered(&desk, cx));
}

#[gpui::test]
fn a_question_waits_for_the_person(cx: &mut TestAppContext) {
    stays_until_there_is_an_answer(asks(), cx);
}

#[gpui::test]
fn a_fault_waits_for_the_person(cx: &mut TestAppContext) {
    let problem = Scene::Problem {
        title: "I could not send it".into(),
        text: "The address is missing.".into(),
        fix: None,
    };
    stays_until_there_is_an_answer(problem, cx);
}

/// Whoever has read it goes on speaking, and then nothing has to wait.
#[gpui::test]
fn whoever_speaks_has_read_the_answer(cx: &mut TestAppContext) {
    let desk = both_end(done(), cx);
    after(1, cx);
    desk.hears("save it", cx);
    assert_eq!(*desk.films.did.lock().unwrap(), ["begin", "save"]);
    assert!(desk.engine.submitted.take().is_empty());
}

/// Two lines that waited are read one after the other.
#[gpui::test]
fn nothing_that_waited_covers_the_next_one(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.works(cx);
    desk.studio.update(cx, |studio, cx| {
        for text in ["It is saved", "It is sent"] {
            studio.says_surely(text.into(), cx);
        }
    });
    desk.engine_shows(done(), cx);
    desk.engine.works.set(false);
    after(8, cx);
    assert_eq!(desk.line(cx), "It is saved");
    after(8, cx);
    assert_eq!(desk.line(cx), "It is sent");
}

/// The bar belongs to the task, and these words are still about the video that they have just stopped.
#[gpui::test]
fn what_was_just_recorded_can_be_used_while_the_task_goes_on(cx: &mut TestAppContext) {
    for (words, does) in [
        ("save it", "save"),
        ("open it", "open 20270101-104200"),
        ("इसे खोलो", "open 20270101-104200"),
    ] {
        let desk = Desk::new(cx);
        let film = records(&desk, usual(), cx);
        desk.engine.works.set(true);
        desk.hears("open the calculator", cx);
        desk.engine.added.take();
        is_over(&film, kept(), cx);
        for words in ["stop recording", "रिकॉर्डिंग बंद करो", "பதிவை நிறுத்து"]
        {
            desk.hears(words, cx);
            assert!(desk.engine.added.take().is_empty(), "{words}");
        }
        desk.hears(words, cx);
        assert!(desk.engine.added.take().is_empty(), "{words}");
        let did = desk.films.did.lock().unwrap().clone();
        assert_eq!(did.last().map(String::as_str), Some(does), "{words}");
    }
}

#[gpui::test]
fn what_was_thrown_away_beside_a_task_comes_back_at_once(cx: &mut TestAppContext) {
    for back in [
        "undo that",
        "take that back",
        "bring it back",
        "वापस लाओ",
        "इसे वापस लो",
        "அதை திரும்ப எடு",
    ] {
        let desk = Desk::new(cx);
        let film = records(&desk, usual(), cx);
        desk.engine.works.set(true);
        desk.hears("open the calculator", cx);
        desk.engine.added.take();
        is_over(&film, kept(), cx);
        desk.hears("throw it away", cx);
        let did = || std::mem::take(&mut *desk.pictures.did.lock().unwrap());
        assert!(did().contains(&"delete 1".into()));
        desk.hears(back, cx);
        assert!(did().contains(&"bring back".into()), "{back}");
        assert!(desk.engine.added.take().is_empty(), "{back}");
    }
}

/// An hour later "save it" is about what the task works on.
#[gpui::test]
fn without_a_video_the_same_words_are_for_the_task(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.works(cx);
    for words in ["save it", "undo that", "stop recording", "throw it away"] {
        desk.hears(words, cx);
        assert_eq!(desk.engine.added.take(), [words]);
    }
}

/// They look at what they explain. Until they can know that it is over, nothing of that is an order for the task.
#[gpui::test]
fn they_do_not_know_that_it_is_over_before_they_could_read_it(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.works(cx);
    film.set_unnoticed(Some(Instant::now()));
    let by_itself = Became::Kept {
        id: id(),
        length: Millis(48_000),
        end: End::Gone,
    };
    is_over(&film, by_itself, cx);
    let long_ago = Instant::now() - Duration::from_secs(60);
    film.set_unnoticed(Some(long_ago));
    after(30, cx);
    assert!(film.unnoticed().unwrap() > long_ago);
    assert_eq!(
        sign::signs(cx).len(),
        1,
        "it says why, as long as nothing else does"
    );
    desk.engine_shows(done(), cx);
    desk.engine.works.set(false);
    after(8, cx);
    assert!(is_offered(&desk, cx) && sign::signs(cx).is_empty());
    film.set_unnoticed(Some(long_ago));
    after(8, cx);
    assert_eq!(
        film.unnoticed(),
        Some(long_ago),
        "from now on the time goes on"
    );
}

/// Whoever says "openctrl" knows it.
#[gpui::test]
fn whoever_knows_that_it_is_over_is_not_asked_again(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.works(cx);
    film.set_unnoticed(Some(Instant::now()));
    is_over(&film, kept(), cx);
    film.set_unnoticed(None);
    after(5, cx);
    assert!(film.unnoticed().is_none());
}

pub fn did(desk: &Desk) -> Vec<String> {
    desk.films.did.lock().unwrap().clone()
}

/// The task pastes what lies there, and that must not be the video.
#[gpui::test]
fn the_clipboard_belongs_to_the_task_until_it_is_done(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(
        &desk,
        Record {
            then: Then::Copy,
            ..usual()
        },
        cx,
    );
    desk.works(cx);
    is_over(&film, kept(), cx);
    after(5, cx);
    assert_eq!(did(&desk), ["begin"]);
    for words in ["copy it", "இதை காப்பி பண்ணு"] {
        desk.hears(words, cx);
        assert!(desk.engine.added.take().is_empty(), "{words}");
        let told = desk.bar(cx).read_with(cx, |bar, _| bar.was_told()).unwrap();
        assert!(told.unwrap().contains("as soon as"), "{words}");
    }
    after(5, cx);
    assert_eq!(did(&desk), ["begin"]);
    desk.engine.works.set(false);
    after(1, cx);
    assert_eq!(did(&desk)[1..], ["copy", "copy", "copy"]);
}

/// The file can take minutes, and they go on meanwhile.
#[gpui::test]
fn a_task_that_begins_while_the_file_is_made_keeps_the_clipboard(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    is_over(&film, kept(), cx);
    desk.films.file_waits.store(true, Ordering::Relaxed);
    desk.hears("copy it", cx);
    desk.works(cx);
    desk.films.file_is_there();
    after(5, cx);
    assert_eq!(did(&desk), ["begin"]);
    desk.engine.works.set(false);
    after(1, cx);
    assert_eq!(did(&desk), ["begin", "copy"]);
}

#[gpui::test]
fn stop_counts_also_while_the_copy_waits_for_the_clipboard(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.works(cx);
    is_over(&film, kept(), cx);
    desk.hears("copy it", cx);
    desk.studio.update(cx, |studio, _| studio.savings_stop());
    desk.engine.works.set(false);
    after(3, cx);
    assert_eq!(did(&desk), ["begin"]);
}
