//! What happens before the sentence is over.

use super::*;
use openctrl_core::action::Action as Deed;
use openctrl_core::preset::Way;
use openctrl_core::screen::ControlId;

const MAKE_A_NOTE: &str = "open calculator and make a note";

/// They begin to speak. Nothing runs, and nothing is on the screen from before.
pub(super) fn begins(tools: FakeTools) -> Desk {
    *tools.0.no_questions.lock().unwrap() = true;
    let engine = LocalEngine::new(FakeSystem::default(), tools);
    engine.apps.wait();
    engine.is_used(true);
    engine.hears("", false);
    let (_, scenes) = Show::new();
    Desk { engine, scenes }
}

impl Desk {
    /// Word by word, as it comes from the recognizer.
    pub(super) fn so_far(&self, words: &str) {
        for (end, _) in words.match_indices(' ').chain([(words.len(), "")]) {
            self.engine.hears(&words[..end], false);
        }
    }
}

#[test]
fn what_a_sentence_opens_first_opens_while_they_speak() {
    let tools = FakeTools::saying([vec![press()], vec![AiStep::Done("Made it".into())]]);
    let mut desk = begins(tools.clone());
    desk.so_far("open calculator and");
    assert!(desk.opened().is_empty(), "it may be the name of two things");
    desk.so_far("open calculator and make a");
    assert_eq!(desk.opened(), ["Calculator"]);
    assert_eq!(*tools.0.connected.lock().unwrap(), 0);
    desk.finish(Ok(()));
    desk.so_far(MAKE_A_NOTE);
    desk.hears(MAKE_A_NOTE);
    assert_eq!(desk.answer(), "Made it");
    assert_eq!(desk.opened(), ["Calculator"], "only once");
    let heard = told(&tools, 0);
    assert!(
        heard.contains("already opened \"Calculator\""),
        "the AI has to know it: {heard}"
    );
}

/// Or the AI would see the window that was in front before.
#[test]
fn the_rest_waits_until_that_is_there() {
    let tools = FakeTools::saying([vec![press()], vec![AiStep::Done("Made it".into())]]);
    let mut desk = begins(tools.clone());
    desk.so_far(MAKE_A_NOTE);
    desk.hears(MAKE_A_NOTE);
    assert_eq!(desk.shown(), ["working: Opening Calculator"]);
    assert_eq!(*tools.0.asked.lock().unwrap(), 0);
    desk.finish(Ok(()));
    assert_eq!(desk.answer(), "Made it");
}

/// The AI may find another way.
#[test]
fn if_it_does_not_open_the_task_begins_all_the_same() {
    for is_late in [false, true] {
        let tools = FakeTools::saying([vec![press()], vec![AiStep::Done("Made it".into())]]);
        let mut desk = begins(tools.clone());
        desk.so_far(MAKE_A_NOTE);
        let fails = |desk: &Desk| desk.finish(Err("It was moved.".into()));
        if !is_late {
            fails(&desk);
        }
        desk.hears(MAKE_A_NOTE);
        if is_late {
            fails(&desk);
        }
        assert_eq!(desk.answer(), "Made it");
        assert!(!told(&tools, 0).contains("already opened"));
    }
}

#[test]
fn several_things_open_one_after_the_other() {
    let desk = begins(FakeTools::default());
    let words = "open calculator and then open example.com and look";
    desk.so_far(words);
    assert_eq!(desk.opened(), ["Calculator"]);
    desk.finish(Ok(()));
    desk.engine.hears(words, true);
    assert_eq!(desk.opened(), ["Calculator", "https://example.com/"]);
}

/// The last words can turn out to be others than those before. A second tab would only be in the way.
#[test]
fn a_page_that_is_open_already_does_not_open_again() {
    for (last, opened) in [("open example.com", 1), ("open example.org", 2)] {
        let mut desk = begins(FakeTools::default());
        desk.so_far("open example.com and go");
        desk.finish(Ok(()));
        desk.hears(last);
        if opened == 1 {
            assert_eq!(desk.answer(), "Opened example.com");
        }
        assert_eq!(desk.opened().len(), opened);
        assert_eq!(desk.engine.is_working(), opened == 2);
    }
}

