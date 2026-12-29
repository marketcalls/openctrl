//! How a task ended, in words for the person, with the one button that helps.

use openctrl_core::ai::AiTrouble;
use openctrl_core::screen::{Place, Trouble};
use openctrl_core::task::{NOT_FILLED, Outcome};
use openctrl_core::{Fix, Part, Progress, Scene, Way};
use std::time::Duration;

/// Longer than this is a text and no title.
const LONGEST_TITLE: usize = 60;

/// `more` is what one more go may cost, such as "$1.00".
/// `about` is what on the screen an answer is about.
pub fn scene(outcome: Outcome, about: Option<Place>, progress: Progress, more: &str) -> Scene {
    let done = |text: &str| Scene::Done {
        progress,
        text: text.into(),
        undo: None,
    };
    match outcome {
        Outcome::Done(text) => match text.trim().trim_end_matches('.') {
            "" => done("Done"),
            text => done(text),
        },
        Outcome::Said(text) => answer(text.trim(), about),
        Outcome::Stopped
        | Outcome::Stuck(Trouble::Stopped)
        | Outcome::AiFailed(AiTrouble::Stopped) => done("Stopped"),
        Outcome::Refused => done("Nothing more was done"),
        Outcome::Stuck(trouble) => stuck(trouble).into(),
        Outcome::TooLong => problem(
            "This takes longer than usual",
            "Look at what is done so far. If it goes the right way, I can go on.",
            Some(("Keep going", Way::GoOn)),
        )
        .into(),
        Outcome::TooExpensive => problem(
            "This would cost more than you allowed",
            &format!("If you let me go on, it is {more} more at most."),
            Some(("Keep going", Way::GoOn)),
        )
        .into(),
        Outcome::AiFailed(trouble) => ai_failed(trouble).into(),
    }
}

pub fn answer(text: &str, about: Option<Place>) -> Scene {
    let (title, rest) = title(text).unwrap_or(("", text));
    Scene::Answer {
        title: title.into(),
        text: rest.into(),
        about,
    }
}

/// The first line or sentence, if it is short, and the rest.
fn title(text: &str) -> Option<(&str, &str)> {
    if text.is_empty() {
        return Some(("I have no answer", ""));
    }
    let end = |mark: &str| text.find(mark).map(|at| at + mark.len());
    let ends = [end("\n"), end(". "), end("? "), end("! ")];
    let first = ends.into_iter().flatten().min().unwrap_or(text.len());
    let (first, rest) = text.split_at(first);
    let first = first.trim().trim_end_matches('.');
    (first.chars().count() <= LONGEST_TITLE).then_some((first, rest.trim()))
}

fn stuck(trouble: Trouble) -> Problem {
    let text = match trouble {
        Trouble::NotPermitted(what) => {
            // Windows has nothing to switch on for this.
            let fix = (!cfg!(windows)).then_some(("Open the settings", Way::Settings(Part::Permissions)));
            return problem("The system does not let me do this yet", &what, fix);
        }
        Trouble::Unclear => "I did something, but I cannot tell for certain what came of it. Please have a look yourself.".into(),
        Trouble::NoAnswer => "The app did not answer in time.".into(),
        Trouble::Gone | Trouble::Several => "I could not find the right place in the window.".into(),
        Trouble::NotInMenu(_) => "I could not find the right item in the menus.".into(),
        Trouble::LostFocus(other) => format!("{other} came to the front, so I did not go on."),
        Trouble::Locked => "The computer is locked.".into(),
        Trouble::Failed(why) if why == NOT_FILLED => {
            "Something private was only on the screen, and I do not copy that. Please type it there yourself.".into()
        }
        Trouble::Failed(why) | Trouble::OutOfReach(why) => why,
        Trouble::Stopped | Trouble::Paused => String::new(),
    };
    problem("I got stuck", &text, None)
}

