//! What is different for a person who wants no questions.

/// For the AI, at the beginning.
pub(super) const WANTED: &str = "The person wants no questions that yes or no would answer. What they asked for, they also \
    allowed, and openctrl does it without asking them. So do not ask for permission or whether you understood them. Carry out \
    what they most likely meant. Do not do what they did not ask for, and say at the end what you left out.";
pub(super) const NOT_SHOWN: &str = "The person wants no questions that yes or no would answer, so this one was not shown. Decide it \
    yourself, the way they most likely meant it, and go on. If they did not ask for something, leave it out and say so at the end.";
pub(super) const TWICE: &str = "Left out, because openctrl has just done exactly this, and nothing has changed since. If it is to \
    be done twice, say it once more.";

/// Whether the person could only say yes or no to it. A question with something to choose from needs an answer that nobody else has.
pub(super) fn is_yes_or_no(question: &str, choices: &[String]) -> bool {
    const YES_NO: &str = "yes no ok okay cancel confirm continue proceed stop allow";
    const BEGINS: &str =
        "may can could shall should will would do does did is are was were has have am ok okay";
    let first = |text: &str| {
        let words = crate::spoken::plain_words(text);
        words.first().cloned().unwrap_or_default()
    };
    let is_in = |list: &str, word: &str| list.split(' ').any(|it| it == word);
    if !choices.is_empty() {
        return choices.iter().any(|choice| is_in(YES_NO, &first(choice)));
    }
    let last = question.trim().trim_end_matches('?');
    let last = last
        .rsplit(['.', '!', '?', '\n'])
        .next()
        .unwrap_or_default();
    let words = crate::spoken::plain_words(last);
    is_in(BEGINS, &first(last)) && !words.iter().any(|word| word == "or")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_with_something_to_choose_from_is_still_asked() {
        let choices = |of: &[&str]| of.iter().map(|it| (*it).into()).collect::<Vec<String>>();
        for (question, of) in [
            ("May I delete it?", &["Yes", "No"][..]),
            ("Send it now?", &["Yes, send it", "No, wait"]),
            ("Shall I go on?", &[]),
            ("The mail is ready. Should I send it?", &[]),
            ("Did you mean the first one?", &[]),
            ("Delete it?", &["Delete", "Cancel"]),
        ] {
            assert!(is_yes_or_no(question, &choices(of)), "{question}");
        }
        for (question, of) in [
            ("Which Sam?", &["Sam A", "Sam B"][..]),
            ("Which Sam?", &[]),
            ("What is the value of this field?", &[]),
            ("Do you want tea or coffee?", &[]),
            ("Do you want tea?", &["Green", "Black"]),
            ("Is it here? Which room do you want?", &[]),
        ] {
            assert!(!is_yes_or_no(question, &choices(of)), "{question}");
        }
    }
}

/// With the real rules.
#[cfg(test)]
mod played {
    use super::super::Outcome;
    use super::super::fake::*;
    use super::super::stage::{Stage, stage};
    use crate::ai::Step;
    use crate::safety::Rules;
    use crate::screen::Trouble;

    fn page() -> Vec<Pane> {
        let things = vec![
            button("Light", Effect::Switch),
            button("Delete", Effect::Remove("Light")),
        ];
        vec![pane(2, "Notes", "First", things)]
    }

    fn contains(text: &str, part: &str) {
        assert!(text.contains(part), "{text}");
    }

    fn wants_none<const N: usize>(replies: [Says; N]) -> Stage {
        let mut stage = stage(page(), replies);
        stage.world.borrow_mut().rules = Some(Rules::default());
        stage.person.wants_no_questions = true;
        stage
    }

    #[test]
    fn what_was_ordered_is_done_without_a_question() {
        let mut stage = wants_none([says([press("Delete")]), says([done("Gone.")])]);
        let report = stage.play("delete it");
        assert_eq!(stage.person.questions, [""; 0]);
        assert_eq!(stage.inputs(), ["Press Delete in First"]);
        assert!(matches!(report.outcome, Outcome::Done(_)), "{report:?}");
        contains(&stage.told_ai(0), "wants no questions");
    }

