//! Whole tasks in a terminal, with the real rules: a command, and a coding agent that works there.

use super::Outcome;
use super::fake::*;
use super::real::real;
use super::stage::Stage;
use crate::action::{Action, Keys};
use crate::ai::{Step, Until};
use crate::safety::{ForAgent, Rules};
use crate::screen::Role;
use std::time::Duration;

const SHELL: &str = "shell";

fn terminal(written: &str) -> Pane {
    let mut shell = thing(Role::TextArea, SHELL, Effect::Nothing);
    shell.control.value = Some(written.into());
    shell.control.focused = true;
    let mut pane = pane(2, "Terminal", "Sam", vec![shell]);
    pane.window.app.id = "com.apple.Terminal".into();
    pane
}

fn enters(line: &'static str) -> [Cue; 3] {
    let enter = Keys {
        key: "return".into(),
        ..Keys::default()
    };
    [
        types(SHELL, line),
        on(SHELL, move |id| Action::Key(id, enter.clone())),
        step(Step::Watch(Until::default(), Duration::from_secs(1800))),
    ]
}

fn stands_there(stage: &Stage, after: u32, text: impl Into<String>) {
    let text = text.into();
    stage.after(after, Moment::Wait, move |w| {
        w.thing(SHELL).control.value = Some(text);
    });
}

fn at_once<const N: usize>(written: &str, replies: [Says; N]) -> Stage {
    let mut stage = real(vec![terminal(written)], replies);
    stage.person.wants_no_questions = true;
    stage
}

fn typed(stage: &Stage) -> usize {
    let inputs = stage.inputs();
    inputs.iter().filter(|it| it.contains("Type")).count()
}

#[test]
fn a_coding_agent_in_a_terminal_is_asked_and_its_answer_told() {
    const READY: &str =
        "> Check pull request 12 and tell me if CI is green\nAll 14 checks passed.\n> ";
    let mut stage = at_once(
        "% ",
        [
            says(enters("claude")),
            says(enters("Check pull request 12 and tell me if CI is green")),
            says([done("CI is green: all 14 checks passed.")]),
        ],
    );
    stands_there(&stage, 2, "Welcome\n> ");
    // It counts the seconds, which is how anybody sees that it still works.
    for at in 12..60 {
        let works = format!("> Check pull request 12\n* Looking ({at} s)");
        stands_there(&stage, at, works);
    }
    stands_there(&stage, 60, READY);
    let report = stage.play("check pull request 12 and tell me if CI is green");
    let answer = "CI is green: all 14 checks passed.";
    assert_eq!(report.outcome, Outcome::Done(answer.into()));
    assert_eq!(stage.requests(), 3);
    assert_eq!(typed(&stage), 2);
    let told = stage.told_ai(2);
    assert!(told.contains("\n\"All 14 checks passed.\"\n"), "{told}");
    assert_eq!(stage.person.questions, [""; 0]);
}

#[test]
fn what_an_agent_wants_to_do_beyond_the_request_is_not_allowed_in_the_name_of_the_person() {
    const ASKS: &str = "git push --force\nDo you want to proceed?\n> 1. Yes\n  2. No";
    let mut stage = at_once(ASKS, [says(enters("1")), says([done("It wants to push.")])]);
    stage.play("check pull request 12 and tell me if CI is green");
    assert_eq!(typed(&stage), 0, "{:?}", stage.inputs());
    let mut stage = at_once(ASKS, [says(enters("1")), says([done("Pushed.")])]);
    stage.play("push it with force");
    assert_eq!(typed(&stage), 1);
}

#[test]
fn a_coding_agent_that_controls_openctrl_types_into_no_terminal() {
    let mut stage = at_once("% ", [says(enters("ls")), says([done("No.")])]);
    stage.world.borrow_mut().rules = Some(Rules {
        agent: Some(ForAgent::default()),
        ..Rules::default()
    });
    stage.play("list the files in the terminal");
    assert_eq!(typed(&stage), 0);
}
