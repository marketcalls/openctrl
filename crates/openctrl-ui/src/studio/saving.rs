//! Files that are made of videos, for the sign, the window for cutting and the library. It takes seconds or minutes, so the person goes
//! on meanwhile, and hears at the end what came of it, whatever is open then.
//!
//! What is made shows the changes that were kept last. So whoever shows the video keeps them first.

use super::{Films, Made, SaveFilm, Saving, Studio};
use gpui::Context;
use openctrl_core::Wish;
use openctrl_core::album::Id;
use openctrl_core::short::Short;
use std::sync::Arc;
use std::time::Duration;

const LOOK_AGAIN: Duration = Duration::from_millis(200);

/// Those that go on.
#[derive(Default)]
pub(super) struct Savings(Vec<Arc<dyn Saving>>);

impl Savings {
    pub fn is_any(&self) -> bool {
        !self.0.is_empty()
    }
}

impl Studio {
    pub(super) fn saves_video(&mut self, id: Id, how: SaveFilm, cx: &mut Context<Self>) {
        self.makes(
            "I could not save the video",
            move |films| films.save(&id, &how),
            cx,
        );
    }

    pub(super) fn copies_video(&mut self, id: Id, cx: &mut Context<Self>) {
        self.makes(
            "I could not copy the video",
            move |films| films.copy(&id),
            cx,
        );
    }

    fn makes(
        &mut self,
        failed: &'static str,
        begins: impl FnOnce(&dyn Films) -> Result<Arc<dyn Saving>, String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let begins = self.ask_films(begins, cx);
        cx.spawn(async move |this, cx| {
            let saving = match begins.await {
                Ok(saving) => saving,
                Err(why) => {
                    let _ = this.update(cx, |this, cx| this.regrets(failed, why, cx));
                    return;
                }
            };
            let goes_on = saving.clone();
            if this
                .update(cx, |this, _| this.savings.0.push(goes_on))
                .is_err()
            {
                return;
            }
            let made = loop {
                if let Some(made) = saving.result() {
                    break made;
                }
                cx.background_executor().timer(LOOK_AGAIN).await;
            };
            let _ = this.update(cx, |this, cx| {
                this.savings.0.retain(|it| !Arc::ptr_eq(it, &saving));
                match made {
                    Made::Done(Ok(told)) => this.says(told),
                    Made::Done(Err(why)) => this.regrets(failed, why, cx),
                    Made::Stopped => this.says(super::STOPPED),
                }
                this.pictures_have_changed(None, cx);
            });
        })
        .detach();
    }

    /// "Stop", if it was for nothing else. All of them stop, because nobody can say which one they mean.
    pub(super) fn savings_hear(&mut self, wish: &Wish) -> bool {
        if wish.short() != Some(Short::Stop) || !self.savings.is_any() {
            return false;
        }
        for saving in &self.savings.0 {
            saving.stop();
        }
        true
    }
}
