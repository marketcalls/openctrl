//! The way of a picture through the UI, with an engine and a library that only write down what they are asked for.

mod deciding;
mod elsewhere;
mod fake;
pub mod films;

use super::*;
use crate::bar::tests::FakeEngine;
use crate::home::tests::preferences;
use crate::overlay::{Options, Overlay};
use crate::voice::{Listening, Moment, Open};
pub use fake::{FORGOTTEN, FakePictures, letters, sheet, taken};
use films::FakeFilms;
use gpui::TestAppContext;
use openctrl_core::editor::{Area, At, Order, Tool};
use openctrl_core::taking::What;
use openctrl_picture::{Editor, Sheet};
use std::sync::atomic::Ordering;

pub struct Desk {
    pub engine: Rc<FakeEngine>,
    pub pictures: Arc<FakePictures>,
    pub films: Arc<FakeFilms>,
    pub studio: Entity<Studio>,
    pub overlay: Entity<Overlay>,
}

/// For choosing an area, and for the sign of a recording.
pub fn has_one_display(studio: &mut Studio) {
    area::tests::has_one_display(studio);
    filming::tests::has_one_display(studio);
}

impl Desk {
    /// The bar and the studio, as the app puts them together.
    pub fn new(cx: &mut TestAppContext) -> Desk {
        let (engine, pictures) = (
            Rc::new(FakeEngine::default()),
            Arc::new(FakePictures::default()),
        );
        let (for_bar, for_studio) = (engine.clone(), engine.clone());
        let films = Arc::new(FakeFilms::default());
        let (store, recorder) = (pictures.clone(), films.clone());
        let (studio, overlay) = cx.update(|cx| {
            let home = preferences(Rc::default(), cx);
            let options = Options { events: false };
            let overlay = cx.new(|cx| Overlay::new(&options, for_bar, home.clone(), Ok(()), cx));
            let studio = cx.new(|_| Studio::new(store, recorder, for_studio, home));
            studio.update(cx, |studio, _| has_one_display(studio));
            let for_overlay = studio.clone();
            overlay.update(cx, |overlay, cx| overlay.works_with(for_overlay, cx));
            studio.update(cx, Studio::starts);
            (studio, overlay)
        });
        cx.run_until_parked();
        Desk {
            engine,
            pictures,
            films,
            studio,
            overlay,
        }
    }

    /// As if the person had said something that the engine works on.
    pub fn says(&self, words: &str, cx: &mut TestAppContext) {
        let words = words.to_owned();
        self.overlay
            .update(cx, |overlay, cx| overlay.open_with(words, cx));
        cx.run_until_parked();
        cx.simulate_keystrokes(self.bar(cx).into(), "enter");
    }

    /// The same by voice.
    pub fn hears(&self, words: &str, cx: &mut TestAppContext) {
        for moment in [Moment::Starting, Moment::Over(words.into())] {
            self.hear(moment, cx);
        }
    }

    /// What stands below the task, about the last words.
    pub fn was_told(&self, cx: &mut TestAppContext) -> Option<String> {
        let told = self.bar(cx).read_with(cx, |bar, _| bar.was_told());
        told.unwrap()
    }

    /// Without a key, as somebody speaks who keeps the microphone on.
    pub fn hears_by_itself(&self, words: &str, cx: &mut TestAppContext) {
        let so_far = Listening {
            words: words.into(),
            ..Listening::default()
        };
        for moment in [
            Moment::Open(Open::default()),
            Moment::Listening(so_far),
            Moment::Over(words.into()),
        ] {
            self.hear(moment, cx);
        }
    }

    pub fn hear(&self, moment: Moment, cx: &mut TestAppContext) {
        self.overlay.update(cx, |overlay, cx| {
            assert!(overlay.hear(moment, cx));
        });
        cx.run_until_parked();
    }

