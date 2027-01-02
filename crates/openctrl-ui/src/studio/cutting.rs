//! The window for cutting inside the app: it opens `FilmWindow`, is its `Host`, and gives it the sentences of the person.
//!
//! - This file brings a video into the window and takes it out again. There is one window at a time: another video takes the place of the
//!   one before.
//! - `cutting/aloud.rs` tells the ears when the video plays, and makes it silent for whoever speaks.
//! - `cutting/keep.rs` writes down what was done with a video, and lets nobody use it before.
//! - `cutting/host.rs` does what the window asks the app for.
//! - `cutting/said.rs` is what the person says while the window is in front.
//!
//! What this part may rely on:
//!
//! - [`Films::open`](super::Films::open) brings everything that the window needs, with its files open. Files stay open until
//!   [`Files::close`](crate::film::Files::close) is back.
//! - [`FilmWindow`] carries out orders and keeps every change by itself. `editor.rs` and its folder are the same for pictures, and the
//!   pattern to follow.
//! - [`Studio::saves_video`] and [`Studio::copies_video`] go on without the window.
//!
//! What the others rely on:
//!
//! - After [`Studio::cuts`] and [`Studio::cutting_gets`] comes either [`InFront`] or a line. Otherwise the bar waits for ever.
//! - Whoever moves the folder of a recording waits for [`Studio::cutting_lets_go_of`] before.
//! - A video of the library always opens here, and never in the editor for pictures.

mod aloud;
mod host;
mod keep;
mod said;
#[cfg(test)]
mod tests;

pub use aloud::{Beside, Plays, SAY_AGAIN};

use super::{InFront, Part, Studio};
use crate::film::{self, Files, FilmWindow, ToCut};
use crate::own;
use aloud::Aloud;
use futures::FutureExt;
use futures::channel::oneshot;
use futures::future::{Shared, join_all};
use futures::lock::Mutex;
use gpui::{AnyWindowHandle, App, AppContext, Context, Task, Window, WindowHandle};
use keep::NotKept;
use openctrl_core::Wish;
use openctrl_core::album::Id;
use openctrl_core::film::Changes;
use said::Hearing;
use std::rc::Rc;
use std::time::Instant;

const NOT_OPENED: &str = "I could not open this video";
const NO_WINDOW: &str = "The window for cutting did not open. Say it once more.";
const CLOSED: &str = "Closed. It is in your pictures";

/// What the studio remembers of the window for cutting.
#[derive(Default)]
pub(super) struct Cutting {
    window: Option<WindowHandle<FilmWindow>>,
    /// The video in it.
    id: Option<Id>,
    /// Which of the openings that was. The app hears a moment later that a window was closed, and by then the same video may be open
    /// again.
    shown: usize,
    /// How often one was to be opened, so that only the last one of them comes.
    times: usize,
    opening: Option<Opening>,
    /// The files of those that were closed, until they are free.
    closing: Option<Shared<Task<()>>>,
    not_kept: NotKept,
    /// One after the other, or an older state could take the place of a newer one.
    keeping: Option<Shared<Task<()>>>,
    /// To read a picture can need the whole computer for some seconds, so nobody reads two at the same time.
    reading: Rc<Mutex<()>>,
    hearing: Hearing,
    aloud: Aloud,
    /// The person said that it should close, so they hear that it did.
    closes_by_word: bool,
    /// For the button that opens it again.
    closed: Option<Id>,
}

struct Opening {
    id: Id,
    /// What they want done there, said before it was open.
    then: Vec<Wish>,
    /// Nobody opens its files any more, whatever came of it.
    over: Shared<oneshot::Receiver<()>>,
}

impl Cutting {
    pub fn open_one(&self) -> Option<Id> {
        self.id.clone()
    }

    pub fn is_open(&self) -> bool {
        self.window.is_some() || self.opening.is_some()
    }

    pub fn has(&self, window: AnyWindowHandle) -> bool {
        self.window
            .is_some_and(|own| own.window_id() == window.window_id())
    }
}

