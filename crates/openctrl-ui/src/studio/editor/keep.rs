//! Keeps the picture in the editor, so that closing it, another picture, quitting and a crash lose nothing and nobody is asked.
//!
//! - A new picture goes into the library before anybody changes it, and then again and again while the person works: after a pause,
//!   or after [`AT_THE_LATEST`] if there is none.
//! - Everything of that runs one after the other, so an older state never replaces a newer one.
//! - What is not kept yet, or could not be kept, stays in memory. It is tried once more as soon as something else could be, and
//!   whoever opens that picture again gets it from there.
//!
//! A file of the person is not for the library. If it was changed, the finished picture is saved beside the screenshots instead, as soon
//! as they are done with it, and the file itself stays as it is. Until then a draft is put aside in the same pauses. Only if openctrl
//! breaks does anybody need it: the next start saves it ([`Studio::saves_drafts`]).

use super::Studio;
use crate::photo::is_the_same;
use crate::studio::{A_FAULT, Left, Pictures, SaveAs};
use futures::FutureExt;
use futures::channel::oneshot;
use futures::future::Shared;
use gpui::{App, AppContext, Context, Task};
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
const NOT_SAVED: &str = "I could not save what you did last";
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

/// How a picture can be found again.
enum Kept {
    Like(Sheet),
    /// This one is on its way. Until it is there, nobody knows.
    Soon(Sheet),
    /// Not as it is now.
    No,
}

/// One picture that is in the editor, or was a moment ago.
pub struct OnDesk {
    /// Only what runs in turn changes it.
    place: Arc<Mutex<Place>>,
    kept: RefCell<Kept>,
    /// How often it was on its way. Only what became of the last time counts.
    times: Cell<u64>,
    /// The person knows that it could not be kept while they worked. Once is enough, until they close it.
    told: Cell<bool>,
    /// The person wants nothing to be left of the original. So whatever is kept from now on, the original goes with it.
    forgets: Cell<bool>,
    /// What was put aside of a file, and the number of it.
    draft: RefCell<Option<(u64, Sheet)>>,
}