    /// One right after the other, before anything in the background has gone on. Returns after which of them there was something to
    /// stop.
    pub fn hears_at_once(&self, all: &[&str], cx: &mut TestAppContext) -> Vec<bool> {
        self.hear(Moment::Starting, cx); // the window of the bar needs a moment
        let hear = |moment, cx: &mut TestAppContext| {
            self.overlay
                .update(cx, |overlay, cx| overlay.hear(moment, cx));
        };
        let hears = |words: &&str| {
            hear(Moment::Over((*words).into()), cx);
            let can_stop = self.can_stop(cx);
            hear(Moment::Starting, cx);
            can_stop
        };
        let can_stop = all.iter().map(hears).collect();
        cx.run_until_parked();
        can_stop
    }

    pub fn can_stop(&self, cx: &TestAppContext) -> bool {
        self.overlay.read_with(cx, Overlay::can_stop)
    }

    /// A task that goes on until the test ends it. Returns what the bar shows of it.
    pub fn works(&self, cx: &mut TestAppContext) -> Scene {
        let working = Scene::Working(Progress::default());
        self.says("open the calculator", cx);
        self.engine_shows(working.clone(), cx);
        self.engine.works.set(true);
        self.engine.submitted.take();
        working
    }

    /// What comes of it.
    pub fn engine_shows(&self, scene: Scene, cx: &mut TestAppContext) {
        assert!(self.engine.show.borrow().as_ref().unwrap().scene(scene));
        cx.run_until_parked();
    }

    pub fn bar(&self, cx: &TestAppContext) -> gpui::WindowHandle<crate::bar::Bar> {
        let mut bars = cx.windows().into_iter().filter_map(|it| it.downcast());
        bars.next().unwrap()
    }

    /// What stands in the bar.
    pub fn shown(&self, cx: &mut TestAppContext) -> Option<Scene> {
        let bar = self.bar(cx);
        bar.update(cx, |bar, _, _| bar.scene().cloned()).unwrap()
    }

    pub fn line(&self, cx: &mut TestAppContext) -> String {
        match self.shown(cx) {
            Some(Scene::Done { text, .. } | Scene::Problem { text, .. }) => text,
            other => panic!("{other:?}"),
        }
    }
}

pub fn picture() -> Scene {
    Scene::Studio(ForStudio::Picture {
        taken: Arc::new(taken()),
        more: String::new(),
    })
}

#[gpui::test]
fn what_was_taken_goes_from_the_engine_into_the_library(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("take a picture", cx);
    assert_eq!(*desk.engine.submitted.borrow(), ["take a picture"]);
    desk.engine_shows(picture(), cx);
    assert!(desk.pictures.did().contains(&"keep".into()));
    *desk.pictures.fails.lock().unwrap() = Some("The disk is full.".into());
    desk.says("take a picture", cx);
    desk.engine_shows(picture(), cx);
    assert_eq!(desk.line(cx), "The disk is full.");
}

/// Nobody may wait for a window that never comes. What the library does stands in its own tests.
#[gpui::test]
fn everything_for_the_studio_ends_with_a_word_or_a_window(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    for what in [
        ForStudio::ChooseArea {
            take: Take::of(What::AreaByHand),
            more: String::new(),
        },
        ForStudio::Orders("put an arrow on Save".into()), // nobody has asked for it
        ForStudio::InsertAgain,
    ] {
        desk.says("do it", cx);
        desk.engine_shows(Scene::Studio(what.clone()), cx);
        if matches!(what, ForStudio::ChooseArea { .. }) {
            assert!(desk.studio.update(cx, |studio, cx| studio.is_in_use(cx)));
            desk.hears("cancel", cx);
            continue;
        }
        assert!(!desk.line(cx).is_empty(), "{what:?}");
    }
}

#[gpui::test]
fn a_fault_in_the_background_is_only_an_error(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.pictures.has_a_fault.store(true, Ordering::Relaxed);
    desk.says("take a picture", cx);
    desk.engine_shows(picture(), cx);
    assert_eq!(desk.line(cx), A_FAULT);
}

