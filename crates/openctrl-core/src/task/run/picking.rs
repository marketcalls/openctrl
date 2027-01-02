//! The three ways with a decision model. It picks one control from the list that the AI would get, in a fraction of the time.
//!
//! - Decisions first: before each request to the AI, as long as it is sure of the next press.
//! - AI and decisions together: once, for the whole order, at the same moment as the AI. The first sure answer counts.
//! - Sort first: once, and only for who gets the order.
//!
//! Whatever it is not sure of, whatever goes wrong with it and whatever it must not press is for the AI, without a word to the person.
//! Its press is a step like any other: found, judged, approved and done by the same code.

use super::*;
use crate::action::Action;
use crate::ai::{DecisionModel, DecisionRequest, Goal, LONGEST_DECISION, Pick};
use crate::decisions::{Deciding, DecidingWith};
use crate::safety::{Reach, may_be_picked, wants_to_switch};
use crate::spoken::plain_words;
use crate::task::deciding::{Asked, Decided, First, Question, Racer};
use crate::task::thought::is_hard;
use std::collections::HashSet;
use std::sync::Arc;

/// In one task, so that two pages that lead to each other do not go on for ever.
const MOST_QUESTIONS: u32 = 30;
/// So many questions in a row may be of no use. After that they only cost time.
const USELESS_QUESTIONS: u32 = 2;
/// Behind a step in the bar.
const QUICK: &str = " (quick decision)";

/// What the decision model does in this task.
pub(in crate::task) struct Picking {
    way: Deciding,
    /// Nothing if it is not asked, or not any more.
    model: Option<Arc<dyn DecisionModel>>,
    /// The step that runs is one that it picked.
    pub(in crate::task) is_at_work: bool,
    /// That step was not for it, as the rules saw once the real control was found.
    was_held_back: bool,
    /// Only the AI knows then whether everything is done.
    ai_took_part: bool,
    /// The last reply of the AI were steps that worked, and nothing else.
    ai_goes_on: bool,
    /// What it pressed, and in which list. The same once more is a circle.
    pressed: HashSet<(String, Vec<String>)>,
    useless: u32,
    /// The question that is put at the same moment as the next request to the AI.
    with_the_ai: Option<List>,
    decided: Decided,
    used_before: Usage,
}

/// What it can choose from.
struct List {
    request: DecisionRequest,
    /// Those that it may press, as far as the list shows that. The press itself is judged once more.
    free: HashSet<ControlId>,
}

/// What came first.
pub(super) enum FirstOf {
    Ai(Result<Reply, AiTrouble>),
    Decisions(ControlId),
}

fn used(worker: &Worker) -> Usage {
    (worker.decisions.as_ref()).map_or(Usage::default(), |it| it.used())
}

impl Picking {
    pub(super) fn new(worker: &Worker, has_begun: bool) -> Picking {
        let way = worker.computer.decides;
        let asks = way.group() == DecidingWith::AiAndDecisions;
        Picking {
            way,
            model: worker.decisions.clone().filter(|_| asks),
            is_at_work: false,
            was_held_back: false,
            ai_took_part: has_begun,
            ai_goes_on: false,
            pressed: HashSet::new(),
            useless: 0,
            with_the_ai: None,
            decided: Decided::default(),
            used_before: used(worker),
        }
    }

    /// What came of it in this task.
    pub(super) fn decided(&self, worker: &Worker) -> Decided {
        Decided {
            usage: used(worker).since(self.used_before),
            ..self.decided.clone()
        }
    }

    /// How the bar names a step.
    pub(in crate::task) fn named(&self, doing: String) -> String {
        match self.is_at_work {
            true => doing + QUICK,
            false => doing,
        }
    }

    /// Before each request to the AI.
    pub(super) fn asks_the_ai(&mut self) {
        self.ai_goes_on = false;
    }

    /// Whether the decision model may take over again after this reply.
    pub(super) fn has_heard(&mut self, heard: &Heard) {
        self.ai_took_part = true;
        self.ai_goes_on = heard.ran
            && heard.done.is_none()
            && heard.said.is_empty()
            && heard.answers.is_empty()
            && !heard.passed_over
            && heard.watches.is_none()
            && heard.listens.is_none();
    }

    fn helps_nothing(&mut self) {
        self.useless += 1;
        if self.useless >= USELESS_QUESTIONS {
            self.model = None;
        }
    }
}

