//! What the studio does while it records: the sign on the screen, the few words for the recording, and what is offered at its end.
//!
//! What this part may rely on:
//!
//! - Each recording comes here before its first picture, whoever asked for it, by [`Films::begun`](super::Films::begun) and
//!   [`Studio::filming_begins`]. The loop in [`Studio::watches_recordings`] keeps the other end as long as the app runs. Without it
//!   nothing can begin.
//! - [`RunningFilm`] is cheap to ask, so the sign asks for its [`State`](openctrl_core::film::State) ten times a second. `Warned` in
//!   the core tells once that the end is near.
//! - Its windows are panels of openctrl, and those are in no video. They never take the keyboard, and never stand over the bar.
//! - With the voice of the person in the recording, the ears give a sentence to the recorder themselves, see `voice/filming.rs` in the
//!   app. Then nothing of it comes here. What they type, press, or say without their voice in it does.
//! - [`Studio::saves_video`] and [`Studio::copies_video`] make a file and say what came of it.
//!
//! What the others rely on:
//!
//! - A recording runs also if nobody looks. So this part is in use only for the words that belong to it, and everything else goes on as
//!   always.
//! - The end is always told, by [`Studio::offers_one_of`] or by [`Studio::offers`]. Nothing is opened unless the person said so.
//! - [`Studio::is_recording`] keeps openctrl from ending by itself.
//!
//! Who does what: `seen.rs` knows what the sign shows, `sign.rs` draws it, `spot.rs` finds a place for it, and `standing.rs` holds it
//! there and ends the recording if it cannot. `kept.rs` has the line at the end and what can be said about it.

#[cfg(all(test, target_os = "windows"))]
mod by_hand;
mod kept;
#[cfg(all(test, target_os = "macos"))]
mod pictures;
mod seen;
mod sign;
mod spot;
mod standing;
#[cfg(test)]
pub mod tests;

#[cfg(feature = "test-support")]
pub use sign::Sign;

use super::{Became, Part, RunningFilm, Studio, Unfinished};
use crate::on_its_way::OnItsWay;
use crate::own::SignGoes;
use futures::StreamExt;
use gpui::Context;
use openctrl_core::Wish;
use openctrl_core::film::{During, End, Then, during};
use openctrl_core::short::Short;
use std::sync::Arc;

const COPY: &str = "Copy";
const OPEN: &str = "Open it";
const NO_SIGN: &str = "openctrl could not show that it records, and it never records without that.";

/// What the studio remembers of recordings.
#[derive(Default)]
pub(super) struct Filming {
    /// The one that runs, until it is known what came of it.
    film: Option<Arc<dyn RunningFilm>>,
    /// What came of the last one, for the buttons and for whoever says "save it".
    pub(super) last: kept::Last,
    /// What they want with the one that is ending, said together with that.
    then: Option<(Wish, OnItsWay)>,
    system: standing::System,
    /// Where the person wants the sign, until it goes there.
    sign_goes: Option<SignGoes>,
}

#[cfg(feature = "test-support")]
impl Filming {
    pub fn stands_on(
        &mut self,
        displays: fn() -> Vec<crate::place::Display>,
        pointer: fn() -> gpui::Point<gpui::Pixels>,
    ) {
        (self.system.displays, self.system.pointer) = (displays, pointer);
    }
}

