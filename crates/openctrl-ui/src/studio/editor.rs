//! The editor inside the app: it opens `PhotoWindow`, is its `Host`, and gives it the sentences of the person.
//!
//! - This file brings a picture to the desk. There is one editor at a time: another picture takes the place of the one before.
//! - `editor/keep.rs` keeps every picture, so that nothing is ever lost and nobody is asked.
//! - `editor/forget.rs` lets go of the original of a picture for good.
//! - `editor/host.rs` does what the window asks the app for: copy, save, print, insert, the library.
//! - `editor/known.rs` fetches the styles and pictures that the person keeps for it.
//! - `editor/said.rs` is what the person says while the editor is in front.
//!
//! What the others rely on: after [`Studio::edits`] and [`Studio::editor_gets`] comes either [`InFront`](super::InFront), also if
//! the window was there already, or a line. Otherwise the bar waits for ever.

mod forget;
mod host;
mod keep;
mod known;
mod said;
#[cfg(test)]
mod tests;

use super::{Part, Studio};
use crate::photo::{self, PhotoWindow, ToWorkOn};
use crate::{own, panel, place};
use futures::future::Shared;
use gpui::{AnyWindowHandle, App, AppContext, Context, DisplayId, Task, Window, WindowHandle};
use keep::{Keeping, OnDesk, Place};
use known::Own;
use openctrl_core::Wish;
use openctrl_core::album::Id;
use openctrl_core::taking::Taken;
use openctrl_picture::Sheet;
use said::{Asked, Heard};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::sync::Arc;

const NOT_OPENED: &str = "I could not open this picture";
const TOO_LARGE: &str = "It is too large to be changed. You find it in your pictures, and there you can copy and save it.";
const NO_WINDOW: &str = "The window of the editor did not open. Say it once more.";

type Opened = gpui::Result<WindowHandle<PhotoWindow>>;

/// What the studio remembers of the editor.
#[derive(Default)]
pub(super) struct Editing {
    window: Option<WindowHandle<PhotoWindow>>,
    /// The picture in it.
    desk: Option<Rc<OnDesk>>,
    /// The one that was asked for last, until it is on the desk.
    next: Option<Next>,
    /// Somebody fetches it already, and looks for another one afterwards.
    opening: bool,
    keeping: Keeping,
    own: Rc<RefCell<Own>>,
    ready: Option<Shared<Task<()>>>,
    /// Said, and not carried out yet, because something is still missing for that.
    heard: VecDeque<Heard>,
    waits: bool,
    asked: Option<Asked>,
    /// What was said last, if it stopped in the middle. The next words may be the rest of it.
    half: Option<String>,
    /// The picture that went to another app last.
    inserted: Weak<OnDesk>,
    /// Why the picture is not all of what they wanted, until they have heard it.
    missing: Option<String>,
    /// The person said that it should close, so they hear that it did.
    closes_by_word: bool,
    /// For the button that opens it again.
    closed: Option<Id>,
}

/// On its way to the desk.
struct Next {
    desk: Rc<OnDesk>,
    /// It was open a moment ago, so what was done with it may be nowhere else than in the editor.
    is_back: bool,
    picture: Task<Result<ToWorkOn, String>>,
    display: Option<DisplayId>,
    /// What was said about it already.
    more: Option<Wish>,
    /// What the person has to know about it, as soon as they see it.
    missing: Option<String>,
}

impl Editing {
    /// The one in the window, if the library has it.
    pub fn open_one(&self) -> Option<Id> {
        self.desk.as_ref()?.id()
    }

    pub fn is_open(&self) -> bool {
        self.window.is_some() || self.opening
    }

    pub fn has(&self, window: AnyWindowHandle) -> bool {
        self.window
            .is_some_and(|own| own.window_id() == window.window_id())
    }
}

impl Studio {
    /// The editor opens with what was just taken, and then does what else was said.
    pub(super) fn edits(&mut self, taken: Arc<Taken>, more: String, cx: &mut Context<Self>) {
        let desk = Rc::new(OnDesk::new(Place::Taken(taken.clone())));
        self.keeps_new(&desk, cx);
        let displays = panel::numbered_displays();
        let display = place::display_of_picture(&displays, &taken.place).map(DisplayId::new);
        let missing = taken.incomplete.clone();
        let picture = self.ask(
            move |_| match Sheet::of(&taken) {
                Some(sheet) => Ok(sheet.into()),
                None => Err(TOO_LARGE.into()),
            },
            cx,
        );
        let more = Some(more).filter(|more| !more.trim().is_empty());
        let next = Next {
            desk,
            is_back: false,
            picture,
            display,
            more: more.map(Wish::from),
            missing,
        };
        self.brings_to_desk(next, cx);
    }