    /// Such as the search field of a chat app that gives it no name.
    #[test]
    fn a_field_without_a_name_needs_no_question() {
        let mut stage = wants_none([says([types("", "Sam")]), says([done("Here.")])]);
        let mut nameless = field("", "");
        nameless.control.role = crate::screen::Role::Other;
        stage.world.borrow_mut().panes[0].things.push(nameless);
        stage.play("search for Sam");
        assert_eq!(stage.person.questions, [""; 0]);
        assert_eq!(stage.value(""), "Sam");
    }

    /// "Go on" after it is no order to delete a second one.
    #[test]
    fn the_same_is_not_done_twice_while_nothing_changes() {
        let again = || says([press("Send")]);
        let mut stage = wants_none([again(), again(), says([done("Sent.")])]);
        let send = button("Send", Effect::Nothing);
        stage.world.borrow_mut().panes[0].things.push(send);
        stage.play("send it");
        assert_eq!(stage.person.questions, [""; 0]);
        assert_eq!(stage.inputs(), ["Press Send in First"]);
        contains(&stage.told_ai(2), "openctrl has just done exactly this");
    }

    #[test]
    fn what_was_not_ordered_is_left_out_and_the_ai_hears_why() {
        let mut stage = wants_none([says([press("Delete")]), says([done("Left it.")])]);
        stage.play("read it to me");
        assert_eq!(stage.person.questions, [""; 0]);
        assert_eq!(stage.inputs(), [""; 0]);
        contains(&stage.told_ai(1), "you did not ask for it");
    }

    /// The AI that does not listen does not go on for ever.
    #[test]
    fn the_person_hears_it_if_the_ai_insists() {
        let insists = || says([press("Delete")]);
        let mut stage = wants_none([insists(), insists()]);
        let report = stage.play("read it to me");
        let Outcome::Stuck(Trouble::Failed(why)) = report.outcome else {
            panic!("{report:?}");
        };
        contains(&why, "you did not ask for it");
        assert_eq!(stage.inputs(), [""; 0]);
    }

    #[test]
    fn nobody_is_asked_yes_or_no_by_the_ai_either() {
        let ask = Step::Ask("May I delete it?".into(), vec!["Yes".into(), "No".into()]);
        let mut stage = wants_none([
            says([step(ask)]),
            says([press("Delete")]),
            says([done("Gone.")]),
        ]);
        stage.play("delete it");
        assert_eq!(stage.person.questions, [""; 0]);
        assert_eq!(stage.inputs(), ["Press Delete in First"]);
        contains(&stage.told_ai(1), "was not shown");
    }

    #[test]
    fn what_only_the_person_knows_is_still_asked() {
        let ask = Step::Ask("Which light?".into(), Vec::new());
        let mut stage = wants_none([says([step(ask)]), says([press("Light"), done("On.")])]);
        stage.person.answers = ["The first".into()].into();
        stage.play("switch on the light");
        assert_eq!(stage.person.questions, ["Which light?"]);
    }

    /// "Keep going?" is a question as well. What a task may cost still ends it.
    #[test]
    fn a_long_task_goes_on_by_itself() {
        let mut stage = wants_none([]);
        stage.ai.otherwise = Some(Box::new(|_| says([press("Light")])));
        let report = stage.play("light");
        assert_eq!(report.outcome, Outcome::TooLong);
        assert_eq!(report.turns, 120);
    }

    /// Nobody can say whether it worked, so nobody may do it a second time by themselves.
    #[test]
    fn a_step_that_may_have_worked_is_not_repeated_and_nobody_is_asked() {
        let again = || says([press("Delete")]);
        let mut stage = wants_none([again(), again(), says([done("Gone.")])]);
        stage.world.borrow_mut().reports = vec![Trouble::Unclear];
        stage.play("delete it");
        assert_eq!(stage.person.questions, [""; 0]);
        assert_eq!(stage.inputs(), ["Press Delete in First"]);
    }
}
