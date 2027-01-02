//! What can be wanted with a video that has just been recorded, and with one that ends with the same words.

use super::beside_task::{after, did};
use super::*;
use crate::engine::AboutVideo;
use crate::voice::{Aside, Moment};

/// What was done with the video, whoever does it.
fn done(desk: &Desk) -> Vec<String> {
    let films = std::mem::take(&mut *desk.films.did.lock().unwrap());
    let pictures = std::mem::take(&mut *desk.pictures.did.lock().unwrap());
    let videos = desk.engine.videos.take().into_iter().map(|it| match it {
        AboutVideo::Send(wish, id) => format!("{}: {id}", wish.words),
        AboutVideo::Insert(id) => format!("insert {id}"),
        other => format!("{other:?}"),
    });
    let all = films.into_iter().chain(pictures).chain(videos);
    let only_looks = |it: &String| ["begin", "shown", "search"].contains(&it.as_str());
    all.filter(|it| !only_looks(it)).collect()
}

/// Nobody looks up which words openctrl knows at this moment, and an app behind it would do the same to something else.
#[gpui::test]
fn right_after_a_recording_it_is_what_they_speak_of(cx: &mut TestAppContext) {
    let opens = "open 20270101-104200";
    for (words, does) in [
        ("cut it", opens),
        ("trim it", opens),
        ("open the video", opens),
        ("इसे काटो", opens),
        ("वीडियो एडिट करो", opens),
        ("இதை வெட்டு", opens),
        ("copy the video", "copy"),
        ("நகலெடு", "copy"),
        ("save it as a gif", "save"),
        ("delete it", "delete 1"),
        ("हटाओ", "delete 1"),
        ("இதை அழி", "delete 1"),
        ("insert it", "insert 20270101-104200"),
        ("send it to Mara", "send it to Mara: 20270101-104200"),
        ("put it on slide 2", "put it on slide 2: 20270101-104200"),
        (
            "put the recording on slide 2",
            "put the recording on slide 2: 20270101-104200",
        ),
        (
            "वीडियो को स्लाइड 2 पर लगाओ",
            "वीडियो को स्लाइड 2 पर लगाओ: 20270101-104200",
        ),
        ("मारा को भेजो", "मारा को भेजो: 20270101-104200"),
        ("மாராவுக்கு அனுப்பு", "மாராவுக்கு அனுப்பு: 20270101-104200"),
    ] {
        let desk = Desk::new(cx);
        let film = records(&desk, usual(), cx);
        is_over(&film, kept(), cx);
        desk.hears(words, cx);
        assert!(desk.engine.submitted.take().is_empty(), "{words}");
        let done = done(&desk);
        assert!(done.contains(&does.to_owned()), "{words}: {done:?}");
    }
}

#[gpui::test]
fn it_is_saved_and_sent_in_one_sentence(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    is_over(&film, kept(), cx);
    desk.hears("save it and send it to Mara", cx);
    let wanted = ["save", "send it to Mara: 20270101-104200"];
    assert_eq!(done(&desk), wanted);
}

/// The window opens for it, and nobody has to say it again there.
#[gpui::test]
fn what_needs_the_window_is_done_there(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    is_over(&film, kept(), cx);
    desk.hears("cut off the first second", cx);
    assert_eq!(done(&desk), ["open 20270101-104200", "keep 0 cuts"]);
    let start = desk.films.played.lock().changes.as_ref().unwrap().start;
    assert_eq!(start, Millis(1_000));
}

/// The line about the video stands there. In the app behind it, there is nobody to hide the address from.
#[gpui::test]
fn what_has_to_be_hidden_is_hidden_in_the_video(cx: &mut TestAppContext) {
    for words in [
        "hide the address",
        "stop recording and hide the address",
        "stop recording and hide the sidebar",
    ] {
        let desk = Desk::new(cx);
        let film = records(&desk, usual(), cx);
        if words.starts_with("hide") {
            is_over(&film, kept(), cx);
            desk.hears(words, cx);
        } else {
            desk.hears(words, cx);
            is_over(&film, kept(), cx);
        }
        assert!(desk.engine.submitted.take().is_empty(), "{words}");
        assert_eq!(
            done(&desk).first().map(String::as_str),
            Some("open 20270101-104200"),
            "{words}"
        );
    }
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    is_over(&film, kept(), cx);
    desk.hears("hide the sidebar", cx);
    assert_eq!(
        desk.engine.submitted.take(),
        ["hide the sidebar"],
        "the app in front has one"
    );
}