    /// One from the library.
    pub(super) fn opens_kept(&mut self, id: Id, cx: &mut Context<Self>) {
        let (desk, sheet) = self.in_memory(&id, cx).unzip();
        let is_there = desk.as_ref().is_some_and(|desk| self.is_on_desk(desk));
        if is_there && !self.editor.opening {
            return self.editor_comes_to_front(cx);
        }
        let pictures = self.pictures.clone();
        let (is_back, kept) = (desk.is_some(), id.clone());
        let opens = async move {
            let sheet = sheet.map_or_else(|| pictures.open(&kept), Ok)?;
            // Without it, the original is how it is now. That is no reason not to open it.
            let original = pictures.original(&kept).ok().flatten();
            Ok(ToWorkOn { sheet, original })
        };
        let opened = self.in_turn(opens, cx);
        let picture = cx.background_spawn(async move {
            opened.await.unwrap_or_else(|_| Err(super::A_FAULT.into()))
        });
        let next = Next {
            desk: desk.unwrap_or_else(|| Rc::new(OnDesk::new(Place::Kept(id)))),
            is_back,
            picture,
            display: super::with_pointer(),
            more: None,
            missing: None,
        };
        self.brings_to_desk(next, cx);
    }

    /// Any picture of the person. The library knows nothing of it.
    pub(super) fn opens_file(&mut self, file: PathBuf, cx: &mut Context<Self>) {
        let next = Next {
            desk: Rc::new(OnDesk::new(Place::File)),
            is_back: false,
            picture: self.ask(move |pictures| Ok(pictures.open_file(&file)?.into()), cx),
            display: super::with_pointer(),
            more: None,
            missing: None,
        };
        self.brings_to_desk(next, cx);
    }

    /// The button below "Closed".
    pub(super) fn editor_takes_back(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.editor.closed.take() {
            self.opens_kept(id, cx);
        }
    }

    /// The picture as it is now.
    pub(super) fn editor_keeps(&mut self, cx: &mut Context<Self>) -> Task<()> {
        self.keeps_all(cx)
    }

    /// If several come at once, the last one counts. All of them are in the library.
    fn brings_to_desk(&mut self, next: Next, cx: &mut Context<Self>) {
        self.editor.next = Some(next);
        if std::mem::replace(&mut self.editor.opening, true) {
            return;
        }
        let _begins_now = self.gets_ready(cx);
        cx.spawn(async move |this, cx| {
            while let Ok(Some(mut next)) = this.update(cx, Self::takes_next) {
                let picture = (&mut next.picture).await;
                let opens = this.update(cx, |this, cx| this.puts_on_desk(next, picture, cx));
                if let Ok(Some((desk, opens))) = opens {
                    let opened = opens.await;
                    let _ = this.update(cx, |this, cx| this.opened(desk, opened, cx));
                }
            }
        })
        .detach();
    }

    fn takes_next(&mut self, cx: &mut Context<Self>) -> Option<Next> {
        let next = self.editor.next.take();
        self.editor.opening = next.is_some();
        if next.is_none() {
            self.editor_left(cx); // if the last one could not be opened
        }
        next
    }

    /// What comes back is the window, if there was none yet.
    fn puts_on_desk(
        &mut self,
        next: Next,
        picture: Result<ToWorkOn, String>,
        cx: &mut Context<Self>,
    ) -> Option<(Rc<OnDesk>, Task<Opened>)> {
        if self.editor.next.is_some() {
            return None; // the person wants another one by now
        }
        if self.is_on_desk(&next.desk) {
            self.editor_comes_to_front(cx);
            return None;
        }
        let picture = match picture {
            Ok(picture) => picture,
            Err(why) => {
                self.regrets(NOT_OPENED, why, cx);
                return None;
            }
        };
        let desk = next.desk;
        if !next.is_back {
            desk.is_like(picture.sheet.clone());
        }
        let host = self.host_of(&desk, cx);
        // Nothing of what was said before is about this one.
        self.editor.heard = next.more.into_iter().map(Heard::with_picture).collect();
        self.editor.asked = None;
        self.editor.missing = next.missing;
        let (again, for_it) = (picture.clone(), host.clone());
        let is_shown = self.in_window(cx, |photo, window, cx| {
            photo.show(again, for_it, window, cx);
        });
        if is_shown.is_some() {
            self.is_on_screen(desk, cx);
            return None;
        }
        let (fonts, preferences) = (self.letters(cx), self.preferences.clone());
        let opens = photo::open(picture, fonts, host, preferences, next.display, cx);
        Some((desk, opens))
    }

