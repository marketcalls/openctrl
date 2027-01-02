//! From the words of the person to the recorder, and who never gets there.

use crate::draft::fake::{Decisions, Says};
use crate::engine::taking::tests::Desk;
use crate::films::tests::Running;
use crate::job::tests::FakeTools;
use openctrl_core::action::Action;
use openctrl_core::ai::Step;
use openctrl_core::decisions::{Deciding, DecidingWith};
use openctrl_core::film::{Record, Then, What, With};
use openctrl_core::preset::{self, Way};
use openctrl_core::screen::{self, ControlId, Place};
use openctrl_core::taking::{Display, Shown, ShownWindow};
use openctrl_core::{ForStudio, Scene, Wish};
use openctrl_ui::{AboutVideo, Engine, Show};
use std::sync::Arc;
use std::time::Duration;

impl Desk {
    /// What the recorder was asked for since the last time.
    fn recorded(&self) -> Vec<Record> {
        std::mem::take(&mut *self.tools.0.films.asked.lock().unwrap())
    }

    fn film(&self) -> Option<Arc<Running>> {
        self.tools.0.films.running.lock().unwrap().clone()
    }

    /// Windows of these apps, side by side, with the numbers 1, 2 and so on.
    fn shows(&self, apps: &[&str]) {
        let windows = apps.iter().zip(1..).map(|(app, number)| ShownWindow {
            number,
            app: screen::Running {
                name: (*app).into(),
                ..screen::Running::default()
            },
            title: String::new(),
            place: place(number),
            is_beside: false,
        });
        let shown = Shown {
            displays: vec![Display {
                place: Place {
                    x: 0.0,
                    y: 0.0,
                    width: 2_400.0,
                    height: 800.0,
                },
                scale: 2.0,
            }],
            windows: windows.collect(),
            ..Shown::default()
        };
        *self.tools.0.library.shown.lock().unwrap() = Some(shown);
    }
}

fn place(number: u64) -> Place {
    Place {
        x: 480.0 * number as f32,
        y: 96.0,
        width: 480.0,
        height: 480.0,
    }
}

fn records() -> Scene {
    Scene::Studio(ForStudio::Records)
}

#[test]
fn a_recording_begins_without_an_ai() {
    let mut desk = Desk::new();
    assert_eq!(desk.says("record this window"), records());
    assert_eq!(desk.recorded(), [Record::of(What::Front)]);
    // In any language, and a translation comes first.
    let tamil = Wish::spoken("இத பதிவு செய்", Some("Record the screen with my voice."));
    assert_eq!(desk.says(tamil), records());
    let screen = desk.recorded();
    assert_eq!(screen[0].what, What::Screen);
    assert!(screen[0].with.my_voice);
    assert_eq!(desk.asked_the_ai(), 0);
}

#[test]
fn an_area_is_chosen_before_anything_is_recorded() {
    let mut desk = Desk::new();
    let Scene::Studio(ForStudio::ChooseAreaOfVideo(record)) = desk.says("record an area") else {
        panic!("nobody can choose it");
    };
    assert_eq!(record.what, What::AreaByHand);
    assert!(desk.recorded().is_empty());
}

#[test]
fn a_way_to_record_has_a_name() {
    let mut desk = Desk::new();
    let way = Way {
        what: preset::What::VideoOfScreen,
        my_voice: true,
        ..Way::default()
    };
    desk.has("lesson video", way);
    for words in ["record my lesson video", "take my lesson video"] {
        assert_eq!(desk.says(words), records(), "{words}");
        let all = desk.recorded();
        let [record] = &all[..] else {
            panic!("{words}: {all:?}");
        };
        assert_eq!(record.what, What::Screen);
        assert!(record.with.my_voice, "{words}");
    }
    assert!(desk.took().is_empty());
}

/// "My lesson video" is recorded as this one was. It opens no window afterwards, unless they have said so.
#[test]
fn the_last_recording_gives_its_way_a_name() {
    let mut desk = Desk::new();
    desk.says("record the screen with my voice");
    let first = desk.recorded().remove(0);
    let Scene::Done { text, .. } = desk.says("keep this as my lesson video") else {
        panic!("it has no name");
    };
    assert!(text.contains("“record my lesson video” records"), "{text}");
    desk.says("record my lesson video");
    assert_eq!(desk.recorded(), [first]);
    desk.shows(&["Notes"]);
    desk.says("record the notes app");
    let Scene::Answer { title, text, .. } = desk.says("keep this as my diary video") else {
        panic!("nothing could be recorded in that way");
    };
    assert!((title + &text).contains("the whole screen"));
}

/// "Record my voice note" is the same again, and the sentence says which sounds it has.
#[test]
fn a_recording_of_only_sound_gives_its_way_a_name_too() {
    let mut desk = Desk::new();
    desk.says("record only my voice");
    let first = desk.recorded().remove(0);
    assert_eq!(first.what, What::OnlySound);
    let Scene::Done { text, .. } = desk.says("keep this as my voice note") else {
        panic!("it has no name");
    };
    assert!(
        text.contains("“record my voice note” records only your voice"),
        "{text}"
    );
    assert_eq!(desk.says("record my voice note"), records());
    assert_eq!(desk.recorded(), [first]);
    assert!(desk.took().is_empty());
}

