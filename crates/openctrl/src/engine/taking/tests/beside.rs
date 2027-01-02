//! Pictures that somebody wants while a task runs.

use super::*;

/// A task for which the AI still thinks, until the test lets go of it.
fn working(tools: &FakeTools) -> Desk {
    let mut desk = Desk::with(tools.clone());
    desk.asks(|engine, show| engine.submit(&"how old is this house".into(), show));
    while desk.asked_the_ai() == 0 {
        std::thread::yield_now();
    }
    desk
}

fn beside(desk: &Desk, words: &str) -> (bool, Option<Scene>) {
    let (show, scenes) = Show::new();
    let is_it = desk.engine().beside(&words.into(), show);
    (is_it, futures::executor::block_on_stream(scenes).next())
}

/// An AI would look for an app that can, and the picture would show something else by then.
#[test]
fn a_picture_is_taken_beside_a_task() {
    let tools = FakeTools::saying([vec![Step::Say("It is 5".into())]]);
    let thinks = tools.0.thinking.lock().unwrap();
    let mut desk = working(&tools);
    for (words, more) in [
        ("take a picture of this", ""),
        ("पूरी स्क्रीन की फोटो लो", ""),
        (
            "take a picture of this and put an arrow on Save",
            "put an arrow on Save",
        ),
    ] {
        assert_eq!(beside(&desk, words), (true, Some(picture(more))), "{words}");
    }
    let (is_it, said) = beside(&desk, "take a picture of the screen and save it");
    assert!(
        is_it && matches!(said, Some(Scene::Done { .. })),
        "{said:?}"
    );
    assert_eq!(desk.took().len(), 4);
    // Each of these needs something that the task needs as well.
    for words in [
        "take a picture of an area",
        "take a picture of the whole page",
        "take a picture of this and copy it",
    ] {
        let (is_it, said) = beside(&desk, words);
        assert!(
            is_it && matches!(said, Some(Scene::Problem { .. })),
            "{words}: {said:?}"
        );
    }
    assert_eq!(beside(&desk, "copy the text in this window"), (false, None));
    assert!(desk.took().is_empty());
    assert!(desk.engine().is_working());
    drop(thinks);
    let end = desk.next();
    assert!(!matches!(end, Scene::Problem { .. }), "{end:?}");
    assert_eq!(desk.asked_the_ai(), 1);
}

#[test]
fn whoever_gets_no_picture_beside_a_task_hears_why() {
    let tools = FakeTools::saying([vec![Step::Say("It is 5".into())]]);
    let thinks = tools.0.thinking.lock().unwrap();
    let desk = working(&tools);
    desk.cannot(NotTaken::Refused("You hid this window.".into()));
    let (is_it, said) = beside(&desk, "take a picture of this");
    assert!(
        is_it && format!("{said:?}").contains("You hid this window"),
        "{said:?}"
    );
    drop(thinks);
}
