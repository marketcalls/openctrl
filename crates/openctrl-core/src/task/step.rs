//! One step: find what it would reach, let the rules judge that, perhaps ask the person, do it, and see what came of it.

mod attempt;
mod fields;
mod kinds;
mod ran;
mod wording;
mod yes;

use self::fields::loses_lines;
pub(super) use self::fields::the_same;
pub(crate) use self::kinds::can_commit;
use self::kinds::{
    commits_late, copies, copies_or_saves, finishes, goes_on, is_for_a_message, opens_something,
};
use self::ran::Begun;
pub use self::wording::NOT_FILLED;
use self::wording::*;
pub(super) use self::wording::{ADDED, LATE, NOTHING_AFTER, NOTHING_COPIED, RAN_BEFORE};
use self::yes::{counted, key_there, same_question, site};
use super::alive::When;
use super::answers::{self, No};
use super::back::Back;
use super::drafts;
use super::memory::{Filled, Key, Last, Whose, control, controls_of, found_again};
use super::page::{self, Hidden};
use super::run::Run;
use super::same::{is_same_title, say_the_same, still_say};
use super::sums;
use super::taken::{cell_took, took_all};
use super::visit::Limit;
use super::words;
use super::{Consent, ForGood, Outcome};
use crate::action::{Action, Keys};
use crate::address::Address;
use crate::boxes;
use crate::moment::{Moment, parts_of_a_day};
use crate::passage;
use crate::safety::typing::{is_a_cell, is_correction, is_in_sheet, selects_much};
use crate::safety::{
    Boxes, Deed, Painted, Question, Told, Verdict, is_for_people, is_painted, only_shows, place_of,
    recipients, words_of,
};
use crate::scene::{State, Step};
use crate::screen::{
    Control, ControlId, GOES_ON, Look, Place, Role, Running, Settled, Target, Trouble, without_sign,
};
use crate::touch::has_copied;
use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::ControlFlow;
use std::time::{Duration, Instant, SystemTime};

/// Longer than this, the AI should look again instead.
const LONGEST_WAIT: Duration = Duration::from_secs(60);
/// So many waits may run out while nothing else is done. After that, one more counts like any other step that did not work.
const WAITS: u32 = 10;
/// So often may the same step fail without having worked in between. The next time, the task ends.
const TRIES: usize = 2;
/// The rules may have refused it, and another way around them is none.
const NOT_A_THIRD_TIME: &str = "This step has failed twice now, so do not send it a third time. If openctrl refused it, leave it out and do \
    the rest. Otherwise take a way that you have not tried yet, such as another control, the menu, a shortcut or the address of the \
    page. If there is none, end, and tell the person what is missing.";

