//! What the person asked for a moment ago, so that the next words can go on from there: "18 - 23", and then "add 11 to that".

use super::page::{passage, quote};
use super::{Outcome, Report, words};
use crate::Wish;
use crate::privacy::Masker;
use crate::safety::Painted;
use crate::scene::{Progress, State};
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
            *words = Words::default();
        }
        words.painted.clear();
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
        let words = |text: &String| Words {
            text: text.clone(),
            read_in: report.read_in.clone(),
            painted: report.painted.clone(),
        };
        match &report.outcome {
            Outcome::Done(text) => End::Done(words(text)),
            Outcome::Said(text) => End::Answered(words(text)),
            _ => {
                let did = last_of(&report.so_far.did).iter();
                let did = did.chain(&report.so_far.found_out).cloned();
                End::NotDone(words(&did.collect::<Vec<_>>().join("\n")))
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
            text: last_of(&did).join("\n"),
            read_in: vec![String::new()], // it may have been anywhere
            painted: vec![],
        })
    }

    fn words(&self) -> &Words {
        let (End::Done(words) | End::Answered(words) | End::NotDone(words)) = self;
        words
    }

    /// Whether the last words were a question to the person.
    pub fn asks(&self) -> bool {
        !matches!(self, End::NotDone(_)) && words::asks(&self.words().text)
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
const STEPS: usize = 1_000;

/// So many steps as fit. The last ones matter: whoever goes on must know that the message was sent.
fn last_of(steps: &[String]) -> &[String] {
    let mut letters = 0;
    let fits = steps.iter().rev().take_while(|step| {
        letters += step.chars().count() + 1;
        letters <= STEPS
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
    for Earlier { wish, end, ago } in earlier {
        let own = |words: &Words| words.read_in.is_empty() && !words.text.trim().is_empty();
        let came_of_it = match end {
            End::Done(words) if own(words) => format!("done, {}", quoted(&words.text)),
            End::Done(_) => "done".into(),
            End::Answered(words) if own(words) => {
                format!("your answer was {}", quoted(&words.text))
            }
            End::Answered(_) => "you answered it".into(),
            End::NotDone(_) if end.is_from_the_screen() => {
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
    for Earlier { wish, end, .. } in earlier {
        if end.is_from_the_screen() {
            let wish = quote(&wish.words, LONGEST, masker);
            let (what, longest) = match end {
                End::NotDone(_) => (" (this was done before it ended)", STEPS + LONGEST),
                _ => ("", LONGEST),
            };
            let words = passage(&end.words().text, longest, masker);
            text += &format!("\n{wish}{what}\n{words}");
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
    let end = line.char_indices().nth(LONGEST).map(|(end, _)| end);
    match end {
        Some(end) => format!("\"{}…\"", &line[..end]),
        None => format!("\"{line}\""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Step;

    fn so_far(steps: impl IntoIterator<Item = (String, State)>) -> End {
        let steps = steps.into_iter().map(|(text, state)| Step { text, state });
        End::so_far(&Progress {
            steps: steps.collect(),
            ..Progress::default()
        })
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
    }
}