pub fn ai_failed(trouble: AiTrouble) -> Problem {
    let again = Some(("Try again", Way::GoOn));
    let settings = Some(("Open the settings", Way::Settings(Part::Ai)));
    match trouble {
        AiTrouble::NoInternet => problem(
            "There is no internet connection",
            "What is done so far stays done. I can go on from here.",
            again,
        ),
        AiTrouble::KeyMissing => problem(
            "The key for your AI is missing",
            "Enter it in the settings.",
            settings,
        ),
        AiTrouble::KeyRefused => problem(
            "Your AI service did not accept the key",
            "It may have been deleted or mistyped.",
            settings,
        ),
        AiTrouble::Limit(words) => {
            problem("Your AI service lets me ask nothing more", &words, again)
        }
        AiTrouble::BrokenReply => problem(
            "The reply of the AI broke off",
            "What is done so far stays done. I can go on from here.",
            again,
        ),
        AiTrouble::UselessReply(_) => problem(
            "The AI gave no answer that I can use",
            "What is done so far stays done. I can go on from here.",
            again,
        ),
        AiTrouble::Unreachable(words) => problem("Your AI service does not answer", &words, again),
        AiTrouble::Wait(time, words) => {
            let words = with_the_time(&words, time);
            problem("Your AI service needs a pause", &words, again)
        }
        AiTrouble::WrongChoice(words) => {
            problem("I cannot use the AI that you chose", &words, settings)
        }
        AiTrouble::TooLong(words) => {
            problem("Your AI cannot read so much at once", &words, settings)
        }
        AiTrouble::Other(words) => problem("Your AI service has a problem", &words, again),
        AiTrouble::Stopped => problem("Stopped", "", None),
    }
}

/// A shorter pause is over soon, and most services did not ask for it themselves.
const WORTH_NAMING: Duration = Duration::from_secs(20);

/// Whoever tries again too early only gets the same card once more.
fn with_the_time(words: &str, time: Duration) -> String {
    if time < WORTH_NAMING {
        return words.into();
    }
    let time = match time.as_secs() {
        seconds @ ..=90 => format!("{seconds} seconds"),
        seconds => format!("{} minutes", seconds.div_ceil(60)),
    };
    let point = if words.ends_with(['.', '!', '?']) {
        ""
    } else {
        "."
    };
    format!("{words}{point} It takes requests again in {time}.")
}

#[derive(Debug, PartialEq)]
pub struct Problem {
    title: String,
    text: String,
    fix: Option<Fix>,
}

impl Problem {
    /// For somebody who does not see the bar.
    pub fn words(&self) -> String {
        format!("{}. {}", self.title, self.text)
    }
}

impl From<Problem> for Scene {
    fn from(problem: Problem) -> Scene {
        Scene::Problem {
            title: problem.title,
            text: problem.text,
            fix: problem.fix,
        }
    }
}

