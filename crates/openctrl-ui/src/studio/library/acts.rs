//! What can be done with pictures without opening them, and how it is taken back.

use super::videos::ONLY_VIDEOS;
use crate::studio::sending::Goes;
use crate::studio::{AsLeft, Back, Card, Finished, Part, Pictures, SaveAs, SaveFilm, Studio, Told};
use gpui::Context;
use openctrl_core::Wish;
use openctrl_core::album::{Id, Kind};
use openctrl_core::editor::Use;

const UNDO: &str = "Undo";
const NO_WORDS: &str = "There are no words in it";
const HERE: &str = "Here it is";

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Open,
    Copy,
    CopyWords,
    Insert,
    /// What the person said about it, such as "send it to Mara".
    Send(Wish),
    Print,
    Save(SaveAs),
    /// In a way that only a video knows, such as a moving GIF.
    SaveFilm(SaveFilm),
    ShowFile,
    /// Nobody can take it back, so it is only done with one at a time.
    ForgetOriginal,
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
        matches!(
            self,
            Print | Save(_) | SaveFilm(_) | Add(_) | TakeOff(_) | Delete
        )
    }

    /// Above the reason why it did not work.
    fn failed(&self) -> &'static str {
        match self {
            Act::Open => "I could not open it",
            Act::Copy | Act::CopyWords => "I could not copy it",
            Act::Insert => "I could not insert it",
            Act::Send(_) => "I could not send it",
            Act::Print => "I could not print it",
            Act::Save(_) | Act::SaveFilm(_) => "I could not save it",
            Act::ShowFile => "I could not show its file",
            Act::ForgetOriginal => "I could not forget its original",
            Act::Add(_) | Act::TakeOff(_) => "I could not change its words",
            Act::Delete => "I could not delete it",
        }
    }
}

/// Something that can be taken back.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// With the number of the deletion: others delete, too.
    Deleted(Vec<Id>, u64),
    /// Only those that did not have them before.
    Added(Vec<(Vec<Id>, String)>),
    TakenOff(Vec<(Vec<Id>, String)>),
}