#[test]
fn the_next_sentence_knows_nothing_of_the_one_before() {
    let tools = FakeTools::saying([vec![AiStep::Say("Ready.".into())]]);
    let mut desk = begins(tools.clone());
    desk.so_far("open calculator and make");
    desk.finish(Ok(()));
    // They thought better of it.
    desk.engine.hears("", false);
    desk.so_far("open calculator and make");
    assert_eq!(desk.opened().len(), 2);
    desk.finish(Ok(()));
    desk.engine.hears("", false);
    desk.hears("what is on this page");
    desk.next();
    assert!(!told(&tools, 0).contains("already opened"));
}

/// Typed words begin only with Return, so what was said before is over.
#[test]
fn typed_words_are_no_end_of_a_sentence() {
    let tools = FakeTools::saying([vec![AiStep::Say("Ready.".into())]]);
    let mut desk = begins(tools.clone());
    desk.so_far("open calculator and make");
    desk.finish(Ok(()));
    desk.then("what is on this page");
    desk.next();
    assert!(!told(&tools, 0).contains("already opened"));
}

#[test]
fn nothing_opens_while_something_runs_or_a_text_may_go_on() {
    let desk = Desk::submit("open calculator");
    desk.engine.hears("", false);
    desk.so_far("open example.com and look");
    assert_eq!(desk.opened(), ["Calculator"]);

    let (desk, _) = dictates("type hello", vec![]);
    desk.engine.hears("", false);
    desk.so_far("open example.com and look");
    assert!(
        desk.opened().is_empty(),
        "it may be the next sentence of it"
    );
}

/// Nothing of it is on the screen, because they see what they are saying there.
#[test]
fn a_task_that_ended_early_can_still_go_on_after_that() {
    let tools = FakeTools::default();
    *tools.0.no_ai.lock().unwrap() = true;
    let mut desk = Desk::with(tools, "make a note");
    desk.next();
    assert!(desk.engine.is_unfinished());
    desk.engine.hears("", false);
    desk.so_far("open calculator and make");
    desk.finish(Ok(()));
    assert!(desk.shown().is_empty());
    assert!(lock(&desk.engine.task).left.is_some());
}

fn notes() -> FakeTools {
    let tools = FakeTools::saying([vec![press()], vec![AiStep::Done("Made it".into())]]);
    *tools.0.price.lock().unwrap() = 0.01;
    tools
}

pub(super) fn asked(tools: &FakeTools) -> usize {
    *tools.0.asked.lock().unwrap()
}

pub(super) fn pressed(tools: &FakeTools) -> usize {
    *tools.0.pressed.lock().unwrap()
}

pub(super) fn cents(tools: &FakeTools) -> f64 {
    (tools.0.spent.lock().unwrap().iter().sum::<f64>() * 100.0).round()
}

/// Long enough for everything that would happen by mistake.
pub(super) fn a_while() {
    std::thread::sleep(Duration::from_millis(100));
}

#[test]
fn the_ai_thinks_during_a_short_rest_and_nothing_is_done_before_the_end() {
    let tools = notes();
    let mut desk = begins(tools.clone());
    desk.so_far("make a new note");
    a_while();
    assert_eq!(asked(&tools), 0, "they are still speaking");
    desk.engine.hears("make a new note", true);
    eventually(|| asked(&tools) == 1);
    a_while();
    assert_eq!(pressed(&tools), 0);
    assert!(!desk.engine.is_working());
    assert!(desk.shown().is_empty());
    desk.hears("Make a new note.");
    assert_eq!(desk.answer(), "Made it");
    assert_eq!((asked(&tools), pressed(&tools)), (2, 1), "not asked twice");
    assert_eq!(cents(&tools), 2.0);
    a_while();
    assert_eq!(cents(&tools), 2.0, "nothing is paid twice");
}

