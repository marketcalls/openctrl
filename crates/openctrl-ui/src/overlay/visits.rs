//! What others show in the bar, such as a coding agent.

use super::{Listens, Overlay, Slot};
use crate::bar::Bar;
use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{Context, Task};
use openctrl_core::answer::ByVoice;
use openctrl_core::{Choice, Scene, Weight};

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

/// Whether openctrl itself waits for a yes that can be said: before the last step of an order in safe mode, or whether an agent may go
/// on after a stop. An agent cannot show a question like that, so it cannot turn on the microphone with one of its own.
fn waits_for_a_yes(scene: &Scene) -> bool {
    let Scene::Question {
        choices, by_voice, ..
    } = scene
    else {
        return false;
    };
    let is_yes = |it: &Choice| matches!(it.weight, Weight::Main | Weight::Danger);
    *by_voice != ByVoice::Never && choices.iter().any(is_yes)
}

impl Overlay {
    /// That question comes by itself, and nobody has opened the bar for it, or they typed the order. Whoever works without their hands
    /// is heard then, but only as long as it is there: what they say after it may be for somebody else.
    pub(super) fn listens_for_a_yes(&mut self, cx: &mut Context<Self>) {
        let words = self.words(cx);
        if self.scene(cx, waits_for_a_yes) {
            let hands_free = self.preferences.read(cx).settings().speech.hands_free;
            if hands_free && !self.has_let_go && !self.listens_soon(cx) {
                self.listens_for_answer = words;
                cx.emit(Listens::WithTheBar);
            }
        // With other words in the bar, they have said something else instead, and are speaking to openctrl now.
        } else if self
            .listens_for_answer
            .take()
            .is_some_and(|it| Some(it) == words)
        {
            cx.emit(Listens::Not);
        }
    }

    fn listens_soon(&self, cx: &Context<Self>) -> bool {
        self.listens_for_answer.is_some() || self.in_bar(cx, Bar::is_open_soon) == Some(true)
    }

    fn words(&self, cx: &Context<Self>) -> Option<String> {
        self.in_bar(cx, |bar| bar.words().to_owned())
    }

    /// Nothing while there is no bar.
    fn in_bar<T>(&self, cx: &Context<Self>, read: impl Fn(&Bar) -> T) -> Option<T> {
        let Slot::Open { window, .. } = self.slot else {
            return None;
        };
        window.read(cx).ok().map(read)
    }
}
