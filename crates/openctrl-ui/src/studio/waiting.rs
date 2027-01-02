//! What the studio has to say while the bar belongs to a task. It waits for that, and nothing of it gets lost.

use super::Studio;
use gpui::Context;
use openctrl_core::Scene;
use std::time::Duration;

/// How often to look whether the task is over that the bar belongs to.
pub(super) const LOOK_AGAIN: Duration = Duration::from_millis(500);

impl Studio {
    pub(super) fn as_soon_as_free(&mut self, scene: Scene, cx: &mut Context<Self>) {
        self.offered = None;
        self.when_no_task_runs(cx, move |this, _| {
            this.show().scene(scene);
        });
    }

    /// At once most of the time, and otherwise as soon as the bar belongs to no task.
    pub(super) fn when_no_task_runs(
        &mut self,
        cx: &mut Context<Self>,
        does: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        if !self.engine.is_working() {
            does(self, cx);
            return;
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_AGAIN).await;
                let works = this.read_with(cx, |this, _| this.engine.is_working());
                match works {
                    Ok(true) => {}
                    Ok(false) => break,
                    Err(_) => return,
                }
            }
            let _ = this.update(cx, does);
        })
        .detach();
    }
}
