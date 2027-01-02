//! What the person asked for a moment ago, so that the next words can go on from there: "18 - 23", and then "add 11 to that".

use super::drafts::is_text;
use super::page::{lines, passage, quote};
use super::{Outcome, Report, SoFar, words};
use crate::Wish;
use crate::privacy::Masker;
use crate::safety::{Painted, wanted_to_hear_one};
use crate::scene::{Progress, State};
use crate::screen::shortened;
use crate::touch::{HOW_TO_ANSWER, IF_THIS_WINDOW};
use std::time::Duration;

/// A command that is over.
#[derive(Clone, PartialEq, Eq)]
pub struct Earlier {
    pub wish: Wish,
    pub end: End,
    /// How long that has been over.
    pub ago: Duration,
}

/// After a longer time, only the person's own words and openctrl's own answers stay. Somebody else's text would go on making the
/// rules stricter, for something that nobody thinks of any more.
const FRESH: Duration = Duration::from_secs(5 * 60);
const MOST_FRESH: usize = 3;

/// Without what is too old to count in full. The newest is the last.
pub(super) fn remembered(mut earlier: Vec<Earlier>) -> Vec<Earlier> {
    let old = earlier.len().saturating_sub(MOST_FRESH);
    for (at, earlier) in earlier.iter_mut().enumerate() {
        if at >= old && earlier.ago < FRESH {
            continue;
        }
        let (End::Done(words) | End::Answered(words) | End::NotDone(words)) = &mut earlier.end;
        if !words.read_in.is_empty() {
            *words = Words {
                for_good: std::mem::take(&mut words.for_good),
                ..Words::default()
            };
        }
        words.painted.clear();
        words.did.clear();
        words.was.clear();
    }
    earlier
}

impl Earlier {
    pub(super) fn painted(&self) -> &[Painted] {
        &self.end.words().painted
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum End {
    /// With what the person was told.
    Done(Words),
    Answered(Words),
    /// Stopped, or it did not work. With what was done until then.
    NotDone(Words),
}

/// What the person was told, and where text from somebody else was read before that, as `Told::read_in` has it. A website could
/// have written what the AI says then.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Words {
    pub text: String,
    pub read_in: Vec<String>,
    /// Where the person let openctrl draw, play or click, as `Report` has it. What comes next may well go on there.
    pub painted: Vec<Painted>,
    /// The steps, if they are not the text already. "Which ones did you delete?"
    pub did: Vec<String>,
    /// Those of them that nobody can take back, such as who got a message. They stay known as long as the command itself.
    pub for_good: Vec<String>,
    /// As `SoFar` has it.
    pub was: Vec<String>,
}

impl<T: Into<String>> From<T> for Words {
    fn from(text: T) -> Words {
        Words {
            text: text.into(),
            ..Words::default()
        }
    }
}

impl From<&Report> for End {
    fn from(report: &Report) -> End {
        let mut did = steps_of(&report.so_far);
        let for_good = &report.so_far.for_good;
        let for_good: Vec<_> = for_good.iter().map(ToString::to_string).collect();
        let words = |text: &str, did: Vec<String>| Words {
            text: text.into(),
            read_in: report.read_in.clone(),
            painted: report.painted.clone(),
            did,
            for_good: cut_to(&for_good, FOR_GOOD),
            was: cut_to(&report.so_far.was, WAS),
        };
        let for_later = report.for_later.as_ref();
        match &report.outcome {
            Outcome::Done(text) => End::Done(words(for_later.unwrap_or(text), did)),
            Outcome::Said(text) => End::Answered(words(for_later.unwrap_or(text), did)),
            _ => {
                did.extend(for_later.or(report.so_far.found_out.as_ref()).cloned());
                End::NotDone(words(&did.join("\n"), Vec::new()))
            }
        }
    }
}

impl End {
    /// Nothing of it was done.
    pub fn nothing() -> End {
        End::NotDone(Words::default())
    }

