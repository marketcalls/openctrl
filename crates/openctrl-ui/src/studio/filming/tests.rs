//! The words for a recording, and what comes at its end.

mod beside_task;
mod over;
mod sign;
mod wanted;

use super::standing::LOOK_AGAIN;
use super::*;
use crate::place::Display;
use crate::studio::tests::Desk;
use crate::studio::tests::films::{FakeFilm, usual};
use crate::studio::{Deletion, Made};
use crate::voice::{Aside, Moment, Open};
use gpui::{Bounds, Point, TestAppContext, px, size};
use openctrl_core::album::Id;
use openctrl_core::answer::ByVoice;
use openctrl_core::film::{End, Millis, Record};
use openctrl_core::{Action, Choice, Progress, Scene, Weight};
use std::time::{Duration, Instant};

/// Whatever this computer has.
pub fn has_one_display(studio: &mut Studio) {
    fn displays() -> Vec<Display> {
        let all = Bounds::new(Point::default(), size(px(1440.0), px(900.0)));
        vec![Display {
            area: all,
            all,
            scale: 1.0,
        }]
    }
    studio.filming.system = standing::System {
        displays,
        pointer: Point::default,
        ..standing::System::default()
    };
}

fn records(desk: &Desk, record: Record, cx: &mut TestAppContext) -> Arc<FakeFilm> {
    let film = desk.films.records(record);
    cx.run_until_parked();
    film
}

fn is_over(film: &FakeFilm, became: Became, cx: &mut TestAppContext) {
    *film.became.lock().unwrap() = Some(became);
    cx.executor().advance_clock(LOOK_AGAIN);
    cx.run_until_parked();
}

/// 48 seconds of it.
fn kept() -> Became {
    Became::Kept {
        id: id(),
        length: Millis(48_000),
        end: End::Stopped,
    }
}

fn id() -> Id {
    Id::read("20270101-104200").unwrap()
}

#[gpui::test]
fn the_few_words_for_a_recording_come_to_it_and_nothing_else(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.hears("stop recording", cx);
    assert_eq!(desk.engine.submitted.take(), ["stop recording"]);
    let film = records(&desk, usual(), cx);
    for words in ["wait", "go on", "remember this place", "stop recording"] {
        desk.hears(words, cx);
    }
    let told = std::mem::take(&mut *film.told.lock().unwrap());
    use During::{GoOn, Mark, Pause, Stop};
    assert_eq!(told, [Pause, GoOn, Mark, Stop]);
    assert!(desk.engine.submitted.borrow().is_empty());
    desk.hears("open the calculator", cx);
    assert_eq!(desk.engine.submitted.take(), ["open the calculator"]);
}

/// Whoever has their voice in it says "போதும்" as a part of what they explain, and the ears know that. Without it, they say that to
/// openctrl.
#[gpui::test]
fn enough_ends_a_recording_that_has_no_voice_in_it(cx: &mut TestAppContext) {
    for words in ["போதும்", "बस"] {
        let desk = Desk::new(cx);
        let film = records(&desk, usual(), cx);
        desk.hears(words, cx);
        assert_eq!(*film.told.lock().unwrap(), [During::Stop], "{words}");
        assert!(desk.engine.submitted.borrow().is_empty());
    }
}

/// A task runs as well. "Stop" is said in a hurry, and whoever says it wants everything to end: the recording is kept, so nothing is
/// lost by it.
#[gpui::test]
fn stop_ends_the_recording_and_the_task_beside_it(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    let told = || std::mem::take(&mut *film.told.lock().unwrap());
    desk.works(cx);
    desk.hears("never mind", cx);
    assert!(told().is_empty());
    desk.engine.added.take();
    desk.works(cx);
    desk.hears("stop", cx);
    assert_eq!(told(), [During::Stop]);
    assert_eq!(desk.engine.added.take(), ["stop"]);
}

/// "Pause" and "go on" do not say what they are for, and nobody guesses for the person. Who names the recording means only that.
#[gpui::test]
fn a_pause_holds_the_recording_and_the_task_until_both_go_on(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    let told = || std::mem::take(&mut *film.told.lock().unwrap());
    let working = desk.works(cx);
    for (pause, go_on) in [
        ("pause", "go on"),
        ("wait", "continue"),
        ("hold on", "resume"),
        ("ठहरो", "जारी रखो"),
        ("பொறு", "தொடரு"),
    ] {
        desk.engine_shows(working.clone(), cx);
        desk.hears(pause, cx);
        assert_eq!(told(), [During::Pause], "{pause}");
        assert!(desk.engine.pressed.take().is_empty(), "{pause}: it waits");
        desk.engine_shows(Scene::Paused(Progress::default()), cx);
        desk.hears(go_on, cx);
        assert_eq!(told(), [During::GoOn], "{go_on}");
        assert_eq!(desk.engine.pressed.take(), [Action::Resume], "{go_on}");
    }
    for words in ["pause recording", "go on recording"] {
        desk.hears(words, cx);
        assert_eq!(desk.engine.pressed.take(), [Action::Resume], "{words}");
    }
    assert_eq!(told(), [During::Pause, During::GoOn]);
}

