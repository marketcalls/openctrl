//! Pictures that the app brings: those of the person for symbols and watermarks, and another one to put beside this one.

use crate::photo::PhotoWindow;
use crate::photo::host::Another;
use futures::channel::oneshot;
use gpui::{Context, Window};
use openctrl_picture::{Done, Pixmap};
use std::sync::Arc;

impl PhotoWindow {
    /// The names stand in the settings at once. Each picture follows as soon as the app has read it.
    pub fn know_own_pictures(&mut self, cx: &mut Context<Self>) {
        self.own_names = self.host.own_pictures();
        let names = &self.own_names;
        self.own_pictures.retain(|name, _| names.contains(name));
        for name in names {
            if let Some(picture) = self.own_pictures.get(name) {
                self.work.know_picture(name, picture.clone()); // the editor may be a new one
                continue;
            }
            let (answer, answered) = oneshot::channel();
            self.host.own_picture(name, answer);
            let name = name.clone();
            cx.spawn(async move |this, cx| {
                if let Ok(picture) = answered.await {
                    let _ = this.update(cx, |this, cx| this.know_own_picture(name, &picture, cx));
                }
            })
            .detach();
        }
    }

    fn know_own_picture(&mut self, name: String, picture: &Arc<Pixmap>, cx: &mut Context<Self>) {
        self.work.know_picture(&name, picture.clone());
        for drawing in [&self.screen, &self.preview] {
            drawing.update(cx, |drawing, _| drawing.know(&name, picture));
        }
        self.own_pictures.insert(name, picture.clone());
        cx.notify();
    }

    /// Puts another picture beside this one as soon as the app has it. Whatever was said after that waits.
    pub fn bring(&mut self, which: Another, window: &mut Window, cx: &mut Context<Self>) -> Done {
        let (answer, answered) = oneshot::channel();
        self.host.bring_picture(which, answer);
        self.brings = Some(cx.spawn_in(window, async move |this, cx| {
            let brought = answered.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.brings = None;
                match brought {
                    Ok(Ok((picture, scale))) => this.put_beside(picture, scale, window, cx),
                    Ok(Err(why)) => this.nothing_came(&why),
                    Err(_) => this.nothing_came(""),
                }
            });
        }));
        Done::Changed("The other picture comes beside this one".into())
    }

    fn put_beside(
        &mut self,
        picture: Pixmap,
        scale: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.end_typing(window, cx);
        self.end_series();
        let before = self.work.sheet().clone();
        let done = self.work.add_picture(picture, scale);
        self.after(&before, window, cx);
        let done = self.go_on(done, window, cx);
        self.tell_why_not(&done);
    }

    /// What was said after it may have been about that picture.
    fn nothing_came(&mut self, why: &str) {
        self.waiting.clear();
        self.tell_why_not(&Done::Not(why.into()));
    }
}
