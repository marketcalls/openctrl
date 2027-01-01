//! The person goes to another window while openctrl works in one.
//!
//! Nothing of openctrl goes to that window. It waits until their hands rest, puts its own window in front again and goes on with
//! the step that was not done. What may have happened already is no case for this, because nobody does it a second time.

use super::Outcome;
use super::page::Seen;
use super::run::{Run, is_about_windows};
use crate::action::Action;
use crate::ai::Turn;
use crate::hands::wait_until_still;
use crate::safety::Verdict;
use crate::screen::Trouble;
use std::ops::ControlFlow;
use std::thread;
use std::time::{Duration, Instant};

/// After so long without a key, a click or a movement, their hands rest.
const RESTS: Duration = Duration::from_millis(if cfg!(test) { 10 } else { 1_000 });
/// Then it goes on in any case, or whoever works beside it would hold it up for ever.
const LONGEST: Duration = Duration::from_millis(if cfg!(test) { 100 } else { 5_000 });
/// So often within one step. After that, the AI decides.
const MOST: u32 = 3;

/// What the person did, and how openctrl goes on.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Back {
    /// Its window is in front again, so the step can begin anew.
    There,
    /// They had nothing to do with it, or the window did not come back.
    No,
    /// They go away from it again and again.
    TooOften,
    /// They said something meanwhile.
    Corrected,
    /// The coding agent would give up before that.
    Late,
}

/// How often the window was brought back.
#[derive(Default)]
pub(super) struct Away {
    times: u32,
    /// openctrl only waited, and they were free to work elsewhere meanwhile.
    is_free: bool,
}

impl Run<'_, '_> {
    /// Before each step: its window may be brought back a few times.
    pub(super) fn stays_here(&mut self) {
        self.away = Away::default();
    }

    /// openctrl only waits now and needs no window in front, so they can work in any other one until the next step.
    pub(super) fn may_go_away(&mut self) {
        self.away.is_free = true;
    }

    /// For the AI. While it was thinking, the person may have begun to work somewhere else.
    pub(super) fn look_at_its_window(&mut self) -> Result<Seen, Outcome> {
        // Whoever has just said something may have gone there to show what they mean.
        let has_spoken = matches!(self.memory.talk.last(), Some(Turn::Person(_)));
        let before = std::mem::take(&mut self.away);
        match before.is_free || before.times == MOST || has_spoken {
            true => self.look_for_ai(),
            false => self.look_here(false, Self::look_for_ai),
        }
    }

    /// What came of a step.
    pub(super) fn look_beside(&mut self, action: &Action) -> Result<Seen, Outcome> {
        match is_about_windows(action) {
            true => self.look_after(action),
            false => self.look_here(true, |run| run.look_after(action)),
        }
    }

    /// For a saved task, which looks until the screen is as its next step needs it.
    pub(super) fn look_again(&mut self) -> Result<Seen, Outcome> {
        self.look_here(true, |run| run.look(false))
    }

    /// After a step that did not begin.
    pub(super) fn comes_back(&mut self, trouble: &Trouble) -> Result<Back, Outcome> {
        let here = |seen: &Seen| seen.look.window.as_ref().map(|it| it.id);
        let window = here(&self.memory.newest);
        // If a step before this one has led somewhere else, only the AI knows where it wants to go on.
        let is_planned_for_it = window.is_some() && window == here(&self.shown);
        if !matches!(trouble, Trouble::LostFocus(_)) || !is_planned_for_it || !self.has_pressed() {
            return Ok(Back::No);
        }
        let seen = self.read(|desktop| desktop.look_at_front(false))?;
        // They can also be back already, or in another field of the same window.
        if here(&seen) != window && !self.is_with_them(&seen, false) {
            return Ok(Back::No);
        }
        if self.away.times == MOST {
            return Ok(Back::TooOften);
        }
        if self.is_late(LONGEST) {
            return Ok(Back::Late);
        }
        let have_rested = self.until_they_rest()?.is_continue();
        if self.is_corrected() {
            return Ok(Back::Corrected);
        }
        Ok(match !have_rested || self.brings_back()? {
            true => Back::There,
            false => Back::No,
        })
    }