/// What presses keys without an AI takes in no words, and has to end all the same.
#[gpui::test]
fn a_word_for_the_recording_reaches_also_what_takes_in_no_words(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.works(cx);
    desk.engine.is_deaf.set(true);
    for words in ["wait", "stop"] {
        desk.hears(words, cx);
        assert_eq!(desk.engine.submitted.take(), [words]);
        desk.works(cx);
    }
    let told = film.told.lock().unwrap().clone();
    assert_eq!(told, [During::Pause, During::Stop]);
}

/// The bar shows its question, and the recording beside it still hears what is for it.
#[gpui::test]
fn a_question_of_a_task_keeps_no_word_from_the_recording(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.works(cx);
    desk.engine_shows(asks(), cx);
    for (words, heard, added) in [
        ("stop recording", During::Stop, vec![]),
        ("pause the recording", During::Pause, vec![]),
        ("stop", During::Stop, vec!["stop"]),
    ] {
        desk.hears(words, cx);
        let told = std::mem::take(&mut *film.told.lock().unwrap());
        assert_eq!(told, [heard], "{words}");
        assert_eq!(desk.engine.added.take(), added, "{words}");
    }
}

/// Nobody knows by themselves that they have to begin with a name as long as their voice is in the video.
#[gpui::test]
fn while_it_hears_them_the_bar_says_how_to_speak_to_openctrl(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.hear(Moment::Starting, cx);
    desk.hear(Moment::Over("".into()), cx);
    let says = |desk: &Desk, cx: &mut TestAppContext| {
        desk.hear(Moment::Open(Open::default()), cx);
        let bar = desk.bar(cx);
        bar.update(cx, |bar, _, cx| bar.says_what_can_be_said(cx))
            .unwrap()
    };
    assert_eq!(says(&desk, cx), "I’m listening. What should I do?");
    let mut record = usual();
    record.with.my_voice = true;
    let film = records(&desk, record, cx);
    assert_eq!(says(&desk, cx), "I’m listening. Begin with “hey control”");
    desk.works(cx);
    desk.engine_shows(asks(), cx);
    assert_eq!(
        says(&desk, cx),
        "Say which one. Begin everything else with “hey control”"
    );
    is_over(&film, kept(), cx);
    assert_eq!(says(&desk, cx), "Say which one, or something else");
}

fn asks() -> Scene {
    let choice = |label: &str| Choice {
        label: label.into(),
        weight: Weight::Quiet,
    };
    Scene::Question {
        progress: Progress::default(),
        title: "Which Mara?".into(),
        about: String::new(),
        choices: vec![choice("Mara Berg"), choice("Mara Roth")],
        write: false,
        by_voice: ByVoice::Plainly,
    }
}

/// "Not needed", "enough", "leave it" and "stop the task" have nothing to do with the recording, and it would not come back.
#[gpui::test]
fn words_that_only_the_task_can_mean_let_the_recording_go_on(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    for words in [
        "வேண்டாம்",
        "बस",
        "रहने दो",
        "விடு",
        "leave it",
        "stop the task",
        "cancel the task",
        "stop working",
        "काम बंद करो",
    ] {
        desk.works(cx);
        desk.hears(words, cx);
        assert!(film.told.lock().unwrap().is_empty(), "{words}");
        assert_eq!(desk.engine.added.take(), [words]);
    }
}

/// Who names the recording means only that.
#[gpui::test]
fn stop_recording_lets_a_task_go_on(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.works(cx);
    desk.hears("stop recording", cx);
    assert_eq!(*film.told.lock().unwrap(), [During::Stop]);
    assert!(desk.engine.added.borrow().is_empty());
}