#[test]
fn what_the_ai_thought_is_dropped_if_they_go_on_speaking() {
    let tools = FakeTools::saying([
        vec![AiStep::Say("Too early.".into())],
        vec![press()],
        vec![AiStep::Done("Made it".into())],
    ]);
    *tools.0.price.lock().unwrap() = 0.01;
    let mut desk = begins(tools.clone());
    desk.engine.hears("make a new note", true);
    eventually(|| asked(&tools) == 1);
    desk.engine.hears("make a new note called", false);
    eventually(|| cents(&tools) == 1.0);
    desk.hears("make a new note called plan");
    assert_eq!(desk.answer(), "Made it");
    assert!(told(&tools, 1).contains("called plan"));
    assert_eq!((asked(&tools), pressed(&tools)), (3, 1));
    assert_eq!(cents(&tools), 3.0);
}

/// Its steps would mean other controls.
#[test]
fn what_the_ai_thought_is_dropped_if_the_screen_has_changed() {
    let tools = FakeTools::saying([
        vec![AiStep::Say("Too early.".into())],
        vec![press()],
        vec![AiStep::Done("Made it".into())],
    ]);
    let mut desk = begins(tools.clone());
    desk.engine.hears("make a new note", true);
    eventually(|| asked(&tools) == 1);
    *tools.0.title.lock().unwrap() = " of today".into();
    desk.hears("make a new note");
    assert_eq!(desk.answer(), "Made it");
    assert!(told(&tools, 1).contains("Notes of today"));
}

/// Every task hides private things under words of its own. With others, no screen that shows one would ever be the same.
#[test]
fn something_private_on_the_screen_does_not_spoil_what_the_ai_thought() {
    // It writes where that stands, so it has to be the same for the AI in both looks.
    let write = AiStep::Do(Deed::Type(ControlId(5), " Bye.".into()));
    let tools = FakeTools::saying([vec![write], vec![AiStep::Done("Wrote it".into())]]);
    *tools.0.text.lock().unwrap() = Some("Your one-time code is 482193".into());
    let mut desk = begins(tools.clone());
    desk.engine.hears("add a goodbye to it", true);
    eventually(|| asked(&tools) == 1);
    desk.hears("add a goodbye to it");
    assert_eq!(desk.answer(), "Wrote it");
    assert_eq!(
        asked(&tools),
        2,
        "once early, and once after the first step"
    );
    let heard = told(&tools, 0);
    assert!(
        heard.contains("HIDDEN_CODE_1") && !heard.contains("482193"),
        "{heard}"
    );
}

/// A clock on the page is no other page. But what moved may be something else by now, so no early step touches it.
#[test]
fn what_moves_on_the_screen_spoils_only_a_step_that_touches_it() {
    let write = AiStep::Do(Deed::Type(ControlId(5), "hello".into()));
    let done = || vec![AiStep::Done("Made it".into())];
    for (early, times) in [
        // Nothing of it moved: once early, and once after the first step.
        (vec![press()], 2),
        // The first one is thrown away.
        (vec![write.clone()], 3),
        // The rest is, and the AI is told how far it came.
        (vec![press(), write], 2),
    ] {
        let tools = FakeTools::saying([early.clone()]);
        let next = if times == 3 { vec![press()] } else { done() };
        tools
            .0
            .replies
            .lock()
            .unwrap()
            .extend([Ok(next), Ok(done())]);
        *tools.0.text.lock().unwrap() = Some("9:41:07".into());
        let mut desk = begins(tools.clone());
        desk.engine.hears("make a new note", true);
        eventually(|| asked(&tools) == 1);
        *tools.0.text.lock().unwrap() = Some("9:41:08".into());
        desk.hears("make a new note");
        assert_eq!(desk.answer(), "Made it", "{early:?}");
        assert_eq!((asked(&tools), pressed(&tools)), (times, 1), "{early:?}");
        let text = tools.0.text.lock().unwrap().clone();
        assert_eq!(
            text.as_deref(),
            Some("9:41:08"),
            "nothing was written there"
        );
    }
}