/// The key for it would take something back in the app behind.
#[gpui::test]
fn nothing_was_done_that_could_be_taken_back(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    is_over(&film, kept(), cx);
    for words in ["undo", "undo that", "वापस लो"] {
        desk.hears(words, cx);
        assert!(desk.engine.submitted.take().is_empty(), "{words}");
        let Some(Scene::Offer { text, .. }) = desk.shown(cx) else {
            panic!("{words}: {:?}", desk.shown(cx));
        };
        assert!(text.contains("nothing to take back"), "{words}: {text}");
    }
    desk.hears("save it", cx);
    assert_eq!(done(&desk), ["save"], "it is still about the same one");
}

#[gpui::test]
fn the_line_goes_and_the_app_stays(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    for words in ["hide it", "close it"] {
        let film = records(&desk, usual(), cx);
        is_over(&film, kept(), cx);
        desk.hears(words, cx);
        assert!(desk.engine.submitted.take().is_empty(), "{words}");
        assert!(done(&desk).is_empty(), "{words}");
        assert_eq!(desk.shown(cx), None, "{words}");
    }
}

/// It is one sentence, so the recording ends with it and not only after a pause.
#[gpui::test]
fn a_recording_ends_and_is_used_with_one_sentence(cx: &mut TestAppContext) {
    for (words, does) in [
        ("stop recording and save it", "save"),
        (
            "stop and send it to Mara",
            "send it to Mara: 20270101-104200",
        ),
        ("stop recording and open it", "open 20270101-104200"),
        ("रिकॉर्डिंग बंद करो और सेव करो", "save"),
        ("ரெக்கார்டிங்கை நிறுத்தி சேமி", "save"),
    ] {
        let desk = Desk::new(cx);
        let film = records(&desk, usual(), cx);
        desk.hears(words, cx);
        assert_eq!(*film.told.lock().unwrap(), [During::Stop], "{words}");
        assert!(desk.engine.submitted.take().is_empty(), "{words}");
        assert!(done(&desk).is_empty(), "{words}: it is not there yet");
        is_over(&film, kept(), cx);
        assert_eq!(done(&desk), [does], "{words}");
    }
}

#[gpui::test]
fn what_follows_the_end_is_for_the_video_also_beside_a_task(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.works(cx);
    // Nobody knows which of the two they mean.
    desk.hears("stop and send it to Mara", cx);
    assert_eq!(desk.engine.added.take(), ["stop and send it to Mara"]);
    assert!(film.told.lock().unwrap().is_empty());
    desk.hears("stop recording and save it", cx);
    assert!(desk.engine.added.take().is_empty());
    assert_eq!(*film.told.lock().unwrap(), [During::Stop]);
    is_over(&film, kept(), cx);
    assert_eq!(done(&desk), ["save"]);
}

/// The engine does one thing after the other, and a task may not end because somebody gets a video.
#[gpui::test]
fn a_video_is_sent_when_the_task_is_done(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.works(cx);
    is_over(&film, kept(), cx);
    for stops in [true, false] {
        desk.hears("send it to Mara", cx);
        assert!(desk.engine.added.take().is_empty());
        let told = desk.bar(cx).read_with(cx, |bar, _| bar.was_told()).unwrap();
        assert_eq!(told.as_deref(), Some("I send it when this is done"));
        after(5, cx);
        assert!(done(&desk).is_empty());
        if stops {
            desk.hears("stop", cx);
            desk.engine.added.take();
        }
        desk.engine.works.set(false);
        after(3, cx);
        let wanted = ["send it to Mara: 20270101-104200"];
        assert_eq!(done(&desk), if stops { &[][..] } else { &wanted[..] });
        desk.engine.works.set(true);
    }
    assert!(did(&desk).is_empty());
}

fn fault() -> Scene {
    Scene::Problem {
        title: "I could not save the form".into(),
        text: "The page did not answer.".into(),
        fix: None,
    }
}