pub fn problem(title: &str, text: &str, fix: Option<(&str, Way)>) -> Problem {
    Problem {
        title: title.into(),
        text: text.into(),
        fix: fix.map(|(label, way)| Fix {
            label: label.into(),
            way,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn end(outcome: Outcome) -> Scene {
        scene(outcome, None, Progress::default(), "$1.00")
    }

    #[test]
    fn an_answer_begins_with_what_matters() {
        for (said, title, text) in [
            (
                "Yes, until 4:30 pm. The call ends at 3:30, and the next thing is dinner.",
                "Yes, until 4:30 pm",
                "The call ends at 3:30, and the next thing is dinner.",
            ),
            (
                "Three unread messages\nOne is from Sam.",
                "Three unread messages",
                "One is from Sam.",
            ),
            ("42", "42", ""),
            ("Is it raining? No.", "Is it raining?", "No."),
            ("  ", "I have no answer", ""),
        ] {
            let found = end(Outcome::Said(said.into()));
            let expected = Scene::Answer {
                title: title.into(),
                text: text.into(),
                about: None,
            };
            assert_eq!(found, expected);
        }
        // A title of five lines would be no title.
        let long = "word ".repeat(40) + "end. And more.";
        let Scene::Answer { title, text, .. } = end(Outcome::Said(long.clone())) else {
            panic!("an answer")
        };
        assert_eq!((title.as_str(), text), ("", long));
    }

    #[test]
    fn what_was_done_or_not_is_said_plainly() {
        for (outcome, expected) in [
            (Outcome::Done("Sent to Sam.".into()), "Sent to Sam"),
            (Outcome::Done(String::new()), "Done"),
            (Outcome::Stopped, "Stopped"),
            (Outcome::Refused, "Nothing more was done"),
        ] {
            let Scene::Done { text, undo, .. } = end(outcome) else {
                panic!("{expected}")
            };
            assert_eq!((text.as_str(), undo), (expected, None));
        }
    }

    #[test]
    fn every_problem_has_the_button_that_helps() {
        let ai = Some(Way::Settings(Part::Ai));
        let go_on = Some(Way::GoOn);
        for (outcome, words, way) in [
            (Outcome::TooLong, "longer than usual", go_on),
            (Outcome::TooExpensive, "$1.00", go_on),
            (Outcome::AiFailed(AiTrouble::NoInternet), "internet", go_on),
            (Outcome::AiFailed(AiTrouble::KeyMissing), "key", ai),
            (Outcome::AiFailed(AiTrouble::KeyRefused), "key", ai),
            (
                Outcome::AiFailed(AiTrouble::Limit("No credit left.".into())),
                "No credit left.",
                go_on,
            ),
            (
                Outcome::AiFailed(AiTrouble::BrokenReply),
                "broke off",
                go_on,
            ),
            (
                Outcome::AiFailed(AiTrouble::UselessReply("Step 2 is not known.".into())),
                "no answer that I can use",
                go_on,
            ),
            (
                Outcome::AiFailed(AiTrouble::Other("Busy".into())),
                "Busy",
                go_on,
            ),
            (
                Outcome::AiFailed(AiTrouble::Unreachable("Is it running?".into())),
                "does not answer\nIs it running?",
                go_on,
            ),
            (
                Outcome::AiFailed(AiTrouble::Wait(Duration::from_secs(8), "Slow down.".into())),
                "pause\nSlow down.",
                go_on,
            ),
            // Trying again would bring the same card for ever.
            (
                Outcome::AiFailed(AiTrouble::WrongChoice(
                    "It does not know this model.".into(),
                )),
                "that you chose\nIt does not know this model.",
                ai,
            ),
            (
                Outcome::AiFailed(AiTrouble::TooLong("Another one may read more.".into())),
                "Another one may read more.",
                ai,
            ),
            (
                Outcome::Stuck(Trouble::NotPermitted("Accessibility".into())),
                "Accessibility",
                (!cfg!(windows)).then_some(Way::Settings(Part::Permissions)),
            ),
            (Outcome::Stuck(Trouble::NoAnswer), "did not answer", None),
            (
                Outcome::Stuck(Trouble::Failed("The disk is full.".into())),
                "The disk is full.",
                None,
            ),
            (Outcome::Stuck(Trouble::Unclear), "certain", None),
            (
                Outcome::Stuck(Trouble::Failed(NOT_FILLED.into())),
                "type it there yourself",
                None,
            ),
        ] {
            let name = format!("{outcome:?}");
            let Scene::Problem { title, text, fix } = end(outcome) else {
                panic!("{name}")
            };
            assert!(
                !title.is_empty() && !title.ends_with('.'),
                "{name}: {title}"
            );
            assert!(
                format!("{title}\n{text}").contains(words),
                "{name}: {title}\n{text}"
            );
            assert_eq!(fix.map(|fix| fix.way), way, "{name}");
        }
    }

    #[test]
    fn who_has_to_wait_longer_hears_how_long() {
        for (seconds, said, expected) in [
            (
                240,
                "Too many requests.",
                "Too many requests. It takes requests again in 4 minutes.",
            ),
            (
                61,
                "Too many requests",
                "Too many requests. It takes requests again in 61 seconds.",
            ),
            (
                100,
                "Slow down!",
                "Slow down! It takes requests again in 2 minutes.",
            ),
            // Nobody knows whether that is enough.
            (15, "Too many requests.", "Too many requests."),
        ] {
            let trouble = AiTrouble::Wait(Duration::from_secs(seconds), said.into());
            let Scene::Problem { text, .. } = end(Outcome::AiFailed(trouble)) else {
                panic!("{seconds}")
            };
            assert_eq!(text, expected);
        }
    }

    /// The task ended there. What the person sees must not sound as if it were still going on.
    #[test]
    fn stopping_by_the_person_is_no_problem() {
        for outcome in [
            Outcome::Stuck(Trouble::Stopped),
            Outcome::AiFailed(AiTrouble::Stopped),
        ] {
            assert!(matches!(end(outcome), Scene::Done { text, .. } if text == "Stopped"));
        }
    }
}
