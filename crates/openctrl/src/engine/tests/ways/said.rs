//! Words that name a way to decide and mean something else: a part of an order, an answer, or the next words of a text. And how the
//! last choice is taken back.

use super::*;

impl Person {
    fn way(&self) -> Deciding {
        home::look(&self.folder).unwrap().decides
    }

    /// The caret stands in an empty message, and somebody begins it.
    fn dictates(&mut self, first: &str) {
        *self.tools.0.text.lock().unwrap() = Some(String::new());
        assert_eq!(self.says(first).trim_end_matches(". "), "Typed it");
    }
}

/// "Sort first" is a name, and "and sort first" goes on with what they want done.
#[test]
fn what_is_added_to_a_running_order_belongs_to_it() {
    for words in [
        "and sort first",
        "then sort first",
        "sort first",
        "just use the decisions",
        "and take the decisions first",
        "and use the key I copied",
    ] {
        let mut person = Person::new("added", "Codex", &[KeyOf::Google]);
        let done = || Ok(vec![AiStep::Done("Made it".into())]);
        let replies = [Ok(vec![press()]), done(), done(), done()];
        *person.tools.0.replies.lock().unwrap() = replies.into();
        let tools = person.tools.clone();
        let thinking = tools.0.thinking.lock().unwrap();
        person.desk.hears(NEW_NOTE);
        eventually(|| asked(&tools) == 1);
        let wish = Wish::spoken(words, None);
        assert!(!person.desk.engine.answers_between(&wish), "{words}");
        assert!(person.desk.engine.add(&wish), "{words}");
        drop(thinking);
        assert!(person.hears_back().starts_with("Made it"), "{words}");
        assert_eq!(person.way(), Deciding::AiOnly, "{words}");
        let heard = tools.0.heard.lock().unwrap().join("\n").to_lowercase();
        assert!(heard.contains(words.to_lowercase().as_str()), "{words}");
    }
}

/// The AI asks who should write the letter, and hears it.
#[test]
fn an_answer_to_the_ai_is_no_choice() {
    let mut person = Person::new("answer", "Codex", &[KeyOf::Google]);
    let says = |words: &str| vec![AiStep::Say(words.into())];
    let asks = || says("Should people do it, or the AI only?");
    let replies = [asks(), says("Then the AI does it."), asks()];
    *person.tools.0.replies.lock().unwrap() = replies.map(Ok).into();
    person.says("write who does the minutes");
    let answer = person.says("AI only");
    assert!(answer.contains("Then the AI does it"), "{answer}");
    assert_eq!(asked(&person.tools), 2);
    person.chooses(|set| set.decides = Deciding::DecisionsFirst);
    person.says("write who does the minutes");
    let answer = person.says("use AI only");
    assert!(answer.contains("“AI only” is on"), "{answer}");
    assert_eq!(person.way(), Deciding::AiOnly);
}

/// Nobody hears that a sentence of their letter became a setting.
#[test]
fn a_name_that_is_dictated_is_a_part_of_the_text() {
    for words in ["Decisions first.", "AI only.", "Sort first."] {
        let mut person = Person::new("dictated", "Codex", &[KeyOf::Google]);
        person.chooses(|set| set.decides = Deciding::Together);
        person.dictates("type We should do this");
        person.says(words);
        let text = person.tools.0.text.lock().unwrap().clone().unwrap();
        assert!(text.contains(words.trim_end_matches('.')), "{text}");
        assert_eq!(person.way(), Deciding::Together, "{words}");
        // Nothing else can be meant here.
        person.says("use AI only");
        assert_eq!(person.way(), Deciding::AiOnly);
        assert_eq!(person.tools.0.text.lock().unwrap().clone(), Some(text));
    }
}

/// The pages say these words. In a window that has such a name, the one there is meant.
#[test]
fn a_way_can_be_chosen_like_something_in_a_list() {
    let mut person = Person::new("chosen", "Codex", &[KeyOf::Google]);
    let answer = person.says("choose decisions first");
    assert!(answer.contains("“Decisions first” is on"), "{answer}");
    let answer = person.says("pick AI only");
    assert!(answer.contains("“AI only” is on"), "{answer}");
    assert_eq!(asked(&person.tools), 0);
}

/// What they wanted before is there again, also if it came from somewhere else.
#[test]
fn the_last_choice_is_taken_back() {
    let mut person = Person::new("taken-back", "Codex", &[KeyOf::Google, KeyOf::OpenAi]);
    person.says("take the decisions from OpenAI");
    person.says("use sort first with Gemini");
    let set = || home::look(&person.folder).unwrap();
    let now = set();
    assert_eq!(
        (now.decides, now.decisions_from),
        (Deciding::SortFirst, Some(DecisionsFrom::Gemini))
    );
    let pressed_before = pressed(&person.tools);
    person.desk.hears("undo that");
    let Scene::Answer { title, text, .. } = person.desk.next() else {
        panic!("it says what is on now")
    };
    let answer = format!("{title}. {text}");
    assert!(answer.contains("“Decisions first” is on"), "{answer}");
    assert!(answer.contains("come from OpenAI"), "{answer}");
    assert_eq!(pressed(&person.tools), pressed_before, "in no app");
    let now = home::look(&person.folder).unwrap();
    assert_eq!(now.decisions_from, Some(DecisionsFrom::OpenAi));
}

#[test]
fn after_no_a_sentence_about_the_way_counts_as_always() {
    let mut person = Person::new("no", "Codex", &[KeyOf::Google]);
    person.says("decisions first");
    assert!(person.says("no").contains("What should I do instead"));
    let answer = person.says("use AI only");
    assert!(answer.contains("“AI only” is on"), "{answer}");
    let answer = person.says("no, sort first");
    assert!(answer.contains("“Sort first” is on"), "{answer}");
    assert_eq!(asked(&person.tools), 0);
}

