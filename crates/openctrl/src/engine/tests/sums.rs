//! Sums need no AI, as long as it is certain that it is one.

use super::*;

fn with(language: Option<&str>) -> (Desk, FakeTools) {
    let tools = FakeTools::saying([
        vec![AiStep::Say("The AI did it".into())],
        vec![AiStep::Say("And this".into())],
    ]);
    let engine = LocalEngine::new(FakeSystem::default(), tools.clone());
    engine.apps.wait();
    *engine.system.language.lock().unwrap() = language.map(String::from);
    let (_, scenes) = Show::new();
    (Desk { engine, scenes }, tools)
}

#[test]
fn a_sum_is_worked_out_without_an_ai() {
    for (words, answer) in [
        ("What is 18 percent of 2,450?", "18% of 2,450 = 441"),
        ("8 plus 3 plus 7", "8 + 3 + 7 = 18"),
        ("10 divided by 3", "10 ÷ 3 = 3.33, rounded"),
        ("5 divided by 0", "Nothing can be divided by zero"),
        ("12 और 30 जोड़ो", "12 + 30 = 42"),
    ] {
        let (mut desk, tools) = with(Some("en-IN"));
        desk.hears(words);
        assert_eq!(desk.answer(), answer, "{words}");
        assert_eq!(*tools.0.asked.lock().unwrap(), 0, "{words}");
    }
}

#[test]
fn the_next_order_knows_what_came_out() {
    let (mut desk, tools) = with(None);
    desk.hears("18 minus 23");
    assert_eq!(desk.answer(), "18 - 23 = -5");
    desk.hears("add 11 to that");
    assert_eq!(desk.answer(), "The AI did it");
    let told = told(&tools, 0);
    assert!(told.contains("your answer was \"18 - 23 = -5\""), "{told}");
}

/// On a computer whose language is not known, nobody knows what "2,450" is.
#[test]
fn what_can_be_read_in_two_ways_is_for_the_ai() {
    for (language, words, answer) in [
        (Some("en-US"), "2,450 + 1", "2,450 + 1 = 2,451"),
        (Some("de-DE"), "2.450 + 1", "2.450 + 1 = 2.451"),
        (None, "2,450 + 1", "The AI did it"),
        (Some("en-US"), "3.5 - 4.0", "The AI did it"),
        (Some("en-US"), "add 8+3 in the calculator", "The AI did it"),
    ] {
        let (mut desk, tools) = with(language);
        desk.hears(words);
        assert_eq!(desk.answer(), answer, "{words}");
        if answer == "The AI did it" {
            assert!(told(&tools, 0).contains(words), "{words}");
        }
    }
}

#[test]
fn a_wrong_number_in_a_translation_does_no_harm() {
    let (mut desk, _) = with(Some("en-IN"));
    for (own, english) in [
        ("12 உம் 30 உம் கூட்டு", "Add 12 and 13."),
        // Nothing else is known of these words.
        ("பன்னிரண்டும் முப்பதும் கூட்டு", "Add 12 and 30."),
    ] {
        let (show, scenes) = Show::new();
        desk.engine.submit(&Wish::spoken(own, Some(english)), show);
        desk.scenes = scenes;
        assert_eq!(desk.answer(), "12 + 30 = 42", "{own}");
    }
}

#[test]
fn what_comes_out_stands_there_while_they_type() {
    let (desk, _) = with(Some("en-US"));
    let first = |text: &str| {
        let all = desk.engine.suggest(text);
        all.first().map(|it| (it.label.clone(), it.text.clone()))
    };
    let sum = Some(("8+3".to_string(), "8 + 3 = 11".to_string()));
    assert_eq!(first("8+3").map(|(label, text)| (text, label)), sum);
    assert_eq!(first("8+"), None);
    assert_eq!(first("3.5 - 4.0"), None);
}
