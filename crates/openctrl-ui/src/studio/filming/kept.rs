//! The video that was kept or thrown away a moment ago: the line that says so, its buttons, and everything that can be said about it.
//!
//! While a task runs, the line waits until the bar is free. What can be said about the video counts at once, because nobody waits for a
//! line that they do not know of.

use super::{COPY, OPEN, is_for_recording, names_what_to_do};
use crate::bar::{is_still_meant, says_undo};
use crate::studio::library::{Act, open_one};
use crate::studio::sending::Sending;
use crate::studio::waiting::Turn;
use crate::studio::{Deletion, Part, Studio};
use gpui::Context;
use openctrl_core::Wish;
use openctrl_core::album::{Does, Id};
use openctrl_core::film::{During, Wanted, ends_and, ends_before, wanted, wanted_with_its_end};
use openctrl_core::slides::surely_goes_back;
use openctrl_core::touch::takes_back;
use std::time::{Instant, SystemTime};

const IS_OVER: &str = "It is over already, and the video was kept";
const NOTHING_TO_UNDO: &str =
    "There is nothing to take back. The video was kept, and “throw it away” deletes it";

/// What came of the last recording.
#[derive(Default)]
pub(in crate::studio) struct Last {
    pub kept: Option<Id>,
    /// The number of the deletion, if it was thrown away.
    thrown_away: Option<u64>,
    /// The line about it, while it waits.
    line: Option<Turn>,
    /// Since when "it" is this video although the bar does not offer it, because something else stands there. Until it does, or until they
    /// say something else.
    is_it: Option<SystemTime>,
}

impl Last {
    /// From now on "it" is something else, or only what the bar offers.
    pub fn is_alone(&mut self) {
        self.is_it = None;
    }
}

impl Studio {
    /// The bar belongs to a task while that runs, and nobody may miss that their video is there. So it waits.
    pub(super) fn filming_offers(&mut self, id: Id, text: String, cx: &mut Context<Self>) {
        self.filming.last.kept = Some(id.clone());
        let line = self.when_no_task_runs(cx, move |this, cx| {
            this.filming.last.kept = Some(id);
            this.filming.last.is_alone();
            this.offers_one_of(text, &[COPY, OPEN], Part::Filming, cx);
        });
        self.last_one_ended(line);
    }

    /// The same if something goes on with the video at once: they get a line only if they have to know why it is over.
    pub(super) fn filming_goes_on(&mut self, id: &Id, why: Option<String>, cx: &mut Context<Self>) {
        self.filming.last.kept = Some(id.clone());
        self.filming.last.line = why.and_then(|why| self.says_surely(why, cx));
        self.filming.last.is_it = Some(SystemTime::now());
    }

    fn last_one_ended(&mut self, line: Option<Turn>) {
        self.filming.last.line = line;
        self.filming.last.is_it = line.map(|_| SystemTime::now());
    }

    /// Whether nobody was told yet that it is over, apart from what its sign says.
    pub(super) fn end_is_untold(&self) -> bool {
        self.waiting.has(self.filming.last.line)
    }

    /// As long as nobody could read that it is over, whoever explains something for it still does. So their time begins only after that.
    pub(in crate::studio) fn filming_still_waits(&self) {
        if self.end_is_untold()
            && let Some(film) = self.films.running()
            && film.unnoticed().is_some()
        {
            film.set_unnoticed(Some(Instant::now()));
        }
    }

    /// It ended while a task had the bar, a while ago at most. So the same words are about it as below the line that still waits.
    fn is_just_over(&self) -> bool {
        let since = self.filming.last.is_it.as_ref();
        since.is_some_and(is_still_meant)
    }

    /// What was recorded while a task had the bar, if the words are about that.
    pub(in crate::studio) fn last_video_hears(
        &mut self,
        wish: &Wish,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.is_just_over() || self.in_use(cx).is_some() {
            return false;
        }
        let mut texts = std::iter::once(&wish.words).chain(&wish.english);
        let is_undo =
            says_undo(wish) || surely_goes_back(wish) || texts.any(|text| takes_back(text));
        if is_undo && self.filming.last.thrown_away.is_some() {
            self.filming_takes_back(cx);
            return true;
        }
        self.offer_hears(wish, cx)
    }

    /// "Stop recording" and "throw it away", when nothing records any more.
    pub(super) fn hears_about_the_last(&mut self, what: During, cx: &mut Context<Self>) -> bool {
        match what {
            During::ThrowAway => self.throws_kept_away(cx),
            During::Stop if self.is_offered() => {
                self.knows_that_it_is_over();
                self.offers_one_of(IS_OVER, &[COPY, OPEN], Part::Filming, cx);
                true
            }
            _ => false,
        }
    }

