//! Another picture to put beside the one on the desk. The app brings it, which takes a moment.

use crate::photo::PhotoWindow;
use crate::photo::host::Another;
use futures::channel::oneshot;
use gpui::{Context, Window};
use openctrl_picture::{Done, Pixmap};

impl PhotoWindow {
    /// Asks the app for it. Whatever is said after that waits until it is there, but nobody waits while the person looks for a file.
    pub fn bring(&mut self, which: Another, window: &mut Window, cx: &mut Context<Self>) {
        let (answer, answered) = oneshot::channel();
        self.host.bring_picture(which, answer);
        let on_its_way = cx.spawn_in(window, async move |this, cx| {
            let brought = answered.await;
            let _ = this.update_in(cx, |this, window, cx| {
                *this.place_for(which) = None;
                let done = match brought {
                    Ok(Ok((picture, scale))) => this.put_beside(picture, scale, window, cx),
                    Ok(Err(why)) => this.nothing_came(which, vec![Done::Not(why)]),
                    Err(_) => this.nothing_came(which, Vec::new()), // the person wants none any more
                };
                this.host.went_on(done);
            });
        });
        *self.place_for(which) = Some(on_its_way);
    }

    fn place_for(&mut self, which: Another) -> &mut Option<gpui::Task<()>> {
        match which {
            Another::File => &mut self.chooses,
            Another::Number(_) | Another::Last => &mut self.brings,
        }
    }

    /// Whether the next sentence should wait, because it may be about the picture that is on its way.
    pub fn waits_for_a_picture(&self) -> bool {
        self.brings.is_some()
    }

    fn put_beside(
        &mut self,
        picture: Pixmap,
        scale: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Done> {
        self.end_typing(window, cx);
        self.end_series();
        if self.asked.is_some() {
            self.ask_no_more(); // the numbers stand on the picture as it was
        }
        let before = self.work.sheet().clone();
        let done = self.work.add_picture(picture, scale);
        self.was_something_else();
        self.after(&before, window, cx);
        self.goes_on_after(vec![done], window, cx)
    }

    /// What was said after it may have been about that picture. Nothing ever waits for a file.
    fn nothing_came(&mut self, which: Another, why: Vec<Done>) -> Vec<Done> {
        if which != Another::File {
            self.waiting.clear();
            self.sentence_is_over();
        }
        why
    }
}
