//! How openctrl decides is chosen by voice, from start to end, and no AI hears any of it.

use super::*;
use openctrl_core::decisions::{Deciding, DecisionsFrom};
use openctrl_core::{AboutDeciding, Source};

#[test]
fn how_openctrl_decides_is_chosen_by_voice() {
    let tools = FakeTools::default();
    *tools.0.no_ai.lock().unwrap() = true;
    let mut desk = Desk::with(tools.clone(), "Decisions first.");
    assert_eq!(desk.answer(), "It is another way now");
    for words in [
        "use AI and decisions together",
        "sirf AI use karo",
        "take the decisions from Jev",
        "what are you using?",
        "use the key I copied",
    ] {
        desk.then(words);
        assert_eq!(desk.answer(), "It is another way now", "{words}");
    }
    let jev = Source::Exactly(DecisionsFrom::JevOverOpenRouter);
    assert_eq!(
        *tools.0.about_deciding.lock().unwrap(),
        [
            AboutDeciding::Way(Deciding::DecisionsFirst),
            AboutDeciding::Way(Deciding::Together),
            AboutDeciding::Way(Deciding::AiOnly),
            AboutDeciding::From(jev),
            AboutDeciding::Which,
            AboutDeciding::CopiedKey(None),
        ]
    );
    assert_eq!(*tools.0.asked.lock().unwrap(), 0);
}

/// It looks like one of these sentences, and it is work.
#[test]
fn an_order_that_begins_like_a_choice_is_done() {
    let says = || vec![press(), AiStep::Done("Sorted".into())];
    let tools = FakeTools::saying([says(), says()]);
    let mut desk = Desk::with(tools.clone(), "sort first the mails from today");
    assert_eq!(desk.answer(), "Sorted");
    desk.then("use AI only for this letter");
    assert_eq!(desk.answer(), "Sorted");
    assert!(tools.0.about_deciding.lock().unwrap().is_empty());
}