/// A button and what was said end in the same place.
#[test]
fn a_window_records_as_well() {
    let with_voice = With {
        my_voice: true,
        ..With::default()
    };
    let only_voice = With {
        my_voice: true,
        computer: false,
        camera: false,
        pointer: false,
    };
    for (what, with) in [(What::Screen, with_voice), (What::OnlySound, only_voice)] {
        let mut desk = Desk::new();
        let record = Record {
            with,
            ..Record::of(what)
        };
        let about = AboutVideo::Record(record.clone());
        desk.asks(|engine, show| engine.video(about, show));
        assert_eq!(desk.next(), records());
        assert_eq!(desk.recorded(), [record]);
    }
}

#[test]
fn why_it_does_not_begin_is_said() {
    let mut desk = Desk::new();
    *desk.tools.0.films.fails.lock().unwrap() = Some("The disk is full.".into());
    let Scene::Problem { title, text, .. } = desk.says("record the screen") else {
        panic!("nobody hears of it");
    };
    assert_eq!(
        (&*title, &*text),
        ("Nothing is recorded", "The disk is full.")
    );
}

/// As with pictures, the person says the number that stands on the right one.
#[test]
fn several_windows_with_one_name_get_numbers() {
    let mut desk = Desk::new();
    desk.shows(&["Notes", "Mail", "Notes"]);
    let words = "record the notes window with my voice and save it";
    let scene = desk.says(words);
    assert_eq!(scene, Scene::Numbers(vec![place(1), place(3)]));
    assert!(desk.recorded().is_empty(), "nobody has chosen yet");
    assert_eq!(desk.says("number two"), records());
    let chosen = desk.recorded().remove(0);
    assert_eq!(chosen.what, What::Window(3));
    assert!(chosen.with.my_voice && chosen.then == Then::Save);
    // Something else is no answer, and then the numbers are gone.
    desk.says(words);
    assert!(matches!(desk.says("no"), Scene::Done { .. }));
    desk.says("two");
    assert!(desk.recorded().is_empty());
}

#[test]
fn a_name_that_fits_one_window_needs_no_number() {
    let mut desk = Desk::new();
    desk.shows(&["Notes", "Mail"]);
    assert_eq!(desk.says("record the mail window"), records());
    assert_eq!(desk.recorded()[0].what, What::Window(2));
    // The recorder knows best what to say if there is none.
    desk.shows(&["Mail"]);
    desk.says("record the notes window");
    assert_eq!(desk.recorded()[0].what, What::App("notes".into()));
}

/// The one that the system opens web pages with.
#[test]
fn the_browser_is_the_one_that_the_person_has_chosen() {
    let mut desk = Desk::new();
    desk.shows(&["Notes", "Photo Studio"]);
    for words in ["record the browser window", "record my web browser window"] {
        assert_eq!(desk.says(words), records(), "{words}");
        assert_eq!(desk.recorded()[0].what, What::Window(2), "{words}");
    }
}

/// Somebody can hide an app in the settings just when a recording begins.
#[test]
fn the_rules_of_this_moment_hold() {
    let mut desk = Desk::new();
    desk.says("record the screen");
    assert_eq!(desk.film().unwrap().told(), ["hide "]);
}

/// "Again" can be meant for many things, and it can be said long after the screen looks otherwise.
#[test]
fn again_begins_no_recording() {
    let mut desk = Desk::new();
    let films = desk.tools.0.films.clone();
    *films.fails.lock().unwrap() = Some("The disk is full.".into());
    desk.says("record the screen");
    *films.fails.lock().unwrap() = None;
    for words in ["try again", "one more time"] {
        let Scene::Done { text, .. } = desk.says(words) else {
            panic!("{words}");
        };
        assert!(text.contains("record the screen"), "{text}");
    }
    desk.says("record the screen");
    desk.recorded();
    desk.says("try once more");
    assert!(desk.recorded().is_empty());
    assert_eq!(desk.asked_the_ai(), 0);
}