impl Run<'_, '_> {
    /// Directly before the AI would be asked. Whether the decision model did something instead, so that there is something new to look at.
    ///
    /// `is_clear` is false if the AI has to hear first what came up by itself.
    pub(super) fn picks(&mut self, seen: &Seen, is_clear: bool) -> Result<bool, Outcome> {
        self.picking.with_the_ai = None;
        let Some(question) = self.question().filter(|_| is_clear) else {
            return Ok(false);
        };
        let Some(list) = self.choices(seen) else {
            return Ok(false);
        };
        if self.picking.way == Deciding::Together {
            self.picking.with_the_ai = Some(list);
            return Ok(false);
        }
        let Some(model) = &self.picking.model else {
            return Ok(false);
        };
        let signal = self.worker.signal;
        let asked = Asked::new(model, list.request.clone(), question, signal, |_| {});
        let since = asked.since();
        let answer = asked.answer(signal);
        self.picking.decided.questions += 1;
        self.picking.decided.took += since.elapsed();
        let pick = match answer {
            Ok(pick) => pick,
            Err(AiTrouble::Stopped) => {
                self.hold()?;
                return Ok(true); // whoever said "wait" may have changed something
            }
            Err(trouble) => {
                self.picking.decided.trouble = Some(trouble);
                self.picking.model = None;
                return Ok(false);
            }
        };
        match pick {
            Some(Pick::Press(control)) => self.follows(control, &list, seen),
            Some(Pick::Done) => {
                self.picking.model = None;
                match self.is_done_by_it() {
                    true => self.ends_by_it(),
                    false => Ok(false),
                }
            }
            Some(Pick::Nothing) | None => {
                self.picking.helps_nothing();
                Ok(false)
            }
        }
    }

    /// What it is asked now. Nothing if this is for the AI.
    fn question(&self) -> Option<Question> {
        let picking = &self.picking;
        let memory = &self.memory;
        picking.model.as_ref()?;
        let is_first = picking.decided.questions == 0 && !picking.ai_took_part;
        // What the AI has just done went well, and it is not about to end. Otherwise it has to see that itself.
        let goes_on = !picking.ai_took_part
            || picking.ai_goes_on
                && memory.last == Last::Changed
                && memory.unfinished.is_none()
                && memory.left_out.is_none();
        let question = match picking.way {
            Deciding::DecisionsFirst if goes_on => Question::Press(Goal::Next),
            Deciding::Together if is_first => Question::Press(Goal::Whole),
            Deciding::SortFirst if is_first => Question::Who,
            _ => return None,
        };
        let may = picking.decided.questions < MOST_QUESTIONS && self.looks_like_clicks();
        may.then_some(question)
    }

    /// Whether presses could be all that the person wants. A text, a picture, an answer, something to switch on or off and whatever takes
    /// thought is for the AI, and so is what only makes sense with what was said before.
    fn looks_like_clicks(&self) -> bool {
        // Words that lean on what was said before, also in Hindi and Tamil.
        const LEANS: &str = "again same instead other another undo no not it them too also previous earlier continue \
            wahi phir dobara वही वो उसे इसे फिर दोबारा भी அது அதை அதே இதை மறுபடியும் மீண்டும்";
        let memory = &self.memory;
        let (told, request) = (&memory.told, memory.request());
        let leans = || {
            let words = plain_words(request);
            words
                .iter()
                .any(|it| LEANS.split(' ').any(|word| word == it))
        };
        told.words.is_some()
            && told.gave.is_empty()
            && told.takes_back.is_none()
            && told.canvas().is_none()
            && !memory.wants_a_text()
            && !wants_to_switch(told)
            && !words::asks(request)
            && !is_hard(request)
            && (memory.earlier.is_empty() || !leans())
    }

    /// Everything masked, as the AI would get it. Nothing if something is missing in the list or the window is private, and if the money
    /// for this task is used up.
    fn choices(&mut self, seen: &Seen) -> Option<List> {
        self.count();
        if !self.has_money_left() {
            return None;
        }
        let controls = page::choices(seen, &mut self.memory.masker)?;
        if controls.is_empty() {
            return None;
        }
        let free = controls.iter().map(|entry| entry.control);
        let free = free.filter(|id| self.seems_free(*id, &seen.look));
        let free = free.collect();
        let told = &self.memory.told;
        let mut order = told.words.clone().unwrap_or_default();
        if let Some(english) = &told.english {
            order += &format!("\n(In English: {english})");
        }
        let done = self.memory.did();
        let masker = &mut self.memory.masker;
        let done = done.iter();
        let done = done.map(|step| masker.mask(step.strip_suffix(QUICK).unwrap_or(step)));
        let done = done.collect();
        let order = masker.mask(&order);
        Some(List {
            request: DecisionRequest {
                order,
                done,
                controls,
            },
            free,
        })
    }

