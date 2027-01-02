//! What the bar has to do with the windows for pictures and videos. They hear a sentence first while they are in use, and get what the
//! engine has for them.

use super::meant::is_still_meant;
use super::{Bar, BarEvent, To};
use crate::overlay::{reads, stays};
use crate::own::SignGoes;
use crate::scene_view::Pressed;
use crate::studio::{Beside, Did, SAY_AGAIN, Shows, Studio};
use crate::voice::{Aside, Open};
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{App, Context, Entity, Window};
use openctrl_core::film::During;
use openctrl_core::slides::surely_goes_back;
use openctrl_core::touch::takes_back;
use openctrl_core::{AboutDeciding, Action, ForStudio, Scene, Wish, about_deciding};
use std::time::{Instant, SystemTime};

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
        self.for_studio = Some(SystemTime::now());
        self.follows(String::new(), scenes, window, cx);
    }

    /// Whoever says "undo that" with the library in front means what openctrl did last, and that may be this.
    pub(super) fn tells_studio(&mut self, scene: &Scene, cx: &mut Context<Self>) {
        if !matches!(scene, Scene::Working(_) | Scene::Paused(_)) {
            self.told = None; // it was about the task that is over now
        }
        let did = match scene {
            Scene::Done { undo: Some(_), .. } => Did::Work,
            Scene::Answer { .. } if self.chooses_way => Did::Choice,
            _ => return,
        };
        if self.for_studio.is_none()
            && let Some(studio) = self.studio.clone()
        {
            studio.update(cx, |studio, cx| studio.engine_did(did, cx));
        }
    }

    /// Something about what they have just said, below what the task shows.
    pub fn is_told(&mut self, text: String, cx: &mut Context<Self>) {
        self.told = Some(text);
        cx.notify();
    }

    #[cfg(test)]
    pub fn was_told(&self) -> Option<String> {
        self.told.clone()
    }

    /// For how long nothing may take the place of what a task shows.
    pub fn shows_of_task(&self) -> Option<Shows> {
        let is_read_after = |title: &str, text: &str| {
            self.shown_since + reads(title.chars().count() + text.chars().count())
        };
        if self.for_studio.is_some() {
            return match self.scene.as_ref()? {
                Scene::Problem { title, text, .. } => Some(Shows::Ours(is_read_after(title, text))),
                scene => stays(scene).map(|time| Shows::Ours(self.shown_since + time)),
            };
        }
        match self.scene.as_ref()? {
            Scene::Working(_) | Scene::Paused(_) => Some(Shows::Work),
            Scene::Question { .. } => Some(Shows::Question),
            Scene::Problem { title, text, .. } => Some(Shows::Fault(
                self.scene.clone()?,
                is_read_after(title, text),
            )),
            scene => stays(scene).map(|time| Shows::Until(self.shown_since + time)),
        }
    }

    /// Whether the words were for a window of the studio. Then they are done or under way.
    pub(super) fn is_for_studio(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let Some(studio) = &self.studio else {
            return false;
        };
        let mut texts = std::iter::once(&wish.words).chain(&wish.english);
        let is_said = texts.any(|text| takes_back(text)) || surely_goes_back(wish);
        let takes_back = is_said && self.undoes_for_studio();
        let is_for_it = studio.clone().update(cx, |it, cx| {
            it.is_read();
            // Also if its window is not in front any more: the button is still there.
            it.hear(wish, cx) || takes_back && it.press(Action::Undo, cx)
        });
        if is_for_it {
            self.own = None; // "undo" is not about the settings any more
        }
        is_for_it
    }

    /// What is left of a sentence that ended a recording: "stop recording and open the calculator". The rest is an order like any other.
    pub(super) fn after_recording(&self, wish: Wish, cx: &mut Context<Self>) -> Wish {
        let studio = self.studio.clone();
        let rest =
            studio.and_then(|it| it.update(cx, |it, cx| it.ends_recording_before(&wish, cx)));
        rest.unwrap_or(wish)
    }

    /// Whether they want something with what is offered that no button says.
    pub(super) fn studio_offer_hears(&self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let studio = self.studio.clone();
        studio.is_some_and(|it| {
            it.update(cx, |it, cx| {
                it.is_read();
                it.offer_hears(wish, cx)
            })
        })
    }

    /// Whether the task that runs has nothing to do with these words, and goes on: a window did that, or it is about openctrl.
    pub(super) fn is_beside_task(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        if self.arranges_openctrl(wish, cx) {
            return true;
        }
        let studio = self.studio.clone();
        let is_for_window =
            studio.is_some_and(|it| it.update(cx, |it, cx| it.hear_beside_task(wish, cx)));
        if is_for_window {
            self.own = None;
        }
        if is_for_window || self.is_about_openctrl(wish, cx) {
            return true;
        }
        let is_answered = self.engine.answers_between(wish);
        if is_answered
            && about_deciding(wish).is_some_and(AboutDeciding::is_a_choice)
            && let Some(studio) = self.studio.clone()
        {
            studio.update(cx, |studio, cx| studio.engine_did(Did::Choice, cx));
        }
        is_answered
    }

    /// Whether there is a sign that could go anywhere.
    pub(super) fn sends_sign(&self, goes: SignGoes, cx: &mut Context<Self>) -> bool {
        let studio = self.studio.clone();
        studio.is_some_and(|it| it.update(cx, |it, _| it.sends_sign(goes)))
    }

    /// The same for a task that asks something. Then only the recording is asked, because everything else may be the answer.
    pub(super) fn is_for_recording(&self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let studio = self.studio.clone();
        studio.is_some_and(|it| it.update(cx, |it, cx| it.recording_hears_beside_task(wish, cx)))
    }

    /// Whatever else "stop" is for: what is on its way to somebody does not go out, and a recording ends.
    pub(super) fn stops_studio(&self, wish: &Wish, cx: &mut Context<Self>) {
        if let Some(studio) = self.studio.clone() {
            studio.update(cx, |studio, cx| {
                studio.is_stopped(wish, cx);
                studio.recording_hears_short(wish, cx);
            });
        }
    }

    /// While something else can be heard as well. "Stop", "wait", "pause" and "go on" are for the recording, whatever else they are for.
    pub(super) fn recording_hears_beside(&self, aside: &Aside, cx: &mut Context<Self>) {
        let what = match aside {
            Aside::Stop => return self.stops_studio(&Wish::spoken("stop", None), cx),
            Aside::Recording(what) => *what,
            Aside::Wait | Aside::Pause => During::Pause,
            Aside::GoOn => During::GoOn,
            _ => return,
        };
        if let Some(studio) = self.studio.clone() {
            studio.update(cx, |studio, cx| studio.recording_hears(what, cx));
        }
    }

    /// Whether "undo that" can be about what the studio said last. Not if something about openctrl itself came later, such as "move the
    /// bar down". The button below it stays what it is.
    fn undoes_for_studio(&self) -> bool {
        self.for_studio.is_some_and(|since| {
            let own_came_later = self.own.as_ref().is_some_and(|(_, own)| *own >= since);
            is_still_meant(&since) && !own_came_later
        })
    }

    /// Then the words may be for one of its windows, so nothing begins with the first of them.
    pub(super) fn studio_is_in_use(&self, cx: &mut Context<Self>) -> bool {
        let studio = self.studio.clone();
        studio.is_some_and(|studio| studio.update(cx, |it, cx| it.is_in_use(cx)))
    }

    /// Since when the person speaks to the bar, so that a video that plays becomes silent, or that they do not speak any more.
    pub(super) fn tells_studio_who_speaks(&self, since: Option<Instant>, cx: &mut Context<Self>) {
        let Some(studio) = self.studio.clone() else {
            return;
        };
        studio.update(cx, |studio, cx| match since {
            Some(since) => studio.speaks_since(since, cx),
            None => studio.speaks_no_more(cx),
        });
    }

    /// Whoever clicks on the microphone is about to speak, and a video that plays would only disturb them.
    pub(super) fn hushes_studio(&self, cx: &mut Context<Self>) {
        self.tells_studio_who_speaks(Some(Instant::now()), cx);
        self.tells_studio_who_speaks(None, cx);
    }

    /// Nobody speaks at this moment. With `now`, the microphone is still on, and this may only be the pause between two words.
    pub(super) fn tells_studio_of_rest(&self, now: Option<&Open>, cx: &mut Context<Self>) {
        let goes_on = now.is_some_and(|open| !open.taken);
        if let Some(studio) = self.studio.clone() {
            studio.update(cx, |studio, cx| match goes_on {
                true => studio.speaks_no_more(cx),
                false => studio.hears_no_more(cx),
            });
        }
    }

    /// What is left to do for something that was said beside sound. The own player of openctrl becomes silent, and the window with the video
    /// knows what it was.
    pub(super) fn beside_own_player(
        &self,
        aside: Aside,
        to: To,
        cx: &mut Context<Self>,
    ) -> Option<Aside> {
        let Some(studio) = self.studio.clone() else {
            return Some(aside);
        };
        studio.update(cx, |studio, cx| match aside {
            Aside::Speaks(since) => {
                studio.speaks_beside(since, cx);
                None
            }
            Aside::Spoke(spoke) => match studio.spoke_beside(&spoke, cx) {
                Beside::Done => None,
                Beside::Stop => Some(Aside::Stop),
                Beside::Unclear => {
                    // A question stays where it is, and then the answer to it counts.
                    if to != To::Question {
                        studio.says(SAY_AGAIN, cx);
                    }
                    None
                }
            },
            // These count beside anything that plays, so they get here in this way if something else can be heard, too.
            Aside::Stop | Aside::Wait | Aside::Pause if studio.plays() => {
                studio.is_made_silent(Instant::now(), cx).then_some(aside)
            }
            other => Some(other),
        })
    }

    /// The sentence is over. Twice later, because the words are submitted a moment later, and "here" has to mean the same until then.
    pub(super) fn tells_studio_of_silence(&self, window: &Window, cx: &mut Context<Self>) {
        cx.defer_in(window, |_, window, cx| {
            cx.defer_in(window, |this, _, cx| {
                this.tells_studio_who_speaks(None, cx);
            });
        });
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
    pub(super) fn studio_button<'a>(
        &self,
        scene: &'a Scene,
        cx: &App,
    ) -> Option<(&'a str, Pressed)> {
        let studio = self.studio.as_ref().filter(|_| self.for_studio.is_some())?;
        match scene {
            Scene::Done {
                undo: Some(label), ..
            } if studio.read(cx).can_take_back() => Some((label, Pressed::Action(Action::Undo))),
            _ => None,
        }
    }

    /// Whether the button belongs to something that the studio said.
    pub(super) fn studio_presses(&self, action: Action, cx: &mut Context<Self>) -> bool {
        let studio = self.studio.clone().filter(|_| self.for_studio.is_some());
        studio.is_some_and(|studio| {
            studio.update(cx, |it, cx| {
                it.is_read();
                it.press(action, cx)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::STILL_MEANT;
    use crate::studio::Part;
    use crate::studio::tests::Desk;
    use gpui::TestAppContext;
    use openctrl_core::Progress;
    use openctrl_core::album::Id;
    use openctrl_core::taking::{Take, What};
    use std::cell::Cell;
    use std::rc::Rc;

    /// Whoever clicks there wants to say something, and nothing that plays may stand in for them.
    #[gpui::test]
    fn the_click_on_the_microphone_makes_a_video_silent(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.studio.update(cx, |studio, cx| {
            studio.opens(ForStudio::Cut(Id::read("20270101-104200").unwrap()), cx);
        });
        cx.run_until_parked();
        desk.hears("play it", cx);
        let plays = || desk.films.played.lock().plays;
        assert!(plays());
        in_bar(&desk, cx, Bar::turn_listening);
        assert!(!plays());
    }

    /// Each of them shows this button, whatever it is that it takes back.
    fn done() -> Scene {
        Scene::Done {
            progress: Progress::default(),
            text: "Inserted".into(),
            undo: Some("Undo".into()),
        }
    }

    fn offers(desk: &Desk, part: Part, cx: &mut TestAppContext) {
        desk.studio
            .update(cx, |studio, cx| studio.offers("Deleted", "Undo", part, cx));
        cx.run_until_parked();
    }

    fn in_bar(
        desk: &Desk,
        cx: &mut TestAppContext,
        change: impl FnOnce(&mut Bar, &mut Context<Bar>),
    ) {
        let bar = desk.bar(cx);
        bar.update(cx, |bar, _, cx| change(bar, cx)).unwrap();
        cx.run_until_parked();
    }

    /// Whether the studio would still take something back.
    fn is_offered(desk: &Desk, cx: &mut TestAppContext) -> bool {
        desk.studio
            .update(cx, |studio, cx| studio.press(Action::Undo, cx))
    }

    /// "Delete number 3", "insert number 1", and then the button brought back what was deleted, and what was inserted stayed.
    #[gpui::test]
    fn the_button_takes_back_what_the_engine_did_for_the_studio(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let begins = |part, cx: &mut TestAppContext| {
            offers(&desk, part, cx);
            desk.studio
                .update(cx, |studio, _| studio.takes(&Take::of(What::Screen), ""));
            cx.run_until_parked();
            desk.engine_shows(done(), cx);
        };
        for part in [Part::Library, Part::Area] {
            begins(part, cx);
            in_bar(&desk, cx, |bar, cx| {
                bar.press(Pressed::Action(Action::Undo), cx);
            });
            assert_eq!(desk.engine.pressed.take(), [Action::Undo], "{part:?}");
            begins(part, cx);
            desk.hears("undo that", cx);
            assert_eq!(desk.engine.submitted.take(), ["undo that"], "{part:?}");
            assert!(!is_offered(&desk, cx), "{part:?}");
        }
    }

    /// An hour later they mean something else, perhaps in another app.
    #[gpui::test]
    fn what_was_offered_long_ago_is_not_meant(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        offers(&desk, Part::Library, cx);
        in_bar(&desk, cx, |bar, _| {
            *bar.for_studio.as_mut().unwrap() -= STILL_MEANT;
        });
        desk.hears("undo that", cx);
        assert_eq!(*desk.engine.submitted.borrow(), ["undo that"]);
    }

    #[gpui::test]
    fn what_came_last_is_what_undo_is_about(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let moved_back = Rc::new(Cell::new(false));
        let (moves, bar) = (moved_back.clone(), desk.bar(cx));
        let bar = bar.entity(cx).unwrap();
        cx.update(|cx| {
            let sees = move |_, event: &BarEvent, _: &mut _| {
                moves.set(moves.get() || *event == BarEvent::MoveBack);
            };
            cx.subscribe(&bar, sees).detach();
        });
        offers(&desk, Part::Library, cx);
        desk.hears("move the bar down", cx);
        desk.hears("undo that", cx);
        assert!(moved_back.replace(false));
        assert!(is_offered(&desk, cx), "nobody took that back");
        // And the other way around.
        desk.hears("move the bar down", cx);
        offers(&desk, Part::Library, cx);
        desk.hears("undo that", cx);
        assert!(!moved_back.get());
        assert!(!is_offered(&desk, cx));
        assert!(desk.engine.submitted.borrow().is_empty());
    }
}