/// Something plays, or the person talks to somebody else meanwhile.
#[gpui::test]
fn beside_other_sound_a_recording_hears_few_words(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let beside = |aside, cx: &mut TestAppContext| {
        desk.hear(Moment::Starting, cx);
        desk.hear(Moment::Aside(aside), cx);
    };
    beside(Aside::Recording(During::Stop), cx); // nothing runs
    let film = records(&desk, usual(), cx);
    let told = || std::mem::take(&mut *film.told.lock().unwrap());
    for (aside, heard) in [
        (Aside::Wait, During::Pause),
        (Aside::GoOn, During::GoOn),
        (Aside::Recording(During::Mark), During::Mark),
        (Aside::Stop, During::Stop),
        (Aside::Recording(During::Stop), During::Stop),
    ] {
        beside(aside, cx);
        assert_eq!(told(), [heard]);
    }
    beside(Aside::Sound("next song"), cx);
    assert_eq!(desk.engine.submitted.take(), ["next song"]);
    desk.works(cx);
    for aside in [Aside::Wait, Aside::Pause] {
        beside(aside, cx);
        assert!(told() == [During::Pause] && desk.engine.waits.take());
    }
    beside(Aside::NeverMind("never mind".into()), cx);
    assert!(told().is_empty(), "that is only for the task");
    assert_eq!(desk.engine.added.take(), ["never mind"]);
    beside(Aside::Stop, cx);
    assert_eq!(told(), [During::Stop]);
    assert!(desk.engine.added.take().contains(&"stop".into()));
}

/// Nobody said that only the music has to wait.
#[gpui::test]
fn beside_music_a_pause_holds_both(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.hear(Moment::Starting, cx);
    desk.hear(Moment::Aside(Aside::Pause), cx);
    assert_eq!(desk.engine.submitted.take(), ["pause the music"]);
    assert_eq!(*film.told.lock().unwrap(), [During::Pause]);
}

#[gpui::test]
fn what_was_recorded_is_offered_and_opens_only_if_somebody_says_so(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    assert!(desk.can_stop(cx), "stop means something");
    is_over(&film, kept(), cx);
    let offer = Scene::Offer {
        text: "Video kept, 0:48".into(),
        buttons: vec!["Copy".into(), "Open it".into()],
    };
    assert_eq!(desk.shown(cx), Some(offer));
    assert_eq!(*desk.films.did.lock().unwrap(), ["begin"]);
    assert!(!desk.can_stop(cx));
    desk.hears("open it", cx);
    let did = desk.films.did.lock().unwrap().clone();
    assert_eq!(did[1..], [format!("open {}", id())]);
}

/// Nobody says exactly what stands on a button, least of all in another language. What comes back from a translation is "open this".
#[gpui::test]
fn the_offer_is_taken_in_other_words_too(cx: &mut TestAppContext) {
    for (said, does) in [
        ("open this", "open"),
        ("इसे खोलो", "open"),
        ("ise kholo", "open"),
        ("இதை திற", "open"),
        ("copy it", "copy"),
        ("इसे कॉपी करो", "copy"),
        ("இதை காப்பி பண்ணு", "copy"),
    ] {
        let desk = Desk::new(cx);
        let film = records(&desk, usual(), cx);
        is_over(&film, kept(), cx);
        desk.hears(said, cx);
        let did = desk.films.did.lock().unwrap().clone();
        assert!(
            did.last().is_some_and(|it| it.starts_with(does)),
            "{said}: {did:?}"
        );
        assert!(desk.engine.submitted.take().is_empty(), "{said}");
    }
}

/// Whoever did not end it themselves has to know why it is over.
#[gpui::test]
fn an_end_that_nobody_asked_for_says_why(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    let full = Became::Kept {
        id: id(),
        length: Millis(48_000),
        end: End::NoRoom,
    };
    is_over(&film, full, cx);
    let Some(Scene::Offer { text, buttons }) = desk.shown(cx) else {
        panic!("{:?}", desk.shown(cx));
    };
    assert!(text.starts_with("Video kept, 0:48. "), "{text}");
    assert!(text.contains("disk"), "{text}");
    assert_eq!(buttons.len(), 2);
}