/// What was done, and how it is taken back. Nothing if they had that word already, or never had it.
type Done = Result<(String, Option<Step>), String>;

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
    pub(in crate::studio) fn library_does(
        &mut self,
        act: Act,
        cards: Vec<Card>,
        cx: &mut Context<Self>,
    ) {
        let cards = self.does_with_videos(&act, cards, cx);
        let ids: Vec<Id> = cards.iter().map(|card| card.id.clone()).collect();
        let Some(first) = ids.first().cloned() else {
            return;
        };
        match act.clone() {
            Act::Open => self.opens_kept(first, cx),
            Act::Insert | Act::Send(_) => self.hands_over(act, first, cx),
            Act::ForgetOriginal => self.forgets_original(first, cx),
            Act::SaveFilm(_) => self.says(ONLY_VIDEOS, cx),
            Act::CopyWords => self.library_tells(
                act,
                move |library| match library.words(&first)?.as_str() {
                    "" => Ok(NO_WORDS.into()),
                    words => library.pictures.copy_words(words),
                },
                cx,
            ),
            Act::Copy => self.library_tells(
                act,
                move |library| library.pictures.copy(&library.finished(&first)?),
                cx,
            ),
            Act::ShowFile => self.library_tells(
                act,
                move |library| library.pictures.show_in_folder(&first),
                cx,
            ),
            Act::Save(how) => self.library_tells(
                act,
                move |library| {
                    let save = |id: &Id| {
                        let finished = library.finished(id)?;
                        library.pictures.save(Some(id), &finished, &how)
                    };
                    each(&cards, || true, save)
                },
                cx,
            ),
            Act::Print => {
                let way = self.leaving.begins();
                let signal = way.signal();
                let print = move |library: &AsLeft| {
                    let goes_on = || signal.check().is_ok();
                    let print = |id: &Id| library.pictures.print(&library.finished(id)?, &signal);
                    each(&cards, goes_on, print)
                };
                let told = self.ask_as_left(print, cx);
                self.printer_tells(act.failed(), told, way, cx);
            }
            Act::Add(words) => {
                let new = changed(&cards, &words, false);
                let step = (!new.is_empty()).then_some(Step::Added(new));
                let work =
                    move |library: &AsLeft| Ok((library.pictures.add_words(&ids, &words)?, step));
                self.changes(act, work, cx);
            }
            Act::TakeOff(words) => {
                let old = changed(&cards, &words, true);
                let step = (!old.is_empty()).then_some(Step::TakenOff(old));
                let work = move |library: &AsLeft| {
                    Ok((library.pictures.take_words_off(&ids, &words)?, step))
                };
                self.changes(act, work, cx);
            }
            Act::Delete => {
                let going = ids.clone();
                let work = move |library: &AsLeft| {
                    let deletion = library.pictures.delete(&ids)?;
                    Ok((deletion.told, Some(Step::Deleted(ids, deletion.number))))
                };
                // Nobody can take a recording away whose files are open.
                let closed = self.cutting_lets_go_of(&going, cx);
                cx.spawn(async move |this, cx| {
                    closed.await;
                    let _ = this.update(cx, |this, cx| this.changes(act, work, cx));
                })
                .detach();
            }
        }
    }

    /// What changes nothing in the library but perhaps where a file is.
    fn library_tells(
        &mut self,
        act: Act,
        work: impl FnOnce(&AsLeft) -> Told + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let told = self.ask_as_left(work, cx);
        cx.spawn(async move |this, cx| {
            let told = told.await;
            let _ = this.update(cx, |this, cx| {
                match told {
                    Ok(told) if told.is_empty() => this.says(HERE, cx),
                    Ok(told) => this.says(told, cx),
                    Err(why) => this.regrets(act.failed(), why, cx),
                }
                this.library_looks_again(cx);
                this.library_rests(cx);
            });
        })
        .detach();
    }

    /// What can be taken back.
    fn changes(
        &mut self,
        act: Act,
        work: impl FnOnce(&AsLeft) -> Done + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let done = self.ask_as_left(work, cx);
        cx.spawn(async move |this, cx| {
            let done = done.await;
            let _ = this.update(cx, |this, cx| {
                match done {
                    Ok((told, None)) => this.says(told, cx),
                    Ok((told, Some(step))) => {
                        if let Step::Deleted(ids, _) = &step {
                            this.editor_lets_go_of(ids, cx);
                        }
                        this.library.steps.push(step);
                        this.offers(told, UNDO, Part::Library, cx);
                    }
                    Err(why) => this.regrets(act.failed(), why, cx),
                }
                this.pictures_have_changed(None, cx);
                this.library_rests(cx);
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
        let back = self.ask(move |pictures| Ok(takes_back(pictures, &step)), cx);
        cx.spawn(async move |this, cx| {
            // After a fault nobody knows how far it got.
            let back = back.await.unwrap_or_else(|why| Back {
                told: Err(why),
                is_left: true,
            });
            let _ = this.update(cx, |this, cx| {
                if back.is_left {
                    this.library.steps.push(again);
                }
                match back.told {
                    Ok(told) if back.is_left => this.offers(told, UNDO, Part::Library, cx),
                    Ok(told) => this.says(told, cx),
                    Err(why) => this.regrets("I could not take it back", why, cx),
                }
                this.pictures_have_changed(None, cx);
                // What could not be kept of a deleted one finds its place again.
                this.editor_keeps_first(cx).detach();
                this.library_rests(cx);
            });
        })
        .detach();
        true
    }

    pub(in crate::studio) fn library_inserts(&mut self, id: Id, cx: &mut Context<Self>) {
        self.hands_over(Act::Insert, id, cx);
    }

    /// To the engine, which goes on with it in another app.
    fn hands_over(&mut self, act: Act, id: Id, cx: &mut Context<Self>) {
        if act == Act::Insert {
            self.inserted = Some((id.clone(), Kind::Picture));
        }
        let way = self.leaving.begins();
        let finished = self.ask_as_left(move |library| library.finished(&id), cx);
        cx.spawn(async move |this, cx| {
            let finished: Result<Finished, String> = finished.await;
            let _ = this.update(cx, |this, cx| {
                match finished {
                    _ if way.is_stopped() => {} // the person heard that already
                    // The engine says what came of it.
                    Ok(finished) => {
                        let to = match act {
                            Act::Send(wish) => Some(wish),
                            _ => None,
                        };
                        this.goes_out(Goes::Picture(finished), to, way, cx);
                    }
                    Err(why) => this.regrets(act.failed(), why, cx),
                }
                this.library_rests(cx);
            });
        })
        .detach();
    }
}

/// One that does not work costs the others nothing. Only "stop" ends it early.
fn each(cards: &[Card], goes_on: impl Fn() -> bool, work: impl Fn(&Id) -> Told) -> Told {
    let (mut done, mut told, mut failed) = (0, String::new(), None);
    for card in cards.iter().take_while(|_| goes_on()) {
        match work(&card.id) {
            Ok(it) => (done, told) = (done + 1, it),
            Err(why) => failed = failed.or(Some((card.name.as_str(), why))),
        }
    }
    came_of(Kind::Picture, cards.len(), done, told, failed)
}

/// What was done with so many of all these, in one line. `told` is what was said about the last of them, and `failed` is the first that did
/// not work, with its name.
pub(in crate::studio) fn came_of(
    kind: Kind,
    all: usize,
    done: usize,
    told: String,
    failed: Option<(&str, String)>,
) -> Told {
    let in_words = super::words::so_many(kind, all);
    match failed {
        Some((_, why)) if done == 0 => Err(why),
        Some((name, why)) => Ok(format!("Done with {done} of {in_words}.\n“{name}”: {why}")),
        None if done == 0 => Err("It was stopped before it began.".into()),
        None if done < all => Ok(format!("Stopped. Done with {done} of {in_words}")),
        None if done == 1 => Ok(told),
        None => Ok(format!("Done with {in_words}")),
    }
}

fn takes_back(pictures: &dyn Pictures, step: &Step) -> Back {
    let each = |words: &[(Vec<Id>, String)], change: &dyn Fn(&[Id], &[String]) -> Told| {
        let mut all = words.iter();
        let told =
            all.try_for_each(|(ids, word)| change(ids, std::slice::from_ref(word)).map(drop));
        Back {
            is_left: told.is_err(),
            told: told.map(|()| "Taken back".into()),
        }
    };
    match step {
        Step::Deleted(_, number) => pictures.bring_back(*number),
        Step::Added(words) => each(words, &|ids, words| pictures.take_words_off(ids, words)),
        Step::TakenOff(words) => each(words, &|ids, words| pictures.add_words(ids, words)),
    }
}
