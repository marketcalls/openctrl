//! Listening without a key: whether the bar does it, and why it does not hear everything.

use super::{Bar, BarEvent, LISTENS, ONE_MOMENT, PAUSES, To, WHAT_TO_DO};
use crate::voice::{
    HEARS_NOTHING, LOST, Moment, NO_SERVICE, NO_SERVICE_BUT_STOP, NOTHING_HEARD, NotDone, Open,
    PLAYS, PLAYS_AT_WORK, PLAYS_BUT_STOP, TAKEN, TAKEN_BUT_STOP, THE_KEYS, Unheard,
};
use gpui::{App, Context, Window};
use openctrl_core::{Scene, Wish};
#[cfg(test)]
use std::time::Duration;
use std::time::SystemTime;

impl Bar {
    /// Nobody speaks now, whether it goes on listening or not.
    pub(super) fn keep_open(
        &mut self,
        now: Option<Open>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.listening.is_some() {
            self.hear(Moment::Over(Wish::default()), window, cx); // the end of the sentence got lost
        }
        self.speaks_to = None;
        if now.is_some_and(|open| open.level > 0.0) {
            let to = self.begins_to_speak.unwrap_or_else(|| self.who_listens());
            self.begins_to_speak = Some(to); // not for the studio yet: this may be the voice in a video
        } else {
            self.begins_to_speak = None;
            self.tells_studio_of_rest(now.as_ref(), cx);
        }
        if now.is_some() && self.needs_settings {
            self.about_words = None;
            self.needs_settings = false;
        }
        self.open = now;
        if !matches!(self.scene, Some(Scene::Question { .. })) {
            self.ask_for(self.invites(cx), cx);
        }
        cx.notify();
    }

    pub(super) fn invites(&self, cx: &App) -> &'static str {
        match self.open {
            Some(open) if open.taken => WHAT_TO_DO,
            Some(_) if self.hears_for_video(cx) => "I’m listening. Begin with “openctrl”",
            Some(_) => LISTENS,
            None if self.asked_to_listen => ONE_MOMENT,
            None => WHAT_TO_DO,
        }
    }

    /// A recording hears the person as well, so only what begins with the name is for openctrl, and a few words.
    pub(super) fn hears_for_video(&self, cx: &App) -> bool {
        let studio = self.studio.as_ref();
        studio.is_some_and(|studio| studio.read(cx).records_my_voice())
    }

    pub(super) fn is_beside_sound(&self) -> bool {
        self.open.is_some_and(|open| open.plays || open.taken)
    }

    /// The same for the person, who may not know which keys these are.
    pub(crate) fn trouble_in_words(&self) -> Option<String> {
        if let Some(told) = &self.told {
            return Some(told.clone());
        }
        let why = self.not_done.map(NotDone::in_words);
        Some(why.or_else(|| self.trouble())?.replace(THE_KEYS, self.keys))
    }

    /// Why it does not hear everything now.
    pub(super) fn trouble(&self) -> Option<&'static str> {
        match (self.open?, self.who_listens()) {
            (Open { taken: true, .. }, To::Bar | To::Nobody) => Some(TAKEN),
            (Open { lost: Some(_), .. }, _) if self.is_beside_sound() => Some(HEARS_NOTHING),
            (Open { taken: true, .. }, _) => Some(TAKEN_BUT_STOP),
            (Open { plays: true, .. }, To::Bar | To::Nobody) => Some(PLAYS),
            (Open { plays: true, .. }, To::Task { paused: true }) => Some(PLAYS_BUT_STOP),
            (Open { plays: true, .. }, To::Task { .. }) => Some(PLAYS_AT_WORK),
            // The question says itself what counts then.
            (Open { plays: true, .. }, To::Question) => None,
            (Open { muted: true, .. }, _) => Some(NOTHING_HEARD),
            (Open { lost, .. }, _) => lost.map(|why| match why {
                Unheard::Words => LOST,
                Unheard::Service => NO_SERVICE,
                Unheard::AllButStop => NO_SERVICE_BUT_STOP,
            }),
        }
    }

    /// The click on the microphone.
    pub(super) fn turn_listening(&mut self, cx: &mut Context<Self>) {
        let on = !(self.asked_to_listen || self.is_open());
        self.asked_to_listen = on;
        self.hushes_studio(cx);
        if !self.is_open() {
            self.ask_for(self.invites(cx), cx);
        }
        cx.emit(BarEvent::Listen(on));
        cx.notify();
    }

    /// It listens hands-free, whether someone speaks or not.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The same, or it will in a moment, such as when the microphone is back. Nobody expects that the next day.
    pub fn is_open_soon(&self) -> bool {
        let is_soon = |since: SystemTime| since.elapsed().is_ok_and(|time| time < PAUSES);
        self.is_open() || self.pauses.is_some_and(is_soon)
    }

    /// The line below a question, or the one where somebody writes.
    #[cfg(test)]
    pub fn says_what_can_be_said(&self, cx: &App) -> String {
        let below = self.can_be_said(true, cx);
        below.unwrap_or_else(|| self.invites(cx).into())
    }

    #[cfg(test)]
    pub fn waits_since(&mut self, time: Duration) {
        self.pauses = Some(SystemTime::now() - time);
    }
}