    /// Looks again after its window was brought back, if the person had gone to another one.
    fn look_here(
        &mut self,
        after_a_step: bool,
        look: impl Fn(&mut Self) -> Result<Seen, Outcome>,
    ) -> Result<Seen, Outcome> {
        loop {
            let seen = look(self)?;
            if !self.is_with_them(&seen, after_a_step) {
                return Ok(seen);
            }
            if self.away.times == MOST {
                self.note(AWAY.into());
                return Ok(seen);
            }
            if self.is_late(LONGEST) {
                return Ok(seen);
            }
            if self.until_they_rest()?.is_break() || !self.brings_back()? {
                // That took a while, and whoever spoke meanwhile may mean what is in front now.
                return look(self);
            }
        }
    }

    /// Whether another window is in front because the person went there. One can also come up by itself, and then the AI has to hear
    /// of it. Right `after_a_step`, that step can have opened it, so only a click into a window that was there before says enough.
    fn is_with_them(&mut self, seen: &Seen, after_a_step: bool) -> bool {
        let before = &self.memory.newest;
        let Some(ours) = before.look.window.as_ref() else {
            return false;
        };
        let there = seen.look.window.as_ref().map(|it| it.id);
        // What openctrl may not see is nothing to guess about.
        if there == Some(ours.id) || before.hidden.is_some() || seen.hidden.is_some() {
            return false;
        }
        let was_there = before.look.others.iter().any(|it| Some(it.id) == there);
        match (before.look.front != seen.look.front, after_a_step) {
            (true, false) => self.has_pressed(),
            // In the same app, it can also be a question that came up by itself and that they answer.
            (true, true) | (false, false) => was_there && self.has_clicked_here(),
            (false, true) => false,
        }
    }

    /// Since openctrl last looked at the window that it works in.
    fn has_pressed(&mut self) -> bool {
        let pressed = self.worker.desktop.person_did().pressed;
        self.is_new(pressed)
    }

    /// Into the window that is in front now.
    fn has_clicked_here(&mut self) -> bool {
        let clicked = self.worker.desktop.person_clicked_here();
        self.is_new(clicked)
    }

    fn is_new(&self, at: Option<Instant>) -> bool {
        let since = self.memory.newest.began;
        since.is_some_and(|since| at.is_some_and(|at| at >= since))
    }

    /// Whatever they type or click at this moment would go to the window of openctrl. Breaks off if they speak or said "wait".
    fn until_they_rest(&mut self) -> Result<ControlFlow<()>, Outcome> {
        self.away.times += 1;
        self.waited = true;
        let rested = self.meanwhile(WAITS.into(), |run| {
            let desktop = &mut run.worker.desktop;
            let hands = || {
                let did = desktop.person_did();
                did.moved.max(did.pressed)
            };
            wait_until_still(hands, (RESTS, LONGEST), run.worker.signal, thread::sleep)
        });
        self.hold()?;
        Ok(match rested {
            Ok(()) => ControlFlow::Continue(()),
            Err(_) => ControlFlow::Break(()),
        })
    }

    /// Goes the way of every step, through the rules as well. Gives back whether it worked.
    fn brings_back(&mut self) -> Result<bool, Outcome> {
        let window = self.memory.newest.look.window.as_ref().map(|it| it.id);
        let action = Action::FocusWindow(window.unwrap_or_default());
        let worker = &mut *self.worker;
        let Ok(target) = worker.desktop.find(&action, &self.memory.newest.look) else {
            return Ok(false);
        };
        let Verdict::Go(approved) = (worker.judge)(&action, &target, &self.memory.told) else {
            return Ok(false);
        };
        let is_there = worker.desktop.act(approved, worker.signal).is_ok();
        self.settle()?;
        Ok(is_there)
    }
}