impl Studio {
    /// The window opens with this video of the library, as it was left.
    pub(super) fn cuts(&mut self, id: Id, cx: &mut Context<Self>) {
        let is_on_its_way = |opening: &Opening| opening.id == id;
        if self.cutting.opening.as_ref().is_some_and(is_on_its_way) {
            return;
        }
        self.cutting.times += 1;
        self.cutting.opening = None;
        if self.cutting.id.as_ref() == Some(&id) && self.has_film_window(cx) {
            return self.cutting_comes_to_front(cx);
        }
        let time = self.cutting.times;
        let (is_over, over) = oneshot::channel();
        self.cutting.opening = Some(Opening {
            id: id.clone(),
            then: Vec::new(),
            over: over.shared(),
        });
        let kept = self.keeps_video(&id, cx);
        cx.spawn(async move |this, cx| {
            let _ = kept.await; // what could not be kept is still here, see `as_left`
            let wanted = id.clone();
            let opens = this.update(cx, |this, cx| {
                this.ask_films(move |films| films.open(&wanted), cx)
            });
            let Ok(opens) = opens else { return };
            let film = opens.await;
            let window = this.update(cx, |this, cx| {
                if this.cutting.times != time {
                    // The person wants another one by now.
                    if let Ok(film) = film {
                        this.closes(film.into_files(), cx);
                    }
                    return None;
                }
                this.cutting_shows(&id, film, cx)
            });
            if let Ok(Some(window)) = window {
                let window = window.await;
                let _ = this.update(cx, |this, cx| this.cutting_opened(id, time, window, cx));
            }
            drop(is_over);
        })
        .detach();
    }

    /// The same, and then what they have said is done there.
    pub(super) fn cuts_and(&mut self, id: Id, wish: &Wish, cx: &mut Context<Self>) {
        self.cuts(id, cx);
        match &mut self.cutting.opening {
            Some(opening) => opening.then.push(wish.clone()),
            None => {
                self.cutting_hears(wish, cx);
            }
        }
    }

    /// What comes back is the window, if there was none yet.
    fn cutting_shows(
        &mut self,
        id: &Id,
        film: Result<ToCut, String>,
        cx: &mut Context<Self>,
    ) -> Option<Task<gpui::Result<WindowHandle<FilmWindow>>>> {
        let film = match film {
            Ok(film) => self.as_left(id, film),
            Err(why) => {
                self.cutting.opening = None;
                self.regrets(NOT_OPENED, why, cx);
                self.window_left(cx);
                return None;
            }
        };
        let time = self.cutting.times;
        let host = self.host_of_video(id, time, cx);
        if let Some(window) = self.cutting.window
            && self.has_film_window(cx)
        {
            let shown = window.update(cx, |window, _, cx| window.show(film, host, cx));
            if shown.is_ok() {
                self.cutting_is_on_screen(id.clone(), cx);
            }
            return None;
        }
        let preferences = self.preferences.clone();
        Some(film::open(
            film,
            host,
            preferences,
            super::with_pointer(),
            cx,
        ))
    }

    /// With the last changes, also if they could not be written down.
    fn as_left(&self, id: &Id, mut film: ToCut) -> ToCut {
        if let Some(last) = self.cutting.not_kept.of(id) {
            (film.changes, film.steps) = (last.changes.clone(), last.steps.clone());
            film.player.change(&film.changes);
        }
        film
    }

    fn cutting_opened(
        &mut self,
        id: Id,
        time: usize,
        window: gpui::Result<WindowHandle<FilmWindow>>,
        cx: &mut Context<Self>,
    ) {
        match window {
            // Another one was wanted while it opened, and that one brings its own window.
            Ok(window) if self.cutting.times != time => {
                let files = window.update(cx, |film, window, _| {
                    window.remove_window();
                    film.lets_go()
                });
                if let Ok(Some(files)) = files {
                    self.closes(files, cx);
                }
            }
            Ok(window) => {
                self.cutting.window = Some(window);
                self.tells_when_it_plays(window, cx);
                self.cutting_is_on_screen(id, cx);
            }
            Err(error) => {
                eprintln!("openctrl could not open its window for cutting: {error}");
                if self.cutting.times == time {
                    self.cutting.opening = None;
                    self.regrets(NOT_OPENED, NO_WINDOW.into(), cx);
                }
                self.window_left(cx);
            }
        }
    }

    fn cutting_is_on_screen(&mut self, id: Id, cx: &mut Context<Self>) {
        let opening = self.cutting.opening.take();
        self.cutting.id = Some(id);
        self.cutting.shown = self.cutting.times;
        self.cutting.hearing.forgets();
        self.last_look_again(None, cx); // another one of them is open now
        self.another_video_may_play(cx);
        (self.cutting.closes_by_word, self.cutting.closed) = (false, None);
        self.cutting_comes_to_front(cx);
        for wish in opening.into_iter().flat_map(|it| it.then) {
            self.cutting_hears(&wish, cx);
        }
    }

