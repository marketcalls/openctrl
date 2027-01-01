//! What can be done with pictures without opening them, and how it is taken back.

use super::Looking;
use crate::studio::{Card, Finished, Left, Part, Pictures, SaveAs, Studio, Told};
use gpui::Context;
use openctrl_core::album::Id;
use openctrl_core::editor::Use;
use openctrl_picture::Letters;

const UNDO: &str = "Undo";
const NO_WORDS: &str = "There are no words in this picture";
const HERE: &str = "Here it is";
const SAY_AGAIN: &str = "Say it once more.";

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Open,
    Copy,
    CopyWords,
    Insert,
    Print,
    Save(SaveAs),
    ShowFile,
    Add(Vec<String>),
    TakeOff(Vec<String>),
    Delete,
}

impl Act {
    /// Nothing for what is about the window.
    pub fn of(used: Use) -> Option<Act> {
        Some(match used {
            Use::Copy => Act::Copy,
            Use::CopyWords => Act::CopyWords,
            Use::Save(format) => Act::Save(SaveAs { name: None, format }),
            Use::SaveAs(name, format) => Act::Save(SaveAs {
                name: Some(name),
                format,
            }),
            Use::Print => Act::Print,
            Use::Insert => Act::Insert,
            Use::Close => return None,
        })
    }

    /// The clipboard holds only one picture, and the editor shows only one.
    pub fn takes_several(&self) -> bool {
        use Act::*;
        matches!(self, Print | Save(_) | Add(_) | TakeOff(_) | Delete)
    }

    /// Above the reason why it did not work.
    fn failed(&self) -> &'static str {
        match self {
            Act::Open => "I could not open it",
            Act::Copy | Act::CopyWords => "I could not copy it",
            Act::Insert => "I could not insert it",
            Act::Print => "I could not print it",
            Act::Save(_) => "I could not save it",
            Act::ShowFile => "I could not show its file",
            Act::Add(_) | Act::TakeOff(_) => "I could not change its words",
            Act::Delete => "I could not delete it",
        }
    }
}

/// Something that can be taken back.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Deleted,
    /// Only those that did not have them before.
    Added(Vec<(Vec<Id>, String)>),
    TakenOff(Vec<(Vec<Id>, String)>),
}

impl Step {
    /// They had that word already, or never had it.
    fn is_nothing(&self) -> bool {
        match self {
            Step::Deleted => false,
            Step::Added(words) | Step::TakenOff(words) => words.is_empty(),
        }
    }
}

/// Whose own words really change, one word after the other.
fn changed(cards: &[Card], words: &[String], had: bool) -> Vec<(Vec<Id>, String)> {
    let has = |card: &Card, word: &str| {
        let mut own = card.own_words.iter();
        own.any(|own| own.to_lowercase() == word.to_lowercase())
    };
    let of = |word: &String| {
        let cards = cards.iter().filter(|card| has(card, word) == had);
        let ids: Vec<_> = cards.map(|card| card.id.clone()).collect();
        (ids, word.clone())
    };
    let all = words.iter().map(of);
    all.filter(|(ids, _)| !ids.is_empty()).collect()
}

impl Studio {
    /// Does it at once, and says in a few words what came of it.
    pub(super) fn library_does(&mut self, act: Act, cards: Vec<Card>, cx: &mut Context<Self>) {
        let ids: Vec<Id> = cards.iter().map(|card| card.id.clone()).collect();
        let Some(first) = ids.first().cloned() else {
            return;
        };
        match act.clone() {
            Act::Open => self.opens_kept(first, cx),
            Act::Insert => self.inserts(act, first, cx),
            Act::CopyWords => self.copies_words(act, first, cx),
            Act::Copy => self.library_tells(
                act,
                move |pictures| pictures.copy(&pictures.finished(&first)?),
                cx,
            ),
            Act::ShowFile => {
                self.library_tells(act, move |pictures| pictures.show_in_folder(&first), cx)
            }
            Act::Save(how) => self.library_tells(
                act,
                move |pictures| {
                    each(&ids, |id| {
                        pictures.save(Some(id), &pictures.finished(id)?, &how)
                    })
                },
                cx,
            ),
            Act::Print => {
                self.library.prints.count += 1;
                let signal = self.library.prints.signal.clone();
                self.library_tells(
                    act,
                    move |pictures| {
                        each(&ids, |id| pictures.print(&pictures.finished(id)?, &signal))
                    },
                    cx,
                );
            }
            Act::Add(words) => {
                let step = Step::Added(changed(&cards, &words, false));
                let work = move |pictures: &dyn Pictures| pictures.add_words(&ids, &words);
                self.changes(act, step, work, cx);
            }
            Act::TakeOff(words) => {
                let step = Step::TakenOff(changed(&cards, &words, true));
                let work = move |pictures: &dyn Pictures| pictures.take_words_off(&ids, &words);
                self.changes(act, step, work, cx);
            }
            Act::Delete => {
                let work = move |pictures: &dyn Pictures| pictures.delete(&ids);
                self.changes(act, Step::Deleted, work, cx);
            }
        }
    }