    fn is_offered(&self) -> bool {
        let is_shown = self.chooses == Some(Part::Filming) || self.is_just_over();
        is_shown && self.filming.last.kept.is_some()
    }

    /// The same: nobody can undo what they were not told.
    pub(super) fn filming_ended_in_the_trash(
        &mut self,
        deletion: Deletion,
        cx: &mut Context<Self>,
    ) {
        self.pictures_have_changed(None, cx);
        let Deletion { number, told } = deletion;
        (self.filming.last.kept, self.filming.last.thrown_away) = (None, Some(number));
        let line = self.when_no_task_runs(cx, move |this, cx| {
            this.filming.last.thrown_away = Some(number);
            this.filming.last.is_alone();
            this.offers(told, "Undo", Part::Filming, cx);
        });
        self.last_one_ended(line);
    }

    /// What can be done with the video that the bar offers at this moment, although no button says so: "save it", "send it to Mara", "cut off
    /// the first second".
    pub fn offer_hears(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        if wish.short().is_none() && names_what_to_do(wish) == Some(During::Stop) {
            return self.hears_about_the_last(During::Stop, cx);
        }
        wants(wish).is_some_and(|wanted| self.does_if_offered(wanted, wish, cx))
    }

    fn does_if_offered(&mut self, wanted: Wanted, wish: &Wish, cx: &mut Context<Self>) -> bool {
        if wanted == Wanted::Undo {
            // Beside a task, it is about what that has done.
            let is_shown = self.chooses == Some(Part::Filming) && self.in_use(cx).is_none();
            if is_shown {
                self.offers_one_of(NOTHING_TO_UNDO, &[COPY, OPEN], Part::Filming, cx);
            }
            return is_shown;
        }
        let Some(id) = self.takes_offered(cx) else {
            return false;
        };
        self.does_with_video(wanted, wish, id, cx);
        true
    }

    /// Before anybody has opened it. What only its window can do is done there.
    fn does_with_video(&mut self, wanted: Wanted, wish: &Wish, id: Id, cx: &mut Context<Self>) {
        match wanted {
            Wanted::ThrowAway => self.throws_away(id, cx),
            Wanted::Open => self.cuts(id, cx),
            Wanted::Use(used) => self.uses_video(&id, used, cx),
            Wanted::InItsWindow => self.cuts_and(id, wish, cx),
            Wanted::InLibrary(does) => {
                let act = match does {
                    Does::Use(used, _) => Act::of(used),
                    does => open_one::can_do(does),
                };
                if let Some(act) = act {
                    self.library_does_with(act, id, cx);
                }
            }
            Wanted::Send => {
                let Some(Sending { before, to }) = Sending::of_video(wish) else {
                    return;
                };
                match before.as_ref().map(wants) {
                    None => self.hands_over_video(to, id, cx),
                    Some(Some(Wanted::Use(used))) => {
                        self.uses_video(&id, used, cx);
                        self.hands_over_video(to, id, cx);
                    }
                    Some(_) => self.cuts_and(id, wish, cx),
                }
            }
            Wanted::Undo => {} // nothing was done to it
        }
    }

    /// "Stop recording and save it", in one sentence. "Stop and send it to Mara" does not say what has to stop, so beside a task it is for
    /// that.
    pub(super) fn filming_ends_and(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let mut texts = std::iter::once(&wish.words).chain(&wish.english);
        let Some(ends) = texts.find_map(|text| ends_and(text)) else {
            return false;
        };
        let is_meant = self.is_recording() && !self.engine.is_working() || ends.is_named;
        if !is_meant || !self.is_recording() && !self.is_offered() {
            return false;
        }
        self.ends_recording_and(Wish::spoken(ends.then, None), cx)
    }

    /// Whether these words, or the first of them, are for a recording that runs.
    pub fn recording_is_meant(&self, wish: &Wish) -> bool {
        let mut texts = std::iter::once(&wish.words).chain(&wish.english);
        let ends = |text: &String| ends_and(text).is_some() || ends_before(text).is_some();
        self.is_recording() && (is_for_recording(wish).is_some() || texts.any(ends))
    }

    /// What they want with the video waits until it is there. Anything else has nothing to do with it and begins at once, and for that
    /// this returns false.
    pub fn ends_recording_and(&mut self, then: Wish, cx: &mut Context<Self>) -> bool {
        let wanted = wants_with_its_end(&then);
        let is_for_it = wanted.is_some();
        if let Some(film) = &self.filming.film {
            film.stop();
            if is_for_it {
                self.filming.then = Some((then, self.leaving.begins()));
            }
            cx.notify();
        } else if let Some(wanted) = wanted {
            self.does_if_offered(wanted, &then, cx);
        }
        is_for_it
    }