/// Jeff writes mails, too.
#[test]
fn a_first_name_is_the_model_only_for_whoever_uses_it() {
    let jeff = "take the decisions from Jeff";
    let mut person = Person::new("jeff", "Codex", &[KeyOf::OpenRouter]);
    person.is_ready();
    assert_eq!(person.says(jeff), "Made it", "an order for the AI");
    assert_eq!(person.way(), Deciding::AiOnly);
    person.says("decisions first");
    let answer = person.says(jeff);
    assert!(answer.contains("come from Jev over OpenRouter"), "{answer}");
    let mut person = Person::new("jeff-google", "Codex", &[KeyOf::Google]);
    person.says("decisions first");
    person.is_ready();
    person.says(jeff);
    let set = home::look(&person.folder).unwrap();
    assert_eq!(set.decisions_from, None, "nobody there has a key for it");
}

/// What they said last is what they want back, and not what the task does. Also if the task has ended since.
#[test]
fn a_choice_beside_a_task_is_taken_back_first() {
    for (has_ended, words) in [
        (false, "undo that"),
        (false, "इसे वापस लो"),
        (true, "undo that"),
        (true, "take that back"),
    ] {
        let name = format!("undo-beside-{has_ended}-{}", words.len());
        let mut person = Person::new(&name, "Codex", &[KeyOf::Google]);
        person.is_ready();
        let tools = person.tools.clone();
        let thinking = tools.0.thinking.lock().unwrap();
        person.desk.hears(NEW_NOTE);
        eventually(|| asked(&tools) == 1);
        person.desk.says_meanwhile("use decisions first");
        person.desk.hears_between("“Decisions first” is on");
        assert_eq!(person.way(), Deciding::DecisionsFirst);
        if !has_ended {
            person.desk.says_meanwhile(words);
            person.desk.hears_between("“AI only” is on");
            assert_eq!(person.way(), Deciding::AiOnly);
        }
        drop(thinking);
        assert_eq!(person.did(), by_the_ai(), "{has_ended}");
        if has_ended {
            let answer = person.says(words);
            assert!(answer.contains("“AI only” is on"), "{answer}");
            assert_eq!(person.way(), Deciding::AiOnly);
        }
        assert_eq!(asked(&tools), 2, "{has_ended}: no AI hears that");
        let heard = tools.0.heard.lock().unwrap().join("\n").to_lowercase();
        assert!(!heard.contains(words), "{words}, {has_ended}");
        // The next one is about what the task did.
        person.is_ready();
        person.says("undo that");
        assert_eq!(person.way(), Deciding::AiOnly, "{has_ended}");
        assert!(asked(&tools) > 0, "{has_ended} {words}");
    }
}

/// They chose how it decides, and then the mode. Only the mode is meant, and no task and no AI takes back what it has done.
#[test]
fn a_mode_that_was_chosen_beside_a_task_is_meant_first() {
    for (has_ended, words) in [
        (false, "undo that"),
        (false, "इसे वापस लो"),
        (true, "undo that"),
        (true, "take that back"),
    ] {
        let name = format!("undo-mode-{has_ended}-{}", words.len());
        let mut person = Person::new(&name, "Codex", &[KeyOf::Google]);
        person.is_ready();
        let tools = person.tools.clone();
        let thinking = tools.0.thinking.lock().unwrap();
        person.desk.hears(NEW_NOTE);
        eventually(|| asked(&tools) == 1);
        person.desk.says_meanwhile("use decisions first");
        person.desk.hears_between("“Decisions first” is on");
        person.desk.says_meanwhile("YOLO mode");
        person.desk.hears_between("YOLO mode is on");
        if !has_ended {
            person.desk.says_meanwhile(words);
            person
                .desk
                .hears_between("Say “Safe mode” to have that back");
        }
        drop(thinking);
        assert_eq!(person.did(), by_the_ai(), "{has_ended}");
        if has_ended {
            let answer = person.says(words);
            assert!(answer.contains("Say “Safe mode”"), "{words}: {answer}");
        }
        assert_eq!(person.way(), Deciding::DecisionsFirst, "{words}");
        assert_eq!(asked(&tools), 2, "{has_ended}: no AI hears that");
        let heard = tools.0.heard.lock().unwrap().join("\n").to_lowercase();
        assert!(!heard.contains(words), "{words}, {has_ended}");
    }
}

/// "And call it plan", said after the choice, is newer. So is the next order.
#[test]
fn what_was_ordered_after_a_choice_is_taken_back_before_it() {
    let mut person = Person::new("undo-later", "Codex", &[KeyOf::Google]);
    let done = || Ok(vec![AiStep::Done("Made it".into())]);
    *person.tools.0.replies.lock().unwrap() = [Ok(vec![press()]), done(), done()].into();
    let tools = person.tools.clone();
    let thinking = tools.0.thinking.lock().unwrap();
    person.desk.hears(NEW_NOTE);
    eventually(|| asked(&tools) == 1);
    person.desk.says_meanwhile("use decisions first");
    eventually(|| person.way() == Deciding::DecisionsFirst);
    assert!(
        person
            .desk
            .engine
            .add(&Wish::spoken("and call it plan", None))
    );
    let undo = Wish::spoken("undo that", None);
    assert!(!person.desk.engine.answers_between(&undo));
    drop(thinking);
    assert!(person.hears_back().starts_with("Made it"));
    assert_eq!(person.way(), Deciding::DecisionsFirst);
}
