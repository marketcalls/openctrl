//! How a task ended, in words for the person, with the one button that helps.

use openctrl_core::ai::AiTrouble;
use openctrl_core::screen::{Place, Trouble};
use openctrl_core::task::{End, NOT_FILLED, Outcome, Report, SoFar};
use openctrl_core::{Fix, It, Part, Progress, Scene, Way};
use std::time::Duration;

/// Longer than this is a text and no title.
const LONGEST_TITLE: usize = 60;

/// As on a price tag.
pub fn dollars(amount: f64) -> String {
    format!("${amount:.2}")
}

/// `per_day` is the limit that the person has set, such as "$5.00".
/// `about` is what on the screen an answer is about.
pub fn scene(outcome: Outcome, about: Option<Place>, progress: Progress, per_day: &str) -> Scene {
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
        Outcome::TooExpensive => problem(
            "This would cost more than you allowed",
            &format!(
                "Your limit for a day is {per_day}. If you say \u{201c}go on\u{201d}, I do the rest and do not stop for it again."
            ),
            Some(("Keep going", Way::GoOn)),
        )
        .into(),
        Outcome::AiFailed(trouble) => ai_failed(trouble).into(),
    }
}

/// Of a task that an AI worked on, or one that was saved. Without `per_day`, it cannot go on.
pub fn card(report: &Report, progress: Progress, per_day: Option<&str>) -> Scene {
    let is_over = matches!(report.outcome, Outcome::Done(_) | Outcome::Said(_));
    let outcome = report.outcome.clone();
    let scene = scene(outcome, report.about, progress, per_day.unwrap_or_default());
    match is_over {
        true => scene,
        false => with_what_was_done(scene, &report.so_far, per_day.is_some()),
    }
}

pub fn answer(text: &str, about: Option<Place>) -> Scene {
    let (title, rest) = title(text).unwrap_or(("", text));
    Scene::Answer {
        title: title.into(),
        text: rest.into(),
        about,
        it: It::Answer,
    }
}

/// The words are openctrl's own, because no AI was asked.
pub fn hint(scene: Scene, end: &End) -> Scene {
    match scene {
        Scene::Answer {
            title, text, about, ..
        } => Scene::Answer {
            title,
            text,
            about,
            it: match end.is_about_a_window() {
                true => It::Window,
                false => It::Hint,
            },
        },
        scene => scene,
    }
}

/// For a task that ended before its time. The card takes the place of the steps, and nobody should have to look in every chat.
fn with_what_was_done(scene: Scene, so_far: &SoFar, goes_on: bool) -> Scene {
    let sent = what_was_sent(so_far);
    match scene {
        Scene::Done {
            progress,
            text,
            undo,
        } => {
            let sent = sent.map(|sent| format!(". {sent}")).unwrap_or_default();
            Scene::Done {
                progress,
                text: text + &sent,
                undo,
            }
        }
        Scene::Problem { title, text, fix } => {
            let sent = sent.map(|sent| format!("{sent}."));
            let steps = last_steps(so_far).filter(|_| goes_on);
            let done: Vec<_> = sent.into_iter().chain(steps).collect();
            let done = Some(done.join("\n")).filter(|done| !done.is_empty());
            let tried = what_was_tried(so_far).filter(|_| !goes_on);
            let parts: Vec<_> = done.into_iter().chain([text]).chain(tried).collect();
            let text = parts.join("\n\n");
            Scene::Problem { title, text, fix }
        }
        scene => scene,
    }
}

/// They asked for more in the meantime, and it would have happened in the wrong place.
pub fn with_what_waits(scene: Scene, words: &[String]) -> Scene {
    let quoted: Vec<_> = words.iter().map(|it| format!("“{}”", it.trim())).collect();
    let (all, them) = match &quoted[..] {
        [] => return scene,
        [one] => (one.clone(), "it"),
        [first @ .., last] => (format!("{} and {last}", first.join(", ")), "them"),
    };
    let left = format!("I have not done {all} yet. Say {them} once more.");
    let with = |text: String| format!("{text}\n\n{left}").trim_start().into();
    match scene {
        Scene::Done {
            progress,
            text,
            undo,
        } => Scene::Done {
            progress,
            text: format!("{text}. {left}"),
            undo,
        },
        Scene::Answer {
            title,
            text,
            about,
            it,
        } => Scene::Answer {
            title,
            text: with(text),
            about,
            it,
        },
        Scene::Problem { title, text, fix } => Scene::Problem {
            title,
            text: with(text),
            fix,
        },
        scene => scene,
    }
}

