//! The three ways with a decision model. It picks one control from the list that the AI would get, in a fraction of the time.
//!
//! - Decisions first: before each request to the AI, as long as it is sure of the next press.
//! - AI and decisions together: once, for the whole order, at the same moment as the AI. The first sure answer counts.
//! - Sort first: once, and only for who gets the order.
//!
//! Whatever it is not sure of, whatever goes wrong with it and whatever it must not press is for the AI, without a word to the person.
//! Its press is a step like any other: found, judged, approved and done by the same code.

mod orders;

use super::*;
use crate::action::Action;
use crate::ai::{DecisionModel, DecisionRequest, Goal, LONGEST_DECISION, Pick};
use crate::decisions::{Deciding, DecidingWith};
use crate::safety::{Reach, can_read_the_names, is_another_thing_in_a_form, may_be_picked};
use crate::task::deciding::{Asked, Decided, First, Question, Racer};
use crate::task::step::{is_to_fill_in, says_it_went_wrong};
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
    /// What the AI pressed. Once more could end what it has begun.
    pressed_by_the_ai: HashSet<String>,
    useless: u32,
    /// So long the answers took that were of no use, and the last answer alone.
    lost: Duration,
    took: Duration,
    /// Two of the ways ask only once. A question that a pause ended does not count.
    had_its_say: bool,
    /// The last page that it was to choose from, and whether the rules can read the names there.
    page: Option<(Option<Window>, bool)>,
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
    /// Those of them that nothing else can speak against. Only for these the AI is stopped, or it would be asked twice.
    certain: HashSet<ControlId>,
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
            pressed_by_the_ai: HashSet::new(),
            useless: 0,
            lost: Duration::ZERO,
            took: Duration::ZERO,
            had_its_say: false,
            page: None,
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

    /// For a press of the AI that ran.
    pub(in crate::task) fn hears_of_a_press(&mut self, action: &Action, look: &Look) {
        let (false, Action::Press(id) | Action::DoubleClick(id)) = (self.is_at_work, action) else {
            return;
        };
        let control = look.controls.iter().find(|it| it.id == *id);
        self.pressed_by_the_ai.extend(control.map(called));
    }

    fn helps_nothing(&mut self) {
        self.useless += 1;
        self.lost += self.took;
        if self.useless >= USELESS_QUESTIONS {
            self.model = None;
        }
    }

    /// A service can be slow and still in time. Each answer that is of no use makes the order longer, and all of them together may not
    /// take longer than the one that openctrl would not wait for.
    fn has_time_for_another(&self) -> bool {
        self.lost + self.took <= LONGEST_DECISION
    }
}