#[gpui::test]
fn a_button_takes_back_what_the_studio_did_last(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let press = |desk: &Desk, action, cx: &mut TestAppContext| {
        desk.studio
            .update(cx, |studio, cx| studio.press(action, cx))
    };
    assert!(!press(&desk, Action::Undo, cx), "there is nothing");
    let offer = |desk: &Desk, cx: &mut TestAppContext| {
        desk.studio.update(cx, |studio, cx| {
            studio.offers("Deleted", "Undo", Part::Library, cx);
        });
        cx.run_until_parked();
    };
    offer(&desk, cx);
    let Some(Scene::Done { undo, .. }) = desk.shown(cx) else {
        panic!("nothing was said");
    };
    assert_eq!(undo.as_deref(), Some("Undo"));
    assert!(!press(&desk, Action::Stop, cx), "that is for a task");
    assert!(press(&desk, Action::Undo, cx));
    assert!(!press(&desk, Action::Undo, cx), "only once");
    offer(&desk, cx);
    desk.studio
        .update(cx, |studio, cx| studio.says("Copied", cx));
    assert!(
        !press(&desk, Action::Undo, cx),
        "it is about something else"
    );
    // Whoever says it means the button, and the engine hears nothing of that.
    offer(&desk, cx);
    desk.says("undo that", cx);
    assert!(desk.engine.submitted.borrow().is_empty());
    assert!(!press(&desk, Action::Undo, cx));
    // Whatever stands on the button, "undo" is about that and not about the app behind it.
    for label in ["Undo", "Open again"] {
        for undo in ["undo", "bring it back", "वापस लाओ", "திரும்ப கொண்டு வா"]
        {
            desk.studio.update(cx, |studio, cx| {
                studio.offers("Closed", label, Part::Cutting, cx);
            });
            cx.run_until_parked();
            desk.hears(undo, cx);
            assert!(desk.engine.submitted.take().is_empty(), "{label}: {undo}");
            assert!(desk.engine.pressed.take().is_empty(), "{label}: {undo}");
            assert!(!press(&desk, Action::Undo, cx), "{label}: {undo}");
        }
    }
    // It counts once. Said again, it is about something else, such as what was done in the window that is open again.
    offer(&desk, cx);
    assert!(press(&desk, Action::Undo, cx));
    desk.hears("undo", cx);
    assert!(desk.engine.pressed.take().is_empty());
    assert_eq!(desk.engine.submitted.take(), ["undo"]);
    // Typed, it is the key for the app in front, as always.
    offer(&desk, cx);
    desk.says("undo", cx);
    assert_eq!(*desk.engine.submitted.borrow(), ["undo"]);
}

/// The card with the reason keeps the keyboard, so holding a key opens nothing new.
#[gpui::test]
fn the_next_words_count_although_the_last_ones_did_not_work(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.hears("open the calculator", cx);
    desk.studio.update(cx, |studio, cx| {
        studio.regrets("It did not work", "The disk is full.".into(), cx);
    });
    cx.run_until_parked();
    assert_eq!(desk.line(cx), "The disk is full.");
    desk.hears("open the editor", cx);
    let submitted = desk.engine.submitted.borrow();
    assert_eq!(*submitted, ["open the calculator", "open the editor"]);
}

/// Nothing may begin with the first words, because only the whole sentence tells for whom it is.
#[gpui::test]
fn half_a_sentence_is_kept_for_the_window_in_use(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let begins = |desk: &Desk, cx: &mut TestAppContext| {
        let half = Moment::Listening(Listening {
            words: "open the".into(),
            ..Listening::default()
        });
        for moment in [Moment::Starting, half, Moment::Over("".into())] {
            desk.hear(moment, cx);
        }
        let mut told = desk.engine.so_far.take().into_iter();
        told.any(|(words, _)| words == "open the")
    };
    let suggested = |desk: &Desk, cx: &mut TestAppContext| {
        let typed = |overlay: &mut Overlay, cx: &mut Context<Overlay>| {
            overlay.open_with("calc".into(), cx);
        };
        desk.overlay.update(cx, typed);
        cx.run_until_parked();
        let bar = desk.bar(cx);
        bar.update(cx, |bar, _, _| bar.suggests()).unwrap()
    };
    assert!(begins(&desk, cx));
    assert!(suggested(&desk, cx), "the calculator");
    desk.studio.update(cx, |studio, cx| {
        studio.chooses_area(Take::of(What::AreaByHand), String::new(), cx);
    });
    cx.run_until_parked();
    assert!(desk.studio.update(cx, |studio, cx| studio.is_in_use(cx)));
    assert!(!begins(&desk, cx));
    assert!(!suggested(&desk, cx), "Return would take it");
}