    /// What changes nothing in the library but perhaps where a file is.
    fn library_tells(
        &mut self,
        act: Act,
        work: impl FnOnce(&dyn Pictures) -> Told + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let told = self.ask(work, cx);
        cx.spawn(async move |this, cx| {
            let told = told.await;
            let _ = this.update(cx, |this, cx| {
                if act == Act::Print {
                    let count = &mut this.library.prints.count;
                    *count = count.saturating_sub(1); // it is out of our hands
                }
                match told {
                    Ok(told) if told.is_empty() => this.says(HERE),
                    Ok(told) => this.says(told),
                    Err(why) => this.regrets(act.failed(), why, cx),
                }
                this.library_looks_again(cx);
            });
        })
        .detach();
    }

    /// What can be taken back.
    fn changes(
        &mut self,
        act: Act,
        step: Step,
        work: impl FnOnce(&dyn Pictures) -> Told + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let told = self.ask(work, cx);
        cx.spawn(async move |this, cx| {
            let told = told.await;
            let _ = this.update(cx, |this, cx| {
                match told {
                    Ok(told) if step.is_nothing() => this.says(told),
                    Ok(told) => {
                        this.library.steps.push(step);
                        this.offers(told, UNDO, Part::Library);
                    }
                    Err(why) => this.regrets(act.failed(), why, cx),
                }
                this.library_looks_again(cx);
            });
        })
        .detach();
    }

    /// The last thing first. Returns whether there was anything.
    pub(super) fn undoes(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(step) = self.library.steps.pop() else {
            return false;
        };
        let again = step.clone();
        let told = self.ask(move |pictures| takes_back(pictures, &step), cx);
        cx.spawn(async move |this, cx| {
            let told = told.await;
            let _ = this.update(cx, |this, cx| {
                match told {
                    Ok(told) => this.says(told),
                    Err(why) => {
                        this.library.steps.push(again);
                        this.regrets("I could not take it back", why, cx);
                    }
                }
                this.library_looks_again(cx);
            });
        })
        .detach();
        true
    }

    fn inserts(&mut self, act: Act, id: Id, cx: &mut Context<Self>) {
        let finished = self.ask(move |pictures| pictures.finished(&id), cx);
        cx.spawn(async move |this, cx| {
            let finished: Result<Finished, String> = finished.await;
            let _ = this.update(cx, |this, cx| match finished {
                // The engine says what came of it.
                Ok(finished) => this.engine.insert(&finished, this.show()),
                Err(why) => this.regrets(act.failed(), why, cx),
            });
        })
        .detach();
    }

    /// Those that can still be read, as for an AI: what a mark hides is not among them.
    fn copies_words(&mut self, act: Act, id: Id, cx: &mut Context<Self>) {
        let letters = self.letters(cx);
        cx.spawn(async move |this, cx| {
            let letters = letters.await;
            let _ = this.update(cx, |this, cx| match letters {
                Some(letters) => {
                    this.library_tells(act, move |pictures| words_of(pictures, &id, &letters), cx);
                }
                None => this.regrets(act.failed(), SAY_AGAIN.into(), cx),
            });
        })
        .detach();
    }
}

fn words_of(pictures: &dyn Pictures, id: &Id, letters: &Letters) -> Told {
    let words = Left::of(pictures.open(id)?, letters).words;
    match words.is_empty() {
        true => Ok(NO_WORDS.into()),
        false => pictures.copy_words(&words),
    }
}

/// The last one says it for all of them.
fn each(ids: &[Id], mut work: impl FnMut(&Id) -> Told) -> Told {
    let mut told = String::new();
    for id in ids {
        told = work(id)?;
    }
    Ok(match ids.len() {
        0 | 1 => told,
        many => format!("Done with {}", super::words::pictures(many)),
    })
}

fn takes_back(pictures: &dyn Pictures, step: &Step) -> Told {
    let mut told = Ok(String::from("Taken back"));
    match step {
        Step::Deleted => told = pictures.bring_back(),
        Step::Added(words) => {
            for (ids, word) in words {
                pictures.take_words_off(ids, std::slice::from_ref(word))?;
            }
        }
        Step::TakenOff(words) => {
            for (ids, word) in words {
                pictures.add_words(ids, std::slice::from_ref(word))?;
            }
        }
    }
    told
}

impl Looking {
    /// Stops what goes to the printer. Returns whether there was anything.
    pub fn stops(&mut self) -> bool {
        if self.prints.count == 0 {
            return false;
        }
        // The next one needs a signal of its own.
        std::mem::take(&mut self.prints.signal).stop();
        true
    }
}
