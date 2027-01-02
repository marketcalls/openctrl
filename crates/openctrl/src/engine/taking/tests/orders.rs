//! What the editor did not understand goes to the AI, and comes back as lines for the editor.

use super::without_editor::says;
use super::*;
use openctrl_core::ai::{AiTrouble, Thought};
use openctrl_core::editor::Seen;
use openctrl_core::film::{self, Millis};
use openctrl_ui::{AboutVideo, AskedOfEditor, AskedOfFilm};

const CARD: &str = "4111 1111 1111 1111";

fn asked() -> AskedOfEditor {
    AskedOfEditor {
        words: "make it clear where to click".into(),
        seen: Seen::default(),
        things: vec!["Save".into(), format!("Card: {CARD}")],
        marks: vec!["an arrow".into()],
    }
}

impl Desk {
    fn orders(&mut self) -> Scene {
        self.asks(|engine, show| engine.orders(&asked(), show));
        self.next()
    }
}

fn orders(text: &str) -> Scene {
    Scene::Studio(ForStudio::Orders(text.into()))
}

/// The window for cutting reads the answer itself, and the AI hears nothing out of the video.
#[test]
fn a_video_gets_its_orders_the_same_way() {
    const CUT: &str = "cut out from 0:12 to 0:18";
    let mut desk = Desk::with(FakeTools::saying([vec![Step::Say(CUT.into())]]));
    *desk.tools.0.price.lock().unwrap() = 0.25;
    *desk.tools.0.replies.lock().unwrap() =
        [Err(AiTrouble::NoInternet), Ok(vec![Step::Say(CUT.into())])].into();
    let asked = AskedOfFilm {
        words: format!("take out the boring part with {CARD}"),
        seen: film::Seen {
            length: Millis(60_000),
            here: Millis(12_000),
            ..film::Seen::default()
        },
    };
    desk.asks(|engine, show| engine.video(AboutVideo::Orders(asked), show));
    assert!(says(desk.next()).contains("internet"));
    let orders = Scene::Studio(ForStudio::OrdersForVideo(CUT.into()));
    assert_eq!(desk.says("go on"), orders);
    let told = desk.tools.0.told.lock().unwrap();
    let asked = told.last().unwrap();
    assert!(asked.contains("the boring part") && asked.contains("1:00 long"));
    assert!(!asked.contains(CARD), "this is nobody's business");
    assert_eq!(*desk.tools.0.looked_around.lock().unwrap(), 0);
}

const ARROW: &str = "arrow at \"Save\"";

#[test]
fn one_call_brings_the_orders() {
    let tools = FakeTools::saying([vec![Step::Say(ARROW.into())]]);
    *tools.0.thinks.lock().unwrap() = Some(Thought::Most);
    *tools.0.price.lock().unwrap() = 0.25;
    let mut desk = Desk::with(tools);
    assert_eq!(desk.orders(), orders(ARROW));
    assert_eq!(desk.asked_the_ai(), 1);
    assert_eq!(*desk.tools.0.thought.lock().unwrap(), [Thought::Most]);
    let told = desk.tools.0.told.lock().unwrap();
    assert!(told[0].contains("make it clear") && told[0].contains("Save"));
    assert!(!told[0].contains(CARD), "this is nobody's business");
    // It counts like every other question.
    assert_eq!(*desk.tools.0.spent.lock().unwrap(), [0.25]);
    // Nothing was touched, and nobody looked at the screen.
    assert_eq!(*desk.tools.0.looked_around.lock().unwrap(), 0);
    assert_eq!(*desk.tools.0.pressed.lock().unwrap(), 0);
    assert!(desk.tools.0.board.counts() == [0, 0, 0]);
}

#[test]
fn whoever_has_no_ai_hears_it() {
    let mut desk = Desk::new();
    *desk.tools.0.no_ai.lock().unwrap() = true;
    let Scene::Problem { title, .. } = desk.orders() else {
        panic!("nobody can answer");
    };
    assert_eq!(title, "This needs an AI");
}

#[test]
fn a_lost_connection_is_told_and_it_goes_on_from_there() {
    let mut desk = Desk::new();
    *desk.tools.0.replies.lock().unwrap() = [
        Err(AiTrouble::NoInternet),
        Ok(vec![Step::Say(ARROW.into())]),
    ]
    .into();
    let text = says(desk.orders());
    assert!(text.contains("internet"), "{text}");
    assert_eq!(desk.says("go on"), orders(ARROW));
}

/// It is asked for lines, and it must not touch anything instead.
#[test]
fn an_ai_that_wants_to_click_is_not_heard() {
    let mut desk = Desk::with(FakeTools::saying([vec![press()]]));
    assert!(matches!(desk.orders(), Scene::Problem { .. }));
    assert_eq!(*desk.tools.0.pressed.lock().unwrap(), 0);
}

#[test]
fn the_limit_of_the_day_holds_here_too() {
    let mut desk = Desk::with(FakeTools::saying([vec![Step::Say(ARROW.into())]]));
    let limit = desk.tools.budget().per_day;
    desk.tools.spent(limit + 1.0);
    let text = says(desk.orders());
    assert!(text.contains("more than you allowed"), "{text}");
    assert_eq!(desk.asked_the_ai(), 0);
    // The person decides to spend more.
    assert_eq!(desk.says("go on"), orders(ARROW));
}

#[test]
fn stop_ends_the_question() {
    let mut desk = Desk::with(FakeTools::saying([vec![Step::Say(ARROW.into())]]));
    let thinks = desk.tools.0.thinking.lock().unwrap();
    let (show, scenes) = Show::new();
    desk.engine.orders(&asked(), show);
    desk.scenes = scenes;
    while *desk.tools.0.asked.lock().unwrap() == 0 {
        sleep(Duration::from_millis(2));
    }
    desk.engine.press(Action::Stop);
    drop(thinks);
    while let Ok(scene) = desk.scenes.try_recv() {
        assert!(!matches!(scene, Scene::Studio(_)));
    }
    assert!(matches!(desk.next(), Scene::Done { text, .. } if text == "Stopped"));
}
