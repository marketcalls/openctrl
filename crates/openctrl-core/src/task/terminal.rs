//! Whole tasks in a terminal, with the real rules: a command, and a coding agent that works there.

use super::Outcome;
use super::fake::*;
use super::real::real;
use super::stage::Stage;
use crate::action::{Action, Keys};
use crate::ai::{Step, Until};
use crate::safety::{ForAgent, Rules};
use crate::screen::{Role, Trouble};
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

/// Somebody who says the whole line has ordered it. That is what the question is about, and not the answer to it.
#[test]
fn safe_mode_asks_once_about_a_line_that_somebody_says_word_for_word() {
    const MAIL: &str = "echo hi | mail -s Hello mara@localhost";
    for (words, line) in [
        (
            "Run echo hi | mail -s Hello mara@localhost in the terminal",
            MAIL,
        ),
        ("Mail hi to Mara from the terminal", MAIL),
        (
            "Run chmod 777 notes.txt in the terminal",
            "chmod 777 notes.txt",
        ),
        (
            "Open https://www.example.com/logout in the terminal",
            "open https://www.example.com/logout",
        ),
    ] {
        for (yes, count) in [(true, 1), (false, 0)] {
            let mut stage = at_once("% ", [says(enters(line)), says([done("Done.")])]);
            stage.person.wants_no_questions = false;
            stage.person.yes = [yes].into();
            stage.play(words);
            let asked = &stage.person.questions;
            assert!(
                matches!(&asked[..], [one] if one.starts_with("Run this?")),
                "{words}: {asked:?}"
            );
            assert_eq!(typed(&stage), count, "{words}: {:?}", stage.inputs());
        }
        // The pretend computer wants a verb for a mail, and the line has none.
        if words.contains("echo hi") {
            continue;
        }
        let mut stage = at_once("% ", [says(enters(line)), says([done("Done.")])]);
        stage.play(words);
        assert_eq!(stage.person.questions, [""; 0], "{words}");
        assert_eq!(typed(&stage), 1, "{words}: {:?}", stage.inputs());
    }
}

/// What only safe mode asks about is a step like any other in YOLO mode, also if the app does not answer.
#[test]
fn yolo_mode_makes_nothing_of_a_line_that_only_safe_mode_asks_about() {
    let told = |line: &'static str| {
        let replies = [says(enters(line)), says([done("Done.")])];
        let mut stage = at_once("% ", replies);
        stage.world.borrow_mut().reports = vec![Trouble::NoAnswer];
        stage.play("tidy up in the terminal");
        assert_eq!(stage.person.questions, [""; 0]);
        let told = stage.told_ai(1).replace(line, "the line");
        (told, stage.inputs().len())
    };
    let usual = told("make build");
    assert_eq!(told("make deploy"), usual);
    assert_eq!(told("chmod 777 notes.txt"), usual);
}
