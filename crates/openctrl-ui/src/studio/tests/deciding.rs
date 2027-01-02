//! "Decisions first", "use the key I copied", "what are you using?" and "safe mode", said while one of these windows is in front. They are
//! about openctrl, so they go to the engine, and never to a picture, to a video or to an AI that would have to think about them.

use super::*;
use openctrl_core::ForStudio;
use openctrl_core::album::Id;
use openctrl_core::film;
use openctrl_core::taking::Take;

const SAID: [&str; 37] = [
    "use AI only",
    "AI only as before",
    "decisions first",
    "AI and decisions together",
    "sort first",
    "take the decisions from Gemini",
    "use sort first with OpenAI",
    "what are you using?",
    "how do you decide",
    "use the key I copied",
    "use the key I copied for OpenAI",
    "add a Google key",
    "forget my OpenRouter key",
    "sirf AI use karo",
    "decisions first karo",
    "पहले decisions",
    "AI only use pannu",
    "நான் copy பண்ண key-ஐ use பண்ணு",
    "choose decisions first",
    "pick AI only",
    "select sort first",
    "change to AI only",
    "change to AI only as before",
    "change to decisions first",
    "change to AI and decisions together",
    "change to sort first",
    "remove my Google key",
    "remove the Google key",
    "keep the key I copied",
    "save the key I copied",
    "add a key",
    "add my Google key",
    "turn off the decisions",
    "where do you get the decisions",
    "पहले जैसा सिर्फ AI use करो",
    "sirf AI pehle jaisa use karo",
    "जो key मैंने copy की है उसे use करो",
];

/// YOLO mode and safe mode. Somebody who wants to be asked may say so with a picture in front, just before it is sent.
const MODES: [&str; 12] = [
    "safe mode",
    "YOLO mode",
    "turn on safe mode",
    "safe mode off",
    "stop asking me",
    "don't ask me",
    "ask me before you send anything",
    "never send anything without asking me",
    "which mode is on?",
    "safe mode चालू करो",
    "भेजने से पहले मुझसे पूछो",
    "இனிமே என்கிட்ட கேக்காத",
];

/// Only those that openctrl understands at all: how each of them is said is tested where that is.
fn all() -> Vec<&'static str> {
    let is_known = |words: &&str| openctrl_core::about_deciding(&(*words).into()).is_some();
    let all: Vec<_> = SAID.into_iter().filter(is_known).collect();
    assert!(all.len() > 12, "{all:?}");
    all.into_iter().chain(MODES).collect()
}

/// The engine hears each of them as it was said, and nothing else happens.
fn all_go_to_the_engine(desk: &Desk, cx: &mut TestAppContext) {
    desk.engine.submitted.take();
    desk.films.did.lock().unwrap().clear();
    for words in all() {
        for by_itself in [false, true] {
            match by_itself {
                true => desk.hears_by_itself(words, cx),
                false => desk.hears(words, cx),
            }
            assert_eq!(desk.engine.submitted.take(), [words], "{by_itself}");
        }
    }
    assert!(desk.engine.orders.borrow().is_empty(), "no AI is asked");
    assert_eq!(*desk.films.did.lock().unwrap(), [""; 0]);
}