/// What a person sees of it. Two of them that are called the same look the same.
fn called(control: &Control) -> String {
    let Control {
        role,
        name,
        row,
        under,
        ..
    } = control;
    format!("{role:?} {name:?} {row:?} {under:?}")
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
        if self.is_about_slides() {
            return Ok(false);
        }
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
        let picking = &mut self.picking;
        picking.took = since.elapsed();
        picking.decided.questions += 1;
        picking.decided.took += picking.took;
        picking.had_its_say |= answer != Err(AiTrouble::Stopped);
        let pick = match answer {
            Ok(pick) => pick,
            Err(AiTrouble::Stopped) => {
                self.hold()?;
                self.memory.learned = true; // nobody had time to change anything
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
                match self.is_done_by_it(&seen.look) {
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
        let is_first = !picking.had_its_say && !picking.ai_took_part;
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
        let may = picking.decided.questions < MOST_QUESTIONS && picking.has_time_for_another();
        (may && self.looks_like_clicks()).then_some(question)
    }

    /// Everything masked, as the AI would get it. Nothing if something is missing in the list, if the window is private or in another
    /// language, and if the money for this task is used up.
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
        let free: HashSet<_> = free.collect();
        // Behind a press of its own, it can still say that this was all.
        if free.is_empty() && self.picking.decided.pressed == 0 {
            return None;
        }
        let certain = self.looks_one_up(&free, &seen.look)?;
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
            certain,
        })
    }

    /// Looks for one of them as the press itself does it, before anybody is asked. Nothing if the rules cannot read the names in this
    /// window: then every press would be held back, and the question would only take time.
    ///
    /// Otherwise those that are certain. Only the desktop can tell what belongs to a form, and here nobody has the time to ask it about each
    /// one. So they are certain if the window has nothing to fill in, or if it is the one that was looked up.
    fn looks_one_up(
        &mut self,
        free: &HashSet<ControlId>,
        look: &Look,
    ) -> Option<HashSet<ControlId>> {
        let stops_the_ai = self.picking.way == Deciding::Together;
        let known = self.picking.page.as_ref();
        let known = known.filter(|(window, _)| *window == look.window);
        match known.map(|(_, is_readable)| *is_readable) {
            Some(false) => return None,
            Some(true) if !stops_the_ai => return Some(HashSet::new()),
            _ => {}
        }
        let all = look.controls.iter().filter(|it| free.contains(&it.id));
        let Some(one) = all.min_by_key(|it| !is_another_thing_in_a_form(it)) else {
            return Some(HashSet::new());
        };
        let action = Action::Press(one.id);
        let target = self.worker.desktop.find(&action, look).ok()?;
        let is_readable = can_read_the_names(&action, &target);
        self.picking.page = Some((look.window.clone(), is_readable));
        if !is_readable {
            return None;
        }
        if !stops_the_ai || !self.may_press_it(&action, &target, look) {
            return Some(HashSet::new());
        }
        let may_be_a_form = look.controls.iter().any(is_to_fill_in);
        let is_certain = |it: &&Control| {
            it.id == one.id
                || free.contains(&it.id) && !may_be_a_form && !is_another_thing_in_a_form(it)
        };
        let certain = look.controls.iter().filter(is_certain);
        Some(certain.map(|it| it.id).collect())
    }

    /// Whether it may press this, as far as the list shows it. So nobody sees a step begin that the rules would only stop, and the AI goes
    /// on at once. What counts is the same question once more, about the real control.
    fn seems_free(&self, control: ControlId, look: &Look) -> bool {
        let action = Action::Press(control);
        let mut controls = look.controls.iter();
        let Some(control) = controls.find(|it| it.id == control) else {
            return false;
        };
        let name = called(control);
        if self.picking.pressed_by_the_ai.contains(&name) {
            return false;
        }
        let alike = look.controls.iter().filter(|it| called(it) == name);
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
        (self.picking.useless, self.picking.lost) = (0, Duration::ZERO);
        self.picking.ai_goes_on = false; // only the AI can end what it has begun
        if self.memory.last != Last::Changed {
            self.picking.decided.wrong += 1;
            self.picking.model = None;
            return Ok(true);
        }
        // There one press was to be all of it.
        if self.picking.way != Deciding::DecisionsFirst {
            self.picking.model = None;
            let now = self.memory.newest.look.clone();
            if self.is_done_by_it(&now) {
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
    fn is_done_by_it(&mut self, now: &Look) -> bool {
        !self.picking.ai_took_part
            && self.memory.last == Last::Changed
            && self.memory.unfinished.is_none()
            && self.memory.left_out.is_none()
            && self.memory.next.is_empty()
            && self.doubt(true).is_none()
            && !says_it_went_wrong(&self.shown.look, now)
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
            let (first, for_the_ai) = (first.clone(), for_the_ai.clone());
            let (certain, signal_now) = (list.certain.clone(), signal.clone());
            Asked::new(
                &model,
                list.request.clone(),
                question,
                signal,
                move |answer| {
                    if let Ok(Some(Pick::Press(control))) = answer
                        && certain.contains(control)
                        && signal_now.check().is_ok()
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
        let was_stopped = matches!(answer, Some(Err(AiTrouble::Stopped)));
        self.picking.had_its_say = !was_stopped;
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
        let is_free = list.free.contains(&control);
        if !is_known(&control) {
            decided.wrong += 1;
        } else if !is_free {
            decided.held_back += 1;
        }
        (is_free && !is_late).then_some(control)
    }
}

/// For the AI, before the steps.
const HAS_BEGUN: &str = "openctrl has already begun with the request, and this was done. Do not do it again, and go on with what is \
    still missing:";

#[cfg(test)]
mod tests;
