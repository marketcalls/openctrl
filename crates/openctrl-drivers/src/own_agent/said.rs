//! Reads the reply of an agent while it writes it.

use crate::list::List;
use crate::reading::holds_steps;
use crate::trouble::Failure;
use openctrl_core::ai::Step;

/// Of everything that comes in one reply.
const MOST_LETTERS: usize = 64_000;
const FENCE: &str = "```";

/// The reply so far. Steps count only if it begins with them: words can repeat what stands on the screen, and that is data.
pub(super) struct Said {
    list: List,
    /// Everything as it came, for as long as it is not clear yet what it is.
    words: String,
    is_list: bool,
    letters: usize,
}

pub(super) struct News {
    pub(super) steps: Vec<Step>,
    pub(super) end: Option<Result<(), Failure>>,
}

impl News {
    fn end(end: Result<(), Failure>) -> News {
        News {
            steps: vec![],
            end: Some(end),
        }
    }
}

impl Said {
    /// A reply to a request in which the newest one ended with this number.
    pub(super) fn after(before: u64) -> Said {
        Said {
            list: List::after(before),
            words: String::new(),
            is_list: false,
            letters: 0,
        }
    }

    /// Some agents first tell what they are about to do, and then answer.
    pub(super) fn next_message(&mut self) {
        if !self.is_list {
            self.words.clear();
        }
    }

    pub(super) fn add(&mut self, piece: &str) -> News {
        self.letters += piece.chars().count();
        if self.letters > MOST_LETTERS {
            return News::end(Err(Failure::too_long()));
        }
        if self.is_list {
            return self.add_to_list(piece);
        }
        self.words.push_str(piece);
        match begin(&self.words) {
            Some(list) if list.starts_with('{') => {
                self.is_list = true;
                let list = list.to_string();
                self.add_to_list(&list)
            }
            _ => News {
                steps: vec![],
                end: None,
            },
        }
    }

    fn add_to_list(&mut self, piece: &str) -> News {
        // Nothing after the end of the list counts, such as a second one or the end of a fence.
        let mut steps = vec![];
        for part in piece.split_inclusive('}') {
            steps.extend(self.list.add(part));
            if self.list.is_broken() {
                let why = self.list.what_is_wrong();
                return News {
                    steps,
                    end: Some(Err(Failure::useless(why))),
                };
            }
            if self.list.is_whole() {
                return News {
                    steps,
                    end: Some(Ok(())),
                };
            }
        }
        News { steps, end: None }
    }

    pub(super) fn end(&mut self) -> News {
        let words = self.words.trim();
        match self.is_list {
            // Complete, but without a single step.
            true if self.list.is_empty() => News::end(Err(Failure::empty())),
            true => News::end(Err(Failure::broken())),
            false if words.is_empty() => News::end(Err(Failure::empty())),
            false if holds_steps(words) => News::end(Err(Failure::useless(AS_WORDS.into()))),
            false => News {
                steps: vec![Step::Say(words.into())],
                end: Some(Ok(())),
            },
        }
    }

    pub(super) fn text(&self) -> String {
        match self.is_list {
            true => self.list.text().trim().into(),
            false => self.words.clone(),
        }
    }

    /// As if the reply had ended after so many steps.
    pub(super) fn first(&self, steps: usize) -> String {
        match self.is_list {
            true => self.list.first(steps),
            false => self.words.clone(),
        }
    }
}

const AS_WORDS: &str = "Your reply did not begin with the steps, so nothing ran, and the person did not see it. Reply with the JSON object \
    alone, from the first letter on. If you only want to answer, use a say step in it.";

/// Without blanks and without the line that opens a fence. Nothing if that line is not over yet.
fn begin(words: &str) -> Option<&str> {
    let words = words.trim_start();
    match words.strip_prefix(FENCE) {
        Some(rest) => rest.split_once('\n').map(|(_, rest)| rest.trim_start()),
        None if FENCE.starts_with(words) => None,
        None => Some(words),
    }
}
