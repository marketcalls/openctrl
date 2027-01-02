//! What it is sure of and still must not do: the same press twice, one of two that look the same, and what has become something else
//! while it thought.

use super::*;

fn player() -> Vec<Pane> {
    let things = vec![
        button("Play", Effect::Add("Plays Rain in June")),
        button("Next", Effect::Nothing),
    ];
    vec![pane(1, "Player", "Songs", things)]
}

/// The second one would end it, or begin it twice.
#[test]
fn what_the_ai_has_just_pressed_is_not_pressed_again() {
    let replies = [says([press("Play")]), says([done("It plays.")])];
    let mut stage = real(player(), replies);
    let says = [leaves_it_to_the_ai(1.0), sure("Play"), sure("Play")];
    with(&mut stage, Deciding::DecisionsFirst, says);
    let report = play(&mut stage, ("play my songs", None));
    assert_eq!(stage.inputs(), ["Press Play in Songs"]);
    assert_eq!(report.outcome, Outcome::Done("It plays.".into()));
}

/// Nobody knows which one it meant. That is the same if the AI cannot be asked.
#[test]
fn of_two_that_look_the_same_none_is_pressed() {
    in_each_way(|way, wants_no_questions| {
        let things = vec![
            button("Show", Effect::Add("The plan")),
            button("Show", Effect::Add("The bill")),
            button("Back", Effect::Nothing),
        ];
        let fails = || Says {
            end: Err(AiTrouble::KeyRefused),
            ..says([])
        };
        let mut stage = real(
            vec![pane(1, "Office", "Papers", things)],
            [fails(), fails()],
        );
        stage.person.wants_no_questions = wants_no_questions;
        with(&mut stage, way, [sure("Show"), sure("Show"), sure("Show")]);
        let report = play(&mut stage, ("show the plan", None));
        assert_eq!(stage.inputs(), [""; 0], "{way:?}");
        assert_eq!(report.outcome, Outcome::AiFailed(AiTrouble::KeyRefused));
        assert_eq!(report.decided.pressed, 0);
    });
}

/// A shop shows it a moment later, and then "Next" pays.
#[test]
fn a_total_that_comes_up_while_it_thinks_is_seen_before_the_press() {
    for way in WITH_DECISIONS {
        for comes_up in [false, true] {
            let things = vec![
                button("Next", Effect::Nothing),
                button("Back", Effect::Nothing),
            ];
            let replies = [
                says_nothing_in_time(),
                says([done("Hm.")]),
                says([done("Hm.")]),
            ];
            let mut stage = real(vec![pane(1, "Shop", "Basket", things)], replies);
            stage.world.borrow_mut().has_no_forms = true;
            if way != Deciding::Together {
                stage.ai.replies.borrow_mut().pop_front();
            }
            with(&mut stage, way, [sure("Next")]);
            if comes_up {
                // The first time openctrl only looks whether the rules can read the window.
                stage.after(1, Moment::Find, |world| {
                    let total = ["Total", "$48.00"].map(text);
                    world.front_mut().things.extend(total);
                });
            }
            let report = play(&mut stage, ("go on to the next one", None));
            let pressed = u32::from(!comes_up);
            assert_eq!(report.decided.pressed, pressed, "{way:?} {comes_up}");
            assert_eq!(stage.inputs().is_empty(), comes_up);
            assert_eq!(stage.person.questions, [""; 0]);
        }
    }
}

/// It says that nothing is left to do, and the page says something else. Only the AI reads that.
#[test]
fn nobody_hears_done_if_the_page_says_that_it_did_not_work() {
    for words in [
        "Sorry, something went wrong",
        "This video is not available",
        "Your session has expired",
        "The offer has ended",
        "Could not load the letters",
    ] {
        for way in WITH_DECISIONS {
            let things = vec![thing(Role::Tab, "Unread", Effect::Add(words))];
            let replies = [says_nothing_in_time(), says([done("It did not work.")])];
            let mut stage = real(vec![pane(1, "Letters", "Inbox", things)], replies);
            if way != Deciding::Together {
                stage.ai.replies.borrow_mut().pop_front();
            }
            with(
                &mut stage,
                way,
                [sure("Unread"), picks_no_control(Pick::Done, 1.0)],
            );
            let report = play(&mut stage, UNREAD[0]);
            assert_eq!(stage.inputs(), ["Press Unread in Inbox"]);
            assert_eq!(
                report.outcome,
                Outcome::Done("It did not work.".into()),
                "{way:?} {words}"
            );
        }
    }
}