    /// As far as the bar has shown it. Of a step that was under way, nobody knows whether it ran.
    pub fn so_far(progress: &Progress) -> End {
        let did = progress.steps.iter().filter_map(|step| match step.state {
            State::Done(_) => Some(step.text.clone()),
            State::Now => Some(format!(
                "{} (nobody knows, it may have been done)",
                step.text
            )),
            State::Next | State::Failed => None,
        });
        let did: Vec<_> = did.collect();
        if did.is_empty() {
            return End::nothing();
        }
        End::NotDone(Words {
            text: last_of(&did, STEPS).join("\n"),
            read_in: vec![String::new()], // it may have been anywhere
            ..Words::default()
        })
    }

    pub fn text(&self) -> &str {
        &self.words().text
    }

    /// Only an answer, or it did not even begin.
    pub fn did_nothing(&self) -> bool {
        match self {
            End::Done(_) => false,
            End::Answered(words) => words.did.is_empty(),
            End::NotDone(words) => words.text.is_empty(),
        }
    }

    fn words(&self) -> &Words {
        let (End::Done(words) | End::Answered(words) | End::NotDone(words)) = self;
        words
    }

    /// Whether the last words were a question to the person.
    pub fn asks(&self) -> bool {
        !matches!(self, End::NotDone(_)) && words::asks(&self.words().text)
    }

    /// Whether they were told that an app asks something, and how to answer it.
    pub fn app_asks(&self) -> bool {
        matches!(self, End::Answered(words) if words.text.ends_with(HOW_TO_ANSWER))
    }

    /// Whether they were told of a window that came up. Then "close it" is about that one.
    pub fn is_about_a_window(&self) -> bool {
        let came_up = matches!(self, End::Answered(words) if words.text.ends_with(IF_THIS_WINDOW));
        came_up || self.app_asks()
    }

    /// Where the AI may have got its words from.
    pub(super) fn read_in(&self) -> &[String] {
        &self.words().read_in
    }

    /// The names of the steps are from the screen, too.
    fn is_from_the_screen(&self) -> bool {
        let words = self.words();
        let is_foreign = matches!(self, End::NotDone(_)) || !words.read_in.is_empty();
        is_foreign && !words.text.trim().is_empty()
    }
}

/// More would only cost time and money.
const LONGEST: usize = 400;
/// Except of the last long answer. The person has read it, and "put that into my notes" means all of it.
const LAST_ANSWER: usize = 4_000;
const STEPS: usize = 1_000;
const WAS: usize = 2_000;
/// Of those that nobody can take back, because one of them missing is a message that somebody gets twice.
const FOR_GOOD: usize = 4_000;

/// Which answer that is.
fn last_answer(earlier: &[Earlier]) -> Option<usize> {
    earlier.iter().rposition(|earlier| match &earlier.end {
        End::Done(words) | End::Answered(words) => words.text.chars().nth(LONGEST).is_some(),
        End::NotDone(_) => false,
    })
}

/// Behind an answer that is too long even for that.
fn cut(text: &str) -> &'static str {
    match text.chars().nth(LAST_ANSWER) {
        Some(_) => "\n(cut here, the person saw more)",
        None => "",
    }
}

/// First who got something or what is gone, and then the other steps.
fn steps_of(so_far: &SoFar) -> Vec<String> {
    let for_good = &so_far.for_good;
    let is_known = |step: &&String| for_good.iter().any(|it| it.step == **step);
    let others: Vec<_> = so_far
        .did
        .iter()
        .filter(|step| !is_known(step))
        .cloned()
        .collect();
    let for_good: Vec<_> = for_good.iter().map(ToString::to_string).collect();
    [cut_to(&for_good, FOR_GOOD), cut_to(&others, STEPS)].concat()
}

/// Whether the last text that they got stood only in an answer, and no app has it.
pub(super) fn was_only_told(earlier: &[Earlier]) -> bool {
    for Earlier { wish, end, .. } in earlier.iter().rev() {
        let words = end.words();
        let has_typed = match end {
            // Its steps are the text.
            End::NotDone(_) => words.text.lines().any(words::has_typed),
            _ => words.did.iter().any(|it| words::has_typed(it)),
        };
        // A joke is short.
        let is_told = || end.did_nothing() && wanted_to_hear_one(wish);
        match end {
            _ if has_typed => return false,
            End::NotDone(_) => {}
            _ if is_text(&words.text) || is_told() => return true,
            _ => {}
        }
    }
    false
}

