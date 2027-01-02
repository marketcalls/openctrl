//! From the words of the person to the recorder, and who never gets there.

use crate::draft::fake::{Decisions, Says};
use crate::engine::taking::tests::Desk;
use crate::films::tests::Running;
use openctrl_core::decisions::{Deciding, DecidingWith};
use openctrl_core::film::{Record, What, With};
use openctrl_core::preset::{self, Way};
use openctrl_core::{ForStudio, Scene, Wish};
use openctrl_ui::{AboutVideo, Engine};
use std::sync::Arc;
use std::time::Duration;

impl Desk {
    /// What the recorder was asked for since the last time.
    fn recorded(&self) -> Vec<Record> {
        std::mem::take(&mut *self.tools.0.films.asked.lock().unwrap())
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

/// A button and what was said end in the same place.
#[test]
fn a_window_records_as_well() {
    let mut desk = Desk::new();
    let record = Record {
        with: With {
            my_voice: true,
            ..With::default()
        },
        ..Record::of(What::Screen)
    };
    let about = AboutVideo::Record(record.clone());
    desk.asks(|engine, show| engine.video(about, show));
    assert_eq!(desk.next(), records());
    assert_eq!(desk.recorded(), [record]);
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