impl OnDesk {
    pub fn new(place: Place) -> OnDesk {
        OnDesk {
            place: Arc::new(Mutex::new(place)),
            kept: RefCell::new(Kept::No),
            times: Cell::new(0),
            told: Cell::new(false),
            forgets: Cell::new(false),
            draft: RefCell::new(None),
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

    /// Whether nobody has to do anything for this one.
    fn has(&self, sheet: &Sheet) -> bool {
        let is_there = self.is_file() || self.id().is_some();
        is_there && matches!(&*self.kept.borrow(), Kept::Like(kept) if is_the_same(kept, sheet))
    }

    /// The same, as long as the person is not done with it. Of a file, a draft is enough until then.
    fn is_safe(&self, sheet: &Sheet) -> bool {
        let draft = self.draft.borrow();
        let has_draft = matches!(&*draft, Some((_, draft)) if is_the_same(draft, sheet));
        has_draft || self.has(sheet)
    }

    fn is_on_its_way(&self) -> bool {
        matches!(*self.kept.borrow(), Kept::Soon(_))
    }

    /// So it was opened, or the person has saved a file with its marks.
    pub fn is_like(&self, sheet: Sheet) {
        *self.kept.borrow_mut() = Kept::Like(sheet);
    }

    pub fn forgets(&self, forgets: bool) {
        self.forgets.set(forgets);
    }

    /// Gives back a number for [`OnDesk::came_back`].
    fn goes(&self, sheet: Sheet) -> u64 {
        *self.kept.borrow_mut() = Kept::Soon(sheet);
        self.times.set(self.times.get() + 1);
        self.times.get()
    }

    /// Whether everything of it is kept now.
    fn came_back(&self, time: u64, is_kept: bool) -> bool {
        if time != self.times.get() {
            return false; // another one is on its way, or was
        }
        let mut kept = self.kept.borrow_mut();
        *kept = match std::mem::replace(&mut *kept, Kept::No) {
            Kept::Soon(sheet) if is_kept => Kept::Like(sheet),
            Kept::Soon(_) => Kept::No,
            other => other,
        };
        matches!(*kept, Kept::Like(_))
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
    /// Their windows are closed, and they are still on their way, or it did not work.
    unkept: Vec<(Rc<OnDesk>, Sheet)>,
    /// Waits for a pause of the person.
    watches: bool,
    /// How many files had a draft.
    drafts: u64,
}

impl Keeping {
    /// The newest state is the only one that counts.
    fn holds(&mut self, desk: &Rc<OnDesk>, sheet: Sheet) {
        self.lets_go(desk);
        self.unkept.push((desk.clone(), sheet));
    }

    pub fn lets_go(&mut self, desk: &Rc<OnDesk>) {
        self.unkept.retain(|(other, _)| !Rc::ptr_eq(other, desk));
    }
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
    pub(super) fn keeps_new(&mut self, desk: &OnDesk, cx: &mut Context<Self>) {
        let (pictures, in_library) = (self.pictures.clone(), desk.in_library());
        let kept = self.in_turn(async move { in_library(&*pictures) }, cx);
        cx.spawn(async move |this, cx| {
            let Ok(kept) = kept.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.says_what_is_behind(cx); // before this, it had no number in the library
                match kept {
                    Ok(_) => this.pictures_have_changed(None, cx),
                    Err(why) => this.regrets(NOT_KEPT, why, cx),
                }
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
            self.lets_draft_go(desk, cx);
            return Task::ready(Ok(None));
        }
        let time = desk.goes(sheet.clone());
        if !self.is_on_desk(desk) {
            self.editor.keeping.holds(desk, sheet.clone());
        }
        let fonts = self.letters(cx);
        let (pictures, in_library) = (self.pictures.clone(), desk.in_library());
        let forgets = desk.forgets.get();
        let draft = desk.draft.borrow().as_ref().map(|(number, _)| *number);
        let left = self.in_turn(
            async move {
                let id = in_library(&*pictures)?;
                let letters = fonts.await.unwrap_or_else(Letters::none);
                let left = Left::drawn(sheet, &letters, |name| pictures.own_picture(name));
                match id {
                    Some(id) => {
                        pictures.leave(&id, &left)?;
                        if forgets {
                            pictures.forget_original(&[id])?;
                        }
                        Ok(None)
                    }
                    None => {
                        let saved = pictures.save(None, &left.finished, &SaveAs::default())?;
                        if let Some(draft) = draft {
                            pictures.let_draft_go(draft);
                        }
                        Ok(Some(saved))
                    }
                }
            },
            cx,
        );
        let desk = desk.clone();
        cx.spawn(async move |this, cx| {
            let left = left.await.unwrap_or_else(|_| Err(A_FAULT.into()));
            let _ = this.update(cx, |this, cx| {
                if desk.came_back(time, left.is_ok()) {
                    this.editor.keeping.lets_go(&desk);
                }
                this.says_what_is_behind(cx);
                if left.is_ok() {
                    this.pictures_have_changed(desk.id().as_ref(), cx);
                    this.tries_again(cx);
                }
            });
            left
        })
    }

    /// The disk may have room again.
    fn tries_again(&mut self, cx: &mut Context<Self>) {
        for (desk, sheet) in self.editor.keeping.unkept.clone() {
            if desk.is_on_its_way() {
                continue;
            }
            let left = self.leaves(&desk, sheet, cx);
            cx.spawn(async move |this, cx| {
                let left = left.await;
                let _ = this.update(cx, |this, cx| {
                    if let Ok(Some(saved)) = left {
                        this.says(saved, cx); // whoever heard that it did not work has to know that it is safe, and where
                    }
                    this.editor_left(cx); // it has loaded the fonts once more
                });
            })
            .detach();
        }
    }

    /// Somebody wants to see or use pictures without the editor, so the library gets all of them as they are now. What comes back are
    /// those that it could not get. A file is none of them: it is saved when somebody is done with it, and not in the middle of the work.
    pub(in crate::studio) fn editor_keeps_first(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Task<Vec<Id>> {
        let closed = self.editor.keeping.unkept.clone().into_iter();
        let all: Vec<_> = closed.chain(self.on_desk(cx)).collect();
        let pictures = all.into_iter().filter(|(desk, _)| !desk.is_file());
        let left: Vec<_> = pictures
            .map(|(desk, sheet)| (self.leaves(&desk, sheet, cx), desk))
            .collect();
        cx.spawn(async move |_, _| {
            let mut behind = Vec::new();
            for (left, desk) in left {
                if left.await.is_err() {
                    behind.extend(desk.id());
                }
            }
            behind
        })
    }

    /// This one, if it is open or was a moment ago. The library may not have its last changes.
    pub(super) fn in_memory(&self, id: &Id, cx: &App) -> Option<(Rc<OnDesk>, Sheet)> {
        let closed = self.editor.keeping.unkept.iter().cloned();
        let mut all = self.on_desk(cx).into_iter().chain(closed);
        all.find(|(desk, _)| desk.id().as_ref() == Some(id))
    }

    /// So that nobody else uses a picture before the library has what was done with it last.
    fn says_what_is_behind(&self, cx: &App) {
        let closed = self.editor.keeping.unkept.iter().cloned();
        let all = self.on_desk(cx).into_iter().chain(closed);
        let behind = all.filter(|(desk, sheet)| !desk.has(sheet));
        let behind = behind.filter_map(|(desk, _)| desk.id()).collect();
        self.pictures.are_behind(behind);
    }

    /// Somebody did something in the window. That can have changed the picture, or only what the window shows.
    pub(super) fn may_have_changed(&mut self, cx: &mut Context<Self>) {
        self.says_what_is_behind(cx);
        if std::mem::replace(&mut self.editor.keeping.watches, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let (mut before, mut pauses) = (None::<Sheet>, 0);
            loop {
                cx.background_executor().timer(PAUSE).await;
                pauses += 1;
                let goes_on = this.update(cx, |this, cx| {
                    let now = this.on_desk(cx).filter(|(desk, now)| !desk.is_safe(now));
                    let Some((desk, now)) = now else {
                        return false;
                    };
                    if desk.is_on_its_way() {
                        return true; // on a slow disk, one after the other
                    }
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
        let left = match desk.is_file() {
            true => self.puts_aside(&desk, sheet, cx),
            false => self.leaves(&desk, sheet, cx),
        };
        cx.spawn(async move |this, cx| {
            if let Err(why) = left.await
                && !desk.told.replace(true)
            {
                let _ = this.update(cx, |this, cx| this.regrets(NOT_KEPT, why, cx));
            }
        })
        .detach();
    }

    /// A draft of a file that the person still works on, in the place of the one before.
    fn puts_aside(
        &mut self,
        desk: &OnDesk,
        sheet: Sheet,
        cx: &mut Context<Self>,
    ) -> Task<Result<Option<String>, String>> {
        let before = desk.draft.borrow().as_ref().map(|(number, _)| *number);
        let number = before.unwrap_or_else(|| {
            self.editor.keeping.drafts += 1;
            self.editor.keeping.drafts
        });
        *desk.draft.borrow_mut() = Some((number, sheet.clone()));
        let (pictures, fonts) = (self.pictures.clone(), self.letters(cx));
        let done = self.in_turn(
            async move {
                let letters = fonts.await.unwrap_or_else(Letters::none);
                let left = Left::drawn(sheet, &letters, |name| pictures.own_picture(name));
                pictures.keep_draft(number, &left.finished)
            },
            cx,
        );
        cx.background_spawn(async move {
            let done = done.await.unwrap_or_else(|_| Err(A_FAULT.into()));
            done.map(|()| None)
        })
    }

    /// The person is done with the file, or has saved it.
    pub(super) fn lets_draft_go(&mut self, desk: &OnDesk, cx: &Context<Self>) {
        if let Some((number, _)) = desk.draft.take() {
            let pictures = self.pictures.clone();
            let gone = async move {
                pictures.let_draft_go(number);
                Ok(())
            };
            drop(self.in_turn(gone, cx)); // it runs also if nobody waits
        }
    }

    /// At the start, for what an openctrl that broke has left behind. Closing the file would have saved it, so this does.
    pub(crate) fn saves_drafts(&mut self, cx: &mut Context<Self>) {
        let saved = self.in_turn(
            {
                let pictures = self.pictures.clone();
                async move { Ok(pictures.save_drafts()) }
            },
            cx,
        );
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(saved))) = saved.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| match saved {
                Ok(told) => this.says(told, cx),
                Err(why) => this.regrets(NOT_SAVED, why, cx),
            });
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
                    Ok(Some(saved)) => this.says(saved, cx),
                    Ok(None) if by_word => this.says_closed(&desk, cx),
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