    /// "Stop recording and open the calculator": it ends, and the second half comes back. Only to be asked for words that are surely for
    /// openctrl and not for the video.
    pub fn ends_recording_before(&mut self, wish: &Wish, cx: &mut Context<Self>) -> Option<Wish> {
        if !self.is_recording() && !self.is_offered() {
            return None;
        }
        // What has to stop is the task if they do not name the recording.
        let is_clear = self.is_recording() && !self.engine.is_working();
        let rest = |text| {
            let ends = ends_before(text).filter(|it| it.is_named || is_clear)?;
            Some(ends.then.to_owned())
        };
        let (own, english) = (rest(&wish.words), wish.english.as_deref().and_then(rest));
        let then = match own {
            Some(words) => Wish {
                words,
                english,
                ..wish.clone()
            },
            None => Wish::spoken(&english?, None),
        };
        self.ends_recording_and(then.clone(), cx);
        Some(then)
    }

    pub(super) fn does_what_they_said(&mut self, wish: &Wish, id: &Id, cx: &mut Context<Self>) {
        if let Some(wanted) = wants_with_its_end(wish) {
            self.does_with_video(wanted, wish, id.clone(), cx);
        }
    }

    /// Nothing if it is not offered any more, or if they work in a window of openctrl, because then they mean what is open there.
    fn takes_offered(&mut self, cx: &mut Context<Self>) -> Option<Id> {
        if !self.is_offered() || self.in_use(cx).is_some() {
            return None;
        }
        self.knows_that_it_is_over();
        if self.is_just_over() {
            // There is no line that could be gone, so the next words can be about it as well.
            return self.filming.last.kept.clone();
        }
        self.filming.last.kept.take()
    }

    fn throws_kept_away(&mut self, cx: &mut Context<Self>) -> bool {
        let offered = self.takes_offered(cx);
        let is_there = offered.is_some();
        if let Some(id) = offered {
            self.throws_away(id, cx);
        }
        is_there
    }

    fn throws_away(&mut self, id: Id, cx: &mut Context<Self>) {
        let deletion = self.ask(move |pictures| pictures.delete(&[id]), cx);
        cx.spawn(async move |this, cx| {
            let deletion = deletion.await;
            let _ = this.update(cx, |this, cx| match deletion {
                Ok(deletion) => this.filming_ended_in_the_trash(deletion, cx),
                Err(why) => this.regrets("I could not delete it", why, cx),
            });
        })
        .detach();
    }

    /// They pressed something about the video that was kept, so what they say now is not for it any more.
    fn knows_that_it_is_over(&mut self) {
        if let Some(film) = self.films.running() {
            film.set_unnoticed(None);
        }
        if let Some(line) = self.filming.last.line.take() {
            self.waiting.forgets(line);
        }
    }

    /// The button with this place in the last offer.
    pub(in crate::studio) fn filming_presses(&mut self, button: usize, cx: &mut Context<Self>) {
        self.knows_that_it_is_over();
        match (button, self.filming.last.kept.take()) {
            (0, Some(id)) => self.copies_video(id, cx),
            (1, Some(id)) => self.cuts(id, cx),
            _ => {}
        }
    }

    /// What was thrown away comes back into the library.
    pub(in crate::studio) fn filming_takes_back(&mut self, cx: &mut Context<Self>) {
        let Some(number) = self.filming.last.thrown_away.take() else {
            return;
        };
        self.knows_that_it_is_over();
        let back = self.ask(move |pictures| pictures.bring_back(number).told, cx);
        cx.spawn(async move |this, cx| {
            let back = back.await;
            let _ = this.update(cx, |this, cx| {
                match back {
                    Ok(told) => this.says(told, cx),
                    Err(why) => this.regrets("I could not take it back", why, cx),
                }
                this.pictures_have_changed(None, cx);
            });
        })
        .detach();
    }
}

/// In the words of the person, or in their translation.
fn wants(wish: &Wish) -> Option<Wanted> {
    let mut texts = std::iter::once(&wish.words).chain(&wish.english);
    texts.find_map(|text| wanted(text))
}

/// The same of what stood in one sentence with the end.
fn wants_with_its_end(wish: &Wish) -> Option<Wanted> {
    let mut texts = std::iter::once(&wish.words).chain(&wish.english);
    texts.find_map(|text| wanted_with_its_end(text))
}