/// The last ones, and how many are missing before them.
fn cut_to(steps: &[String], most: usize) -> Vec<String> {
    let last = last_of(steps, most);
    let cut = match steps.len() - last.len() {
        0 => None,
        cut => Some(format!("({cut} earlier steps are left out here)")),
    };
    cut.into_iter().chain(last.iter().cloned()).collect()
}

/// So many steps as fit. The last ones matter: whoever goes on must know that the message was sent.
fn last_of(steps: &[String], most: usize) -> &[String] {
    let mut letters = 0;
    let fits = steps.iter().rev().take_while(|step| {
        letters += step.chars().count() + 1;
        letters <= most
    });
    &steps[steps.len() - fits.count()..]
}

/// The request, with the earlier ones before it. For the AI only: what a rule asks of the person's words has to be in the new
/// ones. What may be somebody else's text is missing here, because here it would look like part of the request.
pub(super) fn with(earlier: &[Earlier], now: String) -> String {
    if earlier.is_empty() {
        return now;
    }
    let mut text = String::from(
        "What I asked for before, and what came of it. All of that is over, so do none of it again. It only tells you what I \
         mean now, and most often that is about the last ones.\n",
    );
    let last_answer = last_answer(earlier);
    for (at, Earlier { wish, end, ago }) in earlier.iter().enumerate() {
        let own = |words: &Words| words.read_in.is_empty() && !words.text.trim().is_empty();
        let came_of_it = match end {
            End::Done(words) | End::Answered(words) if own(words) && Some(at) == last_answer => {
                let text = &words.text;
                format!("your answer was\n{}{}", lines(text, LAST_ANSWER), cut(text))
            }
            End::Done(words) if own(words) => format!("done, {}", quoted(&words.text)),
            End::Done(_) => "done".into(),
            End::Answered(words) if own(words) => {
                format!("your answer was {}", quoted(&words.text))
            }
            End::Answered(_) => "you answered it".into(),
            End::NotDone(words) if end.is_from_the_screen() || !words.for_good.is_empty() => {
                "not finished, and further down is what was done of it".into()
            }
            End::NotDone(_) => "not finished".into(),
        };
        let english = wish.english.as_deref();
        let english = english.map(|it| format!(" (in English: {})", quoted(it)));
        let from = wish.translated_from.as_ref();
        let english = english.or_else(|| from.map(|it| format!(" (translated from {it})")));
        let english = english.unwrap_or_default();
        let ago = match ago.as_secs() / 60 {
            0 => String::new(),
            1 => " (a minute ago)".into(),
            minutes => format!(" ({minutes} minutes ago)"),
        };
        text += &format!("- {}{english}{ago}: {came_of_it}\n", quoted(&wish.words));
    }
    let last = earlier.last().map(|earlier| &earlier.end);
    text += match last {
        Some(End::NotDone(_)) => GOES_ON,
        Some(end) if end.asks() => ANSWERS,
        _ => "",
    };
    format!("{text}\nWhat I want now: {now}")
}

const GOES_ON: &str = "If what I want now is to go on with the last one, do what is left of it.\n";
const ANSWERS: &str = "You asked me something at the end. If what I say now answers that, go on with what I had asked for.\n";

/// What is missing there, marked like everything from the screen.
pub(super) fn from_the_screen(earlier: &[Earlier], masker: &mut Masker) -> Option<String> {
    let mut text = String::new();
    let last_answer = last_answer(earlier);
    let last_steps = earlier
        .iter()
        .rposition(|it| !it.end.words().did.is_empty());
    for (at, Earlier { wish, end, .. }) in earlier.iter().enumerate() {
        let words = end.words();
        let mut add = |what: &str, words: &str, longest, cut| {
            let wish = quote(&wish.words, LONGEST, masker);
            let words = passage(words, longest, masker);
            text += &format!("\n{wish}{what}\n{words}{cut}");
        };
        if end.is_from_the_screen() {
            let (what, longest, cut) = match end {
                End::NotDone(_) => {
                    let longest = FOR_GOOD + STEPS + LONGEST;
                    (" (this was done before it ended)", longest, "")
                }
                _ if Some(at) == last_answer => ("", LAST_ANSWER, cut(&words.text)),
                _ => ("", LONGEST, ""),
            };
            add(what, &words.text, longest, cut);
        }
        if Some(at) == last_steps {
            let steps = words.did.join("\n");
            add(" (these steps were done)", &steps, FOR_GOOD + STEPS, "");
        }
        if !words.was.is_empty() {
            let was = words.was.join("\n");
            add(" (this stood there before)", &was, WAS + LONGEST, "");
        }
        let is_told =
            Some(at) == last_steps || matches!(end, End::NotDone(_)) && end.is_from_the_screen();
        if !is_told && !words.for_good.is_empty() {
            let steps = words.for_good.join("\n");
            add(
                " (this was done and stays done)",
                &steps,
                FOR_GOOD + LONGEST,
                "",
            );
        }
    }
    let head =
        "What you told the person at the end of what they asked for before, or did for them:";
    (!text.is_empty()).then(|| format!("{head}{text}"))
}