#[test]
fn nobody_pays_for_more_than_two_tries_in_a_sentence() {
    let tools = FakeTools::default();
    let desk = begins(tools.clone());
    let words = "make a new note with all the names of today";
    for end in [15, 20, 24, 34] {
        desk.engine.hears(&words[..end], true);
        desk.engine.hears(&words[..end], true);
        a_while();
    }
    assert_eq!(asked(&tools), 2);
    desk.engine.hears("", false);
    desk.engine.hears("make a new note", true);
    eventually(|| asked(&tools) == 3);
}

pub(super) fn has_a_preset(tools: &FakeTools) {
    let mut presets = tools.presets();
    presets.keep("report picture", Way::default()).unwrap();
    tools.keep_presets(presets).unwrap();
}

#[test]
fn the_ai_is_not_asked_early_for_what_needs_none() {
    let tools = FakeTools::default();
    *tools.0.call.lock().unwrap() = Some(vec!["Meeting".into()]);
    has_a_preset(&tools);
    for words in [
        "scroll down",
        "make the page smaller",
        "please stop the music",
        "what is 12 plus 30",
        "open photo studio",
        "open the web browser",
        "make a",
        "mute my microphone",
        "use Claude Code",
        "use AI and decisions together",
        "use the key I copied",
        "take my report picture",
        "show my presets",
        "rename my report picture to weekly picture",
        "forget my report picture",
        "forget my holiday picture",
        "keep this as my other picture",
        "take a picture of this window and put a red arrow on Save",
        "take a picture of this window and put it on slide 2",
    ] {
        let desk = begins(tools.clone());
        desk.engine.hears(words, true);
        a_while();
        assert_eq!(asked(&tools), 0, "{words}");
    }
    // Something runs, or the words may be the next ones of a text.
    let desk = Desk::with(tools.clone(), "open calculator");
    desk.engine.hears("", false);
    desk.engine.hears("make a new note", true);
    let (desk, typed) = dictates("type hello", vec![]);
    desk.engine.hears("", false);
    desk.engine.hears("make a new note", true);
    a_while();
    assert_eq!((asked(&tools), asked(&typed)), (0, 0));
}

impl Desk {
    /// The translation comes with the end of the sentence, and never before.
    pub(super) fn hears_with(&mut self, words: &str, english: &str) {
        let (show, scenes) = Show::new();
        let wish = Wish::spoken(words, Some(english));
        self.engine.submit(&wish, show);
        self.scenes = scenes;
    }
}

#[test]
fn a_translation_at_the_end_does_not_spoil_what_the_ai_thought() {
    let words = "ஒரு புது குறிப்பை உருவாக்கு";
    let tools = FakeTools::saying([vec![press()], vec![AiStep::Done("Made it".into())]]);
    let mut desk = begins(tools.clone());
    // Also for whoever has got one before.
    for asked_before in [0, 2] {
        desk.engine.hears("", false);
        desk.engine.hears(words, true);
        eventually(|| asked(&tools) == asked_before + 1);
        a_while();
        assert_eq!(pressed(&tools), asked_before / 2, "not before the end");
        desk.hears_with(&format!("{words}."), "Create a new note.");
        assert_eq!(desk.answer(), "Made it");
        assert_eq!(asked(&tools), asked_before + 2, "not asked twice");
        assert_eq!(pressed(&tools), asked_before / 2 + 1);
        let early = told(&tools, asked_before);
        assert!(early.contains(words) && !early.contains("In English"));
        let later = told(&tools, asked_before + 1);
        assert!(
            later.contains("(In English: Create a new note.)"),
            "{later}"
        );
        let again = [vec![press()], vec![AiStep::Done("Made it".into())]];
        tools.0.replies.lock().unwrap().extend(again.map(Ok));
    }
}

/// Only the translation may be new. Here the last word came late, or the screen has changed.
#[test]
fn with_a_translation_the_words_and_the_screen_have_to_be_the_same_too() {
    for (words, title) in [
        ("नया नोट बनाओ अभी मत", ""),
        ("नया नोट बनाओ अभी", " of today"),
    ] {
        let tools = FakeTools::saying([vec![press()], vec![AiStep::Say("I asked again.".into())]]);
        let mut desk = begins(tools.clone());
        desk.engine.hears("नया नोट बनाओ अभी", true);
        eventually(|| asked(&tools) == 1);
        *tools.0.title.lock().unwrap() = title.into();
        desk.hears_with(words, "Make a new note now");
        assert_eq!(desk.answer(), "I asked again", "{words}");
        assert_eq!((asked(&tools), pressed(&tools)), (2, 0), "{words}");
    }
}

