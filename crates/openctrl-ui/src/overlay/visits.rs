//! What others show in the bar, such as a coding agent.

use super::{Listens, Overlay, Slot};
use crate::bar::Bar;
use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{Context, Task};
use openctrl_core::answer::ByVoice;
use openctrl_core::{Scene, Weight};

pub(super) fn show_visits(
    mut visits: UnboundedReceiver<UnboundedReceiver<Scene>>,
    cx: &mut Context<Overlay>,
) -> Task<()> {
    cx.spawn(async move |this, cx| {
        while let Some(scenes) = visits.next().await {
            let window = this.read_with(cx, |this, _| match this.slot {
                Slot::Open { window, .. } => Some(window),
                _ => None,
            });
            // Without a window nobody could see it, and whoever works then finds that out and stops.
            if let Ok(Some(window)) = window {
                let _ = window.update(cx, |bar, window, cx| {
                    bar.follow(String::new(), scenes, window, cx);
                });
            }
        }
    })
}

/// Whether openctrl itself waits for a yes: before the last step of an order in safe mode, or whether an agent may go on after a stop.
/// An agent cannot show a question like that, so it cannot turn on the microphone with one of its own.
fn waits_for_a_yes(scene: &Scene) -> bool {
    let Scene::Question {
        choices, by_voice, ..
    } = scene
    else {
        return false;
    };
    let has_yes = choices
        .iter()
        .any(|it| matches!(it.weight, Weight::Main | Weight::Danger));
    has_yes && matches!(by_voice, ByVoice::Plainly | ByVoice::WithNumber)
}

impl Overlay {
    /// That question comes by itself, and nobody has opened the bar for it. Whoever works without their hands is heard then, but
    /// only as long as it is there: what they say after it may be for somebody else.
    pub(super) fn listens_for_a_yes(&mut self, cx: &mut Context<Self>) {
        if self.scene(cx, waits_for_a_yes) {
            let hands_free = self.preferences.read(cx).settings().speech.hands_free;
            if hands_free && !self.has_let_go && !self.listens_soon(cx) {
                self.listens_for_answer = true;
                cx.emit(Listens::WithTheBar);
            }
        } else if std::mem::take(&mut self.listens_for_answer) && !self.follows_the_person(cx) {
            cx.emit(Listens::Not);
        }
    }

    fn listens_soon(&self, cx: &Context<Self>) -> bool {
        self.listens_for_answer || self.bar_is(cx, Bar::is_open_soon)
    }

    /// Whether they said something else instead, so that they are speaking to openctrl now.
    fn follows_the_person(&self, cx: &Context<Self>) -> bool {
        self.bar_is(cx, Bar::follows_the_person)
    }

    fn bar_is(&self, cx: &Context<Self>, like: impl Fn(&Bar) -> bool) -> bool {
        let Slot::Open { window, .. } = self.slot else {
            return false;
        };
        window.read(cx).is_ok_and(like)
    }
}
