//! "Stop" and "never mind", as long as something is on its way to somebody, into another app, or to the printer, or still waits for its
//! turn. No task of the engine runs then that could hear it.

use super::{STOPPED, Studio, Told};
use crate::on_its_way::OnItsWay;
use gpui::{App, Context, Task};
use openctrl_core::Wish;
use openctrl_core::short::Short;

impl Studio {
    /// Whether a "stop" would mean something here.
    pub fn can_stop(&self, cx: &App) -> bool {
        self.is_leaving(cx) || self.is_at_work()
    }

    /// Something is on its way, or still waits for its turn.
    fn is_leaving(&self, cx: &App) -> bool {
        self.leaving.is_any() || self.editor_goes_on(cx) || self.cutting_goes_on()
    }

    /// Whether the person took back what has not happened yet. It does not matter which window is in front: they have said it a
    /// moment ago, and it would go out while they look.
    pub fn is_stopped(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let takes_back = matches!(wish.short(), Some(Short::Stop | Short::No | Short::Wait));
        if !takes_back || !self.is_leaving(cx) {
            return false;
        }
        self.leaving.stops();
        self.editor_forgets_the_rest(cx);
        self.cutting_forgets_the_rest();
        self.says(STOPPED, cx);
        true
    }

    /// What the printer said. Whoever stopped it knows already that nothing came of it.
    pub(super) fn printer_tells(
        &self,
        title: &'static str,
        told: Task<Told>,
        way: OnItsWay,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let told = told.await;
            let _ = this.update(cx, |this, cx| {
                match told {
                    Ok(told) => this.says(told, cx),
                    Err(_) if way.is_stopped() => {}
                    Err(why) => this.regrets(title, why, cx),
                }
                this.library_rests(cx);
            });
        })
        .detach();
    }
}