/// The AI answered without it. But whether a step was ordered is judged when it is done, and then the translation is there.
#[test]
fn an_early_step_is_judged_with_the_translation() {
    let words = "obriši ovu belešku odmah";
    let delete = || AiStep::Do(Deed::Press(ControlId(4)));
    for (english, times) in [
        ("Delete this note right now", 1),
        ("Do not delete this note", 0),
    ] {
        let ends = [true, false].map(|begins_early| {
            let replies = vec![vec![delete()], vec![AiStep::Say("That was it.".into())]];
            let tools = FakeTools::saying(replies);
            let mut desk = begins(tools.clone());
            if begins_early {
                desk.engine.hears(words, true);
                eventually(|| asked(&tools) == 1);
                a_while();
                assert_eq!(pressed(&tools), 0);
            }
            desk.hears_with(words, english);
            let answer = desk.answer();
            assert_eq!(pressed(&tools), times, "{english}: {answer}");
            (answer, asked(&tools))
        });
        assert_eq!(ends[0], ends[1], "{english}");
    }
}

/// Openctrl knows the command from the translation. So nobody needs what the AI thought, and it is paid all the same.
#[test]
fn a_command_that_needs_no_ai_comes_first_with_a_translation_too() {
    let tools = FakeTools::saying([vec![press()]]);
    *tools.0.price.lock().unwrap() = 0.01;
    let mut desk = begins(tools.clone());
    desk.engine.hears("otvori kalkulator sada molim", true);
    eventually(|| asked(&tools) == 1);
    desk.hears_with("otvori kalkulator sada molim", "Open the calculator");
    desk.finish(Ok(()));
    assert_eq!(desk.answer(), "Opened Calculator");
    eventually(|| cents(&tools) == 1.0);
    assert_eq!((asked(&tools), pressed(&tools)), (1, 0));
}

#[test]
fn stop_also_ends_what_the_ai_began_early() {
    let tools = notes();
    let mut desk = begins(tools.clone());
    let thinking = tools.0.thinking.lock().unwrap();
    desk.engine.hears("make a new note", true);
    eventually(|| asked(&tools) == 1);
    desk.hears("make a new note");
    eventually(|| *tools.0.connected.lock().unwrap() == 2);
    a_while();
    desk.engine.press(Action::Stop);
    let shown = desk.after_the_pause();
    assert!(
        matches!(shown, Scene::Done { ref text, .. } if text.contains("Stopped")),
        "{shown:?}"
    );
    drop(thinking);
    a_while();
    assert_eq!((asked(&tools), pressed(&tools)), (1, 0));
}

/// The AI has to hear early what it would hear later, or it would be asked twice.
#[test]
fn the_ai_knows_early_what_is_open_and_what_they_spoke_to() {
    let tools = notes();
    *tools.0.in_front.lock().unwrap() = Some(InFront { pid: 9, window: 4 });
    let mut desk = begins(tools.clone());
    eventually(|| lock(&desk.engine.task).said_to.is_some());
    desk.so_far("open calculator and make a");
    *tools.0.in_front.lock().unwrap() = Some(InFront { pid: 1, window: 1 });
    desk.finish(Ok(()));
    let words = "open calculator and make a new note";
    desk.engine.hears(words, true);
    eventually(|| asked(&tools) == 1);
    desk.hears(words);
    assert_eq!(desk.answer(), "Made it");
    assert_eq!(asked(&tools), 2, "not asked twice");
    let heard = told(&tools, 0);
    assert!(heard.contains("already opened \"Calculator\""), "{heard}");
    assert!(!heard.contains("came up while they spoke"), "{heard}");

    let tools = notes();
    *tools.0.in_front.lock().unwrap() = Some(InFront { pid: 9, window: 4 });
    let mut desk = begins(tools.clone());
    eventually(|| lock(&desk.engine.task).said_to.is_some());
    *tools.0.in_front.lock().unwrap() = Some(InFront { pid: 1, window: 1 });
    desk.engine.hears("make a new note", true);
    eventually(|| asked(&tools) == 1);
    desk.hears("make a new note");
    assert_eq!(desk.answer(), "Made it");
    assert_eq!(asked(&tools), 2, "not asked twice");
    assert!(told(&tools, 0).contains("came up while they spoke"));
}