/// "Record this window, and save it": something goes on with the video at once. That half of it is missing must not get lost in that.
#[gpui::test]
fn the_reason_is_told_also_if_something_goes_on_with_the_video(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    for (end, had_no_sign, reason) in [
        (End::NoRoom, false, "disk"),
        (End::Gone, false, "was closed"),
        (End::Stopped, true, "could not show that it records"),
    ] {
        for (then, does) in [
            (Then::Save, "save"),
            (Then::Copy, "copy"),
            (Then::Edit, "open 20270101-104200"),
        ] {
            let end = standing::End {
                became: Became::Kept {
                    id: id(),
                    length: Millis(130_000),
                    end,
                },
                had_no_sign,
            };
            let ended = |studio: &mut Studio, cx: &mut Context<Studio>| {
                studio.filming_ended(end, then, cx);
            };
            desk.studio.update(cx, ended);
            cx.run_until_parked();
            let text = |cx: &mut TestAppContext| match desk.shown(cx) {
                Some(Scene::Done { text, .. }) => text,
                other => panic!("{then:?}: {other:?}"),
            };
            let has_all = |text: &str| text.contains("Video kept, 2:10. ") && text.contains(reason);
            let now = text(cx);
            assert!(has_all(&now), "{then:?}: {now:?}");
            let did = std::mem::take(&mut *desk.films.did.lock().unwrap());
            if then == Then::Edit {
                // It is open already from the second time on.
                assert!(did.iter().all(|it| it == does), "{did:?}");
                continue;
            }
            assert_eq!(did, [does]);
            let saving = desk.films.saving.lock().unwrap().take().unwrap();
            // The line that says how far it is goes away, perhaps before anybody has looked.
            *saving.0.lock().unwrap() = Some(Made::Done(Ok("It is there".into())));
            cx.executor().advance_clock(Duration::from_secs(1));
            cx.run_until_parked();
            let now = text(cx);
            assert!(
                has_all(&now) && now.ends_with("It is there"),
                "{then:?}: {now:?}"
            );
        }
    }
}

/// The bar belongs to the task until that is over, and then nobody has to look for their video.
#[gpui::test]
fn beside_a_task_the_end_is_told_afterwards(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    let working = desk.works(cx);
    is_over(&film, kept(), cx);
    cx.executor().advance_clock(Duration::from_secs(5));
    cx.run_until_parked();
    assert_eq!(desk.shown(cx), Some(working));
    desk.engine.works.set(false);
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert!(matches!(desk.shown(cx), Some(Scene::Offer { .. })));
    desk.hears("open it", cx);
    let did = desk.films.did.lock().unwrap().clone();
    assert_eq!(did[1..], [format!("open {}", id())]);
}

/// The buttons are about the newest one. Nobody looks for a file that they believe is there.
#[gpui::test]
fn after_a_crash_all_that_was_not_finished_is_told(cx: &mut TestAppContext) {
    let recording = || Unfinished::Recording(id());
    let file = |name: &str| Unfinished::File {
        of: id(),
        name: name.into(),
    };
    let desk = Desk::new(cx);
    for (unfinished, text) in [
        (
            vec![recording()],
            "Your last recording was kept, although openctrl ended",
        ),
        (
            vec![file("How to book"), recording()],
            "Your last recording was kept, although openctrl ended. “How to book” was not finished",
        ),
        (
            vec![file("How to book"), file("Notes"), recording(), recording()],
            "Your last 2 recordings were kept, although openctrl ended. 2 files were not finished",
        ),
        (
            vec![file("How to book")],
            "“How to book” was not finished before openctrl ended",
        ),
        (
            vec![file("How to book"), file("Notes")],
            "2 files were not finished before openctrl ended. “Notes” is the newest",
        ),
    ] {
        *desk.films.unfinished.lock().unwrap() = unfinished;
        desk.studio
            .update(cx, |studio, cx| studio.tells_what_is_unfinished(cx));
        cx.run_until_parked();
        let offer = Scene::Offer {
            text: text.into(),
            buttons: vec!["Copy".into(), "Open it".into()],
        };
        assert_eq!(desk.shown(cx), Some(offer));
    }
}

#[gpui::test]
fn the_button_copies_it(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    is_over(&film, kept(), cx);
    desk.hears("copy", cx);
    assert_eq!(*desk.films.did.lock().unwrap(), ["begin", "copy"]);
    assert!(desk.engine.pressed.borrow().is_empty());
    assert!(desk.can_stop(cx), "it is still being made");
    let saving = desk.films.saving.lock().unwrap().clone().unwrap();
    *saving.0.lock().unwrap() = Some(Made::Done(Ok("Copied".into())));
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert!(matches!(desk.shown(cx), Some(Scene::Done { text, .. }) if text == "Copied"));
    assert!(!desk.can_stop(cx));
}

#[gpui::test]
fn what_was_thrown_away_comes_back(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.hears("throw it away", cx);
    assert_eq!(*film.told.lock().unwrap(), [During::ThrowAway]);
    let deletion = Deletion {
        number: 0,
        told: "The video is in the trash".into(),
    };
    is_over(&film, Became::ThrownAway(deletion), cx);
    let undo =
        |scene| matches!(scene, Some(Scene::Done { undo: Some(undo), .. }) if undo == "Undo");
    assert!(undo(desk.shown(cx)));
    desk.hears("undo that", cx);
    assert!(
        desk.pictures
            .did
            .lock()
            .unwrap()
            .contains(&"bring back".into())
    );
}
