//! Keeps the picture in the editor, so that closing it, another picture, quitting and a crash lose nothing and nobody is asked.
//!
//! - A new picture goes into the library before anybody changes it, and then again and again while the person works: after a pause,
//!   or after [`AT_THE_LATEST`] if there is none.
//! - Everything of that runs one after the other, so an older state never replaces a newer one.
//! - What could not be kept stays in memory, and is tried once more as soon as something else could be.
//!
//! A file of the person is not for the library. If it was changed, the finished picture is saved beside the screenshots instead, and
//! the file itself stays as it is.

use super::Studio;
use super::known::Own;
use crate::photo::is_the_same;
use crate::studio::{A_FAULT, Left, Pictures, SaveAs};
use futures::FutureExt;
use futures::channel::oneshot;
use futures::future::Shared;
use gpui::{AppContext, Context, Task};
use openctrl_core::album::Id;
use openctrl_core::taking::Taken;
use openctrl_picture::{Letters, Sheet};
use std::cell::{Cell, RefCell};
use std::panic::AssertUnwindSafe;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Nobody notices the work of it in a pause.
pub(super) const PAUSE: Duration = Duration::from_secs(2);
/// In pauses, for somebody who makes none.
pub(super) const AT_THE_LATEST: usize = 5;

const NOT_KEPT: &str = "I could not keep this picture";
const TRIED_AGAIN: &str =
    "I keep it here until openctrl ends, and try it again with the next picture.";

/// Where a picture of the editor lives.
pub enum Place {
    /// Only here so far, because keeping it has not worked yet.
    Taken(Arc<Taken>),
    Kept(Id),
    /// It came from a file of the person.
    File,
}

/// One picture that is in the editor, or was a moment ago.
pub struct OnDesk {
    /// Only what runs in turn changes it.
    place: Arc<Mutex<Place>>,
    /// As it can be found again.
    kept: RefCell<Sheet>,
    /// The person knows that it could not be kept while they worked. Once is enough, until they close it.
    told: Cell<bool>,
}

impl OnDesk {
    pub fn new(place: Arc<Mutex<Place>>, sheet: Sheet) -> OnDesk {
        OnDesk {
            place,
            kept: RefCell::new(sheet),
            told: Cell::new(false),
        }
    }

    /// Nothing if the library does not have it.
    pub fn id(&self) -> Option<Id> {
        match &*self.place.lock().unwrap_or_else(PoisonError::into_inner) {
            Place::Kept(id) => Some(id.clone()),
            Place::Taken(_) | Place::File => None,
        }
    }

    pub fn is_file(&self) -> bool {
        matches!(
            *self.place.lock().unwrap_or_else(PoisonError::into_inner),
            Place::File
        )
    }

    fn has(&self, sheet: &Sheet) -> bool {
        (self.is_file() || self.id().is_some()) && is_the_same(&self.kept.borrow(), sheet)
    }

    /// For a file that the person has saved with its marks.
    pub fn is_saved(&self, sheet: Sheet) {
        *self.kept.borrow_mut() = sheet;
    }

    /// For the background: puts it into the library if it is not there yet.
    pub fn in_library(&self) -> impl FnOnce(&dyn Pictures) -> Result<Option<Id>, String> + use<> {
        let place = self.place.clone();
        move |pictures| put_into_library(&place, pictures)
    }
}

fn put_into_library(place: &Mutex<Place>, pictures: &dyn Pictures) -> Result<Option<Id>, String> {
    let taken = match &*place.lock().unwrap_or_else(PoisonError::into_inner) {
        Place::Taken(taken) => taken.clone(),
        Place::Kept(id) => return Ok(Some(id.clone())),
        Place::File => return Ok(None),
    };
    let id = pictures.keep(&taken)?;
    *place.lock().unwrap_or_else(PoisonError::into_inner) = Place::Kept(id.clone());
    Ok(Some(id))
}

/// What the editor remembers to keep everything.
#[derive(Default)]
pub struct Keeping {
    /// Over as soon as the last thing is that runs in turn.
    last: Option<Shared<oneshot::Receiver<()>>>,
    /// It did not work, and their windows are closed.
    unkept: Vec<(Rc<OnDesk>, Sheet)>,
    /// Waits for a pause of the person.
    watches: bool,
}