/// Somebody who looks what is in front can be slow.
#[test]
fn what_openctrl_has_opened_is_not_what_they_began_to_speak_to() {
    let tools = FakeTools::default();
    let engine = LocalEngine::new(FakeSystem::default(), tools.clone());
    engine.apps.wait();
    let front = tools.0.in_front.lock().unwrap();
    engine.is_used(true);
    eventually(|| *tools.0.asked_for_front.lock().unwrap() == 1);
    engine.hears("", false);
    engine.hears("open calculator and make", false);
    let then = engine.system.then.lock().unwrap().take();
    then.expect("an app was opened")(Ok(()));
    drop(front);
    *tools.0.in_front.lock().unwrap() = Some(InFront { pid: 1, window: 1 });
    a_while();
    assert_eq!(lock(&engine.task).said_to, None);
}

#[test]
fn a_remembered_task_needs_no_ai_and_does_not_open_twice() {
    let words = "open calculator and turn on the light";
    let light = AiStep::Do(Deed::Press(ControlId(3)));
    let opens = AiStep::Do(Deed::OpenApp("Calculator".into()));
    let does_it = || {
        vec![
            opens.clone(),
            light.clone(),
            AiStep::Done("It is on".into()),
        ]
    };
    let tools = FakeTools::saying([does_it(), does_it()]);
    let mut desk = begins(tools.clone());
    for _ in 0..2 {
        desk.hears(words);
        assert_eq!(desk.answer(), "It is on");
        *tools.0.pressed.lock().unwrap() = 0; // and it is off again
        desk.engine.hears("", false);
    }
    desk.so_far(words);
    desk.finish(Ok(()));
    desk.engine.hears(words, true);
    a_while();
    desk.hears(words);
    desk.next();
    assert_eq!(asked(&tools), 2, "it is known");
    assert_eq!(pressed(&tools), 1);
    assert_eq!(
        tools.0.opened.lock().unwrap().len(),
        2,
        "as often as before"
    );
}

/// An early answer can end with "done" like every other, and nobody has seen then what the press brings up. Whether it was ordered,
/// the translation tells as well, which comes after that answer.
#[test]
fn an_early_done_counts_only_behind_what_was_ordered() {
    for (words, english, times) in [
        ("write down the names of today", None, 2),
        ("open the newest note of today", None, 1),
        (
            "zapiši današnja imena odmah",
            Some("Write down the names of today"),
            2,
        ),
        (
            "otvori najnoviju bilješku odmah",
            Some("Open the newest note right now"),
            1,
        ),
    ] {
        let tools = FakeTools::saying([
            vec![press(), AiStep::Done("Made it".into())],
            vec![AiStep::Done("Looked at it".into())],
        ]);
        *tools.0.leads_to_a_bill.lock().unwrap() = true;
        let mut desk = begins(tools.clone());
        desk.engine.hears(words, true);
        eventually(|| asked(&tools) == 1);
        a_while();
        assert_eq!(pressed(&tools), 0, "{words}");
        match english {
            Some(english) => desk.hears_with(words, english),
            None => desk.hears(words),
        }
        let answer = if times == 1 {
            "Made it"
        } else {
            "Looked at it"
        };
        assert_eq!(desk.answer(), answer, "{words}");
        assert_eq!((asked(&tools), pressed(&tools)), (times, 1), "{words}");
        if times == 2 {
            let told = tools.0.heard.lock().unwrap().join("\n");
            assert!(told.contains("that you have not seen"), "{told}");
        }
    }
}
