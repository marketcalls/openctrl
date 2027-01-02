mod beside;
pub mod fake;
mod inserting;
mod numbers;
mod orders;
mod presented;
mod presets;
pub mod sending;
pub mod without_editor;

use super::*;
use crate::engine::tests::FakeSystem;
use crate::job::tests::{FakeTools, press, taken};
use futures::channel::mpsc::UnboundedReceiver;
use openctrl_core::ai::Step;
use openctrl_core::album::{Does, Kind};
use openctrl_core::screen::{Place, Trouble};
use openctrl_core::taking::What;
use openctrl_picture::{About, Pixmap};
use openctrl_ui::Engine;
use std::thread::sleep;
use std::time::{Duration, Instant};

pub(in crate::engine) struct Desk {
    engine: LocalEngine<FakeSystem>,
    pub tools: FakeTools,
    scenes: UnboundedReceiver<Scene>,
}

impl Desk {
    pub fn new() -> Desk {
        Desk::with(FakeTools::default())
    }

    pub fn with(tools: FakeTools) -> Desk {
        let engine = LocalEngine::new(FakeSystem::default(), tools.clone());
        engine.apps.wait();
        let (_, scenes) = Show::new();
        Desk {
            engine,
            tools,
            scenes,
        }
    }

    pub fn engine(&self) -> &impl Engine {
        &self.engine
    }

    pub fn asks(&mut self, ask: impl FnOnce(&LocalEngine<FakeSystem>, Show)) {
        let (show, scenes) = Show::new();
        self.scenes = scenes;
        ask(&self.engine, show);
    }

    pub fn says(&mut self, words: impl Into<Wish>) -> Scene {
        let wish = words.into();
        self.asks(|engine, show| engine.submit(&wish, show));
        self.next()
    }

    /// Waits for the next scene that is not only about the way there.
    pub fn next(&mut self) -> Scene {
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

    /// Until the bar says that this goes on.
    pub fn waits_for(&mut self, title: &str) {
        let until = Instant::now() + Duration::from_secs(60);
        while Instant::now() < until {
            match self.scenes.try_recv() {
                Ok(Scene::Working(now)) if now.title == title => return,
                Ok(_) => {}
                Err(_) => sleep(Duration::from_millis(2)),
            }
        }
        panic!("the bar never says “{title}”");
    }

    pub fn took(&self) -> Vec<Take> {
        std::mem::take(&mut *self.tools.0.taken.lock().unwrap())
    }

    fn cannot(&self, why: NotTaken) {
        *self.tools.0.not_taken.lock().unwrap() = Some(why);
    }

    pub fn asked_the_ai(&self) -> usize {
        *self.tools.0.asked.lock().unwrap()
    }

    /// What the library was asked for since the last time.
    fn did(&self) -> Vec<String> {
        std::mem::take(&mut *self.tools.0.library.did.lock().unwrap())
    }

    /// Whatever begins with this word goes wrong there.
    fn fails(&self, word: &'static str, why: &'static str) {
        *self.tools.0.library.fails.lock().unwrap() = Some((word, why));
    }

    pub fn presses(&mut self, action: Action) -> Scene {
        self.engine.press(action);
        self.next()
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
        hidden: Vec::new(),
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

/// The editor asks the AI about it, which then puts marks on the picture. An AI for the whole computer has no picture, and would look
/// for another app that can draw.
#[test]
fn what_has_to_be_thought_about_goes_to_the_editor_as_well() {
    for more in [
        "explain it with three steps",
        "make it look friendlier",
        "remove the person on the left",
    ] {
        let mut desk = Desk::new();
        let words = format!("Take a picture of this window and {more}");
        assert_eq!(desk.says(&*words), picture(more));
        assert_eq!(desk.took(), [Take::of(What::Front)]);
        assert_eq!(desk.asked_the_ai(), 0);
    }
}

/// The editor gives the finished picture along. An AI for the whole computer would have none, and take the last one of the library.
#[test]
fn a_picture_for_a_slide_goes_through_the_editor() {
    let more = "put it on slide 2";
    let mut desk = Desk::new();
    let scene = desk.says(&*format!("Take a picture of this window and {more}"));
    assert_eq!(scene, picture(more));
    assert_eq!(desk.took(), [Take::of(What::Front)]);
    assert_eq!(desk.asked_the_ai(), 0);
}

/// A task with more in it than a picture stays one.
#[test]
fn what_the_editor_cannot_do_is_still_for_the_ai() {
    let indian = "इस window की picture लो और इसे Mara को भेजो";
    for words in [
        "Take a picture of this window and send it to Mara".into(),
        "Take a picture of this window and close it".into(),
        "Take a picture of this window, explain it with three steps and close the window".into(),
        "Take a picture of this window, make it look friendlier and mail it to Mara".into(),
        "Take a picture of this window and copy it, then make it look friendlier".into(),
        Wish::from(indian),
        Wish::spoken(
            indian,
            Some("Take a picture of this window and send it to Mara."),
        ),
    ] {
        let said = words.words.clone();
        let mut desk = Desk::new();
        let scene = desk.says(words);
        assert!(!matches!(scene, Scene::Studio(_)), "{said}");
        assert!(desk.took().is_empty(), "{said}");
        assert!(desk.asked_the_ai() > 0, "{said}");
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
    for why in [
        NotTaken::Refused("Passwords stay out of pictures.".into()),
        NotTaken::Trouble(Trouble::Failed("There is no window.".into())),
    ] {
        let mut desk = Desk::new();
        desk.cannot(why.clone());
        let words = match desk.says("take a picture of this window") {
            Scene::Answer { title, text, .. } | Scene::Problem { title, text, .. } => title + &text,
            other => panic!("{other:?}"),
        };
        let (NotTaken::Refused(why) | NotTaken::Trouble(Trouble::Failed(why))) = why else {
            unreachable!("only these two");
        };
        assert!(words.contains(why.trim_end_matches('.')), "{words}");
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
