//! Music and films: one key begins them and stops them.

use super::*;

fn with(plays: bool, call: Option<Vec<String>>) -> (Desk, FakeTools) {
    let tools = FakeTools::saying([vec![AiStep::Say("The AI did it".into())]]);
    *tools.0.call.lock().unwrap() = call;
    let engine = LocalEngine::new(FakeSystem::default(), tools.clone());
    engine.apps.wait();
    *engine.system.plays.lock().unwrap() = plays;
    let (_, scenes) = Show::new();
    (Desk { engine, scenes }, tools)
}

#[test]
fn what_plays_stops_and_goes_on_without_an_ai() {
    for (words, plays, done) in [
        ("stop the song", true, "Pressed pause"),
        ("Turn the music off.", true, "Pressed pause"),
        ("continue playing", false, "Pressed play"),
        ("resume the video", false, "Pressed play"),
    ] {
        let (mut desk, tools) = with(plays, None);
        desk.hears(words);
        assert_eq!(desk.answer(), done, "{words}");
        assert_eq!(*tools.0.asked.lock().unwrap(), 0, "{words}");
    }
}

/// The same key would begin to play in silence, and stop a song that goes on already. Perhaps they mean something else, or a film
/// without sound.
#[test]
fn the_ai_looks_if_it_is_so_already() {
    for (words, plays) in [("stop the song", false), ("continue playing", true)] {
        let (mut desk, tools) = with(plays, None);
        desk.hears(words);
        assert_eq!(desk.answer(), "The AI did it", "{words}");
        assert!(told(&tools, 0).contains(words));
    }
}

/// The others are a sound as well. The key would play music into the call.
#[test]
fn in_a_call_nobody_knows_what_plays() {
    for plays in [true, false] {
        let (mut desk, _) = with(plays, Some(vec!["Phone".into()]));
        desk.hears("stop the music");
        assert_eq!(desk.answer(), "The AI did it");
    }
}

/// "Continue" alone means the song then, and not a task from before.
#[test]
fn continue_after_a_stop_is_about_the_music_too() {
    let (mut desk, tools) = with(true, None);
    desk.hears("stop the music");
    assert_eq!(desk.answer(), "Pressed pause");
    *desk.engine.system.plays.lock().unwrap() = false;
    desk.hears("continue");
    assert_eq!(desk.answer(), "Pressed play or pause");
    assert_eq!(*tools.0.asked.lock().unwrap(), 0);
}

#[test]
fn the_ai_hears_also_what_was_said_before() {
    let (mut desk, tools) = with(false, None);
    desk.hears("No.");
    assert_eq!(desk.answer(), "What should I do instead?");
    desk.hears("stop the music");
    assert_eq!(desk.answer(), "The AI did it");
    let told = told(&tools, 0);
    assert!(
        told.contains("No.") && told.contains("stop the music"),
        "{told}"
    );
}
