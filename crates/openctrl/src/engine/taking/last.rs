//! What is known about the picture before, so that "keep this as my report picture" and "undo that" mean something. It holds no
//! picture, only how it was taken and what came of it.

use super::{Taking, presets};
use crate::engine::JUST_DONE;
use crate::slides;
use openctrl_core::album::Id;
use openctrl_core::preset::{Presets, SavedAs, Way};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

/// One for all commands. Clones belong together.
#[derive(Clone, Default)]
pub struct Last(Arc<Mutex<Known>>);

#[derive(Default)]
struct Known {
    /// How it was taken, as long as they have asked for nothing else since.
    way: Option<Result<Way, NoPreset>>,
    /// For the area that the person draws right now.
    saved_as: Option<SavedAs>,
    did: Option<Did>,
    /// What "do it again" means, as long as they have asked for nothing else since.
    taken_back: Option<(slides::Deed, SystemTime)>,
    /// When a picture found no place in another app.
    not_inserted: Option<SystemTime>,
}

/// So long the person looks for a place where the picture can go.
const LOOKS_FOR_A_PLACE: Duration = Duration::from_secs(10 * 60);

/// It shows something that is there only this once, such as one button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct NoPreset;

struct Did {
    /// Of the command that did it.
    words: String,
    /// Nothing once it is taken back.
    deed: Option<Deed>,
}

/// Something that can be taken back.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::engine) enum Deed {
    Saved(Id),
    /// The presets, as they were before.
    Presets(Presets),
    /// It knows by itself whether it was taken back.
    Slides(slides::Deed),
}

impl Last {
    /// Nobody leaves anything half done in here.
    fn known(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn was_taken(&self, taking: &Taking) {
        self.known().way = Some(presets::way(taking));
    }

    pub(super) fn way(&self) -> Option<Result<Way, NoPreset>> {
        self.known().way.clone()
    }

    /// From now on, "this" is no picture any more.
    pub(super) fn is_about_something_else(&self) {
        let mut known = self.known();
        (known.way, known.saved_as) = (None, None);
    }

    /// Only the window for it knows the area, and it knows nothing of the kind of file.
    pub(super) fn waits_for_an_area(&self, saved_as: Option<SavedAs>) {
        self.known().saved_as = saved_as;
    }

    pub(super) fn area_is_there(&self) -> Option<SavedAs> {
        self.known().saved_as.take()
    }

    pub(super) fn did(&self, words: &str, deed: Deed) {
        self.known().did = Some(Did {
            words: words.into(),
            deed: Some(deed),
        });
    }

    /// What came of the command with these words, if that can be taken back. Nothing in it if that was done already.
    pub(super) fn to_take_back(&self, words: &str) -> Option<Option<Deed>> {
        let known = self.known();
        let did = known.did.as_ref().filter(|did| did.words == words);
        did.map(|did| did.deed.clone())
    }

    /// Whether the picture can still go somewhere with the same words. Not if the key went out, because it may be there already.
    pub(super) fn may_be_inserted_again(&self, may: bool) {
        self.known().not_inserted = may.then(SystemTime::now);
    }

    pub(super) fn waits_for_a_place(&self) -> bool {
        let since = self.known().not_inserted;
        let ago = since.and_then(|since| since.elapsed().ok());
        ago.is_some_and(|ago| ago < LOOKS_FOR_A_PLACE)
    }

    #[cfg(test)]
    pub(super) fn was_long_ago(&self) {
        let since = &mut self.known().not_inserted;
        *since = since.map(|since| since - LOOKS_FOR_A_PLACE);
    }

    pub(super) fn is_taken_back(&self) {
        if let Some(did) = &mut self.known().did {
            did.deed = None;
        }
    }

    pub(super) fn can_be_done_again(&self, deed: &slides::Deed) {
        self.known().taken_back = Some((deed.clone(), SystemTime::now()));
    }

    /// Only once, because whatever they say next, the one after that is about something else.
    pub(super) fn to_do_again(&self) -> Option<slides::Deed> {
        let (deed, since) = self.known().taken_back.take()?;
        let is_recent = since.elapsed().is_ok_and(|ago| ago < JUST_DONE);
        is_recent.then_some(deed)
    }
}
