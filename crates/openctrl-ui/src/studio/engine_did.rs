//! What the engine did last, such as making a presentation or saving a picture. "Undo that" is about the last thing, so it goes there
//! although a window is in front in which something can be taken back as well.

use super::{Part, Studio};
use crate::bar::is_still_meant;
use gpui::{App, Context};
use openctrl_core::Wish;
use openctrl_core::film::Changes;
use openctrl_core::slides::{comes_back, goes_back};
use openctrl_core::touch::takes_back;
use openctrl_picture::Sheet;
use std::time::SystemTime;

pub(super) struct EngineDid {
    since: SystemTime,
    /// The window that they worked in meanwhile. Whoever goes to one later has that in mind, and not what was done before.
    beside: Option<Work>,
    /// They have said "undo that" about it. The next one goes back one further, and "do it again" brings it back.
    is_taken_back: bool,
    what: Did,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Did {
    /// Something in an app or with a file.
    Work,
    /// The person chose how openctrl decides. Nothing brings that back once it is taken back.
    Choice,
}

/// What was in the window at that moment. Whatever is changed there later is the last thing that was done.
enum Work {
    Picture(Sheet),
    Video(Changes),
}

impl Work {
    fn is_as_before(&self, now: &Work) -> bool {
        match (self, now) {
            (Work::Picture(before), Work::Picture(now)) => before.looks_like(now),
            (Work::Video(before), Work::Video(now)) => before == now,
            _ => false,
        }
    }
}

impl Studio {
    /// It can be taken back.
    pub fn engine_did(&mut self, what: Did, cx: &mut Context<Self>) {
        self.engine_did = Some(EngineDid {
            since: SystemTime::now(),
            beside: self.work_in_front(cx),
            is_taken_back: false,
            what,
        });
    }

    /// Whether "undo that" is about the engine, whatever is in the library.
    pub(super) fn engine_was_last(&self) -> bool {
        let did = self.engine_did.as_ref();
        did.is_some_and(|did| is_still_meant(&did.since))
    }

    /// The same for the editor and the window for cutting, which know "undo that" and "do it again" themselves.
    pub(super) fn is_about_the_engine(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let mut texts = std::iter::once(&wish.words).chain(&wish.english);
        let takes_back = texts.any(|text| takes_back(text)) || goes_back(wish);
        if !self.engine_was_last() || !takes_back && !comes_back(wish) {
            return false;
        }
        let now = self.work_in_front(cx);
        let Some(did) = &mut self.engine_did else {
            return false;
        };
        let is_beside = match (&did.beside, &now) {
            (Some(before), Some(now)) => before.is_as_before(now),
            _ => false,
        };
        // The one is only about what is there, and the other about what is gone.
        let is_meant = is_beside && did.is_taken_back != takes_back;
        if is_meant {
            did.is_taken_back = takes_back;
            self.engine_gets_undo();
        }
        is_meant
    }

    /// The next "undo that" after a choice is about the window again. In the app behind it, the engine would press a key for it.
    pub(super) fn engine_gets_undo(&mut self) {
        self.engine_did = self.engine_did.take().filter(|did| did.what == Did::Work);
    }

    fn work_in_front(&self, cx: &mut App) -> Option<Work> {
        match self.in_use(cx)? {
            Part::Editor => self.on_desk(cx).map(|(_, sheet)| Work::Picture(sheet)),
            Part::Cutting => self.changes_in_cutting(cx).map(Work::Video),
            Part::Area | Part::Library | Part::Filming | Part::Saving => None,
        }
    }
}
