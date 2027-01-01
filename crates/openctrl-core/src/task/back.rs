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
use std::cell::RefCell;
use std::thread;
use std::time::{Duration, Instant};

/// After so long without a key, a click or a movement, their hands rest.
const RESTS: Duration = Duration::from_millis(if cfg!(test) { 10 } else { 1_000 });
/// Nobody waits longer than that for it, or whoever works beside openctrl would hold it up for ever.
const LONGEST: Duration = Duration::from_millis(if cfg!(test) { 100 } else { 5_000 });
/// After that it waits for the first moment of this length without a key or a click, and again not longer than `LONGEST`.
const GAP: Duration = Duration::from_millis(if cfg!(test) { 5 } else { 500 });
/// So often within one step. After that, the AI decides.
const MOST: u32 = 3;

/// What the person did, and how openctrl goes on.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Back {
    /// Its window is in front again, so the step can begin anew.
    There,
    /// They had nothing to do with it, or the window did not come back.
    No,
    /// The AI decides. What it hears.
    Look(&'static str),
    /// They said something meanwhile.
    Corrected,
    /// The coding agent would give up before that.
    Late,
}

/// What came of the wait for their hands.
enum Hands {
    Rest,
    /// They write on without a stop, or hold something down.
    Busy,
    /// They speak or said "wait".
    Spoke,
}

/// How often the window was brought back.
#[derive(Default)]
pub(super) struct Away {
    times: u32,
    /// openctrl only waited, and they were free to work elsewhere meanwhile.
    is_free: bool,
    /// Until then their keys went somewhere else: to another window, or to a question of openctrl.
    pub(super) until: Option<Instant>,
}

impl Run<'_, '_> {
    /// Before each step: its window may be brought back a few times.
    pub(super) fn stays_here(&mut self) {
        self.away.times = 0;
        self.away.is_free = false;
    }

    /// openctrl only waits now and needs no window in front, so they can work in any other one until the next step.
    pub(super) fn may_go_away(&mut self) {
        self.away.is_free = true;
    }