/// What the person has to hear besides. `news` is asked with whether there is room for it. A problem has none: with two at once, nobody
/// knows which one is theirs.
pub fn with_news(scene: Scene, news: impl FnOnce(bool) -> Option<String>) -> Scene {
    let has_room = matches!(scene, Scene::Done { .. } | Scene::Answer { .. });
    let Some(news) = news(has_room) else {
        return scene;
    };
    let with = |text: String| format!("{text}\n\n{news}").trim_start().into();
    match scene {
        // With a text, it stays until somebody has read it.
        Scene::Done { text, .. } => Scene::Answer {
            title: text,
            text: news,
            about: None,
            it: It::Hint,
        },
        Scene::Answer {
            title,
            text,
            about,
            it,
        } => Scene::Answer {
            title,
            text: with(text),
            about,
            it,
        },
        scene => scene,
    }
}

fn what_was_sent(so_far: &SoFar) -> Option<String> {
    let messages = so_far.for_good.iter().filter(|it| it.is_message);
    let (sent, perhaps): (Vec<_>, Vec<_>) = messages.partition(|it| it.is_certain);
    let messages = |count: usize| match count {
        1 => "1 message".into(),
        count => format!("{count} messages"),
    };
    let were = |count| if count == 1 { "was" } else { "were" };
    match (sent.len(), perhaps.len()) {
        (0, 0) => None,
        (0, perhaps) => Some(format!("{} may have been sent", messages(perhaps))),
        (sent, 0) => Some(format!("{} {} sent", messages(sent), were(sent))),
        (sent, perhaps) => Some(format!(
            "{} {} sent, and {perhaps} more may have been",
            messages(sent),
            were(sent)
        )),
    }
}

/// Their names and no number, because a file that gets a new name takes several of them.
fn last_steps(so_far: &SoFar) -> Option<String> {
    let did = &so_far.did;
    let last = did[did.len().saturating_sub(3)..].join(", ");
    match did.len() {
        0 => None,
        1 => Some(format!("The last step was: {last}.")),
        _ => Some(format!("The last steps were: {last}.")),
    }
}

/// So that somebody who cannot see the screen knows which ways are left.
fn what_was_tried(so_far: &SoFar) -> Option<String> {
    let tried = so_far.tried.join(", ");
    (!tried.is_empty()).then(|| format!("I tried this: {tried}."))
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
            return problem("The system does not let me do this yet", &permission(what), fix);
        }
        Trouble::Unclear => "I did something, but I cannot tell for certain what came of it. Please have a look yourself.".into(),
        Trouble::NoAnswer => "The app did not answer in time.".into(),
        Trouble::Slow => "The app answers very slowly at the moment, so I did not go on. Please try again.".into(),
        Trouble::Gone | Trouble::Several => "I could not find the right place in the window.".into(),
        Trouble::NotInMenu(_) => "I could not find the right item in the menus.".into(),
        Trouble::LostFocus(other) => format!("{other} came to the front, so I did not go on."),
        Trouble::Held => "A key or a button of the mouse was held down, so I did not go on.".into(),
        Trouble::Locked => "The computer is locked.".into(),
        Trouble::Failed(why) if why == NOT_FILLED => {
            "Something private was only on the screen, and I do not copy that. Say \u{201c}click\u{201d} and the name of the field, \
             and then \u{201c}type\u{201d} and the value."
                .into()
        }
        Trouble::Failed(why) | Trouble::OutOfReach(why) => why,
        Trouble::Stopped | Trouble::Paused => String::new(),
    };
    problem("I got stuck", &text, None)
}

/// Only what happened and what the person can do, for somebody who has their own title for it.
pub fn in_words(trouble: Trouble) -> String {
    stuck(trouble).text
}

/// As the settings of openctrl call them.
pub const SEE_THE_SCREEN: &str = "See the screen";
pub const CONTROL_APPS: &str = "Control other apps";

