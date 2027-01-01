//! Keeps what the person does with a video, so that closing it, another video, quitting and a crash lose nothing and nobody is asked.
//!
//! - Every change is here at once, and is written down beside the recording in the background, one after the other.
//! - What could not be written down stays in memory. It is tried again with the next change, before anything is made of the video, and
//!   before openctrl ends. Whoever opens that video again gets it from here.
//! - Nothing is made of a video as long as its last change is not written down, because it could show what was hidden a moment ago. So
//!   whoever uses one asks with [`Studio::ask_films_as_left`].

use crate::studio::{A_FAULT, Films, Studio, caught};
use futures::FutureExt;
use futures::channel::oneshot;
use futures::future::join_all;
use gpui::{AppContext, Context, Task};
use openctrl_core::album::Id;
use openctrl_core::film::{Changes, Steps};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub(super) const NOT_KEPT: &str = "I could not keep what you did with this video";
const TRIED_AGAIN: &str =
    "I keep it here until openctrl ends, and try it again with the next change.";
const SHOWS_WHAT_IS_HIDDEN: &str = "I could not keep what you did with this video last, and without that it may show what you have \
                                    hidden.";

/// The last changes of each video that are not written down yet, or could not be.
#[derive(Clone, Default)]
pub struct NotKept(Arc<Mutex<Vec<Arc<Last>>>>);

pub struct Last {
    id: Id,
    pub changes: Changes,
    pub steps: Steps,
}

impl NotKept {
    /// In the middle of what the window does, so that nobody can come in between.
    pub fn add(&self, id: &Id, changes: Changes, steps: Steps) {
        let last = Arc::new(Last {
            id: id.clone(),
            changes,
            steps,
        });
        let mut all = self.all();
        all.retain(|it| it.id != *id);
        all.push(last);
    }

    pub fn of(&self, id: &Id) -> Option<Arc<Last>> {
        self.all().iter().find(|it| it.id == *id).cloned()
    }

    fn ids(&self) -> Vec<Id> {
        self.all().iter().map(|it| it.id.clone()).collect()
    }

    /// In the background. Nobody waits for the others while it writes.
    fn writes_down(&self, id: &Id, films: &dyn Films) -> Result<(), String> {
        let Some(last) = self.of(id) else {
            return Ok(()); // it was done with another one
        };
        caught(|| films.keep_changes(id, &last.changes, &last.steps))?;
        // Something newer of the same video stays.
        self.all().retain(|it| !Arc::ptr_eq(it, &last));
        Ok(())
    }

    fn all(&self) -> MutexGuard<'_, Vec<Arc<Last>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Studio {
    /// Writes the last changes of this video down. What comes back is over when they are, or says why they could not be.
    pub(in crate::studio) fn keeps_video(
        &mut self,
        id: &Id,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), String>> {
        if self.cutting.not_kept.of(id).is_none() {
            return Task::ready(Ok(()));
        }
        let before = self.cutting.keeping.take();
        let (films, not_kept) = (self.films.clone(), self.cutting.not_kept.clone());
        let (told, comes) = oneshot::channel();
        let (changed, have_changed) = oneshot::channel();
        let id = id.clone();
        // All of it in the background, because nothing else goes on any more while openctrl ends.
        let keeps = cx.background_spawn(async move {
            if let Some(before) = before {
                before.await;
            }
            let mut written = Vec::new();
            let kept = not_kept.writes_down(&id, &*films);
            if kept.is_ok() {
                written.push(id);
                let mut others = not_kept.ids();
                others.retain(|it| not_kept.writes_down(it, &*films).is_ok());
                written.extend(others);
            }
            let _ = told.send(kept); // or nobody waits for it
            let _ = changed.send(written);
        });
        self.cutting.keeping = Some(keeps.shared());
        cx.spawn(async move |this, cx| {
            for id in have_changed.await.unwrap_or_default() {
                let _ = this.update(cx, |this, cx| this.pictures_have_changed(Some(&id), cx));
            }
        })
        .detach();
        cx.background_spawn(async move { comes.await.unwrap_or_else(|_| Err(A_FAULT.into())) })
    }

    /// The same for all of them. Those that could not be written down come back.
    pub(in crate::studio) fn videos_keep_first(&mut self, cx: &mut Context<Self>) -> Task<Vec<Id>> {
        let ids = self.cutting.not_kept.ids();
        let keeps: Vec<_> = ids.iter().map(|id| self.keeps_video(id, cx)).collect();
        cx.background_spawn(async move {
            let kept = join_all(keeps).await;
            let all = ids.into_iter().zip(kept);
            all.filter(|(_, kept)| kept.is_err())
                .map(|(id, _)| id)
                .collect()
        })
    }

    /// As [`Studio::ask_films`], for whatever shows this video outside its window: after its last changes are written down, and not at all
    /// if that does not work.
    pub(in crate::studio) fn ask_films_as_left<T: Send + 'static>(
        &mut self,
        id: &Id,
        work: impl FnOnce(&dyn Films) -> Result<T, String> + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Task<Result<T, String>> {
        let kept = self.keeps_video(id, cx);
        cx.spawn(async move |this, cx| {
            let kept = kept.await;
            kept.map_err(|why| format!("{SHOWS_WHAT_IS_HIDDEN}\n{why}"))?;
            match this.update(cx, |this, cx| this.ask_films(work, cx)) {
                Ok(done) => done.await,
                Err(_) => Err(A_FAULT.into()), // openctrl has ended
            }
        })
    }

    /// A change that is not kept is nothing that somebody may find out later.
    pub(super) fn tells_not_kept(&mut self, why: &str, cx: &mut Context<Self>) {
        self.regrets(NOT_KEPT, format!("{why}\n{TRIED_AGAIN}"), cx);
    }
}