/// For the person, in the bar.
const WAITS: &str = "Waiting until you are done there";
/// For the AI.
pub(super) const AWAY: &str = "The person works in another window at the moment, and the one that you work in did not stay in \
    front, although openctrl brought it back 3 times. Nothing was done in theirs. Bring yours to the front and go on, or end and \
    tell them what is left.";

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::super::stage::{Stage, stage};
    use super::*;
    use crate::ai::{Step, Until};

    /// What the person works in meanwhile. The AI never meant it, so the fake world notices every input that lands there.
    fn letter() -> Pane {
        let things = vec![field("Message", "Dear Kim"), button("Send", Effect::Close)];
        pane(3, "Letters", "To Kim", things)
    }

    fn sends() -> Says {
        says([fill("Message", "hi"), press("Send"), done("Sent.")])
    }

    fn panes() -> Vec<Pane> {
        vec![letter(), chat()]
    }

    /// Everything that arrived, but not that a window came back.
    fn inputs(stage: &Stage) -> Vec<String> {
        let all = stage.inputs().into_iter();
        all.filter(|it| !it.starts_with("Focus")).collect()
    }

    fn came_back(stage: &Stage) -> usize {
        stage.inputs().len() - inputs(stage).len()
    }

    /// Wherever it happens: nothing lands in their window, and the AI is not asked again.
    #[test]
    fn a_click_into_another_window_does_not_end_a_step() {
        for moment in [Moment::Find, Moment::Judge, Moment::Act, Moment::Settle] {
            for before in 0..2 {
                let mut stage = stage(panes(), [sends()]);
                stage.after(before, moment, |w| w.person_goes_to(letter()));
                let report = stage.play("send hi to Sam");
                let what = format!("{moment:?} {before}");
                assert_eq!(report.outcome, Outcome::Done("Sent.".into()), "{what}");
                assert_eq!(stage.sent(), ["hi"], "{what}");
                let all = ["Fill Message in Sam", "Press Send in Sam"];
                assert_eq!(inputs(&stage), all, "{what}");
                assert_eq!(came_back(&stage), 1, "{what}");
                assert_eq!((stage.requests(), report.turns), (1, 1), "{what}");
            }
        }
    }

    /// Otherwise whoever reads mail while openctrl thinks would bring every task to an end.
    #[test]
    fn a_click_while_the_ai_thinks_changes_nothing_that_it_sees() {
        let replies = || {
            let next = says([press("Send"), done("Sent.")]);
            [says([fill("Message", "hi")]), next]
        };
        let mut undisturbed = stage(panes(), replies());
        undisturbed.play("send hi to Sam");
        let mut stage = stage(panes(), replies());
        // Each look for the AI, and the one after the step.
        stage.after(2, Moment::Look, |w| w.person_goes_to(letter()));
        let report = stage.play("send hi to Sam");
        assert_eq!(report.outcome, Outcome::Done("Sent.".into()));
        assert_eq!((stage.sent(), came_back(&stage)), (vec!["hi".into()], 1));
        // Every look gives out new numbers.
        let told = stage.told_ai(1).replace("[400", "[300");
        assert_eq!(told, undisturbed.told_ai(1));
    }

    /// It is the yes to this step, and the step was not done yet.
    #[test]
    fn a_yes_still_counts_after_the_person_was_away() {
        let mut stage = stage(panes(), [sends()]);
        stage.person.yes = [true].into();
        // Before it can count as the first risky step that they asked for.
        stage.after(1, Moment::Act, |w| w.person_goes_to(letter()));
        let report = stage.play("write something nice to Sam");
        assert_eq!(report.outcome, Outcome::Done("Sent.".into()));
        assert_eq!(stage.sent(), ["hi"]);
        assert_eq!(stage.person.questions.len(), 1, "nobody is asked twice");
    }

    /// Half of it has arrived, and nobody does it a second time.
    #[test]
    fn what_may_have_happened_is_not_done_again() {
        let looks = says([step(Step::Say("Half of it is there.".into()))]);
        let typed = says([types("Message", "see you at five"), press("Send")]);
        let mut stage = stage(panes(), [typed, looks]);
        stage.at(Moment::Typing, |w| w.person_goes_to(letter()));
        stage.play("write to Sam");
        assert_eq!(inputs(&stage), ["Type Message in Sam"]);
        assert_eq!(stage.sent(), [""; 0]);
    }

    /// An alarm or a call. What is in front now is news for the AI, as before.
    #[test]
    fn a_window_that_comes_up_by_itself_is_not_taken_away() {
        let looks = || says([step(Step::Say("No.".into()))]);
        let mut stage = stage(panes(), [sends(), looks(), looks()]);
        stage.at(Moment::Act, |w| w.show(letter()));
        stage.play("send hi to Sam");
        assert_eq!(stage.inputs(), [""; 0]);
        assert!(stage.told_ai(1).contains("Dear Kim"));
    }

    /// A step can open another window, and a click of the person into something else at the same time says nothing about that.
    #[test]
    fn what_a_step_has_opened_stays_in_front() {
        let page = || pane(5, "Browser", "News", vec![text("Headlines")]);
        let mut chat = chat();
        chat.things
            .push(button("Link", Effect::Open(Box::new(page()))));
        let replies = [says([press("Link")]), says([done("It is open.")])];
        let mut stage = stage(vec![letter(), chat], replies);
        stage.at(Moment::Act, |w| {
            w.pressed = Some(Instant::now());
        });
        stage.at(Moment::Settle, move |w| w.person_goes_to(page()));
        stage.play("open the link");
        assert_eq!(stage.inputs(), ["Press Link in Sam"]);
        assert!(stage.told_ai(1).contains("Headlines"));
    }

    /// Nobody fights with them over the screen. The AI hears in one sentence what is going on.
    #[test]
    fn whoever_goes_away_again_and_again_is_left_alone() {
        let ends = says([step(Step::Say("You are busy.".into()))]);
        let mut stage = stage(panes(), [sends(), ends]);
        stage.world.borrow_mut().chaos = Some(Box::new(|moment, world| {
            let is_back = world.front().window.id == chat().window.id;
            if moment == Moment::Act && is_back {
                world.person_goes_to(letter());
            }
        }));
        let report = stage.play("send hi to Sam");
        assert_eq!(report.outcome, Outcome::Said("You are busy.".into()));
        assert_eq!(inputs(&stage), [""; 0]);
        assert_eq!(came_back(&stage), MOST as usize);
        assert!(stage.told_ai(1).contains(AWAY));
    }

    /// Also while openctrl waits for their hands.
    #[test]
    fn stop_counts_while_it_waits_for_them() {
        let mut stage = stage(panes(), [sends()]);
        let signal = stage.world.borrow().signal.clone();
        stage.at(Moment::Act, move |w| {
            w.person_goes_to(letter());
            // Their hands never rest, so only Stop can end the wait.
            w.pressed = Some(Instant::now() + Duration::from_secs(60));
            signal.stop();
        });
        let report = stage.play("send hi to Sam");
        assert_eq!(report.outcome, Outcome::Stopped);
        assert_eq!(stage.inputs(), [""; 0]);
    }

    /// What is private stays private. Nobody looks behind it, and nothing is moved.
    #[test]
    fn a_private_window_is_left_in_front() {
        let bank = || pane(6, "Bank", "Account", vec![text("Balance of a rich person")]);
        let looks = || says([step(Step::Say("No.".into()))]);
        let mut stage = stage(vec![bank(), chat()], [sends(), looks(), looks()]);
        stage.at(Moment::Act, move |w| w.person_goes_to(bank()));
        stage.play("send hi to Sam");
        assert_eq!(stage.inputs(), [""; 0]);
        let asked = stage.ai.asked.borrow();
        assert!(asked.iter().all(|it| !it.contains("Balance")));
    }

    /// openctrl needs no window in front while it only waits. They work on, and it does not take that away from them.
    #[test]
    fn whoever_works_elsewhere_during_a_wait_may_stay_there() {
        let until = Until {
            appears: Some("Sent".into()),
            ..Until::default()
        };
        let watches = says([step(Step::Watch(until, Duration::from_secs(60)))]);
        let ends = says([step(Step::Say("It took too long.".into()))]);
        let mut stage = stage(panes(), [watches, ends]);
        stage.after(1, Moment::Wait, |w| w.person_goes_to(letter()));
        stage.play("tell me when it is sent");
        assert_eq!(came_back(&stage), 0);
    }
}