/// On one line, and nothing in it ends the quote.
fn quoted(text: &str) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    let line = words.join(" ").replace('"', "'");
    format!("\"{}\"", shortened(&line, LONGEST + 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::Usage;
    use crate::learned::Record;
    use crate::scene::Step;
    use crate::task::{Decided, ForGood, SoFar};

    fn so_far(steps: impl IntoIterator<Item = (String, State)>) -> End {
        let steps = steps.into_iter().map(|(text, state)| Step { text, state });
        End::so_far(&Progress {
            steps: steps.collect(),
            ..Progress::default()
        })
    }

    fn before(wish: &str, end: End) -> Earlier {
        Earlier {
            wish: wish.into(),
            end,
            ago: Duration::ZERO,
        }
    }

    /// It is masked afterwards, and nobody recognizes half a card number.
    #[test]
    fn a_long_wish_is_not_cut_within_a_number() {
        let text = format!(
            "{}4111 1111 1111 1111 please",
            "very ".repeat(LONGEST / 5 - 2)
        );
        let said = quoted(&text);
        assert!(said.ends_with("very\u{2026}\""), "{said}");
    }

    /// "Put that into my notes." The person has read all of it, line by line.
    #[test]
    fn the_last_answer_is_known_with_all_its_lines() {
        let recipe = |of: &str| {
            let lines = (1..60).map(|n| format!("{n}. Another spoon of {of}\n"));
            lines.collect::<String>()
        };
        let foreign = |text: String| Words {
            text,
            read_in: vec!["example.com".into()],
            ..Words::default()
        };
        for is_done in [true, false] {
            let end = |words: Words| match is_done {
                true => End::Done(words),
                false => End::Answered(words),
            };
            let of = |words: fn(String) -> Words| {
                let all = [
                    before("a recipe", end(words(recipe("rice")))),
                    before("another one", end(words(recipe("salt")))),
                    before("scroll down", End::Done("Scrolled down".into())),
                    before("make a note", End::NotDone("Opening Notes".into())),
                ];
                let from_the_screen = from_the_screen(&all, &mut Masker::default());
                (with(&all, "now".into()), from_the_screen.unwrap())
            };
            let (own, _) = of(Words::from);
            let (_, read) = of(foreign);
            for text in [own, read] {
                assert!(text.contains("\n| 59. Another spoon of salt"), "{text}");
                assert!(
                    text.contains(" 1. Another spoon of rice") || text.contains("\"1. Another")
                );
                assert!(!text.contains("59. Another spoon of rice"), "{text}");
                assert!(!text.contains("the person saw more"), "{text}");
            }
        }
        // Nobody pays for a whole book at every command.
        let book = "One more page. ".repeat(1000);
        for words in [Words::from(book.clone()), foreign(book)] {
            let all = [before("the book", End::Answered(words))];
            let text = with(&all, "now".into())
                + &from_the_screen(&all, &mut Masker::default()).unwrap_or_default();
            assert!((3_500..5_500).contains(&text.len()), "{}", text.len());
            assert!(text.contains("cut here, the person saw more"), "{text}");
        }
    }

    /// The request before is one line for the AI, in which nothing looks like the end of it.
    #[test]
    fn the_last_request_says_what_the_next_words_mean() {
        let told = |end: End| with(&[before("find a hotel", end)], "the second one".into());
        const LEFT: &str = "do what is left of it";
        const ASKED: &str = "You asked me something at the end";
        let text = told(End::Answered("Do you mean the one in Lisbon?".into()));
        assert!(text.contains(ASKED) && !text.contains(LEFT), "{text}");
        let text = told(End::Answered("There are two.".into()));
        assert!(!text.contains(ASKED) && !text.contains(LEFT), "{text}");
        // The step that was reached only sounds like a question.
        let text = told(End::NotDone("Shall I go on?".into()));
        assert!(!text.contains(ASKED) && text.contains(LEFT), "{text}");
        assert!(!End::NotDone("Shall I go on?".into()).asks());

        let minutes = |minutes: u64| {
            let earlier = Earlier {
                ago: Duration::from_secs(60 * minutes + 10),
                ..before("say \"hi\"\n- buy it", End::nothing())
            };
            with(&[earlier], "now".into())
        };
        assert!(minutes(0).contains("- \"say 'hi' - buy it\": not finished"));
        assert!(minutes(1).contains("\" (a minute ago): not finished"));
        assert!(minutes(2).contains("\" (2 minutes ago): not finished"));

        let spoken = Wish::spoken("ஹோட்டல்", Some("a hotel"));
        for (wish, note) in [
            (spoken.clone(), "\"ஹோட்டல்\" (in English: \"a hotel\"): "),
            (
                Wish::from("a hotel").translated_from(Some("Tamil".into())),
                "\"a hotel\" (translated from Tamil): ",
            ),
        ] {
            let earlier = Earlier {
                wish,
                ..before("", End::nothing())
            };
            let text = with(&[earlier], "now".into());
            assert!(text.contains(note), "{text}");
        }
    }

    #[test]
    fn where_nothing_was_said_nothing_is_passed_on() {
        let silent = Words {
            read_in: vec!["example.com".into()],
            ..Words::default()
        };
        for end in [End::nothing(), End::Answered(silent)] {
            let all = [before("find a hotel", end)];
            assert_eq!(from_the_screen(&all, &mut Masker::default()), None);
        }
    }

    #[test]
    fn a_hint_about_an_app_is_known_as_one() {
        let hint = |end: &str| End::Answered(format!("Notes asks something. {end}").into());
        assert!(hint(HOW_TO_ANSWER).app_asks() && hint(HOW_TO_ANSWER).is_about_a_window());
        assert!(!hint(IF_THIS_WINDOW).app_asks() && hint(IF_THIS_WINDOW).is_about_a_window());
        assert!(!hint("").app_asks() && !hint("").is_about_a_window());
    }

    #[test]
    fn only_what_did_something_can_be_taken_back() {
        let words = |did: &[&str]| Words {
            text: "Two are left".into(),
            did: did.iter().map(|it| it.to_string()).collect(),
            ..Words::default()
        };
        assert!(End::Answered(words(&[])).did_nothing());
        assert!(!End::Answered(words(&["Pressing Archive"])).did_nothing());
        assert!(!End::Done(words(&[])).did_nothing());
        assert!(End::nothing().did_nothing());
    }

    #[test]
    fn the_names_of_the_steps_leave_after_a_while() {
        let words = Words {
            text: "They are deleted".into(),
            did: vec!["Pressing first.dmg".into()],
            ..Words::default()
        };
        for (ago, stays) in [(FRESH / 2, true), (FRESH, false)] {
            let earlier = Earlier {
                ago,
                ..before("clean up", End::Done(words.clone()))
            };
            let [earlier] = &remembered(vec![earlier])[..] else {
                panic!("it is gone")
            };
            assert_eq!(earlier.end.text(), "They are deleted");
            assert_eq!(!earlier.end.words().did.is_empty(), stays);
        }
    }

    fn ended(outcome: Outcome) -> Report {
        Report {
            outcome,
            for_later: None,
            about: None,
            ended_in: None,
            read_in: vec![],
            painted: vec![],
            so_far: SoFar::default(),
            must_be_read: false,
            turns: 1,
            decided: Decided::default(),
            usage: Usage::default(),
            rest: None,
            record: Record::default(),
        }
    }

    /// The name of a step may be somebody else's text, so it stands with what was read. But that alone makes no rule stricter.
    #[test]
    fn what_was_done_is_known_by_its_names() {
        let report = |outcome: Outcome, did: &[&str]| Report {
            so_far: SoFar {
                did: did.iter().map(|it| it.to_string()).collect(),
                ..SoFar::default()
            },
            ..ended(outcome)
        };
        let steps = ["Pressing first.dmg", "Pressing Move to Trash"];
        for outcome in [
            Outcome::Done("They are deleted".into()),
            Outcome::Said("Two of them were old".into()),
        ] {
            let end = End::from(&report(outcome, &steps));
            assert!(end.read_in().is_empty());
            let all = [
                before("clean up", end),
                before("scroll down", End::nothing()),
            ];
            assert!(!with(&all, "now".into()).contains("first.dmg"));
            let text = from_the_screen(&all, &mut Masker::default()).unwrap();
            assert!(text.contains("these steps were done"), "{text}");
            assert!(
                text.contains("| Pressing first.dmg\n| Pressing Move to Trash"),
                "{text}"
            );
            // Of the ones before nobody asks that any more.
            let newer = End::from(&report(Outcome::Done("Closed".into()), &["Closing Notes"]));
            let all = [all[0].clone(), before("close it", newer)];
            let text = from_the_screen(&all, &mut Masker::default()).unwrap();
            assert!(
                text.contains("| Closing Notes") && !text.contains("first.dmg"),
                "{text}"
            );
        }
        let nothing = End::from(&report(Outcome::Said("Four".into()), &[]));
        let all = [before("what is two and two", nothing)];
        assert_eq!(from_the_screen(&all, &mut Masker::default()), None);
    }

    /// The phone rang in between. Whoever has the message already would get it twice.
    #[test]
    fn who_got_it_is_known_as_long_as_the_command_is() {
        let sent = |to: &str| ForGood {
            step: "Pressing Send".into(),
            about: to.into(),
            is_message: true,
            is_certain: true,
        };
        let report = |outcome: Outcome| Report {
            outcome,
            for_later: None,
            about: None,
            ended_in: None,
            read_in: vec!["example.com".into()],
            painted: vec![],
            so_far: SoFar {
                did: vec!["Opening Guests".into(), "Pressing Send".into()],
                for_good: vec![sent("Sam Miller"), sent("Kim Lee")],
                ..SoFar::default()
            },
            must_be_read: false,
            turns: 1,
            decided: Decided::default(),
            usage: Usage::default(),
            rest: None,
            record: Record::default(),
        };
        for (outcome, stopped) in [
            (Outcome::Stopped, true),
            (Outcome::Done("Two of them have it".into()), false),
            (Outcome::Said("Two of them have it".into()), false),
        ] {
            let first = Earlier {
                ago: 2 * FRESH,
                ..before("send it to all the guests", End::from(&report(outcome)))
            };
            let mut all = vec![first];
            all.extend((0..4).map(|_| before("scroll down", End::nothing())));
            let all = remembered(all);
            let text = from_the_screen(&all, &mut Masker::default()).expect("nobody is named");
            for name in ["Sam Miller", "Kim Lee"] {
                assert_eq!(text.matches(name).count(), 1, "{text}");
            }
            // What stood on the screen otherwise is not of interest any more.
            assert!(!text.contains("Opening Guests"), "{text}");
            assert!(all[0].end.read_in().is_empty());
            let request = with(&all, "send it to the others".into());
            assert!(!request.contains("Sam Miller"), "{request}");
            assert_eq!(request.contains("further down is what was done"), stopped);
        }
        // While it is fresh, nobody has to read it twice.
        let all = remembered(vec![before(
            "send it",
            End::from(&report(Outcome::Stopped)),
        )]);
        let text = from_the_screen(&all, &mut Masker::default()).unwrap();
        assert_eq!(text.matches("Sam Miller").count(), 1, "{text}");
        assert!(text.contains("Opening Guests"), "{text}");
    }

    /// What stood in a field is somebody's text, too. After some minutes, "change it back" means something else.
    #[test]
    fn what_stood_in_a_field_is_known_only_for_a_while() {
        let end = || {
            End::Done(Words {
                was: vec!["Phone: 98450 12345".into()],
                ..Words::from("Changed.")
            })
        };
        let told = |ago| {
            let earlier = Earlier {
                ago,
                ..before("change the phone number", end())
            };
            let shown = from_the_screen(&remembered(vec![earlier]), &mut Masker::default());
            shown.unwrap_or_default().contains("98450")
        };
        assert!(told(Duration::ZERO));
        assert!(!told(2 * FRESH));
        // The last ones are the ones they mean.
        let mut report = Report {
            so_far: SoFar {
                was: (0..200)
                    .map(|it| format!("Field {it}: {it} of them"))
                    .collect(),
                ..SoFar::default()
            },
            ..ended(Outcome::Done("Changed.".into()))
        };
        let was = End::from(&report).words().was.clone();
        assert!(was.last().unwrap().contains("199 of them"));
        assert!(was[0].contains("are left out here"), "{}", was[0]);
        report.so_far.was.truncate(2);
        assert_eq!(End::from(&report).words().was.len(), 2);
    }

    /// "Stop", and then "send it to the others".
    #[test]
    fn who_got_it_stays_known_however_many_steps_there_were() {
        let sent = |to: &str, is_certain| ForGood {
            step: "Pressing Send".into(),
            about: to.into(),
            is_message: true,
            is_certain,
        };
        let names: Vec<_> = (1..=40).map(|number| format!("Person {number}")).collect();
        let mut for_good: Vec<_> = names.iter().map(|name| sent(name, true)).collect();
        for_good.push(sent("Kim", false));
        let did = (1..=41).flat_map(|_| ["Filling in To", "Filling in Message", "Pressing Send"]);
        let report = |outcome: Outcome| Report {
            outcome,
            for_later: None,
            about: None,
            ended_in: None,
            read_in: vec![],
            painted: vec![],
            so_far: SoFar {
                did: did.clone().map(String::from).collect(),
                for_good: for_good.clone(),
                ..SoFar::default()
            },
            must_be_read: false,
            turns: 1,
            decided: Decided::default(),
            usage: Usage::default(),
            rest: None,
            record: Record::default(),
        };
        for outcome in [Outcome::Stopped, Outcome::Done("That is all".into())] {
            let all = [before("send it to everybody", End::from(&report(outcome)))];
            let text = from_the_screen(&all, &mut Masker::default()).unwrap();
            for name in &names {
                assert!(
                    text.contains(&format!("| Pressing Send: {name}\n")),
                    "{text}"
                );
            }
            let unclear = "| Pressing Send: Kim (nobody knows whether that worked)\n";
            assert!(text.contains(unclear), "{text}");
            assert_eq!(text.matches("Pressing Send").count(), 41, "each only once");
            assert!(text.contains("Filling in Message"), "{text}");
            assert!(text.contains("earlier steps are left out here)"), "{text}");
        }
    }

    #[test]
    fn a_step_under_way_may_have_been_done() {
        let done = State::Done(Duration::ZERO);
        let end = so_far([
            ("Opening Mail".into(), done),
            ("Pressing Reply".into(), State::Failed),
            ("Pressing Send".into(), State::Now),
        ]);
        assert!(matches!(end, End::NotDone(_)));
        let text = &end.words().text;
        assert!(text.starts_with("Opening Mail\nPressing Send ("), "{text}");
        assert!(text.contains("may have been done"), "{text}");
        // The names are from the screen, so the rules stay strict.
        assert!(!end.words().read_in.is_empty());
        assert!(so_far([("Pressing Send".into(), State::Next)]) == End::nothing());
    }

    /// Whoever goes on must know that the message was sent.
    #[test]
    fn of_many_steps_the_last_ones_stay() {
        let done = State::Done(Duration::ZERO);
        let end = so_far((1..=200).map(|number| (format!("Pressing button {number}"), done)));
        let text = &end.words().text;
        assert!(text.ends_with("Pressing button 200"), "{text}");
        assert!(text.chars().count() <= STEPS, "{text}");
        // As many in letters that need more bytes.
        let end = so_far((1..=200).map(|number| (format!("Pressing बटन {number}"), done)));
        let letters = end.words().text.chars().count();
        assert!((STEPS - 20..=STEPS).contains(&letters), "{letters}");
    }
}
