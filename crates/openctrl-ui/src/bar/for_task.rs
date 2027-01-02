//! What the person says while a task runs, and the few words that count beside other sound.

use super::{Bar, BarEvent, SAY_AGAIN};
use crate::voice::{Aside, Moment};
use gpui::{Context, Window};
use openctrl_core::short::Short;
use openctrl_core::{Action, Scene, Wish};

const GO_ON: &str = "Say “go on” when I should continue";

/// For whom the person speaks.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum To {
    /// It is a new command.
    Bar,
    Question,
    Task {
        /// It waited before that.
        paused: bool,
    },
    /// What they spoke to is gone, and something else is there that they did not mean.
    Nobody,
}

impl Bar {
    pub(super) fn who_listens(&self) -> To {
        match self.scene {
            Some(Scene::Question { .. }) => To::Question,
            Some(Scene::Working(_)) => To::Task { paused: false },
            Some(Scene::Paused(_)) => To::Task { paused: true },
            _ if self.starting => To::Task { paused: false },
            _ => To::Bar,
        }
    }

    /// One of the few words that count although a film may have said them. Each does what is safe if nobody meant it.
    pub(super) fn hears_beside(
        &mut self,
        aside: Aside,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let to = match aside {
            Aside::Speaks(_) => self.begins_to_speak,
            _ => self.begins_to_speak.take(),
        };
        let to = to.unwrap_or_else(|| self.who_listens());
        let Some(aside) = self.beside_own_player(aside, to, cx) else {
            return cx.notify();
        };
        let asks = matches!(self.scene, Some(Scene::Question { .. }));
        self.not_done = match aside {
            Aside::NotDone(why) => Some(why),
            _ => None,
        };
        self.recording_hears_beside(&aside, cx);
        match (aside, to) {
            // Whatever is there by now.
            (Aside::Stop, _) if asks || self.engine.is_working() => {
                self.engine.add(&Wish::spoken("stop", None));
            }
            (Aside::NeverMind(wish), _) if asks || self.engine.is_working() => {
                self.engine.add(&wish);
            }
            // It thinks between two calls, also if the last one ended while they spoke.
            (Aside::Stop, _) if self.engine.has_agent() => {
                self.submit(Wish::spoken("stop", None), window, cx);
            }
            (Aside::Yes(wish), To::Question) => self.answered_beside(&wish),
            (Aside::Wait | Aside::Pause, To::Task { paused: false }) => {
                // A film says "go on" as well, so then it counts only after the name.
                let how = match self.is_beside_sound() {
                    true => "Say “hey control, go on” when I should continue",
                    false => GO_ON,
                };
                if !self.waits(how) {
                    self.start(Wish::spoken("wait", None), window, cx);
                }
            }
            (Aside::GoOn, To::Task { paused: true }) => self.goes_on_with_task(),
            (Aside::Sound(words), To::Task { paused: false }) => {
                self.engine.add(&Wish::spoken(words, None));
            }
            // A new command would end what works there.
            (_, To::Bar) if self.engine.is_working() => {}
            (Aside::Pause, To::Bar) => {
                self.submit(Wish::spoken("pause the music", None), window, cx);
            }
            (Aside::Sound(words), To::Bar) => self.submit(Wish::spoken(words, None), window, cx),
            _ => {}
        }
        cx.notify();
    }

    /// The last of what the person said while a task runs. It waited for that.
    pub(super) fn task_hears(
        &mut self,
        moment: Moment,
        paused: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.done_listening(cx);
        let still = match self.starting {
            true => self.submitted.clone(), // an empty line would look as if it was lost
            false => String::new(),
        };
        self.write(&still, cx);
        let moment = match moment {
            Moment::Over(wish) => Moment::Over(self.after_recording(wish, cx)),
            moment => moment,
        };
        let goes_on = match moment {
            Moment::Over(wish) if wish.is_empty() => {
                if !paused {
                    self.engine.press(Action::Resume);
                }
                !paused
            }
            Moment::Over(wish) if self.is_beside_task(&wish, cx) => {
                if !paused {
                    self.engine.press(Action::Resume);
                }
                !paused
            }
            Moment::Over(wish) => match self.short_for_task(&wish) {
                // A row of keys cannot wait, so for that it is a new command.
                Some(Short::Wait) if self.waits(GO_ON) => false,
                Some(Short::No) if self.waits("What should I do instead?") => {
                    self.no = Some(wish);
                    false
                }
                Some(short @ (Short::GoOn | Short::Yes | Short::Kind | Short::Leave)) => {
                    if short == Short::Leave && wish.in_english().contains("listen") {
                        cx.emit(BarEvent::Listen(false));
                    } else if short == Short::Leave {
                        self.leaves = true;
                    }
                    let goes_on = !paused || matches!(short, Short::GoOn | Short::Yes);
                    if goes_on {
                        self.no = None;
                        self.engine.press(Action::Resume);
                    }
                    goes_on
                }
                _ if self.adds(&wish) => {
                    self.own = None;
                    true
                }
                // It has ended meanwhile.
                _ => {
                    if matches!(self.scene, Some(Scene::Answer { .. })) {
                        // It came after they began to speak, so these words say nothing about it.
                        let halts = matches!(wish.short(), Some(Short::Wait | Short::No));
                        if halts && !self.engine.asked_back() {
                            return cx.notify();
                        }
                        self.put_away(cx);
                    }
                    if self.engine.is_working() && wish.short().is_some() {
                        // It takes in no words, and the recording has heard this one already.
                        return self.start(wish, window, cx);
                    }
                    return self.submit(wish, window, cx);
                }
            },
            Moment::Problem { title, .. } => {
                self.engine.wait(); // perhaps nobody has listened at all
                self.your_turn = Some(title);
                false
            }
            _ => {
                self.your_turn = Some(SAY_AGAIN.into());
                false
            }
        };
        if goes_on {
            self.shows_that_it_works();
        }
        cx.notify();
    }

    fn goes_on_with_task(&mut self) {
        self.no = None;
        self.engine.press(Action::Resume);
        self.shows_that_it_works();
    }

    /// At once, or the bar would say for a moment that it is the person's turn.
    fn shows_that_it_works(&mut self) {
        if let Some(Scene::Paused(progress)) = &self.scene {
            self.scene = Some(Scene::Working(progress.clone()));
        }
    }

    /// Whoever says more than such a word wants to be heard again after it.
    pub(super) fn short_for_task(&mut self, wish: &Wish) -> Option<Short> {
        let short = wish.short().filter(|_| self.engine.is_working());
        self.leaves &= short.is_some();
        short
    }

    /// Until the person says more. Returns whether the task can do that.
    pub(super) fn waits(&mut self, why: &str) -> bool {
        let waits = self.engine.wait();
        if waits {
            self.your_turn = Some(why.into());
        }
        waits
    }

    /// If they said only "no" before, the task hears both, or it would not know that it did something wrong.
    pub(super) fn adds(&mut self, wish: &Wish) -> bool {
        let no = self.no.take().filter(|_| wish.short().is_none());
        match no {
            Some(mut all) => {
                all.add(wish);
                self.engine.add(&all)
            }
            None => self.engine.add(wish),
        }
    }

    /// Whether the words of the person stand where a task would be.
    pub(super) fn hears_for_task(&self) -> bool {
        self.listening.is_some() && matches!(self.speaks_to, Some(To::Task { .. }))
    }
}
