//! What is known about the picture before, so that "keep this as my report picture" and "undo that" mean something. It holds no
//! picture, only how it was taken and what came of it.

use super::{Taking, presets};
use crate::ending::Problem;
use crate::job::Ended;
use openctrl_core::album::Id;
use openctrl_core::film::Record;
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
    /// When a picture or a video found no place in another app.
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
    deed: Deed,
    /// Once it is taken back, and when.
    went: Option<(Went, SystemTime)>,
}

/// Something that can be taken back.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::engine) enum Deed {
    Saved(Id),
    /// The presets, as they were before.
    Presets(Presets),
}

/// What brings it back after "undo that".
#[derive(Clone, Debug)]
pub(in crate::engine) enum Went {
    /// With the number of its deletion.
    Saved(u64),
    /// The presets, as they were until then.
    Presets(Presets),
}

impl Last {
    /// Nobody leaves anything half done in here.
    fn known(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn was_taken(&self, taking: &Taking) {
        self.known().way = Some(presets::way(taking));
    }

    /// So "keep this as my lesson video" is about it.
    pub(in crate::engine) fn was_recorded(&self, record: &Record) {
        self.known().way = Some(record.way().ok_or(NoPreset));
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
            deed,
            went: None,
        });
    }

    /// What came of the command with these words, if that can be taken back. Nothing in it if that was done already.
    pub(super) fn to_take_back(&self, words: &str) -> Option<Option<Deed>> {
        let known = self.known();
        let did = known.did.as_ref().filter(|did| did.words == words);
        did.map(|did| did.went.is_none().then(|| did.deed.clone()))
    }

    /// What "do it again" can be about, and since when it is gone.
    pub(super) fn to_do_again(&self) -> Option<(Went, SystemTime)> {
        self.known().did.as_ref()?.went.clone()
    }

    /// Tries to put something into another app. If it found no place, "insert it" means it from then on.
    pub(super) fn inserts(
        &self,
        insert: impl FnOnce() -> Result<Ended, Problem>,
    ) -> Result<Ended, Problem> {
        self.may_be_inserted_again(false);
        let ended = insert();
        let is_gone = |ended: &Ended| ended.in_part || ended.wrote;
        self.may_be_inserted_again(!ended.as_ref().is_ok_and(is_gone));
        ended
    }

    /// Whether it can still go somewhere with the same words. Not if the key went out, because it may be there already.
    fn may_be_inserted_again(&self, may: bool) {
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

    pub(super) fn is_taken_back(&self, went: Went) {
        if let Some(did) = &mut self.known().did {
            did.went = Some((went, SystemTime::now()));
        }
    }

    pub(super) fn is_back(&self) {
        if let Some(did) = &mut self.known().did {
            did.went = None;
        }
    }
}