/// The settings of openctrl have words of their own for what a Mac asks about, and a person needs both.
fn permission(what: String) -> String {
    let (own, system) = match what.as_str() {
        // Since macOS 15 it has the longer name.
        "Screen Recording" => (
            SEE_THE_SCREEN,
            "Screen Recording or Screen & System Audio Recording",
        ),
        "Accessibility" => (CONTROL_APPS, "Accessibility"),
        _ => return what,
    };
    format!(
        "I need the permission \u{201c}{own}\u{201d}. Your Mac calls it {system}, under Privacy & Security."
    )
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
        AiTrouble::Endless => problem(
            "Your AI came to no end",
            "It thought for a very long time and sent no step. Another model may help. What is done so far stays done.",
            settings,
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
    use openctrl_core::task::ForGood;

    /// It is told once, so a scene that has no room for it must not take it. Of two troubles at once, nobody knows which one is theirs.
    #[test]
    fn news_wait_for_a_scene_that_has_room_for_them() {
        let news = |has_room: bool| has_room.then(|| "The credit is used up.".to_string());
        let numbers = Scene::Numbers(vec![]);
        assert_eq!(with_news(numbers.clone(), news), numbers);
        let stuck: Scene = problem("I got stuck", "It is gone.", None).into();
        assert_eq!(with_news(stuck.clone(), news), stuck);
        let Scene::Answer { title, text, .. } = with_news(answer("Ready.", None), news) else {
            panic!("another scene")
        };
        assert_eq!((&*title, &*text), ("Ready", "The credit is used up."));
        let same = answer("Ready.", None);
        assert_eq!(with_news(same.clone(), |_| None), same);
    }

    /// Such as the invitation to a whole list, when the person says "stop".
    #[test]
    fn whatever_ends_names_what_waits() {
        let texts = |scene: Scene, words: &[&str]| {
            let words: Vec<_> = words.iter().map(|it| it.to_string()).collect();
            match with_what_waits(scene, &words) {
                Scene::Answer { text, .. }
                | Scene::Problem { text, .. }
                | Scene::Done { text, .. } => text,
                other => panic!("{other:?}"),
            }
        };
        let problem = |text: &str| Scene::from(super::problem("I got stuck", text, None));
        assert_eq!(texts(problem("Why"), &[]), "Why");
        let one = "I have not done “open notes” yet. Say it once more.";
        assert_eq!(texts(problem(""), &["open notes"]), one);
        assert_eq!(
            texts(problem("Why"), &["open notes"]),
            format!("Why\n\n{one}")
        );
        let done = Scene::Done {
            progress: Progress::default(),
            text: "Stopped".into(),
            undo: None,
        };
        let three = "Stopped. I have not done “a”, “b” and “c” yet. Say them once more.";
        assert_eq!(texts(done, &["a", "b ", "c"]), three);
    }

    #[test]
    fn a_task_that_ended_early_says_what_was_done() {
        let step = |step: &str, is_message, is_certain| ForGood {
            step: step.into(),
            about: "Kim".into(),
            is_message,
            is_certain,
        };
        let sent = || step("Pressing Send", true, true);
        let perhaps = || step("Pressing Send", true, false);
        let gone = || step("Pressing Delete", false, true);
        let did = |names: &[&str]| names.iter().map(|it| it.to_string()).collect();
        let ends = |outcome: Outcome, for_good: Vec<ForGood>, goes_on| {
            let scene = scene(outcome, None, Progress::default(), "$5.00");
            let names = [
                "Opening Mail",
                "Filling in To",
                "Filling in Text",
                "Pressing Send",
            ];
            let so_far = SoFar {
                did: did(&names),
                for_good,
                ..SoFar::default()
            };
            match with_what_was_done(scene, &so_far, goes_on) {
                Scene::Done { text, .. } | Scene::Problem { text, .. } => text,
                scene => panic!("{scene:?}"),
            }
        };
        for (for_good, text) in [
            (vec![], "Stopped"),
            (vec![gone()], "Stopped"),
            (vec![sent()], "Stopped. 1 message was sent"),
            (
                vec![sent(), gone(), sent()],
                "Stopped. 2 messages were sent",
            ),
            (vec![perhaps()], "Stopped. 1 message may have been sent"),
            (
                vec![sent(), sent(), perhaps()],
                "Stopped. 2 messages were sent, and 1 more may have been",
            ),
        ] {
            assert_eq!(ends(Outcome::Stopped, for_good, false), text);
        }
        let stuck = || Outcome::Stuck(Trouble::NoAnswer);
        let plain = "The app did not answer in time.";
        assert_eq!(ends(stuck(), vec![], false), plain);
        let text = ends(stuck(), vec![sent()], false);
        assert_eq!(text, format!("1 message was sent.\n\n{plain}"));

        // Whoever decides whether it goes on wants to know where it is.
        let last = "The last steps were: Filling in To, Filling in Text, Pressing Send.";
        let text = ends(Outcome::TooExpensive, vec![sent(), sent()], true);
        assert!(
            text.starts_with(&format!("2 messages were sent.\n{last}\n\n")),
            "{text}"
        );
        assert!(text.contains("say \u{201c}go on\u{201d}"), "{text}");
        let text = ends(Outcome::TooExpensive, vec![], true);
        assert!(text.starts_with(&format!("{last}\n\n")), "{text}");
        assert!(text.contains("say \u{201c}go on\u{201d}"), "{text}");
        assert!(text.contains("$5.00"), "{text}");
        let lost = Outcome::AiFailed(AiTrouble::NoInternet);
        let text = ends(lost, vec![], true);
        assert!(text.starts_with(last), "{text}");

        let none = SoFar::default();
        let card = || scene(Outcome::TooExpensive, None, Progress::default(), "$5.00");
        assert_eq!(with_what_was_done(card(), &none, true), card());
        let one = SoFar {
            did: did(&["Opening Mail"]),
            ..SoFar::default()
        };
        let Scene::Problem { text, .. } = with_what_was_done(card(), &one, true) else {
            panic!("no problem")
        };
        assert!(
            text.starts_with("The last step was: Opening Mail.\n\n"),
            "{text}"
        );
    }

    fn end(outcome: Outcome) -> Scene {
        scene(outcome, None, Progress::default(), "$5.00")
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
                it: It::Answer,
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

    /// Somebody who has to find another way themselves wants to know which ones are left.
    #[test]
    fn whoever_got_stuck_says_what_it_tried() {
        let text = |tried: &[&str]| {
            let so_far = SoFar {
                tried: tried.iter().map(|it| it.to_string()).collect(),
                ..SoFar::default()
            };
            let stuck = Outcome::Stuck(Trouble::NoAnswer);
            let scene = scene(stuck, None, Progress::default(), "");
            match with_what_was_done(scene, &so_far, false) {
                Scene::Problem { text, .. } => text,
                scene => panic!("{scene:?}"),
            }
        };
        let why = "The app did not answer in time.";
        assert_eq!(text(&[]), why);
        let tried = text(&["Pressing Save", "Opening File > Save"]);
        let ways = "I tried this: Pressing Save, Opening File > Save.";
        assert_eq!(tried, format!("{why}\n\n{ways}"));
    }

    #[test]
    fn every_problem_has_the_button_that_helps() {
        let ai = Some(Way::Settings(Part::Ai));
        let go_on = Some(Way::GoOn);
        for (outcome, words, way) in [
            (Outcome::TooExpensive, "$5.00", go_on),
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
            (
                Outcome::AiFailed(AiTrouble::Endless),
                "Another model may help",
                ai,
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
                Outcome::Stuck(Trouble::NotPermitted("Screen Recording".into())),
                "the permission “See the screen”. Your Mac calls it Screen Recording",
                (!cfg!(windows)).then_some(Way::Settings(Part::Permissions)),
            ),
            (
                Outcome::Stuck(Trouble::NotPermitted(
                    "The app runs as administrator.".into(),
                )),
                "The app runs as administrator.",
                (!cfg!(windows)).then_some(Way::Settings(Part::Permissions)),
            ),
            (
                Outcome::Stuck(Trouble::NotPermitted("Accessibility".into())),
                "“Control other apps”. Your Mac calls it Accessibility",
                (!cfg!(windows)).then_some(Way::Settings(Part::Permissions)),
            ),
            (Outcome::Stuck(Trouble::NoAnswer), "did not answer", None),
            (Outcome::Stuck(Trouble::Slow), "slowly", None),
            (
                Outcome::Stuck(Trouble::Failed("The disk is full.".into())),
                "The disk is full.",
                None,
            ),
            (Outcome::Stuck(Trouble::Unclear), "certain", None),
            (
                Outcome::Stuck(Trouble::Failed(NOT_FILLED.into())),
                "and then “type” and the value",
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