    /// Whether it may press this, as far as the list shows it. So nobody sees a step begin that the rules would only stop, and the AI goes
    /// on at once. What counts is the same question once more, about the real control.
    fn seems_free(&self, control: ControlId, look: &Look) -> bool {
        let action = Action::Press(control);
        let mut controls = look.controls.iter();
        let Some(control) = controls.find(|it| it.id == control) else {
            return false;
        };
        let looks = |it: &Control| (it.role, it.name.clone(), it.row.clone(), it.under.clone());
        let alike = look
            .controls
            .iter()
            .filter(|it| looks(it) == looks(control));
        let target = Target {
            app: look.front.clone(),
            window: look.window.clone(),
            control: Some(control.clone()),
            language: Some("en".into()),
            complete: true,
            ..Target::default()
        };
        // Of two that look the same, nobody knows which one it meant.
        alike.count() == 1 && self.may_press_it(&action, &target, look)
    }

    /// The gate for what a decision model picked, after the verdict that every step gets. It can only say no.
    ///
    /// The rules are asked as if the person had ordered nothing and as if a text on the screen had asked for it, because that text was in
    /// the list that it chose from.
    pub(in crate::task) fn may_press_it(
        &self,
        action: &Action,
        target: &Target,
        look: &Look,
    ) -> bool {
        let nobody_said = Told {
            words: Some(String::new()),
            read_foreign_text: true,
            ..Told::default()
        };
        // The thing of another room, person or file than the one that they named. Whoever only chooses a name sees no difference.
        let reach = Reach {
            action,
            target,
            told: &self.memory.told,
            look,
            is_risky: true,
        };
        may_be_picked(action, target, look)
            && !reach.seems_elsewhere()
            && matches!(
                (self.worker.judge)(action, target, &nobody_said),
                Verdict::Go(_)
            )
    }

    /// The rest of the way from a sure answer to the press.
    fn follows(&mut self, control: ControlId, list: &List, seen: &Seen) -> Result<bool, Outcome> {
        self.picking.decided.sure += 1;
        let entries = &list.request.controls;
        let Some(entry) = entries.iter().find(|entry| entry.control == control) else {
            self.picking.decided.wrong += 1;
            self.picking.model = None;
            return Ok(false);
        };
        if !list.free.contains(&control) {
            self.picking.decided.held_back += 1;
            self.picking.helps_nothing();
            return Ok(false);
        }
        let texts = entries.iter().map(|entry| entry.text.as_str().to_owned());
        let pressed = (entry.text.as_str().to_owned(), texts.collect());
        if !self.picking.pressed.insert(pressed) {
            self.picking.decided.wrong += 1;
            self.picking.model = None;
            return Ok(false);
        }
        self.shown = seen.clone();
        self.memory.see(seen.clone());
        self.memory.unfinished = None; // it has seen that itself
        self.presses(control)
    }

    /// As a step of the task, like one of the AI. `shown` is what the decision model chose from.
    pub(super) fn presses(&mut self, control: ControlId) -> Result<bool, Outcome> {
        if self.hear_added() {
            return Ok(true); // that is for the AI
        }
        self.reply = Heard::default();
        self.picking.is_at_work = true;
        self.picking.was_held_back = false;
        let notes = self.memory.notes.len();
        let result = self.carry_out(Action::Press(control));
        self.picking.is_at_work = false;
        let heard = std::mem::take(&mut self.reply);
        self.memory.talk.extend(heard.answers);
        let _ = result?; // it was the only step
        if !heard.ran {
            let was_held_back = self.picking.was_held_back;
            self.picking.decided.held_back += u32::from(was_held_back);
            self.picking.helps_nothing();
            self.memory.learned = true; // nothing was done, so nothing could change
            return Ok(!was_held_back);
        }
        if !self.memory.notes.iter().any(|note| note == HAS_BEGUN) {
            self.memory.notes.insert(notes, HAS_BEGUN.into());
        }
        self.picking.decided.pressed += 1;
        self.picking.useless = 0;
        if self.memory.last != Last::Changed {
            self.picking.decided.wrong += 1;
            self.picking.model = None;
            return Ok(true);
        }
        // There one press was to be all of it.
        if self.picking.way != Deciding::DecisionsFirst {
            self.picking.model = None;
            if self.is_done_by_it() {
                return self.ends_by_it();
            }
        }
        Ok(true)
    }