impl Studio {
    /// Runs it after everything that came here before, and to its end, also if nobody waits for it.
    pub(super) fn in_turn<T: Send + 'static>(
        &mut self,
        work: impl Future<Output = Result<T, String>> + Send + 'static,
        cx: &Context<Self>,
    ) -> oneshot::Receiver<Result<T, String>> {
        let (over, is_over) = oneshot::channel();
        let before = self.editor.keeping.last.replace(is_over.shared());
        let (send, done) = oneshot::channel();
        cx.background_spawn(async move {
            if let Some(before) = before {
                let _ = before.await;
            }
            let result = AssertUnwindSafe(work).catch_unwind().await;
            let _ = send.send(result.unwrap_or_else(|_| Err(A_FAULT.into())));
            drop(over);
        })
        .detach();
        done
    }

    /// Right after it was taken, whatever becomes of it.
    pub(super) fn keeps_new(&mut self, place: Arc<Mutex<Place>>, cx: &mut Context<Self>) {
        let pictures = self.pictures.clone();
        let kept = self.in_turn(async move { put_into_library(&place, &*pictures) }, cx);
        cx.spawn(async move |this, cx| {
            let Ok(kept) = kept.await else { return };
            let _ = this.update(cx, |this, cx| match kept {
                Ok(_) => this.library_has_changed(cx),
                Err(why) => this.regrets(NOT_KEPT, why, cx),
            });
        })
        .detach();
    }

    /// As it is now. What comes back says where the finished picture of a file was saved, and is over when everything is done.
    pub(super) fn leaves(
        &mut self,
        desk: &Rc<OnDesk>,
        sheet: Sheet,
        cx: &mut Context<Self>,
    ) -> Task<Result<Option<String>, String>> {
        if desk.has(&sheet) {
            return Task::ready(Ok(None));
        }
        let fonts = self.letters(cx);
        let is_ready = self
            .editor
            .ready
            .as_ref()
            .is_some_and(|ready| ready.peek().is_some());
        let own = is_ready.then(|| self.editor.known.borrow().own.pictures.clone());
        let (pictures, place, now) = (self.pictures.clone(), desk.place.clone(), sheet.clone());
        let left = self.in_turn(
            async move {
                let id = put_into_library(&place, &*pictures)?;
                let letters = fonts.await.unwrap_or_else(Letters::none);
                let own = own.unwrap_or_else(|| Own::read(&*pictures).pictures);
                let left = Left::with(now, &letters, &own);
                match id {
                    Some(id) => pictures.leave(&id, &left).map(|()| None),
                    None => pictures
                        .save(None, &left.finished, &SaveAs::default())
                        .map(Some),
                }
            },
            cx,
        );
        let desk = desk.clone();
        cx.spawn(async move |this, cx| {
            let left = left.await.unwrap_or_else(|_| Err(A_FAULT.into()));
            let _ = this.update(cx, |this, cx| {
                if left.is_ok() {
                    desk.is_saved(sheet);
                    this.library_has_changed(cx);
                    this.tries_again(cx);
                } else if !this.is_on_desk(&desk) {
                    let unkept = &mut this.editor.keeping.unkept;
                    unkept.retain(|(other, _)| !Rc::ptr_eq(other, &desk));
                    unkept.push((desk, sheet));
                }
            });
            left
        })
    }

    /// The disk may have room again.
    fn tries_again(&mut self, cx: &mut Context<Self>) {
        for (desk, sheet) in std::mem::take(&mut self.editor.keeping.unkept) {
            let left = self.leaves(&desk, sheet, cx);
            cx.spawn(async move |this, cx| {
                let _ = left.await;
                let _ = this.update(cx, Self::editor_left); // it has loaded the fonts once more
            })
            .detach();
        }
    }

    /// If its last changes could not be kept, they are here.
    pub(super) fn takes_unkept(&mut self, id: &Id) -> Option<(Rc<OnDesk>, Sheet)> {
        let unkept = &mut self.editor.keeping.unkept;
        let place = unkept
            .iter()
            .position(|(desk, _)| desk.id().as_ref() == Some(id))?;
        Some(unkept.remove(place))
    }

    /// Somebody did something in the window. That can have changed the picture, or only what the window shows.
    pub(super) fn may_have_changed(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.editor.keeping.watches, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let (mut before, mut pauses) = (None::<Sheet>, 0);
            loop {
                cx.background_executor().timer(PAUSE).await;
                pauses += 1;
                let goes_on = this.update(cx, |this, cx| {
                    let now = this
                        .on_desk(cx)
                        .filter(|(desk, now)| !desk.is_file() && !desk.has(now));
                    let Some((desk, now)) = now else {
                        return false;
                    };
                    let rests = before
                        .as_ref()
                        .is_some_and(|before| is_the_same(before, &now));
                    if rests || pauses >= AT_THE_LATEST {
                        this.leaves_in_a_pause(desk, now, cx);
                        return false;
                    }
                    before = Some(now);
                    true
                });
                if !goes_on.unwrap_or(false) {
                    break;
                }
            }
            let _ = this.update(cx, |this, _| this.editor.keeping.watches = false);
        })
        .detach();
    }

    fn leaves_in_a_pause(&mut self, desk: Rc<OnDesk>, sheet: Sheet, cx: &mut Context<Self>) {
        let left = self.leaves(&desk, sheet, cx);
        cx.spawn(async move |this, cx| {
            if let Err(why) = left.await
                && !desk.told.replace(true)
            {
                let _ = this.update(cx, |this, cx| this.regrets(NOT_KEPT, why, cx));
            }
        })
        .detach();
    }

    /// The window is closed, or shows another picture now.
    pub(super) fn picture_left(
        &mut self,
        desk: &Rc<OnDesk>,
        sheet: Sheet,
        by_word: bool,
        cx: &mut Context<Self>,
    ) {
        let (left, desk) = (self.leaves(desk, sheet, cx), desk.clone());
        cx.spawn(async move |this, cx| {
            let left = left.await;
            let _ = this.update(cx, |this, cx| {
                match left {
                    Ok(Some(saved)) => this.says(saved),
                    Ok(None) if by_word => this.says_closed(&desk),
                    Ok(None) => {}
                    Err(why) => this.regrets(NOT_KEPT, format!("{why} {TRIED_AGAIN}"), cx),
                }
                this.editor_left(cx);
            });
        })
        .detach();
    }

    /// Before openctrl ends. What comes back is over when everything is kept that can be.
    pub(super) fn keeps_all(&mut self, cx: &mut Context<Self>) -> Task<()> {
        if let Some((desk, sheet)) = self.on_desk(cx) {
            self.leaves(&desk, sheet, cx).detach();
        }
        self.tries_again(cx);
        let last = self.editor.keeping.last.clone();
        cx.background_spawn(async move {
            if let Some(last) = last {
                let _ = last.await;
            }
        })
    }
}