/// Nobody has to wait for a long task to show what it does, and the task hears nothing of it.
#[test]
fn a_recording_begins_beside_a_task() {
    let tools = FakeTools::saying([vec![Step::Say("It is 5".into())]]);
    let mut desk = Desk::with(tools.clone());
    desk.shows(&["Notes", "Notes"]);
    let thinks = tools.0.thinking.lock().unwrap();
    desk.asks(|engine, show| engine.submit(&"how old is this house".into(), show));
    while desk.asked_the_ai() == 0 {
        std::thread::yield_now();
    }
    let beside = |words: &str| {
        let (show, scenes) = Show::new();
        let is_it = desk.engine().beside(&words.into(), show);
        (is_it, futures::executor::block_on_stream(scenes).next())
    };
    for (words, what, my_voice) in [
        ("record the screen with my voice", What::Screen, true),
        ("इस विंडो को मेरी आवाज़ के साथ रिकॉर्ड करो", What::Front, true),
        ("திரையை ரெக்கார்ட் பண்ணு", What::Screen, false),
        // Numbers would be in the way of the task.
        ("record the notes app", What::Window(1), false),
    ] {
        assert_eq!(beside(words), (true, Some(records())), "{words}");
        let all = desk.recorded();
        let [record] = &all[..] else {
            panic!("{words}: {all:?}");
        };
        assert_eq!((&record.what, record.with.my_voice), (&what, my_voice));
    }
    let (is_it, said) = beside("record an area");
    assert!(is_it && desk.recorded().is_empty());
    assert!(
        matches!(&said, Some(Scene::Problem { text, .. }) if text.contains("record the screen")),
        "{said:?}"
    );
    for words in ["show my videos", "open my last video"] {
        let (is_it, said) = beside(words);
        assert!(is_it, "{words}");
        assert!(matches!(said, Some(Scene::Studio(ForStudio::Find(_)))));
    }
    for words in ["take the train instead", "write a mail about the recording"] {
        assert_eq!(beside(words), (false, None), "{words}");
    }
    assert!(desk.engine().is_working());
    drop(thinks);
    let end = desk.next();
    assert!(!matches!(end, Scene::Problem { .. }), "{end:?}");
    assert_eq!(desk.asked_the_ai(), 1);
}

/// It is told what came before, so that "send it to her" can mean something. "Not finished" would make it record once more, with the app of
/// the system.
#[test]
fn an_ai_does_not_finish_what_openctrl_does_itself() {
    for (words, tells) in [
        ("record the screen", "keeps the video in its library"),
        ("record an area", "keeps the video in its library"),
        ("take a picture", "shows it in a window of its own"),
        ("show my videos", "in a window of its own"),
    ] {
        let tools = FakeTools::saying([vec![Step::Say("It is 5".into())]]);
        let mut desk = Desk::with(tools);
        desk.says(words);
        desk.says("how old is this house");
        let told = desk.tools.0.told.lock().unwrap().concat();
        assert!(
            told.contains(&format!("\"{words}\": your answer was")),
            "{told}"
        );
        assert!(told.contains(tells), "{told}");
        assert!(!told.contains("not finished"), "{told}");
    }
}

/// Whatever an AI does is done in the apps on the screen, and openctrl is none of them.
#[test]
fn no_step_of_an_ai_begins_one() {
    for words in ["find the cheapest flight", "make a film for Mara about it"] {
        let planted = || Step::Do(Action::Type(ControlId(1), "record the screen".into()));
        let tools = FakeTools::saying([
            vec![planted()],
            vec![planted(), Step::Done("record the screen".into())],
            vec![Step::Done("Recording".into())],
        ]);
        let mut desk = Desk::with(tools);
        desk.says(words);
        assert!(desk.asked_the_ai() > 0, "{words}");
        assert!(
            desk.recorded().is_empty() && desk.film().is_none(),
            "{words}"
        );
    }
}

/// It does again what worked twice with an AI, and that were only steps in other apps.
#[test]
fn no_saved_task_begins_one() {
    let does_it = || {
        let light = Step::Do(Action::Press(ControlId(3)));
        vec![light, Step::Done("record the screen".into())]
    };
    let tools = FakeTools::saying([does_it(), does_it()]);
    let mut desk = Desk::with(tools);
    for _ in 0..2 {
        desk.says("make a film of the light");
        *desk.tools.0.pressed.lock().unwrap() = 0;
    }
    assert_eq!(desk.asked_the_ai(), 2);
    desk.says("make a film of the light");
    assert_eq!(desk.asked_the_ai(), 2, "it was done from memory");
    assert_eq!(*desk.tools.0.pressed.lock().unwrap(), 1);
    assert!(desk.recorded().is_empty() && desk.film().is_none());
}

/// Whoever shows on a recording how something is done gives orders all the time.
#[test]
fn a_recording_goes_on_while_a_decision_model_picks() {
    for way in Deciding::ALL {
        if way.group() == DecidingWith::AiOnly {
            continue;
        }
        let mut desk = Desk::new();
        *desk.tools.0.no_questions.lock().unwrap() = true;
        let film = Arc::new(Running::new(Record::of(What::Screen)));
        *desk.tools.0.films.running.lock().unwrap() = Some(film.clone());
        // With "AI and decisions together" the AI is asked, too, and says nothing in time.
        *desk.tools.0.thinks_for.lock().unwrap() = Duration::from_secs(5);
        let service = Decisions::saying([Says::Press("New note"), Says::Done]);
        desk.tools.with_decisions(way, &service);
        let Scene::Done { text, .. } = desk.says("make a new note") else {
            panic!("{way:?}")
        };
        assert_eq!(text, "Done", "{way:?}");
        assert_eq!(*desk.tools.0.pressed.lock().unwrap(), 1, "{way:?}");
        assert!(desk.recorded().is_empty(), "no second one begins");
        assert!(film.told().is_empty(), "{way:?}");
    }
}