impl Studio {
    /// Once, at the start.
    pub(super) fn watches_recordings(&self, cx: &mut Context<Self>) {
        let Some(mut begun) = self.films.begun() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            while let Some(film) = begun.next().await {
                if this
                    .update(cx, |this, cx| this.filming_begins(film, cx))
                    .is_err()
                {
                    return;
                }
            }
        })
        .detach();
    }

    /// What was being recorded or saved when openctrl ended the last time. It is there, so this is only a line.
    pub(super) fn tells_what_is_unfinished(&self, cx: &mut Context<Self>) {
        let unfinished = self.ask_films(|films| Ok(films.unfinished()), cx);
        cx.spawn(async move |this, cx| {
            let unfinished = unfinished.await.unwrap_or_default();
            let text = unfinished_in_words(&unfinished);
            // The last one is the newest.
            let Some(last) = unfinished.into_iter().last() else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.filming.last.kept = Some(match last {
                    Unfinished::Recording(id) => id,
                    Unfinished::File { of, .. } => of,
                });
                this.offers_one_of(text, &[COPY, OPEN], Part::Filming, cx);
                this.pictures_have_changed(None, cx);
            });
        })
        .detach();
    }

    /// Whether one runs, also in its countdown and while its files are completed.
    pub fn is_recording(&self) -> bool {
        self.filming.film.is_some()
    }

    /// Nothing happens without one.
    pub fn sends_sign(&mut self, goes: SignGoes) -> bool {
        let is_there = self.is_recording();
        if is_there {
            self.filming.sign_goes = Some(goes);
        }
        is_there
    }

    /// What they say is for the video then, as the ears know it, too.
    pub fn records_my_voice(&self) -> bool {
        let film = self.filming.film.as_ref();
        film.is_some_and(|film| film.record().with.my_voice && film.became().is_none())
    }

    /// What was recorded is kept, as with "stop".
    pub fn stops_recording(&self) {
        if let Some(film) = &self.filming.film {
            film.stop();
        }
    }

    /// The sign comes, and stays until it is over.
    fn filming_begins(&mut self, film: Arc<dyn RunningFilm>, cx: &mut Context<Self>) {
        (self.filming.film, self.filming.then) = (Some(film.clone()), None);
        cx.spawn(async move |this, cx| {
            let end = standing::stands(&this, &film, cx).await;
            let _ = this.update(cx, |this, cx| {
                this.filming.film = None;
                this.filming_ended(end, film.record().then, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn filming_ended(&mut self, end: standing::End, then: Then, cx: &mut Context<Self>) {
        let why = end.had_no_sign.then_some(NO_SIGN);
        match end.became {
            Became::Kept { id, length, end } => {
                self.pictures_have_changed(None, cx);
                let kept = format!("Video kept, {length}");
                // They ended it themselves, or they do not know why it is over. Nobody may send half of what they wanted to show without
                // a word.
                let why = why.or((end != End::Stopped).then(|| end.in_words()));
                let mut reason = why.map(|why| format!("{kept}. {why}"));
                let said = self.filming.then.take();
                let said = said.filter(|(_, way)| !way.is_stopped()).map(|it| it.0);
                if said.is_some() || then != Then::Keep && self.engine.is_working() {
                    self.filming_goes_on(&id, reason.take(), cx); // what they wanted can take minutes
                }
                if let Some(said) = &said {
                    self.does_what_they_said(said, &id, cx);
                }
                match then {
                    Then::Keep if said.is_some() => {}
                    Then::Keep => self.filming_offers(id, reason.unwrap_or(kept), cx),
                    Then::Edit => {
                        if let Some(reason) = reason {
                            self.says_surely(reason, cx);
                        }
                        self.cuts(id, cx);
                    }
                    Then::Save => self.saves_recording(id, reason, cx),
                    Then::Copy => self.copies_recording(id, reason, cx),
                }
            }
            Became::ThrownAway(deletion) => self.filming_ended_in_the_trash(deletion, cx),
            Became::Nothing(told) => {
                if let Some(why) = told.or(why.map(str::to_owned)) {
                    self.regrets("Nothing was recorded", why, cx);
                }
            }
        }
        cx.notify();
    }

    /// Whether it was one of the few words for the recording that runs.
    pub(super) fn filming_hears(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        if self.filming_ends_and(wish, cx) {
            return true;
        }
        // "Stop" alone is not about one that is over.
        let can_be_meant = self.is_recording() || wish.short().is_none();
        let what = is_for_recording(wish).filter(|_| can_be_meant);
        what.is_some_and(|what| self.recording_hears(what, cx))
    }

    /// Whether one runs.
    pub fn recording_hears(&mut self, what: During, cx: &mut Context<Self>) -> bool {
        let Some(film) = &self.filming.film else {
            return self.hears_about_the_last(what, cx);
        };
        match what {
            During::Pause => film.pause(),
            During::GoOn => film.go_on(),
            During::Stop => film.stop(),
            During::ThrowAway => film.throw_away(),
            During::Mark => film.mark(),
        }
        cx.notify();
        true
    }

    /// "Stop", "pause" and "go on" while a task runs as well. Nobody says in a hurry which of the two they mean, so it is for both: what
    /// was recorded is kept, and a pause ends with a word. "Never mind", "enough" and "stop the task" are only about the task, and "stop
    /// recording" only about this.
    pub fn recording_hears_short(&mut self, wish: &Wish, cx: &mut Context<Self>) {
        if self.is_recording()
            && let Some(what @ (During::Stop | During::Pause | During::GoOn)) =
                names_what_to_do(wish)
        {
            self.recording_hears(what, cx);
        }
    }
}

/// One line for all of them: the recordings, which cannot be made again, and the files, which can.
fn unfinished_in_words(all: &[Unfinished]) -> String {
    let files = all.iter().filter_map(|it| match it {
        Unfinished::File { name, .. } => Some(name),
        Unfinished::Recording(_) => None,
    });
    let files: Vec<_> = files.collect();
    let missing = match files[..] {
        [] => String::new(),
        [name] => format!("“{name}” was not finished"),
        _ => format!("{} files were not finished", files.len()),
    };
    let kept = match all.len() - files.len() {
        0 => {
            let text = format!("{missing} before openctrl ended");
            return match files[..] {
                [.., newest] if files.len() > 1 => format!("{text}. “{newest}” is the newest"),
                _ => text,
            };
        }
        1 => "Your last recording was kept, although openctrl ended".to_owned(),
        count => format!("Your last {count} recordings were kept, although openctrl ended"),
    };
    match missing.is_empty() {
        true => kept,
        false => format!("{kept}. {missing}"),
    }
}

/// In the words of the person, or in their translation.
fn names_what_to_do(wish: &Wish) -> Option<During> {
    let mut texts = std::iter::once(&wish.words).chain(&wish.english);
    texts.find_map(|text| during(text))
}

/// Without a task that it could be for. "போதும்" ("enough") is no word for a recording that hears the person, because they say it while
/// they explain something. But what gets here was said to openctrl.
fn is_for_recording(wish: &Wish) -> Option<During> {
    let is_enough = || wish.short() == Some(Short::Stop) && wish.is_enough();
    names_what_to_do(wish).or_else(|| is_enough().then_some(During::Stop))
}