    /// For a step of the decision model that was not done. The AI does not have to hear of it, and nobody else either.
    pub(in crate::task) fn forgets_the_step(&mut self, was_held_back: bool) {
        self.picking.was_held_back = was_held_back;
        self.memory.progress.steps.pop();
        self.show();
    }

    /// Whether nothing speaks against the end. Once the AI did something, only the AI knows what is still missing.
    fn is_done_by_it(&mut self) -> bool {
        !self.picking.ai_took_part
            && self.memory.last == Last::Changed
            && self.memory.unfinished.is_none()
            && self.memory.left_out.is_none()
            && self.memory.next.is_empty()
            && self.doubt(true).is_none()
            && !self.hear_added()
    }

    fn ends_by_it(&mut self) -> Result<bool, Outcome> {
        self.finish(Vec::new(), Some(String::new()), false)?;
        Ok(true)
    }

    /// One request to the AI, and for "AI and decisions together" the question to the decision model at the same moment.
    pub(super) fn asks_for_steps(&mut self, request: &Request) -> FirstOf {
        self.picking.asks_the_ai();
        let (ai, signal) = (self.worker.ai, self.worker.signal);
        let model = self.picking.model.clone();
        let Some((list, model)) = self.picking.with_the_ai.take().zip(model) else {
            return FirstOf::Ai(ai.ask(request, signal, &mut |step| self.hear(step)));
        };
        let (first, for_the_ai) = (First::default(), signal.for_a_part());
        let question = Question::Press(Goal::Whole);
        let asked = {
            let (first, for_the_ai, free) = (first.clone(), for_the_ai.clone(), list.free.clone());
            Asked::new(
                &model,
                list.request.clone(),
                question,
                signal,
                move |answer| {
                    if let Ok(Some(Pick::Press(control))) = answer
                        && free.contains(control)
                        && first.is(Racer::Decisions)
                    {
                        for_the_ai.stop();
                    }
                },
            )
        };
        let since = asked.since();
        self.picking.decided.questions += 1;
        let result = ai.ask(
            request,
            &for_the_ai,
            &mut |step| match first.is(Racer::Ai) {
                true => self.hear(step),
                false => BREAK,
            },
        );
        // An AI that failed has said nothing, so the other answer still counts.
        let is_late = match &result {
            Ok(_) => first.is(Racer::Ai),
            Err(_) => first.was(Racer::Ai),
        };
        let answer = match is_late {
            true => asked.end(),
            false => Some(asked.answer(signal)),
        };
        self.picking.decided.took += since.elapsed().min(LONGEST_DECISION);
        self.tallies(answer, &list, is_late)
            .map_or(FirstOf::Ai(result), FirstOf::Decisions)
    }

    /// The press that came first. What came second counts only as a number.
    fn tallies(
        &mut self,
        answer: Option<Result<Option<Pick>, AiTrouble>>,
        list: &List,
        is_late: bool,
    ) -> Option<ControlId> {
        let decided = &mut self.picking.decided;
        let answer = answer.transpose();
        let Ok(answer) = answer else {
            let trouble = answer.err().filter(|it| *it != AiTrouble::Stopped);
            if trouble.is_some() {
                decided.trouble = trouble;
                self.picking.model = None;
            }
            return None;
        };
        let Some(Some(Pick::Press(control))) = answer else {
            return None;
        };
        decided.sure += 1;
        let is_known = |id: &ControlId| list.request.controls.iter().any(|it| it.control == *id);
        if !is_known(&control) {
            decided.wrong += 1;
        } else if !list.free.contains(&control) {
            decided.held_back += 1;
        }
        (!is_late).then_some(control)
    }
}

/// For the AI, before the steps.
const HAS_BEGUN: &str = "openctrl has already begun with the request, and this was done. Do not do it again, and go on with what is \
    still missing:";

#[cfg(test)]
mod tests;
