//! One step: find what it would reach, let the rules judge that, perhaps ask the person, do it, and see what came of it.

use super::back::Back;
use super::drafts;
use super::memory::{Filled, Key, Last, Whose, control, controls_of, found_again};
use super::page::{self, Hidden};
use super::read_on::LongText;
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
    Control, ControlId, GOES_ON, Look, Place, Role, Running, Settled, Target, Trouble, visible,
    without_sign,
};
use crate::touch::has_copied;
use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::ControlFlow;
use std::time::{Duration, Instant, SystemTime};

/// Longer than this, the AI should look again instead.
const LONGEST_WAIT: Duration = Duration::from_secs(60);
/// So many waits may run out while nothing else is done, and the last of them ends the task.
const WAITS: u32 = 10;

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
}

impl Risky {
    fn of(verdict: &Verdict) -> Risky {
        match verdict {
            Verdict::Ask(question) => Risky {
                is_message: question.sends_a_message(),
                counts: question.counts(),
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
        self.begin(doing);
        match self.fate(&action, &key)? {
            Fate::Ran(text) => {
                self.memory.failed.retain(|failed| *failed != key);
                if !only_looks(&action) {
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
                if !was_not_tried && !only_looks(&action) {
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
        let doing = self.memory.progress.now().to_owned();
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
                if self.memory.failed.contains(&key) {
                    // What is in the way says more than that nothing was found behind it.
                    let trouble = self.memory.newest.in_the_way().unwrap_or(trouble);
                    return Err(Outcome::Stuck(trouble));
                }
                self.memory.failed.push(key);
            }
            Fate::Refused(_) if self.memory.refused_once => return Err(Outcome::Refused),
            Fate::Refused(why) => {
                self.memory.refused_once = true;
                self.tell_step(known, why);
            }
            Fate::Late => self.tell_step(known, LATE),
            Fate::Look(ref why) => self.tell_step(known, why),
            Fate::Interrupted => self.tell_step(known, INTERRUPTED),
            Fate::Corrected => self.tell_step(known, ADDED),
            Fate::Unclear(whose) => {
                let in_part = action.typed().is_some() || matches!(action, Action::Draw(..));
                self.ask_what_came_of_it(&doing, in_part, known, (key, whose))?;
                if action.typed().is_some_and(page::is_cut) {
                    self.note(drafts::READ_ITS_END.into());
                }
            }
        }
        self.note(NOTHING_AFTER.into());
        Ok(())
    }

    /// Everything is looked up again after a yes and after a pause, because seconds went by.
    #[expect(
        clippy::too_many_lines,
        reason = "to be split, see docs/plans/code-quality.md"
    )]
    fn attempt(&mut self, action: &Action, key: &Key) -> Result<Fate, Outcome> {
        let mut agreed: Option<(Question, Target)> = None;
        let mut asked_at = Instant::now();
        loop {
            // A step that begins anew is judged anew.
            let mut deed = None;
            let mut was_a_question = false;
            if self.hold()? && self.is_corrected() {
                return Ok(Fate::Corrected);
            }
            if let Some(fate) = self.waits_for_a_gap(action)? {
                return Ok(fate);
            }
            if !self.is_still_expected()? {
                return Ok(not(Trouble::Gone));
            }
            let found_at = Instant::now();
            let target = match self.worker.desktop.find(action, &self.shown.look) {
                Ok(target) => target,
                Err(Trouble::Paused) => continue,
                Err(Trouble::Locked) => {
                    self.wait_while_locked();
                    continue;
                }
                // Not even the names of the menus, if nobody may see what is in front.
                Err(Trouble::NotInMenu(_)) if self.shown.hidden.is_some() => {
                    return Ok(not(Trouble::Gone));
                }
                Err(trouble) => match self.not_begun(action, trouble)? {
                    Some(fate) => return Ok(fate),
                    None => continue,
                },
            };
            let expected = self.expected.as_ref();
            if expected.is_some_and(|expected| !expected.is(action, &target)) {
                return Ok(not(Trouble::Gone));
            }
            let whose = Whose::of(&target);
            let mut unsure = self.memory.unsure.iter();
            if unsure.any(|(it, before)| it == key && !before.is_for_another(&whose)) {
                return Ok(Fate::Not(Trouble::Unclear, self.hints().may_be_done.into()));
            }
            let doing = words::doing(action, &target);
            let is_shown = self.types_a_sum || doing == self.memory.progress.now();
            if agreed.is_none() && !is_shown {
                self.begin(doing.clone());
            }
            if let Some(why) = self.has_to_look(action, &target) {
                return Ok(Fate::Look(why));
            }
            // The rules see only the page that gets a key, and not the board on it.
            let look = &self.memory.newest.look;
            let has_sheets = |it: &Control| !page::sheets_in(it, look).is_empty();
            self.memory.told.around_a_sheet = target.control.as_ref().is_some_and(has_sheets);
            let told = &mut self.memory.told;
            let words = [&told.words, &told.english];
            let words: Vec<&str> = words.into_iter().flatten().map(String::as_str).collect();
            let partner = &self.memory.partner;
            told.conversation.is_elsewhere = partner.is_elsewhere(&target, &words.join(" "));
            let (verdict, risky) = self.verdict(action, &target);
            if let Some(why) = self.was_changed_by_them(action, &target, risky.is_some()) {
                return Ok(Fate::Look(why));
            }
            // The last moment to notice it before a question or an input.
            if self.worker.signal.check().is_err() {
                continue;
            }
            let approved = match verdict {
                Verdict::Go(approved) => approved,
                Verdict::Never(why) => return Ok(self.forbidden(why, &target)),
                Verdict::Ask(question)
                    if agreed.is_none()
                        && let Some(answer) = self.unasked(&question) =>
                {
                    if let Some(fate) = self.stays_undone(answer, &question, &target) {
                        return Ok(fate);
                    }
                    deed = counted(&question);
                    was_a_question = true;
                    question.person_said_yes()
                }
                Verdict::Ask(question) => {
                    let Some(yes) = &agreed else {
                        if self.limit.is_some_and(|it| self.is_late(it.question)) {
                            return Ok(Fate::Late);
                        }
                        let again = self.memory.ran.contains(&doing);
                        if again {
                            self.begin(format!("{doing} again"));
                        }
                        let (person, signal) = (&mut self.worker.person, self.worker.signal);
                        match person.allows(&question, again, signal) {
                            Consent::Yes => {}
                            Consent::No => return Ok(Fate::Refused(REFUSED)),
                            Consent::NoAnswer => return Ok(Fate::Refused(NOT_ANSWERED)),
                            Consent::Instead => {
                                // What they said is no yes, not even if it names this step. So the rules ask again.
                                if risky.is_some() && can_commit(action) {
                                    self.memory.risky.push(doing);
                                }
                                self.is_corrected();
                                return Ok(Fate::Corrected);
                            }
                        }
                        // The app comes back to the front, because the question had the focus.
                        self.settle()?;
                        self.waited = true;
                        self.away.until = Some(Instant::now());
                        if !self.sees_the_same(action, &target)? {
                            return Ok(not(Trouble::Failed(CHANGED.into())));
                        }
                        agreed = Some((question, target));
                        asked_at = found_at;
                        continue;
                    };
                    let passed = found_at.saturating_duration_since(asked_at);
                    if !same_question(yes, &question, &target, passed) {
                        return Ok(not(Trouble::Failed(CHANGED.into())));
                    }
                    deed = counted(&question);
                    question.person_said_yes()
                }
            };
            let is_message = risky.is_some_and(|it| it.is_message);
            let memory = &self.memory;
            let deletes = memory.told.agreed_to_delete.clone();
            let before = (memory.risky.len(), memory.record.clone(), deletes);
            if is_message
                && was_a_question
                && let Some(why) = self.goes_to_somebody_unseen(&target)
            {
                return Ok(Fate::Look(why));
            }
            // Whatever comes of it, from now on every risky step needs a yes of its own.
            if risky.is_some() && can_commit(action) {
                self.memory.risky.push(doing.clone());
            }
            self.remember_the_yes(action, agreed.as_ref());
            // That yes counts from now on, so a saved task needs none of its own.
            let asked = agreed.is_some() || was_a_question;
            let harmless = !commits_late(action) || only_shows(action, approved.target());
            let memory = &mut self.memory;
            let here = place_of(&approved.target().app, approved.target().window.as_ref());
            let foreign = match action {
                Action::Type(..) | Action::SetValue(..) | Action::Replace { .. } => {
                    memory.told.read_elsewhere(&here.unwrap_or_default())
                }
                _ => memory.told.read_foreign_text,
            };
            let look = &memory.newest.look;
            memory
                .record
                .begin(action, approved.target(), look, asked, foreign);
            let places = page::painted(action, approved.target(), &memory.newest.look);
            self.memory.touched.extend(places);
            let painted = self.painted_by(action, approved.target(), asked);
            self.reply.ran = true;
            self.reply.risky = risky.is_some();
            let selects = selects_much(action);
            let selected_in = place_of(&approved.target().app, approved.target().window.as_ref());
            let about = words::about(approved.target(), is_message);
            let to = approved.target().clone();
            let result = self.worker.desktop.act(approved, self.worker.signal);
            if let (Some(painted), Ok(_)) = (painted, &result) {
                let all = &mut self.memory.painted;
                all.retain(|it| it.place != painted.place);
                all.push(painted);
            }
            let may_have_run = matches!(
                result,
                Ok(_) | Err(Trouble::Paused | Trouble::Unclear | Trouble::NoAnswer)
            );
            if risky.is_some_and(|it| it.counts) && may_have_run {
                self.memory.for_good.push(ForGood {
                    step: doing.clone(),
                    about,
                    is_message,
                    is_certain: result.is_ok(),
                });
            }
            if risky.is_some() && may_have_run {
                self.memory.ran.push(doing);
            }
            if may_have_run {
                self.memory.partner.has_done(action, &to);
                self.memory.drafts.has_done(action, &to);
            }
            if is_message && may_have_run {
                self.memory.partner.has_sent(&to);
                self.memory.drafts.is_there();
                self.memory.told.sent = true;
                self.memory.told.conversation.messages += 1;
            }
            if let Action::Type(_, text)
            | Action::SetValue(_, text)
            | Action::Replace { new: text, .. } = action
                && may_have_run
            {
                self.memory.told.has_typed(text);
            }
            if let Some((deed, at)) = deed.filter(|_| may_have_run) {
                self.memory.deeds.add(deed, at);
            }
            match selects {
                Some(true) if may_have_run => self.memory.told.selected_in = selected_in,
                Some(false) if result.is_ok() => self.memory.told.selected_in = None,
                _ => {}
            }
            return match result {
                Ok(text) => Ok(Fate::Ran(text)),
                Err(Trouble::Paused | Trouble::Locked) => Ok(Fate::Interrupted),
                Err(Trouble::Unclear) => Ok(Fate::Unclear(whose)),
                // The app may still do it when it comes back.
                Err(Trouble::NoAnswer) if risky.is_some() || !harmless => Ok(Fate::Unclear(whose)),
                Err(Trouble::Slow) => failed(Trouble::Slow),
                Err(trouble @ (Trouble::LostFocus(_) | Trouble::Held)) => {
                    match self.not_begun(action, trouble)? {
                        Some(fate) => Ok(in_part(fate)),
                        None => {
                            // Nothing was done, so nothing is remembered of it.
                            self.memory.risky.truncate(before.0);
                            self.memory.record = before.1;
                            self.memory.told.agreed_to_delete = before.2;
                            continue;
                        }
                    }
                }
                Err(trouble) => failed(trouble).map(in_part),
            };
        }
    }

    /// What the person agreed to with this step, so that they are not asked about the same once more. `agreed` is nothing if
    /// nobody was asked.
    fn remember_the_yes(&mut self, action: &Action, agreed: Option<&(Question, Target)>) {
        // Whoever is asked about the same site again and again stops reading.
        if let Some((_, target)) = agreed
            && let Some(site) = site(action, target)
            && !self.memory.told.fills_in_secret
        {
            let told = &mut self.memory.told;
            let types = matches!(
                action,
                Action::Type(..) | Action::SetValue(..) | Action::Replace { .. }
            );
            if types && !told.agreed_to_type.contains(&site) {
                told.agreed_to_type.push(site.clone());
            }
            if !told.agreed_sites.contains(&site) {
                told.agreed_sites.push(site);
            }
        }
        let key = agreed.and_then(|(_, target)| key_there(action, target));
        self.memory.told.agreed_keys.extend(key);
        if let Action::OpenUrl(address) = action {
            self.memory.told.opens(address, agreed.is_some());
        }
        // For the question of the app itself that may follow.
        if !matches!(action, Action::WaitFor(..)) {
            let deletes = agreed.and_then(|(question, target)| {
                let place = place_of(&target.app, target.window.as_ref())?;
                Some((place, question.deletes.clone()?))
            });
            self.memory.told.agreed_to_delete = deletes;
        }
    }

    /// What comes of a step of which nothing was done. Nothing if it begins anew, because the person had gone to another window and
    /// the one of openctrl is back in front.
    fn not_begun(&mut self, action: &Action, trouble: Trouble) -> Result<Option<Fate>, Outcome> {
        Ok(Some(match self.comes_back(action, &trouble)? {
            Back::There => return Ok(None),
            Back::No => failed(trouble)?,
            Back::Look(why) => Fate::Look(format!("not done. {why}")),
            Back::Corrected => Fate::Corrected,
            Back::Late => Fate::Late,
        }))
    }

    /// The field for a text holds something that the AI has not seen, or nobody knows whose chat it belongs to.
    fn has_to_look(&mut self, action: &Action, target: &Target) -> Option<String> {
        let (Action::Type(id, _) | Action::SetValue(id, _)) = action else {
            return None;
        };
        let shown = control(&self.shown.look, *id)?;
        let is_text = matches!(shown.role, Role::TextField | Role::TextArea);
        if self.expected.is_some() || !is_text {
            return None;
        }
        if self.reply.may_be_elsewhere && is_for_a_message(shown) {
            return Some(WHOSE_CHAT.into());
        }
        let now = target
            .control
            .as_ref()?
            .value
            .as_deref()
            .unwrap_or_default();
        let known = shown.value.as_deref().unwrap_or_default();
        let field = Key::of(&Action::ReadText(*id), &self.shown.look);
        let types = matches!(action, Action::Type(..));
        if !types || now.trim().is_empty() || now == known || self.reply.wrote.contains(&field) {
            return None;
        }
        let now = page::quote(now, WHY, &mut self.memory.masker);
        Some(format!(
            "not done, and nothing was typed. {HOLDS} {now}. {TO_REPLACE}"
        ))
    }

    /// "Kim" was written, and the app made "Kimberly Stone" of it. Told once for each name.
    fn goes_to_somebody_unseen(&mut self, target: &Target) -> Option<String> {
        if self.expected.is_some() {
            return None;
        }
        let there = recipients(target);
        // Without the address behind a name
        let words = |name: &str| words_of(name.split(['<', '(']).next().unwrap_or(name));
        let around: Vec<_> = target.around.iter().map(|it| words(it)).collect();
        let is_certain = |name: &&String| {
            let name = words(name);
            there.iter().any(|it| words(it) == name) || around.contains(&name)
        };
        let unseen = !self.reply.recipients.iter().all(|it| is_certain(&it));
        self.reply.recipients.clear();
        if !unseen {
            return None;
        }
        if there.is_empty() {
            return Some(format!("not sent yet. {NOBODY_THERE}"));
        }
        let there = page::quote(&there.join(", "), WHY, &mut self.memory.masker);
        Some(format!("not sent yet. To now holds {there}. {IF_MEANT}"))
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

    /// `find` sees only the control. What a saved task needs around it can have changed while openctrl waited for the person.
    fn is_still_expected(&mut self) -> Result<bool, Outcome> {
        if self.expected.is_none() || !self.waited {
            return Ok(true);
        }
        let seen = self.look(false)?;
        self.waited = false;
        let look = seen.hidden.is_none().then_some(&seen.look);
        let expected = self.expected.as_ref();
        Ok(expected.is_none_or(|expected| expected.is_in(look)))
    }

    /// The place, if this step reaches something that an app paints itself and the person wants that there. The next commands may
    /// go on with it.
    fn painted_by(&self, action: &Action, target: &Target, agreed: bool) -> Option<Painted> {
        let on_canvas = match action {
            Action::Draw(..) => true,
            Action::ClickAt { .. } => is_painted(target.control.as_ref()),
            Action::DragAt { .. } => is_painted(target.drop.as_ref()),
            _ => false,
        };
        let place = place_of(&target.app, target.window.as_ref()).filter(|_| on_canvas)?;
        let told = &self.memory.told;
        let canvas = told.canvas_in(Some(&place));
        let lets = agreed || canvas.is_some() || told.painted_in(Some(&place)).is_some();
        lets.then_some(Painted { place, canvas })
    }

    fn forbidden(&self, why: String, target: &Target) -> Fate {
        let known = self.for_the_ai(&why, target);
        Fate::Not(Trouble::Failed(why), known)
    }

    /// The reason may name what the AI must not know about.
    pub(super) fn for_the_ai(&self, why: &str, target: &Target) -> String {
        let private = self.private(&target.app, target.window.as_ref()).is_some();
        if private { OUT_OF_REACH } else { why }.to_owned()
    }

    /// What the rules say. If they let a risky step pass only because the request names it, the request is the yes to it. That
    /// counts only for the first risky step. Before a later one, what the request names may have happened already, perhaps with
    /// another button, so then they judge as if nobody had said anything.
    ///
    /// A step of a saved task that needed a yes before needs one every time, whatever the request names.
    ///
    /// Also gives back whether the step is risky.
    fn verdict(&self, action: &Action, target: &Target) -> (Verdict, Option<Risky>) {
        let verdict = (self.worker.judge)(action, target, &self.memory.told);
        if !matches!(verdict, Verdict::Go(_)) {
            let risky = Risky::of(&verdict);
            return (verdict, Some(risky));
        }
        let asked = self.expected.as_ref().is_some_and(|e| e.asked);
        if !can_commit(action) && !asked {
            return (verdict, None);
        }
        let mut nobody_said = Told {
            read_foreign_text: asked,
            ..Told::default()
        };
        // The person is there, and has said nothing. That is not the same as a coding agent, for which every site asks. What the
        // person said yes to still counts.
        if !asked {
            let told = &self.memory.told;
            nobody_said.words = Some(String::new());
            nobody_said.agreed_sites = told.agreed_sites.clone();
            nobody_said.agreed_keys = told.agreed_keys.clone();
            nobody_said.around_a_sheet = told.around_a_sheet;
            nobody_said.agreed_to_delete = told.agreed_to_delete.clone();
            nobody_said.canvas = told.canvas();
            nobody_said.painted = told.painted.clone();
            nobody_said.written_there = told.written_there.clone();
        }
        let stricter = (self.worker.judge)(action, target, &nobody_said);
        let risky = Some(Risky::of(&stricter));
        match stricter {
            Verdict::Go(_) if asked => (Verdict::Never(NO_QUESTION.into()), risky),
            Verdict::Go(_) => (verdict, None),
            stricter if asked || !self.memory.risky.is_empty() => (stricter, risky),
            _ => (verdict, risky),
        }
    }

    /// Gives back whether a field now holds something else than what was written into it. The steps after that were planned for the
    /// right text.
    #[expect(
        clippy::too_many_lines,
        reason = "to be split, see docs/plans/code-quality.md"
    )]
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
        let nothing = match action {
            Action::ReadText(id) => self.has_no_text(*id, text.as_deref()),
            _ => None,
        };
        if let Some(why) = nothing {
            self.tell_step(known, why);
        } else if let Some(text) = text {
            let (text, sign) = without_sign(&text);
            self.remember_reading(text);
            let masked = page::masked(text, &mut self.memory.masker);
            self.memory.long_text = LongText::new(&masked, sign.is_none());
            let first = self.memory.long_text.as_mut().and_then(LongText::next);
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
        if matches!(action, Action::ReadText(_)) {
            self.end_step(State::Done(self.began.elapsed()));
            return Ok(false);
        }
        let settled = self.settle()?;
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

    /// Whether this step was to copy something, and nothing new is on the clipboard.
    pub(super) fn has_copied_nothing(&mut self) -> bool {
        let before = self.memory.copied_before.take();
        before.is_some_and(|before| !has_copied(before, &mut *self.worker.desktop))
    }

    /// Not for what only a picture shows, such as a game: there the lists stay the same while a lot happens.
    fn notice_a_circle(&mut self, action: &Action, step: Key) {
        let memory = &mut self.memory;
        let is_shown = matches!(memory.last, Last::Changed | Last::Unchanged);
        if only_looks(action) || !is_shown || !memory.touched.is_empty() {
            return;
        }
        let note = memory.rounds.came_to(step, &memory.newest, memory.turns);
        memory.notes.extend(note);
    }

    /// Many fields rewrite a day or a number only once something else has the focus, or when a button is pressed. Each of them is
    /// told once for each text, because the place in a sheet or the number of a page goes on with the work.
    fn others_differ(&mut self, action: &Action, now: &Look) -> Option<String> {
        let look = &self.shown.look;
        let own = controls_of(action).filter_map(|id| control(look, id));
        let own: Vec<_> = own.collect();
        // A name from the list that opened below the field.
        let chose = matches!(action, Action::Press(_))
            && own.iter().any(|it| {
                it.in_list
                    || it.in_menu
                    || matches!(it.role, Role::Row | Role::Cell | Role::MenuItem)
            });
        // A form that was sent may show something new in the same field, such as the next guest.
        let sent = finishes(action, look, false) || goes_on(action, look);
        let has_number = |text: &str| text.contains(char::is_numeric);
        let address = address_of(now);
        let has_sheet = now
            .controls
            .iter()
            .any(|it| matches!(it.role, Role::Cell | Role::Row) && is_in_sheet(&it.name));
        let key = match action {
            Action::Key(_, keys) => keys.key.as_str(),
            _ => "",
        };
        let mut different = Vec::new();
        for it in &mut self.memory.filled {
            let is_own = own.iter().any(|own| own.place == it.place);
            // Of these letters, the return key chooses what the app offers, or it sends them. A day or a time it only takes over.
            let is_a_moment = || {
                let wanted = it.wanted.as_ref();
                // "12/03/2027" is no certain day, and just that is why somebody has to look.
                wanted.is_some_and(|(_, text)| {
                    Moment::read(text).is_some() || parts_of_a_day(text).is_some()
                })
            };
            let is_left = key == "tab" || key == "return" && (it.is_cell || is_a_moment());
            // The field above a sheet shows the next cell then.
            if is_own && (key == "return" && !is_left || is_left && !it.is_cell && has_sheet) {
                it.wanted = None;
            }
            let there = the_same(&it.field, it.place, now);
            let Some(there) = there.filter(|_| it.address == address) else {
                continue;
            };
            let value = there.value.clone().unwrap_or_default();
            if value == it.value {
                continue;
            }
            it.value = value.clone();
            if chose && !it.is_cell || is_own && !is_left {
                it.wanted = None;
            }
            let wanted = it.wanted.as_ref();
            let wanted = wanted.filter(|it| !sent || has_number(&it.1) && has_number(&value));
            let is_there = |text: &str| match it.is_cell {
                true => cell_took(&value, text),
                false => took_all(&value, text, it.is_whole),
            };
            if let Some((word, _)) = wanted.filter(|(_, text)| !is_there(text)) {
                let text = wanted.cloned()?.1;
                different.push((it.is_cell, there.name.clone(), word.clone(), text, value));
                it.wanted = None;
            }
        }
        if different.is_empty() {
            return None;
        }
        self.memory.record.spoil();
        let mut told = String::new();
        let (mut fields, mut cells) = (false, false);
        for (is_cell, name, word, text, value) in different {
            let what = if is_cell { "cell" } else { "field" };
            let name = page::quote(&name, WHY, &mut self.memory.masker);
            if word != text {
                self.memory.masker.came_out_as(&word, &value);
                told += &format!(
                    " But meanwhile the {what} {name} does not hold all of it any more. Tell the person which {what} it is."
                );
                continue;
            }
            let value = page::quote(&value, WHY, &mut self.memory.masker);
            told += &format!(" But the {what} {name} now holds {value}.");
            (fields, cells) = (fields || !is_cell, cells || is_cell);
        }
        for (_, advice) in [(fields, DIFFERS), (cells, CELL_DIFFERS)]
            .iter()
            .filter(|it| it.0)
        {
            told += &format!(" {advice}");
        }
        Some(told)
    }

    pub(super) fn remember_filled(&mut self, action: &Action, now: &Look) {
        let look = &self.shown.look;
        let (id, word) = match action {
            Action::Type(id, text) | Action::SetValue(id, text) => (*id, Some(text)),
            Action::Replace { control, .. } => (*control, None),
            _ => return,
        };
        let Some(before) = control(look, id) else {
            return;
        };
        let real = filled(action, |text| self.memory.masker.fill_in(text));
        let is_cell = is_a_cell(before);
        let is_one = before.role == Role::TextField
            && (real.as_ref()).is_some_and(|it| boxes::steps(&look.controls, it).is_empty());
        let wanted = match (word, &real) {
            // Nobody knows what comes out of a formula.
            (Some(word), Some(Action::Type(_, text) | Action::SetValue(_, text)))
                if is_cell && !text.starts_with('=') =>
            {
                Some((word.trim_end().to_owned(), text.trim_end().to_owned()))
            }
            (Some(word), Some(Action::Type(_, text) | Action::SetValue(_, text))) if is_one => {
                Some((word.clone(), text.clone()))
            }
            _ => None,
        };
        let field = Key::of(&Action::ReadText(id), look);
        let place = before.place;
        let there = the_same(&field, place, now).and_then(|it| it.value.clone());
        // The list that the AI has can be older than its last step.
        let newest = the_same(&field, place, &self.memory.newest.look).cloned();
        let newest = newest.unwrap_or_else(|| before.clone());
        let memory = &mut self.memory;
        memory.was_there(&newest, field.clone(), real.as_ref(), there.as_deref());
        let is_whole = is_cell || is_empty(before) || matches!(action, Action::SetValue(..));
        let is_this = |it: &Filled| it.field == field && it.place == place;
        self.memory.filled.retain(|it| !is_this(it));
        self.memory.filled.push(Filled {
            address: address_of(now),
            value: there.unwrap_or_default(),
            field,
            place,
            wanted,
            is_whole,
            is_cell,
        });
    }

    /// What the AI hears if a field did not take the text as it is. A phone number that a page cuts is the one of somebody else.
    fn differs(&mut self, action: &Action, now: &Look) -> Option<String> {
        let (Action::Type(id, _) | Action::SetValue(id, _)) = action else {
            return None;
        };
        let look = &self.shown.look;
        if let Some(cell) = control(look, *id).filter(|it| is_a_cell(it)) {
            return self.cell_differs(action, &cell.clone(), now);
        }
        let before = control(look, *id).filter(|it| it.role == Role::TextField)?;
        let real = filled(action, |text| self.memory.masker.fill_in(text))?;
        let (Action::Type(_, text) | Action::SetValue(_, text)) = &real else {
            return None;
        };
        let field = Key::of(&Action::ReadText(*id), look);
        let boxes = boxes::steps(&look.controls, &real);
        let value = match boxes.is_empty() {
            true => {
                let there = the_same(&field, before.place, now)?;
                there.value.clone().unwrap_or_default()
            }
            // Each of them holds its own part.
            false => {
                let places = boxes.iter().flat_map(controls_of);
                let places = places.filter_map(|id| Some(control(look, id)?.place));
                let there = places.map(|place| {
                    let mut now = now.controls.iter();
                    now.find(|it| it.role == Role::TextField && it.place == place)
                });
                let values = there.map(|it| Some(it?.value.clone().unwrap_or_default()));
                values.collect::<Option<String>>()?
            }
        };
        let is_whole = is_empty(before) || matches!(real, Action::SetValue(..));
        if took_all(&value, text, is_whole) {
            return None;
        }
        self.memory.record.spoil();
        // Nobody recognizes half a card number, so nothing would hide it.
        if real != *action {
            let shorter = filled(action, |text| self.memory.masker.fill_in_shorter(text));
            let is_new = !self.memory.cut.iter().any(|(cut, _)| *cut == field);
            let may_help = is_new && is_whole && shorter.as_ref() != Some(&real);
            if is_new {
                self.memory.cut.push((field, is_whole));
            }
            if let Action::Type(_, word) | Action::SetValue(_, word) = action {
                self.memory.masker.came_out_as(word, &value);
            }
            return Some(if may_help { WITH_GAPS } else { CUT }.into());
        }
        let value = page::quote(&value, WHY, &mut self.memory.masker);
        Some(format!("done, but the field now holds {value}. {DIFFERS}"))
    }

    /// The value came with its tab or return, so the sheet has read it already.
    fn cell_differs(&mut self, action: &Action, cell: &Control, now: &Look) -> Option<String> {
        let (Action::Type(id, word) | Action::SetValue(id, word)) = action else {
            return None;
        };
        let real = filled(action, |text| self.memory.masker.fill_in(text))?;
        let (Action::Type(_, text) | Action::SetValue(_, text)) = &real else {
            return None;
        };
        let field = Key::of(&Action::ReadText(*id), &self.shown.look);
        let value = the_same(&field, cell.place, now)?.value.clone()?;
        let is_left = text.ends_with(['\t', '\n', '\r']) && !text.starts_with('=');
        if !is_left || cell_took(&value, text.trim_end()) {
            return None;
        }
        self.memory.record.spoil();
        let name = page::quote(&cell.name, WHY, &mut self.memory.masker);
        if text != word {
            self.memory.masker.came_out_as(word, &value);
            return Some(format!(
                "done, but the cell {name} does not hold all of it. Tell the person which cell it is."
            ));
        }
        let value = page::quote(&value, WHY, &mut self.memory.masker);
        Some(format!(
            "done, but the cell {name} now holds {value}. {CELL_DIFFERS}"
        ))
    }

    /// A form that was sent is empty or gone. One that was refused still holds what this task wrote into it.
    fn form_stays(&self, action: &Action, now: &Look) -> bool {
        let before = &self.memory.newest.look;
        let is_there = |id| {
            let key = Key::of(&Action::ReadText(id), &self.shown.look);
            found_again(&key, now).is_some_and(|control| control.enabled)
        };
        controls_of(action).all(is_there)
            && self.memory.filled.iter().any(|it| {
                let value = |look| found_again(&it.field, look)?.value.as_deref();
                value(now).is_some_and(|now| Some(now) == value(before))
            })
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
            let look = &self.shown.look;
            let place = place_of(&look.front, look.window.as_ref());
            self.memory.told.has_read(place);
        }
        let mut hash = DefaultHasher::new();
        text.hash(&mut hash);
        self.memory.learned |= self.memory.read.insert(hash.finish());
    }

    /// `in_part` is for what openctrl does bit by bit. It ends after the first one that nobody can see.
    fn ask_what_came_of_it(
        &mut self,
        doing: &str,
        in_part: bool,
        known: &str,
        step: (Key, Whose),
    ) -> Result<(), Outcome> {
        self.settle()?;
        // Whoever clicked away in the middle of a text knows least of all how much of it is there.
        let went_away = in_part && self.has_gone_there();
        if self.worker.person.wants_no_questions() || went_away {
            let unclear = if in_part { UNCLEAR_PART } else { UNCLEAR };
            self.memory.last = Last::Unseen;
            let what_now = if in_part || self.reply.risky {
                self.memory.unsure.push(step);
                self.hints().not_again
            } else {
                AGAIN_IF_IT_FAILED
            };
            self.tell_step(known, &format!("{unclear} {what_now}"));
            return Ok(());
        }
        let (question, choices, unclear) = if in_part {
            let question = "openctrl cannot see how much of it is there. Is all of it there?";
            (question, [ALL_OF_IT, A_PART], UNCLEAR_PART)
        } else {
            let question = "openctrl cannot tell whether that worked. Did it?";
            (question, [WORKED, DID_NOT], UNCLEAR)
        };
        let question = format!("{doing}: {question}");
        let choices = choices.map(String::from);
        let has_time = !self.limit.is_some_and(|it| self.is_late(it.question));
        let (person, signal) = (&mut self.worker.person, self.worker.signal);
        let answer = has_time.then(|| person.answers(&question, "", &choices, signal));
        let answer = answer.flatten().map(|answer| answer.words);
        self.show();
        self.settle()?;
        self.memory.last = match answer.as_deref() {
            Some(WORKED | ALL_OF_IT) => Last::Changed,
            Some(DID_NOT | A_PART) => Last::Failed,
            _ => Last::Unseen,
        };
        match answer {
            Some(answer) => {
                self.memory.learned = true;
                let answer = visible(&answer);
                self.tell_step(known, &format!("{unclear} The person says: {answer}"));
            }
            None => {
                self.memory.unsure.push(step);
                let not_again = self.hints().not_again;
                self.tell_step(
                    known,
                    &format!("{unclear} The person did not answer. {not_again}"),
                );
            }
        }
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

const WHY: usize = 500;
const WORKED: &str = "Yes, it worked";
const DID_NOT: &str = "No, it did not";

const ONLY_THE_PICTURE: &str = "done. The list of controls shows no change, but the picture does. Look at it before you do this \
    again.";
/// An AI that makes a heading bold and then goes on with the text would write over the heading.
const IS_SELECTED: &str = "done. The list of controls does not show what is selected. A text that you type now takes its place.";
const ASKS_FIRST: &str =
    "not closed yet, because it asks something first. The question is on the screen now.";
pub(super) const ADDED: &str =
    "not done, because the person has just added something. Read it first.";
const LATE: &str =
    "not done yet, because this call has taken too long. Go on with this step in a new call.";
/// Some apps for drawings and films have a clipboard of their own, so this is no step that did not work.
pub(super) const NOTHING_COPIED: &str = "done, but nothing new came onto the clipboard of the system. What was copied before is still on it, \
    so do not paste that. Select it first and copy again.";
pub(super) const NOTHING_AFTER: &str = "Nothing after that step was carried out.";
const RAN_BEFORE: &str = "not done again, because it already ran before this reply.";
const REFUSED: &str = "not done. The person said no. Do not try it again, also not in another way. After a second no the \
    task ends.";
const NOT_ANSWERED: &str = "not done. Nobody answered the question of openctrl in time, and that is no yes. The person may be away. \
    Do not try to reach it in another way. If a second question gets no yes, the task ends.";
const IN_PART: &str = "Part of it may have run, so look at what is there now.";
const INTERRUPTED: &str = "openctrl was told to wait, or the computer was locked, while it ran, so it may have run in part. Look at \
    what is there now.";
const UNCLEAR: &str = "nobody can tell whether it worked.";
const ALL_OF_IT: &str = "Yes, all of it";
const A_PART: &str = "No, only a part";
const UNCLEAR_PART: &str = "it ended after the first part, because nobody can see whether it arrives. Look at what is there, and \
    if you cannot see it either, do not write the beginning again.";
const AGAIN_IF_IT_FAILED: &str =
    "Look at the screen, and do it again only if it shows that it did not work.";
const OUT_OF_REACH: &str = "This app or site is out of reach for openctrl.";
const CHANGED: &str =
    "It changed while the person was asked, so their yes does not count for it any more.";
const NO_QUESTION: &str =
    "The person had to allow this before, and now there is nothing to ask them.";
/// The AI has seen something private on the screen and wants to type it elsewhere.
pub const NOT_FILLED: &str = "Nothing was typed. openctrl fills in a private value only if the person gave it, and only if its \
    word is written exactly as you got it. If only the screen showed it, do the rest first, and then ask the person for it.";

const NO_TEXT_BUT_LOOK: &str = "done, but it has no text. Use look to see what it shows, such as a chart. If the app also has it \
    as text or as a table, that is more exact.";
const NO_TEXT: &str =
    "done, but it has no text. If the app also has it as text or as a table, open that.";
const NOT_ALL: &str = "This is not all of it. Something can be missing above and below. Scroll until the last line that you got \
    is at the top, read again, and give no total before you have all.";
const ONLY_THE_START: &str = "This is not all of it. Only the beginning can be read, wherever the view is. Say so, and give no \
    total.";
const CELL_DIFFERS: &str = "Go on if that means the same. If not, the sheet read it as something else, such as a date. Write it \
    the way this sheet wants it, or with ' in front if it has to stay as it is.";
const DIFFERS: &str =
    "Go on if that means the same. If not, see what the field wants, and write it that way.";
const LOSES_LINES: &str = "The text there has several lines. With this step it would lose its lines, because the list shows it in \
    one. read_text gives them. Write it with its lines, or replace only the words that have to change. If it is meant to have \
    fewer lines, send the same step once more.";
const WITH_GAPS: &str = "done, but the field did not take all of it. Send the same step once more, and openctrl writes it without \
    spaces.";
const CUT: &str = "done, but the field did not take all of it. Tell the person which field it is.";
const STILL_LOADING: &str =
    "After the last step the screen was still changing, so you have not seen yet what came of it.";
const WHOSE_CHAT: &str = "not done, and nothing was typed. The step that was to open it changed nothing, or the screen is still \
    changing. Look first whose chat this is.";
const HOLDS: &str = "The field already holds";
const TO_REPLACE: &str = "If that is a draft that is not wanted there, replace it with set_value.";
const NOBODY_THERE: &str = "To does not show the name that you wrote. Look who gets it, and send it only if that is who is meant.";
const IF_MEANT: &str =
    "Send it only if that is who is meant. Otherwise put the right one there first.";
const ASKS_NOW: &str = "After the last step the page asks something that you have not seen, so it may not be done yet.";
const FORM_STAYS: &str = "After the last step the form is still there, with what you wrote into it. It may have been refused, \
    so look for a message about that.";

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

/// Whether it can do more than show, open or read something. Only then it can be a second time too much.
pub(crate) fn can_commit(action: &Action) -> bool {
    match action {
        Action::OpenApp(_)
        | Action::OpenUrl(_)
        | Action::OpenFolder(_)
        | Action::FocusWindow(_)
        | Action::Arrange(..)
        | Action::Adjust(_)
        | Action::Photograph(..)
        | Action::Hover(_)
        | Action::Scroll { .. }
        | Action::Select(..)
        | Action::ShowMenu(_)
        | Action::ReadText(_)
        | Action::WaitFor(..) => false,
        Action::CloseApp(_)
        | Action::EndApp(_)
        | Action::Press(_)
        | Action::Also(_)
        | Action::DoubleClick(_)
        | Action::RightClick(_)
        | Action::SetValue(..)
        | Action::Replace { .. }
        | Action::Menu(_)
        | Action::Drag { .. }
        | Action::Draw(..)
        | Action::Type(..)
        | Action::Key(..)
        | Action::ClickAt { .. }
        | Action::DragAt { .. } => true,
    }
}

/// Whether this step should finish something, such as a form. If that needs no yes, only the name of the button tells.
fn finishes(action: &Action, look: &Look, risky: bool) -> bool {
    const FINISH: [&str; 14] = [
        "add", "apply", "book", "confirm", "create", "done", "finish", "ok", "register", "reserve",
        "save", "schedule", "submit", "update",
    ];
    let is_named_so = |control: &Control| {
        let first = control.name.split_whitespace().next().unwrap_or_default();
        FINISH.iter().any(|name| first.eq_ignore_ascii_case(name))
    };
    match action {
        Action::Press(id) => risky || control(look, *id).is_some_and(is_named_so),
        Action::Key(..) if drafts::only_breaks_a_line(action, look) => false,
        Action::DoubleClick(_) | Action::Key(..) | Action::Menu(_) | Action::ClickAt { .. } => {
            risky
        }
        _ => false,
    }
}

/// Whether a text in this field is one for somebody, or stands in something that was opened. In a form nothing goes out by it.
fn is_for_a_message(control: &Control) -> bool {
    const NAMES: [&str; 5] = ["message", "messages", "reply", "chat", "comment"];
    let words = words_of(&control.name);
    control.role == Role::TextArea || words.iter().any(|word| NAMES.contains(&word.as_str()))
}

/// A chat in a list, a tab, a link
fn opens_something(control: &Control) -> bool {
    let is_entry = matches!(
        control.role,
        Role::Row | Role::Cell | Role::Link | Role::Tab
    );
    is_entry || control.in_list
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

/// Whether the page should go on to its next part. "Next" also turns pages, so whoever only waits for it learns nothing.
fn goes_on(action: &Action, look: &Look) -> bool {
    let Action::Press(id) = action else {
        return false;
    };
    let name = control(look, *id).map(|it| it.name.to_lowercase());
    let name = name.unwrap_or_default();
    name.split_whitespace().next() == Some("next") || ["go on", "forward"].contains(&name.trim())
}

/// The AI gets a text in one line, and a clumsy one writes it back like that.
fn loses_lines(action: &Action, look: &Look) -> bool {
    let breaks = |text: &str| text.trim().matches('\n').count();
    let value = |id| control(look, id)?.value.as_deref();
    let (old, new) = match action {
        Action::SetValue(id, new) => match value(*id) {
            Some(old) if is_correction(old, new) => (old, new),
            _ => return false,
        },
        Action::Replace { control, old, new } if !new.trim().is_empty() => {
            let value = value(*control).unwrap_or_default();
            match passage::only_place(value, old) {
                Ok(place) => (&value[place], new),
                Err(_) => return false,
            }
        }
        _ => return false,
    };
    breaks(new) * 2 < breaks(old)
}

/// The field with this name, and the one at this place if there are several.
pub(super) fn the_same<'l>(field: &Key, place: Place, now: &'l Look) -> Option<&'l Control> {
    let is_it = |it: &&Control| Key::of(&Action::ReadText(it.id), now) == *field;
    let same: Vec<_> = now.controls.iter().filter(is_it).collect();
    match same[..] {
        [only] => Some(only),
        _ => same.into_iter().find(|it| it.place == place),
    }
}

fn is_empty(field: &Control) -> bool {
    let value = field.value.as_deref();
    value.is_none_or(|it| it.trim().is_empty())
}

fn address_of(look: &Look) -> Option<String> {
    let address = look.window.as_ref()?.address.as_ref()?;
    address.as_ref().ok().cloned()
}

/// Whether nothing is different after it, so that nothing is missing if it did not work.
fn only_looks(action: &Action) -> bool {
    matches!(
        action,
        Action::ReadText(_) | Action::WaitFor(..) | Action::Hover(_)
    )
}

/// No window shows what was copied, and few show that something was saved.
fn copies_or_saves(action: &Action, look: &Look) -> bool {
    let copies = |name: &str| {
        let first = name.split_whitespace().next().unwrap_or_default();
        first.eq_ignore_ascii_case("copy")
    };
    match action {
        Action::Key(_, keys) => {
            let alone = keys.main && !keys.alt && !keys.shift && !keys.other;
            alone && ["c", "s"].contains(&keys.key.as_str())
        }
        Action::Menu(names) => names
            .last()
            .is_some_and(|name| copies(name) || name.trim().eq_ignore_ascii_case("save")),
        // A button that saves a form says so on the page, or something is wrong with the form.
        Action::Press(id) => control(look, *id).is_some_and(|control| copies(&control.name)),
        _ => false,
    }
}

/// Whether it puts something on the clipboard, and nothing else. "Copy to Folder…" opens a window.
fn copies(action: &Action) -> bool {
    match action {
        Action::Key(_, keys) => {
            let alone = keys.main && !keys.alt && !keys.shift && !keys.other;
            alone && ["c", "x"].contains(&keys.key.as_str())
        }
        Action::Menu(names) => (names.last())
            .is_some_and(|name| ["copy", "cut"].contains(&name.trim().to_lowercase().as_str())),
        _ => false,
    }
}

/// Whether an app that hangs may still do it later, all at once.
fn commits_late(action: &Action) -> bool {
    matches!(
        action,
        Action::Press(_)
            | Action::Also(_)
            | Action::DoubleClick(_)
            | Action::ClickAt { .. }
            | Action::DragAt { .. }
            | Action::Menu(_)
            | Action::Key(..)
            | Action::Drag { .. }
            | Action::Draw(..)
            | Action::CloseApp(_)
    )
}

/// What the person agreed to with a yes to this step: to open the site, or to type, draw or click in a painted area there.
fn site(action: &Action, target: &Target) -> Option<String> {
    match action {
        Action::OpenUrl(address) => Some(address.host().into()),
        Action::Type(..) | Action::SetValue(..) | Action::Replace { .. } | Action::Draw(..) => {
            place_of(&target.app, target.window.as_ref())
        }
        Action::ClickAt { .. } if is_painted(target.control.as_ref()) => {
            place_of(&target.app, target.window.as_ref())
        }
        Action::DragAt { .. } if is_painted(target.drop.as_ref()) => {
            place_of(&target.app, target.window.as_ref())
        }
        _ => None,
    }
}

/// The key that the person agreed to with a yes to this step, and where. It says nothing about any other key, so it is no `site`.
/// In a field a letter is only written, and elsewhere the same one may be a command.
fn key_there(action: &Action, target: &Target) -> Option<(String, Keys)> {
    let role = target.control.as_ref()?.role;
    let writes = matches!(role, Role::TextField | Role::TextArea | Role::PasswordField);
    let Action::Key(_, keys) = action else {
        return None;
    };
    let place = place_of(&target.app, target.window.as_ref());
    Some((place.filter(|_| !writes)?, keys.clone()))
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

/// What must not happen twice by accident, and when it was read.
fn counted(question: &Question) -> Option<(Deed, SystemTime)> {
    (question.counts()).then(|| (question.deed(), SystemTime::now()))
}

/// Whether the person said yes to exactly this. `passed` is the time since it was found for the question.
fn same_question(
    yes: &(Question, Target),
    question: &Question,
    target: &Target,
    passed: Duration,
) -> bool {
    let (asked, seen) = yes;
    let texts = |q: &Question| (q.title.clone(), q.yes.clone(), q.danger);
    let place = |t: &Target| {
        let window = t.window.clone().unwrap_or_default();
        (t.app.clone(), window.id, window.address)
    };
    let title = |t: &Target| t.window.clone().unwrap_or_default().title;
    let controls =
        |t: &Target| [&t.control, &t.drop, &t.pressed_by_key].map(|c| c.as_ref().map(what));
    // Around a message, new ones may arrive. But if something is gone, it may be a message to somebody else by now.
    let dialog = target.window.as_ref().is_some_and(|w| w.dialog);
    let then: Vec<_> = seen.around.iter().map(String::as_str).collect();
    let now: Vec<_> = target.around.iter().map(String::as_str).collect();
    let all_the_same = say_the_same(&then, &now, dialog, passed);
    let lines = |q: &Question| q.about.lines().map(str::to_owned).collect::<Vec<_>>();
    let (asked_about, about) = (lines(asked), lines(question));
    let asked_about: Vec<_> = asked_about.iter().map(String::as_str).collect();
    let about: Vec<_> = about.iter().map(String::as_str).collect();
    // A long text is cut in the question, and a clock in it moves the cut. But what stands in a picture is in no other list.
    let is_in_picture = [&target.control, &target.drop].map(|it| is_painted(it.as_ref()));
    let is_told = all_the_same && !is_in_picture.contains(&true);
    let about = is_told || say_the_same(&asked_about, &about, dialog, passed);
    let around = all_the_same || (!dialog && still_say(&then, &now, passed));
    texts(asked) == texts(question)
        && about
        && place(seen) == place(target)
        && is_same_title(&title(seen), &title(target), passed)
        && controls(seen) == controls(target)
        && seen.menu_item == target.menu_item
        && seen.fields == target.fields
        && seen.inner_pages == target.inner_pages
        && seen.selected == target.selected
        && around
}

/// A control without what changes by itself: its number, its place and the focus.
fn what(control: &Control) -> Control {
    Control {
        id: Default::default(),
        place: Default::default(),
        focused: false,
        ..control.clone()
    }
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
