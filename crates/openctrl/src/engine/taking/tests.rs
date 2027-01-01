use super::*;
use crate::engine::tests::FakeSystem;
use crate::job::tests::{FakeTools, taken};
use futures::channel::mpsc::UnboundedReceiver;
use openctrl_core::ai::Step;
use openctrl_core::album::{Does, Kind};
use openctrl_core::preset::{Presets, Way};
use openctrl_core::screen::{Place, Role, Trouble};
use openctrl_core::taking::{Seen as SeenThing, What};
use openctrl_picture::{About, Pixmap};
use openctrl_ui::Engine;
use std::thread::sleep;
use std::time::{Duration, Instant};

struct Desk {
    engine: LocalEngine<FakeSystem>,
    tools: FakeTools,
    scenes: UnboundedReceiver<Scene>,
}

impl Desk {
    fn new() -> Desk {
        Desk::with(FakeTools::default())
    }

    fn with(tools: FakeTools) -> Desk {
        let engine = LocalEngine::new(FakeSystem::default(), tools.clone());
        engine.apps.wait();
        let (_, scenes) = Show::new();
        Desk {
            engine,
            tools,
            scenes,
        }
    }

    fn asks(&mut self, ask: impl FnOnce(&LocalEngine<FakeSystem>, Show)) {
        let (show, scenes) = Show::new();
        self.scenes = scenes;
        ask(&self.engine, show);
    }

    fn says(&mut self, words: impl Into<Wish>) -> Scene {
        let wish = words.into();
        self.asks(|engine, show| engine.submit(&wish, show));
        self.next()
    }

    /// Waits for the next scene that is not only about the way there.
    fn next(&mut self) -> Scene {
        let until = Instant::now() + Duration::from_secs(60);
        while Instant::now() < until {
            match self.scenes.try_recv() {
                Ok(Scene::Working(_)) => {}
                Ok(scene) => return scene,
                Err(_) => sleep(Duration::from_millis(2)),
            }
        }
        panic!("nothing came of it");
    }

    fn took(&self) -> Vec<Take> {
        std::mem::take(&mut *self.tools.0.taken.lock().unwrap())
    }

    fn cannot(&self, why: NotTaken) {
        *self.tools.0.not_taken.lock().unwrap() = Some(why);
    }

    fn asked_the_ai(&self) -> usize {
        *self.tools.0.asked.lock().unwrap()
    }
}

fn picture(more: &str) -> Scene {
    Scene::Studio(ForStudio::Picture {
        taken: Arc::new(taken()),
        more: more.into(),
    })
}

fn finished() -> Finished {
    Finished {
        picture: Arc::new(Pixmap::new(2, 1).unwrap()),
        scale: 1.0,
        about: Arc::new(About::default()),
    }
}

#[test]
fn a_picture_goes_to_the_editor_without_an_ai() {
    let mut desk = Desk::new();
    assert_eq!(desk.says("take a picture of this window"), picture(""));
    assert_eq!(desk.took(), [Take::of(What::Front)]);
    // In any language, and a translation comes first.
    let tamil = Wish::spoken("இத படம் எடு", Some("Take a picture of this window."));
    assert_eq!(desk.says(tamil), picture(""));
    assert_eq!(desk.took(), [Take::of(What::Front)]);
    assert_eq!(desk.asked_the_ai(), 0);
}

#[test]
fn what_is_said_behind_it_goes_to_the_editor_too() {
    let mut desk = Desk::new();
    let more = "put a red arrow on Save";
    let words = format!("Take a picture of this window and {more}");
    assert_eq!(desk.says(&*words), picture(more));
    assert_eq!(desk.took(), [Take::of(What::Front)]);
}

/// A task with more in it than a picture stays one.
#[test]
fn what_the_editor_cannot_do_is_still_for_the_ai() {
    for words in [
        "Take a picture of this window and send it to Mara",
        "Take a picture of this window and close it",
    ] {
        let mut desk = Desk::new();
        let scene = desk.says(words);
        assert!(!matches!(scene, Scene::Studio(_)), "{words}");
        assert!(desk.took().is_empty(), "{words}");
        assert!(desk.asked_the_ai() > 0, "{words}");
    }
}

#[test]
fn an_area_is_chosen_first() {
    let mut desk = Desk::new();
    desk.cannot(NotTaken::ByHand);
    let Scene::Studio(ForStudio::ChooseArea { take, .. }) = desk.says("take a picture of an area")
    else {
        panic!("nobody can choose");
    };
    assert_eq!(take.what, What::AreaByHand);
    *desk.tools.0.not_taken.lock().unwrap() = None;
    desk.took();
    // The person has drawn it.
    let take = Take {
        what: What::Area(Place {
            x: 10.0,
            y: 10.0,
            width: 50.0,
            height: 20.0,
        }),
        ..take
    };
    desk.asks(|engine, show| engine.take(&take, "make it bigger", show));
    assert_eq!(desk.next(), picture("make it bigger"));
    assert_eq!(desk.took(), [take]);
}