#[gpui::test]
fn the_bar_belongs_to_a_task_that_runs(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("write to Mara", cx);
    let working = Scene::Working(Progress::default());
    desk.engine_shows(working.clone(), cx);
    desk.engine.works.set(true);
    desk.studio.update(cx, |studio, cx| {
        studio.says("Copied", cx);
        studio.regrets("It did not work", "The disk is full.".into(), cx);
    });
    cx.run_until_parked();
    assert_eq!(desk.shown(cx), Some(working), "with its Stop button");
    desk.engine.works.set(false);
    for _ in 0..2 {
        cx.executor().advance_clock(waiting::LOOK_AGAIN);
        cx.run_until_parked();
    }
    assert_eq!(desk.line(cx), "The disk is full.");
}

#[gpui::test]
fn the_engine_shows_what_it_does_for_the_studio(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let take = Take::of(What::Screen);
    desk.studio
        .update(cx, |studio, _| studio.takes(&take, "put an arrow on Save"));
    assert_eq!(
        *desk.engine.takes.borrow(),
        [(take, "put an arrow on Save".into())]
    );
    cx.run_until_parked();
    desk.engine_shows(Scene::Working(Progress::default()), cx);
    assert!(matches!(desk.shown(cx), Some(Scene::Working(_))));
}

#[gpui::test]
fn the_fonts_are_loaded_once_and_let_go_with_the_last_window(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let load = |desk: &Desk, cx: &mut TestAppContext| {
        let letters = desk.studio.update(cx, |studio, cx| studio.letters(cx));
        cx.run_until_parked();
        assert!(letters.now_or_never().flatten().is_some());
    };
    load(&desk, cx);
    load(&desk, cx);
    assert_eq!(desk.pictures.did(), ["letters"]);
    desk.studio.update(cx, |studio, cx| studio.window_left(cx));
    cx.run_until_parked();
    assert_eq!(desk.pictures.did(), ["rests"]);
    load(&desk, cx);
    assert_eq!(desk.pictures.did(), ["letters"]);
}

#[gpui::test]
fn before_the_app_ends_everything_is_put_away(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let ends = desk.studio.update(cx, |studio, cx| studio.ends(cx));
    cx.run_until_parked();
    assert!(ends.is_ready());
    assert_eq!(desk.pictures.did(), ["ends"]);
}

/// As the library keeps it.
#[test]
fn the_words_of_a_picture_leave_out_what_is_hidden() {
    let mut taken = taken();
    let mut price = taken.seen[0].clone();
    price.name = "Price 20".into();
    price.place.y = 60.0;
    taken.seen.push(price);
    let mut editor = Editor::new(Sheet::of(&taken).unwrap(), letters());
    let all = Left::drawn(editor.sheet().clone(), &letters(), |_| None);
    assert_eq!(all.sheet.words(), "Save\nPrice 20");
    editor.carry_out(&Order::Put {
        tool: Tool::Hide,
        settings: Vec::new(),
        at: At::Area(Area {
            x: 10.0,
            y: 50.0,
            width: 100.0,
            height: 40.0,
        }),
    });
    let left = Left::drawn(editor.sheet().clone(), &letters(), |_| None);
    assert_eq!(left.sheet.words(), "Save");
    assert_eq!(left.sheet.marks.len(), 1);
    let (before, after) = (all.finished.picture, left.finished.picture);
    assert_ne!(before.pixel(30, 70), after.pixel(30, 70));
    assert_eq!(before.pixel(150, 20), after.pixel(150, 20));
}