/// openctrl has promised it, and whoever works hands-free does not come back to close the line about the fault.
#[gpui::test]
fn a_video_is_sent_also_after_a_task_that_ended_with_a_fault(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.works(cx);
    is_over(&film, kept(), cx);
    desk.hears("send it to Mara", cx);
    desk.engine_shows(fault(), cx);
    desk.engine.works.set(false);
    after(5, cx);
    assert!(done(&desk).is_empty(), "nobody has read the fault yet");
    after(5, cx);
    assert_eq!(done(&desk), ["send it to Mara: 20270101-104200"]);
    // The fault has still to be seen, after what came of the sending.
    desk.engine.works.set(true);
    after(3, cx);
    let came = Scene::Done {
        progress: Progress::default(),
        text: "Mara has the video".into(),
        undo: None,
    };
    desk.engine_shows(came.clone(), cx);
    desk.engine.works.set(false);
    after(2, cx);
    assert_eq!(desk.shown(cx), Some(came));
    after(8, cx);
    assert_eq!(desk.shown(cx), Some(fault()));
}

/// Then the fault stays, and so does a question.
#[gpui::test]
fn what_was_stopped_covers_no_fault(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.works(cx);
    is_over(&film, kept(), cx);
    desk.hears("send it to Mara", cx);
    desk.hears("stop", cx);
    desk.engine_shows(fault(), cx);
    desk.engine.works.set(false);
    after(60, cx);
    assert!(done(&desk).is_empty());
    assert_eq!(desk.shown(cx), Some(fault()));
}

/// "I send it" would sound as if it went out to somebody.
#[gpui::test]
fn what_goes_onto_a_slide_is_not_called_sent(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.works(cx);
    is_over(&film, kept(), cx);
    desk.hears("put it on slide 2", cx);
    let told = desk.bar(cx).read_with(cx, |bar, _| bar.was_told()).unwrap();
    assert_eq!(told.as_deref(), Some("I do that when this is done"));
}

/// The ears hear it also while the bar is closed.
#[gpui::test]
fn the_ears_say_what_follows_the_end(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    let moment = Moment::Aside(Aside::EndsAnd("save it".into()));
    desk.overlay.update(cx, |it, cx| it.hear(moment, cx));
    assert_eq!(*film.told.lock().unwrap(), [During::Stop]);
    is_over(&film, kept(), cx);
    assert_eq!(done(&desk), ["save"]);
}

/// It takes a moment until the video is there, and they can take it back until then.
#[gpui::test]
fn what_follows_the_end_can_be_stopped(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.hears("stop recording and send it to Mara", cx);
    desk.hears("stop", cx);
    is_over(&film, kept(), cx);
    assert!(done(&desk).is_empty());
    let shown = desk.shown(cx);
    assert!(matches!(shown, Some(Scene::Offer { .. })), "{shown:?}");
}

/// The end needs no sentence of its own, and the AI gets only the other half.
#[gpui::test]
fn a_recording_ends_and_another_order_begins_with_one_sentence(cx: &mut TestAppContext) {
    for (words, then) in [
        (
            "stop recording and make a presentation about water",
            "make a presentation about water",
        ),
        (
            "Stop recording. Open the calculator.",
            "Open the calculator.",
        ),
        (
            "stop and what is the weather tomorrow",
            "what is the weather tomorrow",
        ),
        ("रिकॉर्डिंग बंद करो और कैलकुलेटर खोलो", "कैलकुलेटर खोलो"),
    ] {
        let desk = Desk::new(cx);
        let film = records(&desk, usual(), cx);
        desk.hears(words, cx);
        assert_eq!(*film.told.lock().unwrap(), [During::Stop], "{words}");
        assert_eq!(desk.engine.submitted.take(), [then], "{words}");
        is_over(&film, kept(), cx);
        assert!(done(&desk).is_empty(), "{words}");
    }
}

/// The rest is more for the task then, and "stop" alone may mean the task as well.
#[gpui::test]
fn what_follows_the_end_is_added_to_a_task(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.works(cx);
    desk.hears("stop and take the train", cx);
    assert_eq!(desk.engine.added.take(), ["stop and take the train"]);
    assert!(film.told.lock().unwrap().is_empty());
    desk.hears("stop recording and add a slide about wells", cx);
    assert_eq!(desk.engine.added.take(), ["add a slide about wells"]);
    assert_eq!(*film.told.lock().unwrap(), [During::Stop]);
}

/// The ears hear it while the bar is closed, and it comes for the rest.
#[gpui::test]
fn the_bar_comes_for_an_order_behind_the_end(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    let moment = Moment::Aside(Aside::EndsAnd("open the calculator".into()));
    desk.overlay.update(cx, |it, cx| it.hear(moment, cx));
    cx.run_until_parked();
    assert_eq!(*film.told.lock().unwrap(), [During::Stop]);
    assert_eq!(desk.engine.submitted.take(), ["open the calculator"]);
}
