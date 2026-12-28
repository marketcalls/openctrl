//! What the person asked for a moment ago, so that the next words can go on from there: "18 - 23", and then "add 11 to that".

use super::page::{passage, quote};
use super::{Outcome, Report};
use crate::Wish;
use crate::privacy::Masker;

/// A command that is over.
#[derive(Clone, PartialEq, Eq)]
pub struct Earlier {
    pub wish: Wish,
    pub end: End,
}

#[derive(Clone, PartialEq, Eq)]
pub enum End {
    /// With what the person was told.
    Done(Words),
    Answered(Words),
    /// Stopped, or it did not work.
    NotDone,
}

/// What the person was told, and where text from somebody else was read before that, as `Told::read_in` has it. A website could
/// have written what the AI says then.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Words {
    pub text: String,
    pub read_in: Vec<String>,
    /// The person wanted a drawing, so what comes next may well be about it.
    pub draws: bool,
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
            draws: report.draws,
        };
        match &report.outcome {
            Outcome::Done(text) => End::Done(words(text)),
            Outcome::Said(text) => End::Answered(words(text)),
            _ => End::NotDone,
        }
    }
}

impl End {
    fn words(&self) -> Option<&Words> {
        match self {
            End::Done(words) | End::Answered(words) => Some(words),
            End::NotDone => None,
        }
    }

    pub(super) fn draws(&self) -> bool {
        self.words().is_some_and(|words| words.draws)
    }

    /// Where the AI may have got its words from.
    pub(super) fn read_in(&self) -> &[String] {
        self.words().map_or(&[], |words| &words.read_in)
    }
}

/// More would only cost time and money.
const LONGEST: usize = 400;

/// The request, with the earlier ones before it. For the AI only: what a rule asks of the person's words has to be in the new
/// ones. What may be somebody else's text is missing here, because here it would look like part of the request.
pub(super) fn with(earlier: &[Earlier], now: String) -> String {
    if earlier.is_empty() {
        return now;
    }
    let mut text = String::from(
        "What I asked for before, and what came of it. All of that is over, so do none of it again. It only tells you what I \
         mean now.\n",
    );
    for Earlier { wish, end } in earlier {
        let own = |words: &Words| words.read_in.is_empty() && !words.text.trim().is_empty();
        let came_of_it = match end {
            End::Done(words) if own(words) => format!("done, {}", quoted(&words.text)),
            End::Done(_) => "done".into(),
            End::Answered(words) if own(words) => {
                format!("your answer was {}", quoted(&words.text))
            }
            End::Answered(_) => "you answered it".into(),
            End::NotDone => "not finished".into(),
        };
        let english = wish.english.as_deref();
        let english = english.map(|it| format!(" (in English: {})", quoted(it)));
        let english = english.unwrap_or_default();
        text += &format!("- {}{english}: {came_of_it}\n", quoted(&wish.words));
    }
    format!("{text}\nWhat I want now: {now}")
}

/// What is missing there, marked like everything from the screen.
pub(super) fn from_the_screen(earlier: &[Earlier], masker: &mut Masker) -> Option<String> {
    let mut text = String::new();
    for Earlier { wish, end } in earlier {
        if let Some(words) = end.words()
            && !words.read_in.is_empty()
            && !words.text.trim().is_empty()
        {
            let wish = quote(&wish.words, LONGEST, masker);
            text += &format!("\n{wish}\n{}", passage(&words.text, LONGEST, masker));
        }
    }
    let head = "What you told the person at the end of what they asked for before:";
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