    /// For the AI. While it was thinking, the person may have begun to work somewhere else.
    pub(super) fn look_at_its_window(&mut self) -> Result<Seen, Outcome> {
        // Whoever has just said something may have gone there to show what they mean.
        let has_spoken = matches!(self.memory.talk.last(), Some(Turn::Person(_)));
        let may_stay = self.away.is_free || self.away.times == MOST || has_spoken;
        self.stays_here();
        match may_stay {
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
    pub(super) fn comes_back(
        &mut self,
        action: &Action,
        trouble: &Trouble,
    ) -> Result<Back, Outcome> {
        let here = |seen: &Seen| seen.look.window.as_ref().map(|it| it.id);
        let window = here(&self.memory.newest);
        // If a step before this one has led somewhere else, only the AI knows where it wants to go on.
        let is_planned_for_it = window.is_some() && window == here(&self.shown);
        // A wait needs no window in front, and begun anew it would take longer than it may.
        let only_waits = matches!(action, Action::WaitFor(..));
        let is_held = *trouble == Trouble::Held;
        match trouble {
            Trouble::Held => {}
            Trouble::LostFocus(_) if is_planned_for_it && !only_waits && self.has_pressed() => {
                let seen = self.read(|desktop| desktop.look_at_front(false))?;
                // They can also be back already, or in another field of the same window.
                if here(&seen) != window && !self.is_with_them(&seen, false) {
                    return Ok(Back::Look(CAME_UP));
                }
            }
            _ => return Ok(Back::No),
        }
        if self.away.times == MOST {
            return Ok(Back::Look(if is_held { HOLDS } else { AWAY }));
        }
        if self.is_late(LONGEST * 2) {
            return Ok(Back::Late);
        }
        let hands = self.until_they_rest(if is_held { LETS_GO } else { WAITS })?;
        if self.is_corrected() {
            return Ok(Back::Corrected);
        }
        Ok(match hands {
            Hands::Spoke => Back::There,
            Hands::Busy => Back::Look(if is_held { HOLDS } else { BUSY }),
            Hands::Rest if is_held || self.brings_back()? => Back::There,
            Hands::Rest => Back::No,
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
            if self.is_late(LONGEST * 2) {
                return Ok(seen);
            }
            match self.until_they_rest(WAITS)? {
                Hands::Rest if self.brings_back()? => {}
                // That took a while, and whoever spoke meanwhile may mean what is in front now.
                Hands::Rest | Hands::Spoke => return look(self),
                Hands::Busy => {
                    self.note(BUSY.into());
                    return look(self);
                }
            }
        }
    }

    /// Whether another window is in front because the person went there. One can also come up by itself, and then the AI has to hear
    /// of it. So it has to be one that was there before, and they clicked into it or switched to it.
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
        // Right after a step in the same app, it can also be a question that this step has brought up.
        let may_be_asked = after_a_step && before.look.front == seen.look.front;
        was_there && !may_be_asked && self.has_gone_there()
    }

    /// Since openctrl last looked at the window that it works in.
    fn has_pressed(&mut self) -> bool {
        let pressed = self.worker.desktop.person_did().pressed();
        self.is_new(pressed)
    }

    /// The same for a click into the window that is in front now, or a switch to another one.
    fn has_gone_there(&mut self) -> bool {
        let clicked = self.worker.desktop.person_clicked_here();
        let switched = self.worker.desktop.person_did().switched;
        self.is_new(clicked.max(switched))
    }

    fn is_new(&self, at: Option<Instant>) -> bool {
        let since = self.memory.newest.began;
        since.is_some_and(|since| at.is_some_and(|at| at >= since))
    }

    /// Whatever they type, click or hold at this moment would go to the window of openctrl. Breaks off if they speak or said "wait".
    fn until_they_rest(&mut self, why: &str) -> Result<Hands, Outcome> {
        self.away.times += 1;
        self.waited = true;
        let rested: Result<bool, Trouble> = self.meanwhile(why.into(), |run| {
            let signal = run.worker.signal;
            let desktop = RefCell::new(&mut *run.worker.desktop);
            let pressed = || {
                let did = desktop.borrow_mut().person_did();
                let now = did.holds.then(Instant::now);
                (now.max(did.pressed()), did.moved)
            };
            let all = || {
                let (pressed, moved) = pressed();
                pressed.max(moved)
            };
            wait_until_still(all, (RESTS, LONGEST), signal, thread::sleep)?;
            // A hand that only moves the mouse does no harm.
            wait_until_still(|| pressed().0, (GAP, LONGEST), signal, thread::sleep)?;
            Ok(pressed().0.is_none_or(|last| last.elapsed() >= GAP))
        });
        self.hold()?;
        Ok(match rested {
            Ok(true) => Hands::Rest,
            Ok(false) => {
                // The AI decides, and nobody waits once more before it looks.
                self.away.times = MOST;
                Hands::Busy
            }
            Err(_) => Hands::Spoke,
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
        self.away.until = Some(Instant::now());
        self.settle()?;
        Ok(is_there)
    }
}

/// What the bar says as long as openctrl waits for the hands of the person.
pub const FOR_THEIR_HANDS: [&str; 2] = [WAITS, LETS_GO];
const WAITS: &str = "Waiting until you are done there";
const LETS_GO: &str = "Waiting until you let go of the key or the button";
/// For the AI.
const AWAY: &str = "The person works in another window at the moment, and the one that you work in did not stay in front, \
    although openctrl brought it back 3 times. Nothing was done in theirs. Bring yours to the front and go on, or end and tell \
    them what is left.";
const BUSY: &str = "The person is typing or clicking in another window without a stop, so openctrl did not take it away from them. \
    Nothing was done in theirs. Bring yours to the front and go on, or end and tell them what is left.";
const HOLDS: &str = "The person holds down a key or a button of the mouse, and an input would get mixed up with that. Nothing was \
    done. Try it again, or end and tell them what is left.";
const CAME_UP: &str = "Something else came to the front while the person clicked or typed.";

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::super::stage::{Stage, stage};
    use super::*;
    use crate::ai::{Step, Until};
    use crate::hands::PersonDid;
    use crate::screen::WindowId;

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

    /// With keys, or with the bar that lists the windows. That is no click into the other one.
    #[test]
    fn whoever_switches_to_another_window_gets_it_as_well() {
        for moment in [Moment::Find, Moment::Judge, Moment::Act, Moment::Settle] {
            let mut stage = stage(panes(), [sends()]);
            stage.at(moment, |w| w.person_switches_to(letter()));
            stage.play("send hi to Sam");
            assert_eq!(stage.sent(), ["hi"], "{moment:?}");
            assert_eq!(came_back(&stage), 1, "{moment:?}");
            assert_eq!(stage.requests(), 1, "{moment:?}");
        }
    }

    /// An app that needs a while to open, a call or an alarm. Whatever they click or type at the same time says nothing about that.
    #[test]
    fn what_comes_up_by_itself_stays_in_front() {
        let call = || {
            pane(
                5,
                "Calls",
                "Kim calls",
                vec![button("Accept", Effect::Close)],
            )
        };
        let chat_id = chat().window.id;
        let hands: [fn(&mut World, WindowId); 2] = [
            |w, chat| w.person_clicks(chat),
            |w, _| w.did.typed = Some(Instant::now()),
        ];
        for did in hands {
            for came in [call(), letter()] {
                for moment in [Moment::Find, Moment::Act, Moment::Settle] {
                    let works = says([press("Emoji"), fill("Message", "hi")]);
                    let ends = || says([step(Step::Say("Kim calls.".into()))]);
                    let mut stage = stage(panes(), [works, ends(), ends()]);
                    let (title, came) = (came.window.title.clone(), came.clone());
                    stage.at(moment, move |w| {
                        did(w, chat_id);
                        w.show(came);
                    });
                    stage.play("write hi to Sam");
                    let what = format!("{moment:?} {title}");
                    assert_eq!(came_back(&stage), 0, "{what}");
                    assert!(stage.told_ai(1).contains(&title), "{what}");
                }
            }
        }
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
        stage.at(Moment::Act, |w| w.did.typed = Some(Instant::now()));
        stage.at(Moment::Settle, move |w| w.person_goes_to(page()));
        stage.play("open the link");
        assert_eq!(stage.inputs(), ["Press Link in Sam"]);
        assert!(stage.told_ai(1).contains("Headlines"));
    }

    /// Their letters would land in the window of openctrl, and a key that they hold would delete something there.
    #[test]
    fn nobody_takes_the_window_from_under_their_hands() {
        let types: fn() -> PersonDid = || PersonDid {
            typed: Some(Instant::now()),
            ..PersonDid::default()
        };
        let holds = |clicked| PersonDid {
            clicked,
            holds: true,
            ..PersonDid::default()
        };
        for does_type in [true, false] {
            let ends = says([step(Step::Say("You are busy.".into()))]);
            let mut stage = stage(panes(), [sends(), ends]);
            stage.at(Moment::Act, move |w| {
                w.person_goes_to(letter());
                let clicked = w.did.clicked;
                w.hands = Some(match does_type {
                    true => Box::new(types),
                    false => Box::new(move || holds(clicked)),
                });
            });
            let report = stage.play("send hi to Sam");
            assert_eq!(stage.inputs(), [""; 0]);
            assert!(stage.told_ai(1).contains(BUSY));
            assert_eq!(report.outcome, Outcome::Said("You are busy.".into()));
        }
    }

    /// They need not stop for long: between two sentences is enough, however long they wrote before that.
    #[test]
    fn the_first_gap_between_their_keys_is_enough() {
        for holds in [false, true] {
            let mut stage = stage(panes(), [sends()]);
            stage.at(Moment::Act, move |w| {
                w.person_goes_to(letter());
                let until = Instant::now() + LONGEST + GAP * 2;
                w.hands = Some(Box::new(move || PersonDid {
                    typed: Some(Instant::now().min(until)),
                    holds: holds && Instant::now() < until,
                    ..PersonDid::default()
                }));
            });
            stage.play("send hi to Sam");
            assert_eq!((stage.sent(), stage.requests()), (vec!["hi".into()], 1));
            assert_eq!(came_back(&stage), 1);
        }
    }

    /// A movement is no reason to wait for long.
    #[test]
    fn a_hand_that_never_rests_gets_the_window_taken_away() {
        let mut stage = stage(panes(), [sends()]);
        stage.at(Moment::Act, |w| {
            w.person_goes_to(letter());
            let did = w.did;
            w.hands = Some(Box::new(move || PersonDid {
                moved: Some(Instant::now()),
                ..did
            }));
        });
        stage.play("send hi to Sam");
        assert_eq!((stage.sent(), came_back(&stage)), (vec!["hi".into()], 1));
    }

    /// Shift, or a button of the mouse. Nothing was done, so it was no try, and twice is not too often.
    #[test]
    fn whatever_they_hold_ends_no_task() {
        let mut stage = self::stage(panes(), [sends()]);
        stage.world.borrow_mut().held = 2;
        stage.play("send hi to Sam");
        assert_eq!((stage.sent(), stage.requests()), (vec!["hi".into()], 1));
        // Again and again. Then the AI decides.
        let ends = says([step(Step::Say("You hold a key.".into()))]);
        let mut stage = self::stage(panes(), [sends(), sends(), ends]);
        stage.world.borrow_mut().held = usize::MAX;
        let report = stage.play("send hi to Sam");
        assert_eq!(report.outcome, Outcome::Said("You hold a key.".into()));
        assert_eq!((stage.inputs().len(), stage.requests()), (0, 3));
        assert!(stage.told_ai(1).contains(HOLDS));
    }

    /// Nothing is pressed or typed for it. And begun anew, it could take longer than the coding agent waits.
    #[test]
    fn a_wait_for_some_words_does_not_begin_anew() {
        let waits = Action::WaitFor("Moon".into(), Duration::from_secs(5));
        let ends = says([step(Step::Say("It did not come.".into()))]);
        let mut stage = stage(panes(), [says([step(Step::Do(waits))]), ends]);
        stage.at(Moment::Act, |w| w.person_goes_to(letter()));
        stage.play("wait for the moon");
        assert!(
            stage
                .told_ai(1)
                .contains("Something else came to the front")
        );
        assert_eq!(came_back(&stage), 1, "only for the next look");
    }

    /// What they typed in their own window is nothing that the AI has to see.
    #[test]
    fn a_step_that_sends_goes_on_after_they_typed_elsewhere() {
        let mut stage = stage(panes(), [sends()]);
        stage.after(1, Moment::Find, |w| {
            w.person_goes_to(letter());
            w.person_types("Message", ", how are you?");
        });
        stage.play("send hi to Sam");
        assert_eq!((stage.sent(), stage.requests()), (vec!["hi".into()], 1));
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
            w.did.typed = Some(Instant::now() + Duration::from_secs(60));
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
