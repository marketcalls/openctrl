//! The window for cutting inside the app: it opens `FilmWindow`, is its `Host`, and gives it the sentences of the person.
//!
//! - This file brings a video into the window and takes it out again. There is one window at a time: another video takes the place of the
//!   one before.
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

mod host;
mod said;
#[cfg(test)]
mod tests;

use super::{InFront, Studio};
use crate::film::{self, Files, FilmWindow, ToCut};
use crate::own;
use futures::FutureExt;
use futures::future::Shared;
use gpui::{AnyWindowHandle, App, AppContext, Context, Task, Window, WindowHandle};
use openctrl_core::album::Id;
use said::Asked;
use std::time::Instant;

const NOT_OPENED: &str = "I could not open this video";
const NO_WINDOW: &str = "The window for cutting did not open. Say it once more.";

/// What the studio remembers of the window for cutting.
#[derive(Default)]
pub(super) struct Cutting {
    window: Option<WindowHandle<FilmWindow>>,
    /// The video in it.
    id: Option<Id>,
    /// How often one was to be opened, so that only the last one of them comes.
    times: usize,
    opening: bool,
    /// The files of those that were closed, until they are free.
    closing: Option<Shared<Task<()>>>,
    asked: Option<Asked>,
}

impl Cutting {
    pub fn is_open(&self) -> bool {
        self.window.is_some() || self.opening
    }

    pub fn has(&self, window: AnyWindowHandle) -> bool {
        self.window
            .is_some_and(|own| own.window_id() == window.window_id())
    }
}

impl Studio {
    /// The window opens with this video of the library.
    pub(super) fn cuts(&mut self, id: Id, cx: &mut Context<Self>) {
        if self.cutting.id.as_ref() == Some(&id) && self.cutting.window.is_some() {
            return self.cutting_comes_to_front(cx);
        }
        self.cutting.times += 1;
        self.cutting.opening = true;
        let time = self.cutting.times;
        let wanted = id.clone();
        let opens = self.ask_films(move |films| films.open(&wanted), cx);
        cx.spawn(async move |this, cx| {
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
                let _ = this.update(cx, |this, cx| this.cutting_opened(id, window, cx));
            }
        })
        .detach();
    }

    /// What comes back is the window, if there was none yet.
    fn cutting_shows(
        &mut self,
        id: &Id,
        film: Result<ToCut, String>,
        cx: &mut Context<Self>,
    ) -> Option<Task<gpui::Result<WindowHandle<FilmWindow>>>> {
        let film = match film {
            Ok(film) => film,
            Err(why) => {
                self.cutting.opening = false;
                self.regrets(NOT_OPENED, why, cx);
                self.window_left(cx);
                return None;
            }
        };
        let host = self.host_of_video(id, cx);
        if let Some(window) = self.cutting.window {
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

    fn cutting_opened(
        &mut self,
        id: Id,
        window: gpui::Result<WindowHandle<FilmWindow>>,
        cx: &mut Context<Self>,
    ) {
        match window {
            Ok(window) => {
                self.cutting.window = Some(window);
                self.cutting_is_on_screen(id, cx);
            }
            Err(error) => {
                eprintln!("openctrl could not open its window for cutting: {error}");
                self.cutting.opening = false;
                self.regrets(NOT_OPENED, NO_WINDOW.into(), cx);
                self.window_left(cx);
            }
        }
    }

    fn cutting_is_on_screen(&mut self, id: Id, cx: &mut Context<Self>) {
        self.cutting.opening = false;
        self.cutting.id = Some(id);
        self.cutting.asked = None;
        self.cutting_comes_to_front(cx);
    }

    fn cutting_comes_to_front(&self, cx: &mut Context<Self>) {
        if let Some(window) = self.cutting.window {
            own::bring_to_front(window, cx);
            cx.emit(InFront);
        }
    }

    /// The window is gone, or another video is in it. `id` is the one that was in it.
    fn cutting_left(&mut self, id: &Id, files: Files, cx: &mut Context<Self>) {
        self.closes(files, cx);
        if self.cutting.id.as_ref() == Some(id) {
            (self.cutting.window, self.cutting.id) = (None, None);
            self.cutting.asked = None;
            self.window_left(cx);
        }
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

    /// The folders of these go away. What comes back is over when none of their files is open any more.
    pub(super) fn cutting_lets_go_of(&mut self, ids: &[Id], cx: &mut Context<Self>) -> Task<()> {
        if self.cutting.id.as_ref().is_some_and(|id| ids.contains(id)) {
            let files = self.in_film_window(cx, |film, window, _| {
                window.remove_window();
                film.lets_go()
            });
            (self.cutting.window, self.cutting.id) = (None, None);
            if let Some(files) = files.flatten() {
                self.closes(files, cx);
            }
            self.window_left(cx);
        }
        let closing = self.cutting.closing.clone();
        cx.background_spawn(async move {
            if let Some(closing) = closing {
                closing.await;
            }
        })
    }

    /// The person began to speak then, so a video that plays becomes silent.
    pub(super) fn cutting_listens(&mut self, began: Instant, cx: &mut Context<Self>) {
        self.in_film_window(cx, |film, _, cx| film.speaks_since(began, cx));
    }

    pub(super) fn cutting_listens_no_more(&mut self, cx: &mut Context<Self>) {
        self.in_film_window(cx, |film, _, cx| film.speaks_no_more(cx));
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
