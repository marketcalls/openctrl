//! The person goes to another window while openctrl works in one.
//!
//! Nothing of openctrl goes to that window. It waits until their hands rest, puts its own window in front again and goes on with
//! the step that was not done. What may have happened already is no case for this, because nobody does it a second time.

use super::Outcome;
use super::memory::Last;
use super::page::Seen;
use super::run::{Run, is_about_windows};
use super::step::{Fate, NOTHING_COPIED};
use crate::action::Action;
use crate::hands::{LETS_GO, LONGEST, WAITS, gap, is_at_it, rest};
use crate::safety::Verdict;
use crate::scene::State;
use crate::screen::{Look, Settled, Trouble, WindowId};
use std::time::Instant;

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
    /// They said something by themselves since the AI last looked.
    pub(super) has_spoken: bool,
    /// The same with an answer to a question.
    pub(super) has_answered: bool,
    /// The newest look shows this window, and it is theirs.
    theirs: Option<WindowId>,
    /// What a step has changed in its own window was not seen yet.
    has_missed_a_step: bool,
}

impl Away {
    /// Of a task that begins or goes on. `has_spoken` is whether they said that with words.
    pub(super) fn after_words(has_spoken: bool) -> Away {
        Away {
            has_spoken,
            ..Away::default()
        }
    }
}

impl Run<'_, '_> {
    /// Before each step: its window may be brought back a few times.
    pub(super) fn stays_here(&mut self) {
        self.away.times = 0;
        self.away.is_free = false;
        self.away.theirs = None;
    }

    /// openctrl only waits now and needs no window in front, so they can work in any other one until the next step.
    pub(super) fn may_go_away(&mut self) {
        self.away.is_free = true;
    }

    /// For the AI. While it was thinking, the person may have begun to work somewhere else.
    pub(super) fn look_at_its_window(&mut self) -> Result<Seen, Outcome> {
        // Whoever has just said something may have gone there to show what they mean. An answer to a question is no reason: they
        // give it beside their own work.
        let has_spoken = std::mem::take(&mut self.away.has_spoken);
        let has_answered = std::mem::take(&mut self.away.has_answered);
        let was_told = self.away.times == MOST;
        let may_stay = self.away.is_free || was_told || has_spoken;
        let theirs = self.away.theirs;
        self.stays_here();
        self.away.has_missed_a_step = false;
        if !may_stay {
            let seen = self.look_here(false, Self::look_for_ai)?;
            if has_answered && self.away.times > 0 && self.away.theirs.is_none() {
                self.note(ANSWERED_THERE.into());
            }
            return Ok(seen);
        }
        let seen = self.look_for_ai()?;
        if was_told {
            self.away.theirs = theirs;
            return Ok(seen);
        }
        self.away.theirs = self.their_window(&seen, false);
        if self.away.theirs.is_some() {
            self.note(THEIRS.into());
        }
        Ok(seen)
    }

    /// Whether this look shows a window of theirs, which says nothing about what came of a step.
    pub(super) fn is_theirs(&self, seen: &Seen) -> bool {
        let there = seen.look.window.as_ref().map(|it| it.id);
        self.away.theirs.is_some() && there == self.away.theirs
    }

    /// Whoever is in the middle of a word would write the rest of it into what this step puts in front. What the AI hears if there
    /// is no gap between their keys.
    pub(super) fn waits_for_a_gap(&mut self, action: &Action) -> Result<Option<Fate>, Outcome> {
        let takes_the_front = matches!(
            action,
            Action::FocusWindow(_)
                | Action::OpenApp(_)
                | Action::OpenUrl(_)
                | Action::OpenFolder(_)
        );
        if !takes_the_front || !is_at_it(&mut *self.worker.desktop) {
            return Ok(None);
        }
        if self.is_late(LONGEST) {
            return Ok(Some(Fate::Late));
        }
        let has_gap = self.finds_a_gap();
        if self.hold()? && self.is_corrected() {
            return Ok(Some(Fate::Corrected));
        }
        Ok((has_gap == Ok(false)).then(|| Fate::Look(format!("not done. {NO_GAP}"))))
    }

