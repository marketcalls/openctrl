//! What the bar has to do with the windows for pictures. They hear a sentence first while they are in use, and get what the engine
//! has for them.

use super::{Bar, BarEvent};
use crate::scene_view::Pressed;
use crate::studio::Studio;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{Context, Entity, Window};
use openctrl_core::touch::takes_back;
use openctrl_core::{Action, ForStudio, Scene, Wish};

impl Bar {
    pub fn works_with(&mut self, studio: Entity<Studio>) {
        self.studio = Some(studio);
    }

    /// Shows what the studio has to say, also if it is what the engine does for it.
    pub fn follow_studio(
        &mut self,
        scenes: UnboundedReceiver<Scene>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.follow(String::new(), scenes, window, cx);
        self.for_studio = true;
    }

    /// Whether the words were for a window of the studio. Then they are done or under way.
    pub(super) fn is_for_studio(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let Some(studio) = &self.studio else {
            return false;
        };
        let mut texts = std::iter::once(&wish.words).chain(&wish.english);
        let takes_back = self.for_studio && texts.any(|text| takes_back(text));
        let is_for_it = studio.clone().update(cx, |it, cx| {
            // Also if its window is not in front any more: the button is still there.
            it.hear(wish, cx) || takes_back && it.press(Action::Undo, cx)
        });
        if is_for_it {
            self.own = None; // "undo" is not about the settings any more
        }
        is_for_it
    }

    /// Then the words may be for one of its windows, so nothing begins with the first of them.
    pub(super) fn studio_is_in_use(&self, cx: &mut Context<Self>) -> bool {
        let studio = self.studio.clone();
        studio.is_some_and(|studio| studio.update(cx, |it, cx| it.is_in_use(cx)))
    }

    /// The task is over for the bar, and the line is free for the next words.
    pub(super) fn gives_to_studio(&mut self, what: ForStudio, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.leaves) && self.listening.is_none() {
            cx.emit(BarEvent::Listen(false));
        }
        if std::mem::take(&mut self.starting) {
            self.input.update(cx, |input, cx| input.clear(cx));
        }
        self.answered_elsewhere(cx);
        cx.emit(BarEvent::Studio(what));
    }

    /// The button below what the studio said, for whoever says what stands on it. After a task, "undo" alone is the key for the app in
    /// front, so there it stays without.
    pub(super) fn studio_button<'a>(&self, scene: &'a Scene) -> Option<(&'a str, Pressed)> {
        match scene {
            Scene::Done {
                undo: Some(label), ..
            } if self.for_studio => Some((label, Pressed::Action(Action::Undo))),
            _ => None,
        }
    }

    /// Whether the button belongs to something that the studio said.
    pub(super) fn studio_presses(&self, action: Action, cx: &mut Context<Self>) -> bool {
        let studio = self.studio.clone().filter(|_| self.for_studio);
        studio.is_some_and(|studio| studio.update(cx, |it, cx| it.press(action, cx)))
    }
}