#[test]
fn whoever_gets_no_picture_hears_why() {
    let seen = SeenThing {
        name: "Save".into(),
        role: Role::Button,
        place: Place {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        },
        begins_line: None,
    };
    for why in [
        NotTaken::Refused("Passwords stay out of pictures.".into()),
        NotTaken::Trouble(Trouble::Failed("There is no window.".into())),
        NotTaken::Which(vec![seen.clone(), seen]),
    ] {
        let mut desk = Desk::new();
        desk.cannot(why.clone());
        let words = match desk.says("take a picture of this window") {
            Scene::Answer { title, text, .. } | Scene::Problem { title, text, .. } => title + &text,
            other => panic!("{other:?}"),
        };
        match why {
            NotTaken::Refused(why) | NotTaken::Trouble(Trouble::Failed(why)) => {
                assert!(words.contains(why.trim_end_matches('.')), "{words}");
            }
            _ => assert!(words.contains("more than once"), "{words}"),
        }
    }
}

/// It can wait for seconds, and it scrolls through a long page.
#[test]
fn without_the_stop_keys_no_picture_is_taken() {
    let mut desk = Desk::new();
    *desk.tools.0.cannot_stop.lock().unwrap() = true;
    assert!(matches!(
        desk.says("take a picture of this window"),
        Scene::Problem { .. }
    ));
    assert!(desk.took().is_empty());
}

#[test]
fn what_is_about_the_library_goes_there() {
    let mut desk = Desk::new();
    let Scene::Studio(ForStudio::Find(find)) = desk.says("show my videos") else {
        panic!("the library does not open");
    };
    assert!(matches!(find.does, Does::Show(search) if search.kind == Some(Kind::Video)));
    assert!(!desk.engine.is_working());
}

/// Said one after the other. The picture must not get lost because there is more to do.
#[test]
fn what_waits_behind_a_picture_follows_it() {
    let mut desk = Desk::new();
    desk.asks(|engine, show| {
        let (first, _scenes) = Show::new();
        engine.submit(&"open calculator".into(), first);
        engine.submit(&"take a picture of this window".into(), show.clone());
        engine.submit(&"show my videos".into(), show);
        let then = engine.system.then.lock().unwrap().take();
        then.expect("it opens")(Ok(()));
    });
    assert_eq!(desk.next(), picture(""));
    assert!(matches!(desk.next(), Scene::Studio(ForStudio::Find(_))));
}

/// The names of the person count, also if the sentence would mean something else without them.
#[test]
fn a_preset_comes_before_everything_else() {
    let mut presets = Presets::default();
    presets.keep("my report picture", Way::default()).unwrap();
    let mut desk = Desk::new();
    *desk.tools.0.presets.lock().unwrap() = presets;
    for words in ["take my report picture", "delete my report picture"] {
        assert!(matches!(desk.says(words), Scene::Problem { .. }), "{words}");
    }
    assert!(desk.took().is_empty());
    assert_eq!(desk.asked_the_ai(), 0);
}

/// Nothing of it does anything yet, and above all it says so.
#[test]
fn what_does_not_work_yet_says_so() {
    let mut desk = Desk::new();
    let asked = AskedOfEditor {
        words: "explain this".into(),
        seen: Seen::default(),
        things: Vec::new(),
        marks: Vec::new(),
    };
    for what in ["insert", "send", "orders"] {
        desk.asks(|engine, show| match what {
            "insert" => engine.insert(&finished(), show),
            "send" => engine.send(&"send it to Mara".into(), &finished(), show),
            _ => engine.orders(&asked, show),
        });
        let Scene::Problem { title, .. } = desk.next() else {
            panic!("it says that it was done");
        };
        assert_eq!(title, "This does not work yet");
    }
    assert_eq!(desk.asked_the_ai(), 0);
    assert_eq!(*desk.tools.0.pressed.lock().unwrap(), 0);
}

/// Two at once would share one mouse and one keyboard.
#[test]
fn a_button_ends_the_command_before_it() {
    let tools = FakeTools::saying([vec![Step::Done("It is done.".into())]]);
    let mut desk = Desk::with(tools.clone());
    let thinks = tools.0.thinking.lock().unwrap();
    let wish = "find the cheapest flight".into();
    let (show, mut before) = Show::new();
    desk.engine.submit(&wish, show);
    while desk.asked_the_ai() == 0 {
        sleep(Duration::from_millis(5));
    }
    desk.asks(|engine, show| engine.take(&Take::of(What::Front), "", show));
    drop(thinks);
    assert_eq!(desk.next(), picture(""));
    while let Ok(scene) = before.try_recv() {
        assert!(
            !matches!(scene, Scene::Done { .. }),
            "it is over: {scene:?}"
        );
    }
}