    fn opened(&mut self, desk: Rc<OnDesk>, window: Opened, cx: &mut Context<Self>) {
        let photo = window.and_then(|window| Ok((window, window.entity(cx)?)));
        match photo {
            Ok((window, photo)) => {
                cx.observe(&photo, |this, _, cx| this.may_have_changed(cx))
                    .detach();
                self.editor.window = Some(window);
                self.is_on_screen(desk, cx);
            }
            Err(error) => {
                eprintln!("openctrl could not open its editor: {error}");
                self.regrets(NOT_OPENED, NO_WINDOW.into(), cx);
            }
        }
    }

    fn is_on_screen(&mut self, desk: Rc<OnDesk>, cx: &mut Context<Self>) {
        self.editor.keeping.lets_go(&desk);
        self.editor.desk = Some(desk);
        self.editor_comes_to_front(cx);
        self.last_look_again(None, cx); // another one of them is open now
        if let Some(missing) = self.editor.missing.take() {
            self.says(missing, cx);
        }
        self.hears_what_waits(cx);
    }

    pub(super) fn editor_comes_to_front(&mut self, cx: &mut Context<Self>) {
        if let Some(window) = self.editor.window {
            self.works_in(Part::Editor);
            own::bring_to_front(window, cx);
            cx.emit(super::InFront);
        }
    }

    /// The window is gone, or this one is no longer in it.
    fn window_closed(&mut self, desk: &Rc<OnDesk>, sheet: Sheet, cx: &mut Context<Self>) {
        let was_open = self.is_on_desk(desk);
        let by_word = was_open && std::mem::take(&mut self.editor.closes_by_word);
        if was_open {
            (self.editor.window, self.editor.desk) = (None, None);
            self.editor.heard.clear();
            self.editor.asked = None;
        }
        self.picture_left(desk, sheet, by_word, cx);
    }

    /// These are not in the library any more, so nothing of what somebody does with one could be kept. "Undo" in the library brings it
    /// back as it is now.
    pub(super) fn editor_lets_go_of(&mut self, ids: &[Id], cx: &mut Context<Self>) {
        let id = self.editor.desk.as_ref().and_then(|desk| desk.id());
        if id.is_some_and(|id| ids.contains(&id)) {
            self.in_window(cx, |_, window, _| window.remove_window());
        }
    }

    fn says_closed(&mut self, desk: &OnDesk, cx: &mut Context<Self>) {
        self.editor.closed = desk.id();
        if self.editor.closed.is_some() {
            self.offers(
                "Closed. It is in your pictures",
                "Open again",
                super::Part::Editor,
                cx,
            );
        } else {
            self.says("Closed", cx);
        }
    }

    /// With the last window, the fonts and the own pictures go.
    fn editor_left(&mut self, cx: &mut Context<Self>) {
        if !self.editor.is_open() {
            self.editor.ready = None;
            *self.editor.own.borrow_mut() = Own::default();
            self.window_left(cx);
        }
    }

    fn is_on_desk(&self, desk: &Rc<OnDesk>) -> bool {
        let now = self.editor.desk.as_ref();
        now.is_some_and(|now| Rc::ptr_eq(now, desk))
    }

    /// What is in the window, and how it is now.
    pub(super) fn on_desk(&self, cx: &App) -> Option<(Rc<OnDesk>, Sheet)> {
        let desk = self.editor.desk.clone()?;
        let photo = self.editor.window?.read(cx).ok()?;
        Some((desk, photo.sheet_to_keep()))
    }

    /// The row below has others, or they look different.
    pub(super) fn editor_shows_last(&self, cx: &mut Context<Self>) {
        self.in_window(cx, |photo, _, cx| photo.look_again(cx));
    }

    /// Nothing if there is no window.
    fn in_window<R>(
        &self,
        cx: &mut App,
        does: impl FnOnce(&mut PhotoWindow, &mut Window, &mut Context<PhotoWindow>) -> R,
    ) -> Option<R> {
        self.editor.window?.update(cx, does).ok()
    }
}