    pub(super) fn cutting_comes_to_front(&mut self, cx: &mut Context<Self>) {
        if let Some(window) = self.cutting.window {
            self.works_in(Part::Cutting);
            own::bring_to_front(window, cx);
            cx.emit(InFront);
        }
    }

    /// The window is gone, or another video is in it. `time` says which opening of this video that was.
    fn cutting_left(&mut self, id: &Id, time: usize, files: Files, cx: &mut Context<Self>) {
        self.closes(files, cx);
        let was_open = self.cutting.window.is_some() && self.cutting.shown == time;
        if was_open {
            self.forgets_film_window(cx);
        }
        let by_word = std::mem::take(&mut self.cutting.closes_by_word) && was_open;
        if self.cutting.not_kept.of(id).is_none() && !by_word {
            return;
        }
        let kept = self.keeps_video(id, cx);
        let id = id.clone();
        cx.spawn(async move |this, cx| {
            let kept = kept.await;
            let _ = this.update(cx, |this, cx| match kept {
                Ok(()) if by_word && !this.cutting.is_open() => {
                    this.cutting.closed = Some(id);
                    this.offers(CLOSED, "Open again", Part::Cutting, cx);
                }
                Ok(()) => {}
                Err(why) => this.tells_not_kept(&why, cx),
            });
        })
        .detach();
    }

    fn forgets_film_window(&mut self, cx: &mut Context<Self>) {
        (self.cutting.window, self.cutting.id) = (None, None);
        self.cutting.hearing.forgets();
        self.another_video_may_play(cx);
        self.window_left(cx);
    }

    fn closes(&mut self, files: Files, cx: &mut Context<Self>) {
        let before = self.cutting.closing.take();
        let closes = cx.background_spawn(async move {
            files.close();
            if let Some(before) = before {
                before.await;
            }
        });
        self.cutting.closing = Some(closes.shared());
    }

    /// The folders of these go away. What comes back is over when their last changes are written down and none of their files is open any
    /// more.
    pub(super) fn cutting_lets_go_of(&mut self, ids: &[Id], cx: &mut Context<Self>) -> Task<()> {
        let keeps: Vec<_> = ids.iter().map(|id| self.keeps_video(id, cx)).collect();
        let opening = self.cutting.opening.take_if(|it| ids.contains(&it.id));
        if opening.is_some() {
            self.cutting.times += 1; // it does not come any more
        }
        if self.cutting.id.as_ref().is_some_and(|id| ids.contains(id)) {
            let files = self.in_film_window(cx, |film, window, _| {
                window.remove_window();
                film.lets_go()
            });
            if let Some(files) = files.flatten() {
                self.closes(files, cx);
            }
            self.forgets_film_window(cx);
        }
        cx.spawn(async move |this, cx| {
            join_all(keeps).await; // what does not work now works when it is brought back
            if let Some(opening) = opening {
                let _ = opening.over.await;
            }
            let closing = this.read_with(cx, |this, _| this.cutting.closing.clone());
            if let Ok(Some(closing)) = closing {
                closing.await;
            }
        })
    }

    /// The button below what was done last.
    pub(super) fn cutting_takes_back(&mut self, cx: &mut Context<Self>) {
        match self.cutting.closed.take() {
            Some(id) => self.cuts(id, cx),
            None => self.takes_back_last_cut(cx),
        }
    }

    /// The person began to speak then, so a video that plays becomes silent.
    pub(super) fn cutting_listens(&mut self, began: Instant, cx: &mut Context<Self>) {
        self.in_film_window(cx, |film, _, cx| film.speaks_since(began, cx));
    }

    pub(super) fn cutting_listens_no_more(&mut self, cx: &mut Context<Self>) {
        self.in_film_window(cx, |film, _, cx| film.speaks_no_more(cx));
    }

    /// The row below has others, or they look different.
    pub(super) fn cutting_shows_last(&self, cx: &mut Context<Self>) {
        self.in_film_window(cx, |film, _, cx| film.look_again(cx));
    }

    fn has_film_window(&self, cx: &mut App) -> bool {
        self.in_film_window(cx, |_, _, _| ()).is_some()
    }

    /// What is changed in the video that is open.
    pub(super) fn changes_in_cutting(&self, cx: &App) -> Option<Changes> {
        let film = self.cutting.window?.read(cx).ok()?;
        Some(film.changes().clone())
    }

    /// Nothing if there is no window.
    fn in_film_window<R>(
        &self,
        cx: &mut App,
        does: impl FnOnce(&mut FilmWindow, &mut Window, &mut Context<FilmWindow>) -> R,
    ) -> Option<R> {
        self.cutting.window?.update(cx, does).ok()
    }
}