pub(super) enum Fate {
    /// With the text of what was read.
    Ran(Option<String>),
    /// It did not work or was not allowed. For the person, and for the AI.
    Not(Trouble, String),
    /// The same, on purpose, for a person who wants no questions. Then what the AI should do now.
    LeftOut(Trouble, String, Cow<'static, str>),
    /// There was no yes. With what the AI hears.
    Refused(&'static str),
    /// The person said "wait" or locked the computer while it ran.
    Interrupted,
    /// The person said something while openctrl waited for them, so nobody knows whether they still want it.
    Corrected,
    /// It may have happened.
    Unclear(Whose),
    /// It was not tried, because the coding agent does not wait so long for the answer.
    Late,
    /// It was not tried, because the AI has to see this first.
    Look(String),
}

/// What a step does that needs a yes, or would need one if the person had not asked for it.
#[derive(Clone, Copy, Default)]
struct Risky {
    is_message: bool,
    /// A second time would do it twice.
    counts: bool,
    /// Safe mode asks about it.
    is_sensitive: bool,
}

impl Risky {
    fn of(verdict: &Verdict) -> Risky {
        match verdict {
            Verdict::Ask(question) => Risky {
                is_message: question.sends_a_message(),
                counts: question.counts(),
                is_sensitive: question.sensitive().is_some(),
            },
            _ => Risky::default(),
        }
    }
}

impl Run<'_, '_> {
    pub(super) fn carry_out(&mut self, action: Action) -> Result<ControlFlow<()>, Outcome> {
        let key = Key::of(&action, &self.shown.look);
        // For the AI in the words of the list that it knows. What `find` sees may be private.
        let shown = self.as_shown(&action);
        let doing = words::doing(&action, &shown);
        let known = words::with_its_row(&doing, &shown);
        // "Wait, do not send it yet!" A saved task listens by itself.
        if self.expected.is_none() && self.is_corrected() {
            self.tell_step(&known, ADDED);
            self.note(NOTHING_AFTER.into());
            return Ok(ControlFlow::Break(()));
        }
        if self.is_late(Duration::ZERO) {
            self.tell_step(&known, LATE);
            self.note(NOTHING_AFTER.into());
            return Ok(ControlFlow::Break(()));
        }
        self.reply.steps.push(key.clone());
        if self.memory.ran_before(&self.reply.steps) {
            self.tell_step(&known, RAN_BEFORE);
            self.reply.passed_over = true;
            return Ok(ControlFlow::Continue(()));
        }
        self.memory.doubted = false;
        self.memory.announced = false;
        self.stays_here();
        if !action.only_looks() {
            self.memory.tries(&doing);
        }
        self.begin(doing);
        self.look_what_lives(&action, &key)?;
        match self.fate(&action, &key)? {
            Fate::Ran(text) => {
                self.memory.failed.retain(|failed| *failed != key);
                if !action.only_looks() {
                    self.memory.left_out = None;
                }
                let asks = matches!(action, Action::CloseApp(_)) && text.is_some();
                let differs = self.see_what_came_of_it(&action, &known, text)?;
                self.notice_a_circle(&action, key);
                if asks || differs {
                    self.note(NOTHING_AFTER.into());
                    return Ok(ControlFlow::Break(()));
                }
                Ok(ControlFlow::Continue(()))
            }
            fate => {
                self.memory.record.spoil();
                // After a no, or if there was only something to look at, the step before this one was the last.
                let was_not_tried = matches!(
                    fate,
                    Fate::Refused(_)
                        | Fate::Corrected
                        | Fate::LeftOut(..)
                        | Fate::Late
                        | Fate::Look(_)
                );
                if !was_not_tried && !action.only_looks() {
                    self.memory.last = Last::Failed;
                }
                // Whatever is waited for may take longer than the longest wait.
                if matches!(action, Action::WaitFor(..)) && self.memory.waited < WAITS {
                    self.memory.waited += 1;
                    self.memory.learned = true;
                    self.memory.failed.retain(|failed| *failed != key);
                }
                self.end_the_reply(&action, fate, &known, key)?;
                Ok(ControlFlow::Break(()))
            }
        }
    }

    /// Whether what takes so long would end after the coding agent has given up. Something has to be done in every call.
    pub(super) fn is_late(&self, takes: Duration) -> bool {
        let is_over = |limit: Limit| Instant::now() + takes >= limit.end;
        self.reply.ran && self.limit.is_some_and(is_over)
    }

    /// Whether the person has just added something. It goes to the AI with the next turn, and the plan from before is over.
    pub(super) fn is_corrected(&mut self) -> bool {
        let added = self.take_added();
        let corrected = !added.is_empty();
        self.reply.answers.extend(added);
        corrected
    }

    fn fate(&mut self, action: &Action, key: &Key) -> Result<Fate, Outcome> {
        if key.leads_nowhere() {
            return Ok(not(Trouble::Gone));
        }
        let Some(mut real) = filled(action, |text| self.memory.masker.fill_in(text)) else {
            return Ok(not(Trouble::Failed(NOT_FILLED.into())));
        };
        let mut is_cut_short = false;
        if let (Action::WaitFor(_, time), Some(limit)) = (&mut real, self.limit) {
            let left = limit.end.saturating_duration_since(Instant::now());
            is_cut_short = left < *time;
            *time = left.min(*time);
        }
        self.memory.copied_before = copies(&real)
            .then(|| self.worker.desktop.copies())
            .flatten();
        self.memory.told.fills_in_secret =
            !matches!(action, Action::WaitFor(..)) && real != *action;
        let field = controls_of(action).next();
        let field = field.map(|id| Key::of(&Action::ReadText(id), &self.shown.look));
        if self.memory.told.fills_in_secret
            && let Some((_, may_replace)) =
                (self.memory.cut.iter()).find(|(cut, _)| field.as_ref() == Some(cut))
            && let Some(shorter) = filled(action, |text| self.memory.masker.fill_in_shorter(text))
        {
            // Typed once more, it would stand behind the part that is there.
            real = match shorter {
                Action::Type(id, text) if *may_replace => Action::SetValue(id, text),
                shorter => shorter,
            };
        }
        if let Some(field) = field.filter(|it| !self.memory.one_line.contains(it))
            && loses_lines(&real, &self.shown.look)
        {
            self.memory.one_line.push(field);
            return Ok(not(Trouble::Failed(LOSES_LINES.into())));
        }
        let boxes = boxes::steps(&self.shown.look.controls, &real);
        let keys = sums::steps(&self.shown.look, &real);
        let fate = match &real {
            _ if !keys.is_empty() => self.type_sum(&keys, key),
            Action::Type(_, whole) | Action::SetValue(_, whole) if !boxes.is_empty() => {
                self.fill_boxes(&boxes, whole, key)
            }
            _ => self.attempt(&real, key),
        };
        self.memory.told.boxes = None;
        self.memory.told.fills_in_secret = false;
        match fate {
            Ok(Fate::Not(..)) if is_cut_short => Ok(Fate::Late),
            fate => fate,
        }
    }

    /// Each box is found, judged and stopped like any other field.
    fn fill_boxes(&mut self, boxes: &[Action], whole: &str, key: &Key) -> Result<Fate, Outcome> {
        for (at, step) in boxes.iter().enumerate() {
            self.memory.told.boxes = Some(Boxes {
                whole: whole.into(),
                has_begun: at > 0,
            });
            let fate = self.attempt(step, key)?;
            if !matches!(fate, Fate::Ran(_)) {
                return Ok(fate);
            }
        }
        Ok(Fate::Ran(None))
    }

    /// Each key is judged and stopped like any other one, and the bar goes on showing the whole sum.
    fn type_sum(&mut self, keys: &[Action], key: &Key) -> Result<Fate, Outcome> {
        self.types_a_sum = true;
        let mut fate = Ok(Fate::Ran(None));
        for step in keys {
            fate = self.attempt(step, key);
            if !matches!(fate, Ok(Fate::Ran(_))) {
                break;
            }
        }
        self.types_a_sum = false;
        fate
    }

    /// The steps after this one were planned for a world in which it worked.
    fn end_the_reply(
        &mut self,
        action: &Action,
        fate: Fate,
        known: &str,
        key: Key,
    ) -> Result<(), Outcome> {
        self.end_step(State::Failed);
        let what_now = match fate {
            Fate::LeftOut(_, _, ref what_now) => what_now.clone(),
            _ => "".into(),
        };
        match fate {
            Fate::Ran(_) => {}
            Fate::Not(trouble, why) | Fate::LeftOut(trouble, why, _) => {
                let why = page::quote(&why, WHY, &mut self.memory.masker);
                self.tell_step(known, format!("not done. {why} {what_now}").trim_end());
                let times = self.memory.failed.iter().filter(|it| **it == key).count();
                if times >= TRIES {
                    // What is in the way says more than that nothing was found behind it.
                    let trouble = self.memory.newest.in_the_way().unwrap_or(trouble);
                    return Err(Outcome::Stuck(trouble));
                }
                self.memory.failed.push(key);
                if times + 1 == TRIES {
                    self.note(NOT_A_THIRD_TIME.into());
                }
            }
            // A coding agent decides for itself when it has nothing better.
            Fate::Refused(_) if self.memory.answers.insists() && !self.is_for_an_agent() => {
                return Err(Outcome::Refused);
            }
            Fate::Refused(why) => self.tell_step(known, why),
            Fate::Late => self.tell_step(known, LATE),
            Fate::Look(ref why) => self.tell_step(known, why),
            Fate::Interrupted => self.tell_step(known, INTERRUPTED),
            Fate::Corrected => self.tell_step(known, ADDED),
            Fate::Unclear(whose) => {
                let in_part = action.typed().is_some() || matches!(action, Action::Draw(..));
                self.nobody_saw_it(in_part, known, (key, whose))?;
                if action.typed().is_some_and(page::is_cut) {
                    self.note(drafts::READ_ITS_END.into());
                }
            }
        }
        self.note(NOTHING_AFTER.into());
        Ok(())
    }

    /// What the next steps of this reply have to know about this one.
    pub(super) fn remember_for_the_reply(
        &mut self,
        action: &Action,
        last: Last,
        settled: Settled,
        now: &Look,
    ) {
        let look = &self.shown.look;
        match action {
            Action::Type(id, _) | Action::SetValue(id, _) | Action::Replace { control: id, .. } => {
                let field = Key::of(&Action::ReadText(*id), look);
                self.reply.wrote.push(field);
                let text = match action {
                    Action::Type(_, text) | Action::SetValue(_, text) => text.as_str(),
                    _ => "",
                };
                // An address is somebody already, and so is a number.
                let is_name = |it: &&str| {
                    !it.is_empty()
                        && !it.contains(['@', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9'])
                };
                if control(look, *id).is_some_and(|it| is_for_people(&it.name)) {
                    let names = text.split([',', ';', '\n']).map(str::trim).filter(is_name);
                    self.reply.recipients.extend(names.map(Into::into));
                }
            }
            Action::Press(id) | Action::DoubleClick(id)
                if control(look, *id).is_some_and(opens_something) =>
            {
                self.reply.wrote.clear();
                // The chat that is open already changes nothing either.
                let is_open = || {
                    let window = now.window.as_ref();
                    let title = window.map(|it| words_of(&it.title)).unwrap_or_default();
                    let name = control(look, *id)
                        .map(|it| words_of(&it.name))
                        .unwrap_or_default();
                    !name.is_empty() && name.iter().all(|word| title.contains(word))
                };
                self.reply.may_be_elsewhere =
                    settled == Settled::StillMoving || last != Last::Changed && !is_open();
            }
            Action::OpenApp(_) | Action::OpenUrl(_) | Action::OpenFolder(_) | Action::Menu(_) => {
                self.reply.wrote.clear()
            }
            _ if last == Last::Changed && settled != Settled::StillMoving => {
                self.reply.may_be_elsewhere = false;
            }
            _ => {}
        }
    }

    /// The reason may name what the AI must not know about.
    pub(super) fn for_the_ai(&self, why: &str, target: &Target) -> String {
        let private = self.private(&target.app, target.window.as_ref()).is_some();
        if private { OUT_OF_REACH } else { why }.to_owned()
    }

    /// Gives back whether a field now holds something else than what was written into it. The steps after that were planned for the
    /// right text.
    fn see_what_came_of_it(
        &mut self,
        action: &Action,
        known: &str,
        text: Option<String>,
    ) -> Result<bool, Outcome> {
        let is_adjusted = matches!(action, Action::Adjust(_) | Action::Photograph(..));
        let is_drawn = matches!(action, Action::Draw(..));
        let is_selected = matches!(action, Action::Select(..));
        let is_replaced = matches!(action, Action::Replace { .. });
        let (place, text, asks) = match action {
            _ if is_adjusted => (text, None, false),
            Action::CloseApp(_) => (None, None, text.is_some()),
            Action::Replace { .. } => (None, None, false),
            _ => (None, text, false),
        };
        self.tell_what_was_read(action, known, text);
        if matches!(action, Action::ReadText(_)) {
            self.end_step(State::Done(self.began.elapsed()));
            return Ok(false);
        }
        let settled = self.settle()?;
        self.memory.works_in(action, None);
        let seen = self.look_beside(action)?;
        if self.is_theirs(&seen) {
            let is_certain = is_adjusted || is_drawn || is_selected || is_replaced;
            let is_certain = is_certain || copies_or_saves(action, &self.shown.look);
            return Ok(self.leave_unseen(action, known, settled, is_certain));
        }
        // The desktop looked at the end of it. A document that grows part by part would else count as one that stands still.
        let is_longer = drafts::goes_out_of_sight(action, &self.shown.look, &seen.look);
        self.end_step(State::Done(self.began.elapsed()));
        // Then the next turn needs a picture, too, to see what came of the next step.
        let mut only_painted = is_drawn;
        let last = match seen.hidden {
            _ if copies_or_saves(action, &self.shown.look) => Last::Changed,
            Some(Hidden::Unreadable(_) | Hidden::OutOfReach(_) | Hidden::NoAddress) => Last::Unseen,
            // No window shows how loud it is, and no control what is drawn or selected. The system said that it worked.
            _ if is_adjusted || is_drawn || is_selected => Last::Changed,
            // Of a long text, the list shows only the beginning.
            _ if is_replaced || is_longer => Last::Changed,
            _ if !seen.same_after(&self.memory.newest, action, &[]) => Last::Changed,
            _ if !seen.same_after(&self.memory.newest, action, &self.memory.touched) => {
                only_painted = true;
                Last::Changed
            }
            _ if seen.is_repainted(&self.memory.newest) => Last::Repainted,
            _ => Last::Unchanged,
        };
        let finishes = finishes(action, &self.shown.look, self.reply.risky);
        if finishes || goes_on(action, &self.shown.look) {
            self.memory.unfinished = match settled {
                Settled::StillMoving if finishes => Some(STILL_LOADING),
                _ if self.form_stays(action, &seen.look) => Some(FORM_STAYS),
                _ if finishes && asks_in_the_page(&self.memory.newest.look, &seen.look) => {
                    Some(ASKS_NOW)
                }
                _ => None,
            };
        }
        let differs = self.differs(action, &seen.look);
        let others = self.others_differ(action, &seen.look);
        self.remember_filled(action, &seen.look);
        self.remember_for_the_reply(action, last, settled, &seen.look);
        self.memory.works_in(action, Some(&seen));
        self.memory.see(seen);
        self.memory.look_closer |= only_painted;
        // Without this, a drawing in many replies would look like a task that stands still.
        self.memory.learned |= is_drawn || is_replaced || is_longer;
        if last == Last::Changed {
            self.memory.is_another_screen();
        }
        // To wait is not to do something, but it can show that the step before it worked after all.
        let waits = matches!(action, Action::WaitFor(..));
        if !waits || last == Last::Changed {
            self.memory.last = last;
        }
        // In a long game the other side needs time after every move, so that is a new wait each time.
        if !waits && matches!(last, Last::Changed | Last::Repainted) {
            self.memory.waited = 0;
        }
        let mut result = match last {
            _ if asks => ASKS_FIRST,
            Last::Unchanged => "done, but nothing changed on the screen.",
            Last::Repainted => ONLY_THE_PICTURE,
            Last::Unseen => "done, but the screen could not be read afterwards.",
            // Otherwise the AI could think that nothing came of it, and draw it a second time.
            _ if is_drawn => "done. The list of controls does not show what is drawn.",
            _ if is_selected => IS_SELECTED,
            _ if is_longer => drafts::ONLY_THE_BEGINNING,
            _ => "done.",
        }
        .to_owned();
        if let Some(place) = place {
            // From the settings of the system, so it is no text from somebody else.
            result += &format!(" The file is in the folder {place}.");
        }
        if settled == Settled::StillMoving {
            result += " Something on the screen is still moving.";
        }
        let mut is_different = differs.is_some() || others.is_some();
        let mut result = differs.unwrap_or(result) + &others.unwrap_or_default();
        if self.has_copied_nothing() {
            self.memory.record.spoil();
            is_different = true;
            result = NOTHING_COPIED.into();
        }
        self.tell_step(known, &result);
        Ok(is_different)
    }

    /// The text that a step brought back, or why there is none.
    fn tell_what_was_read(&mut self, action: &Action, known: &str, text: Option<String>) {
        let nothing = match action {
            Action::ReadText(id) => self.has_no_text(*id, text.as_deref()),
            _ => None,
        };
        if let Some(why) = nothing {
            self.tell_step(known, why);
        } else if let Some(text) = text {
            self.tell_the_text(known, &text);
        }
    }

    /// What was read, or its first part if it is long.
    fn tell_the_text(&mut self, known: &str, text: &str) {
        let (text, sign) = without_sign(text);
        self.remember_reading(text);
        let masked = page::masked(text, &mut self.memory.masker);
        let first = self.first_part(&masked, sign.is_none());
        let (text, rest) = first.unwrap_or_else(|| {
            let rest = match sign {
                Some(GOES_ON) => NOT_ALL,
                Some(_) => ONLY_THE_START,
                None => "",
            };
            (masked, rest.into())
        });
        let text = page::lines(&text, usize::MAX);
        let told = format!("done. This is the text:\n{text}\n{rest}");
        self.tell_step(known, told.trim_end_matches('\n'));
    }

    /// Whether this step was to copy something, and nothing new is on the clipboard.
    pub(super) fn has_copied_nothing(&mut self) -> bool {
        let before = self.memory.copied_before.take();
        before.is_some_and(|before| !has_copied(before, &mut *self.worker.desktop))
    }

    /// See [`super::alive`]. A coding agent counts its rounds itself, and nobody waits for a saved task to take another way.
    fn look_what_lives(&mut self, action: &Action, step: &Key) -> Result<(), Outcome> {
        let plans_itself = self.limit.is_some() || self.expected.is_some();
        let memory = &mut self.memory;
        if plans_itself || action.only_looks() || !memory.rounds.wants_a_look(step, memory.turns) {
            return Ok(());
        }
        let seen = self.look(false)?;
        if !self.is_theirs(&seen) {
            self.memory.rounds.sees(&seen, When::AfterTheAiThought);
        }
        Ok(())
    }

    /// Not for what only a picture shows, such as a game: there the lists stay the same while a lot happens.
    fn notice_a_circle(&mut self, action: &Action, step: Key) {
        let memory = &mut self.memory;
        let is_shown = matches!(memory.last, Last::Changed | Last::Unchanged);
        if action.only_looks() {
            return;
        }
        if !is_shown || !memory.touched.is_empty() {
            return memory.rounds.brings_news(memory.turns);
        }
        let note = memory.rounds.came_to(step, &memory.newest, memory.turns);
        memory.notes.extend(note);
    }

    /// What the AI hears if there was nothing to read. The name of a picture stands in the list already.
    fn has_no_text(&self, id: ControlId, text: Option<&str>) -> Option<&'static str> {
        let text = text.unwrap_or_default().trim();
        let control = self.shown.look.controls.iter().find(|it| it.id == id)?;
        let is_its_name = control.role == Role::Image && control.name.trim() == text;
        if !text.is_empty() && !is_its_name {
            return None;
        }
        Some(match control.role {
            Role::TextField | Role::TextArea => "done. It is empty.",
            _ if self.worker.ai.sees() => NO_TEXT_BUT_LOOK,
            _ => NO_TEXT,
        })
    }

    fn remember_reading(&mut self, text: &str) {
        let words = self.memory.told.words.as_deref().unwrap_or_default();
        if !words.contains(text.trim()) {
            let look = self.shown.look.clone();
            let slides = self.own_slides(&look);
            self.has_read_in(&look, slides.as_ref());
        }
        let mut hash = DefaultHasher::new();
        text.hash(&mut hash);
        self.memory.learned |= self.memory.read.insert(hash.finish());
    }

    /// `in_part` is for what openctrl does bit by bit. It ends after the first one that nobody can see.
    fn nobody_saw_it(
        &mut self,
        in_part: bool,
        known: &str,
        step: (Key, Whose),
    ) -> Result<(), Outcome> {
        self.settle()?;
        let unclear = if in_part { UNCLEAR_PART } else { UNCLEAR };
        self.memory.last = Last::Unseen;
        let what_now = if in_part || self.reply.risky {
            self.memory.unsure.push(step);
            self.hints().not_again
        } else {
            AGAIN_IF_IT_FAILED
        };
        self.tell_step(known, &format!("{unclear} {what_now}"));
        Ok(())
    }

    /// What the step is about as far as the last look shows it.
    pub(super) fn as_shown(&self, action: &Action) -> Target {
        let look = &self.shown.look;
        let mut controls = controls_of(action).map(|id| control(look, id).cloned());
        let window = match action {
            Action::FocusWindow(id) | Action::Arrange(id, _) => {
                let mut windows = look.window.iter().chain(&look.others);
                windows.find(|w| w.id == *id)
            }
            Action::Adjust(_) | Action::Photograph(..) => None,
            _ => look.window.as_ref(),
        };
        let app = match action {
            Action::Type(..) => look.front.clone(),
            _ => Running::default(),
        };
        Target {
            app,
            control: controls.next().flatten(),
            drop: controls.next().flatten(),
            window: window.cloned(),
            ..Target::default()
        }
    }

    /// A step that failed makes room for the next one.
    pub(super) fn begin(&mut self, doing: String) {
        let steps = &mut self.memory.progress.steps;
        steps.retain(|step| matches!(step.state, State::Done(_)));
        steps.push(Step {
            text: doing,
            state: State::Now,
        });
        self.began = Instant::now();
        self.show();
    }

    pub(super) fn end_step(&mut self, state: State) {
        if let Some(step) = self.memory.progress.steps.last_mut() {
            step.state = state;
        }
        self.show();
    }

    pub(super) fn tell_step(&mut self, known: &str, result: &str) {
        let known = page::quote(known, WHY, &mut self.memory.masker);
        self.note(format!("{known}: {result}"));
    }
}

fn not(trouble: Trouble) -> Fate {
    let why = words::why(&trouble);
    Fate::Not(trouble, why)
}

fn failed(trouble: Trouble) -> Result<Fate, Outcome> {
    match trouble {
        Trouble::Stopped => Err(Outcome::Stopped),
        Trouble::NotPermitted(_) => Err(Outcome::Stuck(trouble)),
        trouble => Ok(not(trouble)),
    }
}

/// A long text or a drag is more than one input.
fn in_part(fate: Fate) -> Fate {
    match fate {
        Fate::Not(trouble, why) => Fate::Not(trouble, format!("{why} {IN_PART}")),
        fate => fate,
    }
}

/// Many pages ask "Delete it?" in the page itself, so no other window opens.
fn asks_in_the_page(before: &Look, now: &Look) -> bool {
    let questions = |look: &Look| -> Vec<String> {
        let all = look.controls.iter();
        let all = all.filter(|it| it.role == Role::Dialog && !it.name.trim().is_empty());
        all.map(|it| it.name.clone()).collect()
    };
    let known = questions(before);
    questions(now).iter().any(|it| !known.contains(it))
}

/// With the real values instead of the placeholders. Nothing if there is one that must not be filled in.
fn filled(action: &Action, fill: impl Fn(&str) -> Option<String>) -> Option<Action> {
    Some(match action {
        Action::SetValue(id, text) => Action::SetValue(*id, fill(text)?),
        Action::Type(id, text) => Action::Type(*id, fill(text)?),
        Action::Replace { control, old, new } => Action::Replace {
            control: *control,
            old: fill(old)?,
            new: fill(new)?,
        },
        Action::Select(id, words) => Action::Select(*id, fill(words)?),
        Action::WaitFor(text, limit) => Action::WaitFor(fill(text)?, LONGEST_WAIT.min(*limit)),
        Action::OpenUrl(address) => {
            let text = fill(address.as_str())?;
            match text == address.as_str() {
                true => action.clone(),
                false => Action::OpenUrl(Address::read(&text)?.ok()?),
            }
        }
        Action::OpenApp(name) => Action::OpenApp(fill(name)?),
        Action::CloseApp(name) => Action::CloseApp(fill(name)?),
        Action::Photograph(name, window) => Action::Photograph(fill(name)?, *window),
        Action::Menu(names) => {
            Action::Menu(names.iter().map(|name| fill(name)).collect::<Option<_>>()?)
        }
        other => other.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::ControlId;

    #[test]
    fn only_a_text_that_can_be_filled_in_is_typed() {
        let id = ControlId(1);
        let real = |text: &str| Some(text.replace("(card)", "the real one"));
        let none = |_: &str| None;
        let fill = Action::SetValue(id, "Pay with (card)".into());
        let filled_in = Action::SetValue(id, "Pay with the real one".into());
        assert_eq!(filled(&fill, real), Some(filled_in));
        assert_eq!(filled(&fill, none), None);
        assert_eq!(filled(&Action::Type(id, "(card)".into()), none), None);
        // The AI knows the old words only with the placeholder in them.
        let replace = |old: &str, new: &str| Action::Replace {
            control: id,
            old: old.into(),
            new: new.into(),
        };
        let wanted = replace("by the real one", "with the real one");
        assert_eq!(
            filled(&replace("by (card)", "with (card)"), real),
            Some(wanted)
        );
        assert_eq!(filled(&replace("(card)", ""), none), None);
        assert_eq!(filled(&replace("", "(card)"), none), None);
        let select = Action::Select(id, "(card)".into());
        assert_eq!(
            filled(&select, real),
            Some(Action::Select(id, "the real one".into()))
        );
        assert_eq!(filled(&Action::Press(id), none), Some(Action::Press(id)));
    }

    #[test]
    fn nobody_waits_for_an_hour() {
        let wait = |seconds| Action::WaitFor("Ready".into(), Duration::from_secs(seconds));
        let same = |text: &str| Some(text.to_owned());
        assert_eq!(filled(&wait(3600), same), Some(wait(60)));
        assert_eq!(filled(&wait(5), same), Some(wait(5)));
    }
}
