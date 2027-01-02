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

/// It is the value that the AI has asked for, or what they want instead. Alone, nobody would put it there.
#[test]
fn a_sum_that_answers_a_question_is_for_the_ai() {
    for (first, question) in [
        ("put the price into the offer", "How much is it?"),
        ("No.", "What should I do instead?"),
    ] {
        let replies = [vec![AiStep::Say(question.into())], says("It is there")];
        let tools = FakeTools::saying(match first {
            "No." => replies[1..].to_vec(),
            _ => replies.to_vec(),
        });
        let mut desk = Desk::with(tools.clone(), "");
        desk.hears(first);
        assert_eq!(desk.answer(), question.trim_end_matches('.'), "{first}");
        desk.hears("half of 90");
        assert_eq!(desk.answer(), "It is there", "{first}");
        let last = tools.0.told.lock().unwrap().last().cloned().unwrap();
        assert!(
            last.contains("half of 90") && last.contains(first),
            "{last}"
        );
    }
}

/// After a breath it can be the next thing to write.
#[test]
fn a_sum_after_a_text_is_written_or_worked_out_as_the_person_says() {
    for (choice, written) in [(0, "the total is 12 plus 30"), (1, "the total is")] {
        let (mut desk, tools) = dictates("type the total is", vec![says("The AI did it")]);
        desk.hears("12 plus 30");
        assert_eq!(desk.asks_about(), "12 plus 30");
        desk.engine.press(Action::Choose(choice));
        let answer = desk.answer();
        assert_eq!(answer == "12 + 30 = 42", choice == 1, "{answer}");
        assert_eq!(text(&tools), written);
        // Nothing came behind the text, so it still goes on.
        desk.hears("for all of us");
        assert_eq!(desk.asks_about(), "for all of us");
        assert_eq!(asked(&tools), 0);
    }
}

/// Whoever wants no questions is not asked about this either: a plain sum is the next thing to write, and a question is for openctrl.
#[test]
fn without_questions_the_words_tell_whether_a_sum_belongs_to_the_text() {
    for (words, written, answer) in [
        ("12 plus 30", "the total is 12 plus 30", "Typed it"),
        ("What is 12 plus 30?", "the total is", "12 + 30 = 42"),
        ("add 12 and 30", "the total is", "12 + 30 = 42"),
    ] {
        let (mut desk, tools) = dictates("type the total is", vec![]);
        *tools.0.no_questions.lock().unwrap() = true;
        desk.hears(words);
        assert_eq!(desk.answer(), answer, "{words}");
        assert_eq!(
            (text(&tools).as_str(), asked(&tools)),
            (written, 0),
            "{words}"
        );
    }
}

/// The sentences belong together, and a sum alone would be the answer to half of them.
#[test]
fn a_sum_goes_along_with_the_sentence_that_still_waits() {
    let (mut desk, tools) = dictates("type the total is", vec![says("The AI did it")]);
    desk.hears("here comes more");
    desk.asks_about();
    desk.hears("12 plus 30");
    let both = desk.asks_about();
    assert!(
        both.contains("here comes more") && both.contains("12 plus 30"),
        "{both}"
    );
    desk.engine.press(Action::Choose(1));
    assert_eq!(desk.answer(), "The AI did it");
    assert_eq!(asked(&tools), 1);
}

/// While something opens, two halves of a sentence are one, as they always were.
#[test]
fn a_sum_can_be_the_half_of_a_sentence() {
    for halves in [
        ["write down", "12 plus 30"],
        ["what is 12 plus 30", "and write it into my notes"],
    ] {
        let tools = FakeTools::saying([says("The AI did it")]);
        let mut desk = Desk::with(tools.clone(), "open calculator");
        for half in halves {
            desk.hears(half);
        }
        desk.finish(Ok(()));
        assert_eq!(desk.answer(), "The AI did it");
        let told = told(&tools, 0);
        assert!(halves.iter().all(|half| told.contains(half)), "{told}");
    }
}

#[test]
fn a_sum_waits_until_what_opens_is_there() {
    for (words, answer) in [
        ("what is 12 plus 30", "12 + 30 = 42"),
        // In the calculator.
        ("and then add 12 and 30", "The AI did it"),
    ] {
        let tools = FakeTools::saying([says("The AI did it")]);
        let mut desk = Desk::with(tools.clone(), "open calculator");
        desk.hears(words);
        assert_eq!(desk.shown(), ["working: Opening Calculator"], "{words}");
        desk.finish(Ok(()));
        assert_eq!(desk.answer(), answer, "{words}");
        let is_told = tools.0.told.lock().unwrap().first().cloned();
        assert!(is_told.is_none_or(|it| it.contains("\"open calculator\": done")));
    }
}

/// It needs no hands, but the person has asked for something new, and nothing goes on behind their back.
#[test]
fn a_task_that_ended_early_goes_on_after_a_sum() {
    let tools = FakeTools::saying([new_note()]);
    *tools.0.no_ai.lock().unwrap() = true;
    let mut desk = Desk::with(tools.clone(), "make a new note");
    desk.next();
    assert!(desk.engine.is_unfinished());
    desk.hears("12 plus 30");
    assert_eq!(desk.answer(), "12 + 30 = 42");
    *tools.0.no_ai.lock().unwrap() = false;
    desk.hears("go on");
    assert_eq!(desk.answer(), "A new note is open");
}

#[test]
fn a_sum_that_is_typed_while_a_task_runs_takes_its_place_like_every_command() {
    let replies = vec![new_note(), says("It goes on")];
    let (mut desk, tools) = while_it_thinks(replies, |_| ());
    desk.then("12 + 30");
    assert_eq!(desk.answer(), "12 + 30 = 42");
    assert_eq!(asked(&tools), 1);
    // The AI knows of both.
    desk.hears("now the rest of it");
    desk.next();
    let last = tools.0.told.lock().unwrap().last().cloned().unwrap();
    assert!(
        last.contains("make a new note") && last.contains("12 + 30 = 42"),
        "{last}"
    );
}

#[test]
fn what_is_said_to_a_running_task_stays_a_word_to_it() {
    let replies = vec![new_note(), new_note()];
    let (mut desk, tools) = while_it_thinks(replies, |desk| {
        desk.engine.wait();
        assert!(desk.engine.add(&Wish::spoken("12 plus 30", None)));
    });
    desk.after_the_pause();
    assert!(tools.0.said.lock().unwrap().contains("12 plus 30"));
    assert_eq!(asked(&tools), 2);
}

#[test]
fn say_that_again_works_it_out_again() {
    let (mut desk, tools) = with(None);
    desk.hears("12 plus 30");
    assert_eq!(desk.answer(), "12 + 30 = 42");
    desk.hears("try again");
    assert_eq!(desk.answer(), "12 + 30 = 42");
    assert_eq!(asked(&tools), 0);
}
