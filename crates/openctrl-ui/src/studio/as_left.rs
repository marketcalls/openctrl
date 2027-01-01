//! What the windows for one picture or one video and the library need from each other. The same one can be in both: open there, and as a
//! card in the library. What is made of a video goes through [`Studio::ask_films_as_left`] instead.
//!
//! - Whoever uses a picture without the editor gets it through [`AsLeft`], never straight from [`Pictures`]. Somebody may have hidden
//!   something in it a moment ago, and the library does not know that yet.
//! - After something has changed in the library, [`Studio::pictures_have_changed`] tells all three windows.

use super::{A_FAULT, Finished, Pictures, Studio, Told};
use gpui::{Context, Task};
use openctrl_core::album::Id;

const NOT_KEPT_YET: &str = "I could not keep what you did with this one last, and without that it may show what you have hidden.\n\
                            Say “open it”, and use it from there.";

/// The library, as somebody has left the pictures in it.
pub(crate) struct AsLeft<'a> {
    /// For everything but a picture itself and its words.
    pub pictures: &'a dyn Pictures,
    /// What was done with these last is not in the library.
    behind: &'a [Id],
}

impl AsLeft<'_> {
    pub fn finished(&self, id: &Id) -> Result<Finished, String> {
        self.is_kept(id)?;
        self.pictures.finished(id)
    }

    pub fn words(&self, id: &Id) -> Result<String, String> {
        self.is_kept(id)?;
        self.pictures.words(id)
    }

    /// What somebody did last has to be in there, because that is all that is left.
    pub fn forget_original(&self, id: &Id) -> Told {
        self.is_kept(id)?;
        self.pictures.forget_original(std::slice::from_ref(id))
    }

    fn is_kept(&self, id: &Id) -> Result<(), String> {
        match self.behind.contains(id) {
            true => Err(NOT_KEPT_YET.into()),
            false => Ok(()),
        }
    }
}

impl Studio {
    /// As [`Studio::ask`], after everything that is in the editor or in the window for cutting now, or was a moment ago, is in the library.
    pub(super) fn ask_as_left<T: Send + 'static>(
        &mut self,
        work: impl FnOnce(&AsLeft) -> Result<T, String> + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Task<Result<T, String>> {
        let (pictures, videos) = (self.editor_keeps_first(cx), self.videos_keep_first(cx));
        cx.spawn(async move |this, cx| {
            let mut behind = pictures.await;
            behind.extend(videos.await);
            let works = move |pictures: &dyn Pictures| {
                let behind = &behind;
                work(&AsLeft { pictures, behind })
            };
            match this.update(cx, |this, cx| this.ask(works, cx)) {
                Ok(done) => done.await,
                Err(_) => Err(A_FAULT.into()), // openctrl has ended
            }
        })
    }

    /// One is new, gone, or looks different now. `which` is that one, if only its window has changed it.
    pub(super) fn pictures_have_changed(&mut self, which: Option<&Id>, cx: &mut Context<Self>) {
        self.last_look_again(which, cx);
        self.library_looks_again(cx);
    }
}