fn opens(desk: &Desk, what: ForStudio, cx: &mut TestAppContext) {
    desk.studio.update(cx, |studio, cx| studio.opens(what, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn the_way_is_chosen_beside_a_picture(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("take a picture", cx);
    desk.engine_shows(picture(), cx);
    desk.hears("draw an arrow in the middle", cx);
    let marks = |cx: &mut TestAppContext| {
        desk.studio
            .update(cx, |studio, cx| studio.on_desk(cx).map(|(_, it)| it))
    };
    let before = marks(cx).unwrap();
    all_go_to_the_engine(&desk, cx);
    assert!(before.looks_like(&marks(cx).unwrap()));
}

#[gpui::test]
fn the_way_is_chosen_beside_a_video(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    opens(
        &desk,
        ForStudio::Cut(Id::read("20270101-104200").unwrap()),
        cx,
    );
    all_go_to_the_engine(&desk, cx);
    assert!(desk.studio.read_with(cx, |it, _| it.cutting.is_open()));
}

#[gpui::test]
fn the_way_is_chosen_beside_the_library(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("show my pictures", cx);
    let find = openctrl_core::album::read("show my pictures").unwrap();
    desk.engine_shows(Scene::Studio(ForStudio::Find(find)), cx);
    all_go_to_the_engine(&desk, cx);
}

#[gpui::test]
fn the_way_is_chosen_while_openctrl_records(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = desk.films.records(film::read("record the screen").unwrap());
    cx.run_until_parked();
    all_go_to_the_engine(&desk, cx);
    assert!(film.became.lock().unwrap().is_none(), "it goes on");
}

/// The bar lies above the dark window, and nobody has to choose the area anew because of it.
#[gpui::test]
fn the_way_is_chosen_while_they_choose_an_area(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("take a picture of an area", cx);
    let (take, more) = (Take::of(What::AreaByHand), String::new());
    desk.engine_shows(Scene::Studio(ForStudio::ChooseArea { take, more }), cx);
    let is_open = |cx: &mut TestAppContext| desk.studio.read_with(cx, |it, _| it.area.is_open());
    assert!(is_open(cx));
    all_go_to_the_engine(&desk, cx);
    assert!(is_open(cx));
}

/// The answer of the engine to such a choice.
fn answers(desk: &Desk, cx: &mut TestAppContext) {
    let it_is_on = Scene::Answer {
        title: "“Decisions first” is on".into(),
        text: "The decisions come from Gemini.".into(),
        about: None,
        it: openctrl_core::It::Answer,
    };
    desk.engine_shows(it_is_on, cx);
}

/// What they said last is taken back first, and then what they did in the window before.
#[gpui::test]
fn undo_that_is_about_the_choice_and_then_about_the_picture(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("take a picture", cx);
    desk.engine_shows(picture(), cx);
    let sheet = |cx: &mut TestAppContext| {
        desk.studio
            .update(cx, |studio, cx| studio.on_desk(cx).map(|(_, it)| it))
            .unwrap()
    };
    let empty = sheet(cx);
    desk.hears("draw an arrow in the middle", cx);
    let marked = sheet(cx);
    assert!(!marked.looks_like(&empty));
    for choice in ["decisions first", "safe mode"] {
        desk.hears(choice, cx);
        answers(&desk, cx);
        desk.engine.submitted.take();
        desk.hears("undo that", cx);
        assert_eq!(desk.engine.submitted.take(), ["undo that"], "{choice}");
        assert!(sheet(cx).looks_like(&marked), "the arrow stays");
        answers(&desk, cx);
    }
    desk.hears("undo that", cx);
    assert_eq!(desk.engine.submitted.take(), [""; 0]);
    assert!(sheet(cx).looks_like(&empty), "and now it goes");
}

#[gpui::test]
fn undo_that_is_about_the_choice_and_then_about_the_library(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("show my pictures", cx);
    let find = openctrl_core::album::read("show my pictures").unwrap();
    desk.engine_shows(Scene::Studio(ForStudio::Find(find)), cx);
    for (choice, words) in [
        ("decisions first", "undo that"),
        ("decisions first", "take that back"),
        ("decisions first", "take it back"),
        ("decisions first", "इसे वापस लो"),
        ("decisions first", "அதை திரும்ப எடு"),
        ("safe mode", "undo that"),
        ("stop asking me", "इसे वापस लो"),
    ] {
        desk.hears(choice, cx);
        answers(&desk, cx);
        desk.engine.submitted.take();
        desk.hears(words, cx);
        assert_eq!(desk.engine.submitted.take(), [words]);
        answers(&desk, cx);
        // Otherwise the engine would press the key for it in the app behind.
        desk.hears(words, cx);
        assert_eq!(desk.engine.submitted.take(), [""; 0], "{words}");
    }
}

/// The task goes on, and the arrow stays until they say it once more.
#[gpui::test]
fn undo_that_is_about_a_choice_beside_a_task_first(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("take a picture", cx);
    desk.engine_shows(picture(), cx);
    let sheet = |cx: &mut TestAppContext| {
        desk.studio
            .update(cx, |studio, cx| studio.on_desk(cx).map(|(_, it)| it))
            .unwrap()
    };
    let empty = sheet(cx);
    desk.hears("draw an arrow in the middle", cx);
    let marked = sheet(cx);
    desk.works(cx);
    desk.engine.is_about_itself.set(true);
    for choice in ["use decisions first", "safe mode"] {
        desk.hears(choice, cx);
        assert_eq!(desk.engine.between.take(), [choice]);
        desk.hears("undo that", cx);
        assert_eq!(desk.engine.between.take(), ["undo that"], "{choice}");
        assert!(sheet(cx).looks_like(&marked), "the arrow stays");
    }
    desk.engine.is_about_itself.set(false);
    desk.hears("undo that", cx);
    assert!(sheet(cx).looks_like(&empty), "and now it goes");
    assert!(desk.engine.added.take().is_empty());
}

/// Most of it openctrl does alone, and what an AI would have thought meanwhile is paid.
#[gpui::test]
fn words_for_a_recording_are_not_told_early(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.films.records(film::read("record the screen").unwrap());
    cx.run_until_parked();
    let hear = |moment, cx: &mut TestAppContext| {
        desk.overlay.update(cx, |overlay, cx| {
            overlay.hear(moment, cx);
        });
        cx.run_until_parked();
    };
    let told = |words: &str, cx: &mut TestAppContext| {
        let so_far = Listening {
            words: words.into(),
            rests: true,
            ..Listening::default()
        };
        desk.engine.so_far.take();
        hear(Moment::Starting, cx);
        hear(Moment::Listening(so_far), cx);
        let told = desk.engine.so_far.take();
        hear(Moment::Over("".into()), cx);
        told.iter().any(|(it, _)| it == words)
    };
    for words in [
        "end the recording",
        "stop recording and save it",
        "stop recording and open the calculator",
        "pause the recording",
        "move the sign to the top",
        "the sign is in the way",
    ] {
        assert!(!told(words, cx), "{words}");
    }
    assert!(told("make a new note", cx), "that is for the engine");
}