    /// The same for a file that openctrl has made and lets the system open. Whether there is a gap. An error is Stop or a pause.
    pub(super) fn has_a_gap_for_a_file(&mut self) -> Result<bool, Trouble> {
        match is_at_it(&mut *self.worker.desktop) {
            false => Ok(true),
            true if self.is_late(LONGEST) => Ok(false),
            true => self.finds_a_gap(),
        }
    }

    fn finds_a_gap(&mut self) -> Result<bool, Trouble> {
        self.waited = true;
        self.meanwhile(WAITS.into(), |run| {
            gap(&mut *run.worker.desktop, run.worker.signal)
        })
    }

    /// What came of a step.
    pub(super) fn look_beside(&mut self, action: &Action) -> Result<Seen, Outcome> {
        match is_about_windows(action) {
            true => self.look_after(action),
            false => self.look_here(true, |run| run.look_after(action)),
        }
    }

    /// What is left of a step that was done while the person is in a window of their own and does not pause there. That window says
    /// nothing about what came of it, so the newest look stays the one before, and the next step waits for their hands again.
    /// `is_certain` if the system itself said that it worked. Gives back whether the steps after this one make no sense any more.
    pub(super) fn leave_unseen(
        &mut self,
        action: &Action,
        known: &str,
        settled: Settled,
        is_certain: bool,
    ) -> bool {
        let nothing = Look::default();
        let last = if is_certain {
            Last::Changed
        } else {
            Last::Unseen
        };
        self.end_step(State::Done(self.began.elapsed()));
        self.remember_filled(action, &nothing);
        self.remember_for_the_reply(action, last, settled, &nothing);
        self.memory.record.spoil();
        self.away.has_missed_a_step = true;
        // The desktop has seen a text arrive.
        self.memory.learned |= action.typed().is_some();
        if !matches!(action, Action::WaitFor(..)) {
            self.memory.last = last;
        }
        let copied_nothing = self.has_copied_nothing();
        let result = if copied_nothing {
            NOTHING_COPIED
        } else {
            BEHIND_THEIRS
        };
        self.tell_step(known, result);
        copied_nothing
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
                if here(&seen) != window && self.their_window(&seen, false).is_none() {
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
        let is_back = match hands {
            Hands::Spoke => return Ok(Back::There),
            Hands::Busy => return Ok(Back::Look(if is_held { HOLDS } else { BUSY })),
            Hands::Rest => is_held || self.brings_back()?,
        };
        if is_back && std::mem::take(&mut self.away.has_missed_a_step) {
            // Otherwise a message that goes out would look as if nothing had changed since before it was written.
            let seen = self.look(false)?;
            self.memory.is_shown(seen);
        }
        Ok(if is_back { Back::There } else { Back::No })
    }

    /// Looks again after its window was brought back, if the person had gone to another one.
    fn look_here(
        &mut self,
        after_a_step: bool,
        look: impl Fn(&mut Self) -> Result<Seen, Outcome>,
    ) -> Result<Seen, Outcome> {
        let seen = loop {
            let seen = look(self)?;
            if self.their_window(&seen, after_a_step).is_none() {
                break seen;
            }
            if self.away.times == MOST {
                self.note(AWAY.into());
                break seen;
            }
            if self.is_late(LONGEST * 2) {
                break seen;
            }
            match self.until_they_rest(WAITS)? {
                Hands::Rest if self.brings_back()? => {}
                // That took a while, and whoever spoke meanwhile may mean what is in front now.
                Hands::Rest | Hands::Spoke => break look(self)?,
                Hands::Busy => {
                    self.note(BUSY.into());
                    break look(self)?;
                }
            }
        };
        self.away.theirs = self.their_window(&seen, after_a_step);
        Ok(seen)
    }

    /// The window in front, if the person went there. One can also come up by itself, and then the AI has to hear of it. So it has
    /// to be one that was there before, and they clicked into it or switched to it.
    fn their_window(&mut self, seen: &Seen, after_a_step: bool) -> Option<WindowId> {
        let before = &self.memory.newest;
        let ours = before.look.window.as_ref()?;
        let there = seen.look.window.as_ref()?;
        // What openctrl may not see is nothing to guess about.
        if there.id == ours.id || before.hidden.is_some() || seen.hidden.is_some() {
            return None;
        }
        if !before.look.others.iter().any(|it| it.id == there.id) {
            return None;
        }
        // Right after a step in the same app, it can also be what this step has brought up, such as a question. So it has to be
        // certain that they went there after the step had begun.
        let can_be_of_the_step = after_a_step && before.look.front == seen.look.front;
        let is_question = there.dialog;
        let gone_there = match can_be_of_the_step {
            true => !is_question && self.has_gone_since(self.away.until.max(Some(self.began))),
            false => self.has_gone_since(self.memory.newest.began),
        };
        gone_there.then_some(there.id)
    }

    /// Since openctrl last looked at the window that it works in.
    fn has_pressed(&mut self) -> bool {
        let pressed = self.worker.desktop.person_did().pressed();
        is_new(pressed, self.memory.newest.began)
    }

    /// The same for a click into the window that is in front now, or a switch to another one.
    fn has_gone_since(&mut self, since: Option<Instant>) -> bool {
        let clicked = self.worker.desktop.person_clicked_here();
        let switched = self.worker.desktop.person_did().switched;
        is_new(clicked.max(switched), since)
    }

    /// Breaks off if they speak or said "wait".
    fn until_they_rest(&mut self, why: &str) -> Result<Hands, Outcome> {
        self.away.times += 1;
        self.waited = true;
        let rested = self.meanwhile(why.into(), |run| {
            rest(&mut *run.worker.desktop, run.worker.signal)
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
        if worker.signal.check().is_err() {
            return Ok(false);
        }
        let is_there = worker.desktop.act(approved, worker.signal).is_ok();
        self.away.until = Some(Instant::now());
        self.settle()?;
        Ok(is_there)
    }
}

fn is_new(at: Option<Instant>, since: Option<Instant>) -> bool {
    since.is_some_and(|since| at.is_some_and(|at| at >= since))
}

/// For the AI.
const AWAY: &str = "The person works in another window at the moment, and the one that you work in did not stay in front, \
    although openctrl brought it back 3 times. Nothing was done in theirs. Bring yours to the front and go on, or end and tell \
    them what is left.";
const BUSY: &str = "The person is typing or clicking in another window without a stop, so openctrl did not take it away from them. \
    Nothing was done in theirs. Bring yours to the front and go on: openctrl waits up to 5 seconds for a gap between their keys \
    first. Or end and tell them what is left.";
const NO_GAP: &str = "The person is typing without a stop or holds something down, and that would land in what you want to put in \
    front. Wait a moment, for example with wait_for, and try it again. Or end and tell them what is left.";
const THEIRS: &str = "The person went to the window in front themselves, and openctrl left it there. It is not the one that you worked \
    in. Unless they mean it, bring yours to the front before you press or type anything.";
const BEHIND_THEIRS: &str =
    "done, but the person is in another window now, so openctrl could not see what came of it.";
const ANSWERED_THERE: &str = "The person was in another window while they answered, and openctrl brought yours back. If their answer \
    means that window, it is most likely the first one in the list of the others.";
const HOLDS: &str = "The person holds down a key or a button of the mouse, and an input would get mixed up with that. Nothing was \
    done. Try it again, or end and tell them what is left.";
const CAME_UP: &str = "Something else came to the front while the person clicked or typed.";

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::super::stage::{Stage, stage};
    use super::*;
    use crate::ai::{Step, Until};
    use crate::hands::{GAP, PersonDid};
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Duration;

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

    /// They cut a video in openctrl while the last one is sent.
    #[test]
    fn what_they_type_in_a_window_of_openctrl_does_not_end_a_step() {
        let mut stage = stage(vec![chat()], [sends()]);
        stage.world.borrow_mut().below_ours = 2;
        let report = stage.play("send hi to Sam");
        assert_eq!(report.outcome, Outcome::Done("Sent.".into()));
        assert_eq!((stage.sent(), stage.requests()), (vec!["hi".into()], 1));
        let all = ["Fill Message in Sam", "Press Send in Sam"];
        assert_eq!(inputs(&stage), all);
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

    /// A page and a chat beside it are often two windows of one browser. No step has brought the other one up.
    #[test]
    fn a_click_into_another_window_of_the_same_app_counts_right_after_a_step() {
        let same_app = || {
            let mut kim = letter();
            kim.window.app = chat().window.app;
            kim
        };
        let goes: [fn(&mut World, Pane); 2] = [World::person_goes_to, World::person_switches_to];
        for goes in goes {
            for (moment, before) in [(Moment::Settle, 0), (Moment::Look, 1)] {
                let mut stage = stage(vec![same_app(), chat()], [sends()]);
                stage.after(before, moment, move |w| goes(w, same_app()));
                stage.play("send hi to Sam");
                assert_eq!(stage.sent(), ["hi"], "{moment:?}");
                let all = ["Fill Message in Sam", "Press Send in Sam"];
                assert_eq!(inputs(&stage), all, "{moment:?}");
                let count = (came_back(&stage), stage.requests());
                assert_eq!(count, (1, 1), "{moment:?}");
            }
        }
        // But a question of the app has to be read, also if they clicked into it.
        let question = || dialog(4, "Chat", "Delete?", vec![button("No", Effect::Close)]);
        let ends = || says([step(Step::Say("It asks something.".into()))]);
        let mut stage = stage(vec![question(), chat()], [sends(), ends(), ends()]);
        stage.at(Moment::Settle, move |w| w.person_goes_to(question()));
        stage.play("send hi to Sam");
        assert_eq!(came_back(&stage), 0);
        assert!(stage.told_ai(1).contains("Delete?"));
    }

    /// They answer with their voice and write to somebody else meanwhile. What the AI does next is meant for its own window.
    #[test]
    fn an_answer_does_not_leave_their_window_to_the_ai() {
        let choices = vec!["Sam Weber".into(), "Sam Stone".into()];
        let asks = says([step(Step::Ask("Which Sam?".into(), choices))]);
        let mut stage = stage(panes(), [asks, sends()]);
        stage.person.answers = ["Sam Weber".into()].into();
        stage.at(Moment::Answer, |w| w.person_goes_to(letter()));
        stage.play("send hi to Sam");
        assert_eq!((stage.sent(), came_back(&stage)), (vec!["hi".into()], 1));
        let all = ["Fill Message in Sam", "Press Send in Sam"];
        assert_eq!(inputs(&stage), all);
        // "This one" can mean the window that they went to.
        assert!(stage.told_ai(1).contains(ANSWERED_THERE));
    }

    /// Whoever adds something may have gone there to show what they mean. The AI hears whose window it sees.
    #[test]
    fn whoever_says_something_stays_where_they_are() {
        let ends = says([step(Step::Say("I see.".into()))]);
        let mut stage = stage(panes(), [sends(), ends]);
        stage.person.in_pause = ["I mean this one".into()].into();
        stage.at(Moment::Find, |w| w.signal.pause());
        stage.at(Moment::Pause, |w| w.person_goes_to(letter()));
        stage.play("send hi to Sam");
        assert_eq!(stage.inputs(), [""; 0]);
        let told = stage.told_ai(1);
        assert!(told.contains("Dear Kim") && told.contains(THEIRS), "{told}");
    }

    /// The window that openctrl brings back is an input like any other.
    #[test]
    fn after_stop_no_window_comes_back() {
        let mut stopped = 0;
        for judged in 0..6 {
            let mut stage = stage(panes(), [sends()]);
            stage.at(Moment::Act, |w| w.person_goes_to(letter()));
            let before = Rc::new(Cell::new(None));
            let at_stop = before.clone();
            stage.after(judged, Moment::Judge, move |w| {
                at_stop.set(Some(w.inputs.len()));
                w.signal.stop();
            });
            stage.play("send hi to Sam");
            if let Some(before) = before.get() {
                assert_eq!(
                    stage.inputs().len(),
                    before,
                    "{judged}: {:?}",
                    stage.inputs()
                );
                stopped += 1;
            }
        }
        assert!(stopped >= 3, "only {stopped} of them came so far");
    }

    /// Otherwise "Sent." could be said although a page had asked something, or had refused the message.
    #[test]
    fn nobody_hears_that_it_is_done_if_only_their_window_was_seen() {
        let refuses = Effect::Add("It was not sent. Try it again later.");
        let mut chat = chat();
        chat.things[1] = button("Send", refuses);
        let insists = || says([done("Sent.")]);
        let replies = [sends(), insists(), insists()];
        let mut stage = stage(vec![letter(), chat], replies);
        // The first one after the question, and the next one after the step.
        stage.after(2, Moment::Settle, |w| {
            w.person_goes_to(letter());
            w.hands = Some(Box::new(writes_on));
        });
        let report = stage.play("send hi to Sam");
        assert!(stage.told_ai(1).contains("Nobody could see"));
        let Outcome::Said(text) = report.outcome else {
            panic!("{report:?}");
        };
        assert!(text.contains("could not see what came"), "{text}");
    }

    fn writes_on() -> PersonDid {
        PersonDid {
            typed: Some(Instant::now()),
            ..PersonDid::default()
        }
    }

    /// Long after the wait for the first step was over. The next one waits again, and no AI has to be asked for that.
    #[test]
    fn the_next_step_waits_for_them_once_more() {
        // The same field is in their window, and what stands there is theirs.
        let mut stage = stage(panes(), [sends()]);
        stage.at(Moment::Settle, |w| {
            w.person_goes_to(letter());
            let until = Instant::now() + LONGEST * 2 + LONGEST / 2;
            w.hands = Some(Box::new(move || PersonDid {
                typed: Some(Instant::now().min(until)),
                ..PersonDid::default()
            }));
        });
        stage.play("send hi to Sam");
        assert_eq!((stage.sent(), stage.requests()), (vec!["hi".into()], 1));
        let all = ["Fill Message in Sam", "Press Send in Sam"];
        assert_eq!(inputs(&stage), all);
    }

    /// The AI hears that it may bring its window back. In the middle of a word that would be too early as well.
    #[test]
    fn the_ai_takes_no_window_from_under_their_hands_either() {
        let brings = || {
            let focus = step(Step::Do(Action::FocusWindow(WindowId(1))));
            says([focus, fill("Message", "hi"), press("Send"), done("Sent.")])
        };
        let ends = says([step(Step::Say("You are busy.".into()))]);
        let mut stage = self::stage(panes(), [sends(), brings(), ends]);
        stage.at(Moment::Act, |w| {
            w.person_goes_to(letter());
            w.hands = Some(Box::new(writes_on));
        });
        stage.play("send hi to Sam");
        assert_eq!(stage.inputs(), [""; 0], "not even the window");
        assert!(stage.told_ai(2).contains(NO_GAP));

        // They make a pause after all, and the numbers of the other window lead nowhere, so the AI looks first.
        let replies = [sends(), brings(), sends(), sends()];
        let mut stage = self::stage(panes(), replies);
        stage.at(Moment::Act, |w| {
            w.person_goes_to(letter());
            let until = Instant::now() + LONGEST * 2 + LONGEST / 2;
            w.hands = Some(Box::new(move || PersonDid {
                typed: Some(Instant::now().min(until)),
                ..PersonDid::default()
            }));
        });
        stage.play("send hi to Sam");
        assert_eq!(stage.sent(), ["hi"]);
        assert!(!inputs(&stage).iter().any(|it| it.ends_with("To Kim")));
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
        // Whoever clicked away cannot know how much of it is there.
        assert_eq!(stage.person.questions, [""; 0]);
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
