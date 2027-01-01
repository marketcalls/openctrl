//! The editor inside the app: it opens `PhotoWindow`, is its `Host`, and gives it the sentences of the person.
//!
//! So far a picture only goes into the library, and the person hears that nothing shows it yet.
//!
//! What this part may rely on:
//!
//! - `Sheet::of` makes a sheet of a `Taken`. That and `Studio::ask` are for the background, as everything of `Pictures`.
//! - `photo::open` opens the window with `Studio::letters`. `PhotoWindow::hear` carries out orders and already gives what is for the
//!   app to `Host::use_it`, so nobody does that a second time. `PhotoWindow::answer` takes a number while `asks` says that one is
//!   awaited.
//! - `PhotoWindow::seen`, `readable` and `marks_in_words` are all that `editor::understand` and [`AskedOfEditor`] need. What an AI
//!   answers comes to [`Studio::editor_gets`], after the same picture was asked about, because a newer command ends the older one.
//! - [`Left::of`](super::Left::of) makes what `Pictures::leave` keeps, also without the window.
//! - Whatever the window tells in `Host` comes on the UI thread in the middle of its own update. So the host sends it on, and the
//!   studio does it afterwards.
//! - For the library there is [`Studio::finds`], and [`Studio::takes`] for another picture.
//!
//! What the others rely on: after [`Studio::edits`] and [`Studio::editor_gets`] comes either [`InFront`](super::InFront), also if
//! the window was there already, or a line. Otherwise the bar waits for ever.
//!
//! [`AskedOfEditor`]: crate::engine::AskedOfEditor

use super::Studio;
use crate::photo::PhotoWindow;
use gpui::{AnyWindowHandle, Context, Task, WindowHandle};
use openctrl_core::Wish;
use openctrl_core::album::Id;
use openctrl_core::taking::Taken;
use std::path::PathBuf;
use std::sync::Arc;

const NOT_KEPT: &str = "I could not keep this picture";
const NOT_SHOWN: &str = "It is in your pictures. I can’t open it for changes yet";
const NOT_OPENED: &str = "I can’t open pictures for changes yet";

/// What the studio remembers of the editor.
#[derive(Default)]
pub(super) struct Editing {
    window: Option<WindowHandle<PhotoWindow>>,
}

impl Editing {
    pub fn is_open(&self) -> bool {
        self.window.is_some()
    }

    pub fn has(&self, window: AnyWindowHandle) -> bool {
        self.window
            .is_some_and(|own| own.window_id() == window.window_id())
    }
}

impl Studio {
    /// The editor opens with what was just taken, and then does what else was said.
    pub(super) fn edits(&mut self, taken: Arc<Taken>, _more: String, cx: &mut Context<Self>) {
        let kept = self.ask(move |pictures| pictures.keep(&taken), cx);
        cx.spawn(async move |this, cx| {
            let kept = kept.await;
            let _ = this.update(cx, |this, cx| match kept {
                Ok(_) => this.says(NOT_SHOWN),
                Err(why) => this.regrets(NOT_KEPT, why, cx),
            });
        })
        .detach();
    }

    /// One from the library.
    #[expect(dead_code, reason = "for the library, which shows none yet")]
    pub(super) fn opens_kept(&mut self, _id: Id, _: &mut Context<Self>) {
        self.says(NOT_OPENED);
    }

    /// Any picture of the person. The library knows nothing of it.
    #[expect(dead_code, reason = "for the library, which shows none yet")]
    pub(super) fn opens_file(&mut self, _file: PathBuf, _: &mut Context<Self>) {
        self.says(NOT_OPENED);
    }

    /// Whether it was something for the picture in the editor, which is in front.
    pub(super) fn editor_hears(&mut self, _wish: &Wish, _: &mut Context<Self>) -> bool {
        false
    }

    /// What the AI answered to the last words.
    pub(super) fn editor_gets(&mut self, _answer: String, _: &mut Context<Self>) {
        self.says(NOT_OPENED);
    }

    /// The button below the last line of this part.
    pub(super) fn editor_takes_back(&mut self, _: &mut Context<Self>) {}

    /// Keeps the picture as it is now.
    pub(super) fn editor_ends(&mut self, _: &mut Context<Self>) -> Task<()> {
        Task::ready(())
    }
}
