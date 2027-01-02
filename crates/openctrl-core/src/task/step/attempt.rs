//! One step, from finding its control to the input: what the rules say to it, whether the person has to be asked, and what came back.

use super::*;
use crate::safety::{Approved, Reach, is_another_thing_in_a_form, may_be_picked};
use crate::task::no_questions::NOT_THIS_ONE;

/// What a part of the step gives to the next part, or why there is none: the step has ended, or everything is looked up once more if
/// there is no fate.
type Part<T> = ControlFlow<Option<Fate>, T>;

/// A yes of the person, and what stood there when they were asked.
struct Yes {
    given: (Question, Target),
    asked_at: Instant,
}

/// What openctrl found for the step.
struct Found {
    target: Target,
    at: Instant,
    doing: String,
    risky: Option<Risky>,
}

/// What may run.
struct Allowed {
    approved: Approved,
    deed: Option<(Deed, SystemTime)>,
    /// The person was asked, or would have been if they wanted questions.
    asked: bool,
    /// What they were asked then, without the question mark.
    title: Option<String>,
}

impl Run<'_, '_> {
    /// Everything is looked up again after a yes and after a pause, because seconds went by.
    pub(super) fn attempt(&mut self, action: &Action, key: &Key) -> Result<Fate, Outcome> {
        let mut agreed = None;
        loop {
            if let Some(fate) = self.tries(action, key, &mut agreed)? {
                return Ok(fate);
            }
        }
    }

    /// Nothing if it has to begin anew. Then it is judged anew, too.
    fn tries(
        &mut self,
        action: &Action,
        key: &Key,
        agreed: &mut Option<Yes>,
    ) -> Result<Option<Fate>, Outcome> {
        if self.hold()? && self.is_corrected() {
            return Ok(Some(Fate::Corrected));
        }
        if let Some(fate) = self.waits_for_a_gap(action)? {
            return Ok(Some(fate));
        }
        if !self.is_still_expected()? {
            return Ok(Some(not(Trouble::Gone)));
        }
        let at = Instant::now();
        let target = match self.target_of(action)? {
            ControlFlow::Continue(target) => target,
            ControlFlow::Break(end) => return Ok(end),
        };
        let (verdict, found) = match self.judge(action, key, (target, at), agreed.is_some()) {
            ControlFlow::Continue(judged) => judged,
            ControlFlow::Break(end) => return Ok(end),
        };
        if self.picking.is_at_work && !self.is_for_a_decision(action, &verdict, &found) {
            return Ok(Some(Fate::HeldBack));
        }
        if let Some(fate) = self.is_for_another(action, &verdict, &found) {
            return Ok(Some(fate));
        }
        let (doing, risky) = (found.doing.clone(), found.risky);
        let was_asked = agreed.is_some();
        let allowed = match self.is_allowed(action, verdict, found, agreed)? {
            ControlFlow::Continue(allowed) => allowed,
            ControlFlow::Break(end) => return Ok(end),
        };
        if risky.is_some_and(|it| it.is_message)
            && allowed.asked
            && !was_asked
            && let Some(why) = self.goes_to_somebody_unseen(allowed.approved.target())
        {
            return Ok(Some(Fate::Look(why)));
        }
        let agreed = agreed.as_ref().map(|yes| &yes.given);
        self.runs(action, allowed, (doing, risky), agreed)
    }

    /// The control as it is at this moment.
    fn target_of(&mut self, action: &Action) -> Result<Part<Target>, Outcome> {
        let end = |fate| Ok(ControlFlow::Break(fate));
        let target = match self.worker.desktop.find(action, &self.shown.look) {
            Ok(target) => target,
            Err(Trouble::Paused) => return end(None),
            Err(Trouble::Locked) => {
                self.wait_while_locked();
                return end(None);
            }
            // Not even the names of the menus, if nobody may see what is in front.
            Err(Trouble::NotInMenu(_)) if self.shown.hidden.is_some() => {
                return end(Some(not(Trouble::Gone)));
            }
            Err(trouble) => return end(self.not_begun(action, trouble)?),
        };
        let expected = self.expected.as_ref();
        if expected.is_some_and(|expected| !expected.is(action, &target)) {
            return end(Some(not(Trouble::Gone)));
        }
        Ok(ControlFlow::Continue(target))
    }

    /// What the rules say to the step, if there is no reason to look at the screen before it.
    fn judge(
        &mut self,
        action: &Action,
        key: &Key,
        (target, at): (Target, Instant),
        was_asked: bool,
    ) -> Part<(Verdict, Found)> {
        let whose = Whose::of(&target);
        let mut unsure = self.memory.unsure.iter();
        if unsure.any(|(it, before)| it == key && !before.is_for_another(&whose)) {
            let why = self.hints().may_be_done.into();
            return ControlFlow::Break(Some(Fate::Not(Trouble::Unclear, why)));
        }
        let doing = words::doing(action, &target);
        let named = self.picking.named(doing.clone());
        let is_shown = self.types_a_sum || named == self.memory.progress.now();
        if !was_asked && !is_shown {
            self.begin(doing.clone());
        }
        if let Some(why) = self.has_to_look(action, &target) {
            return ControlFlow::Break(Some(Fate::Look(why)));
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
            return ControlFlow::Break(Some(Fate::Look(why)));
        }
        // The last moment to notice it before a question or an input.
        if self.worker.signal.check().is_err() {
            return ControlFlow::Break(None);
        }
        let found = Found {
            target,
            at,
            doing,
            risky,
        };
        ControlFlow::Continue((verdict, found))
    }

    /// Whether a step that a decision model picked may run. The usual verdict has to let it pass without a question and without the words of
    /// the person, and so has the one that is only for such steps.
    fn is_for_a_decision(&mut self, action: &Action, verdict: &Verdict, found: &Found) -> bool {
        let target = &found.target;
        matches!(verdict, Verdict::Go(_))
            && found.risky.is_none()
            && self.may_press_it(action, target, &self.shown.look)
            && self.is_harmless_by_now(action, target)
    }

    /// A shop may have shown a total while the decision model thought, and then "Next" pays. Looked at once more only for such a name.
    fn is_harmless_by_now(&mut self, action: &Action, target: &Target) -> bool {
        let control = target.control.as_ref();
        if !control.is_some_and(is_another_thing_in_a_form) {
            return true;
        }
        let now = self.worker.desktop.look_at_front(false);
        now.is_ok_and(|now| may_be_picked(action, target, &now))
    }

    /// What becomes of a step that is certainly meant for another room, person or file than this one. Nobody is asked about it, also
    /// if they want questions: they have said which one.
    fn is_for_another(
        &mut self,
        action: &Action,
        verdict: &Verdict,
        found: &Found,
    ) -> Option<Fate> {
        if matches!(verdict, Verdict::Never(_)) {
            return None;
        }
        let memory = &self.memory;
        let reach = Reach {
            action,
            target: &found.target,
            told: &memory.told,
            look: &memory.newest.look,
            is_risky: found.risky.is_some_and(|it| it.is_about_one),
        };
        let why = reach.elsewhere()?;
        let why = format!(
            "Left out, because {why}. If you mean this one, name it, and openctrl does it."
        );
        Some(self.leaves_out(why, &found.target, NOT_THIS_ONE.into()))
    }

    /// Turns what the rules say into a yes or a no. The person is asked only if the rules want to hear it from them.
    fn is_allowed(
        &mut self,
        action: &Action,
        verdict: Verdict,
        found: Found,
        agreed: &mut Option<Yes>,
    ) -> Result<Part<Allowed>, Outcome> {
        let end = |fate| Ok(ControlFlow::Break(Some(fate)));
        let question = match verdict {
            Verdict::Go(approved) => {
                let asked = agreed.is_some();
                let allowed = Allowed {
                    approved,
                    deed: None,
                    asked,
                    title: None,
                };
                return Ok(ControlFlow::Continue(allowed));
            }
            Verdict::Never(why) => return end(self.forbidden(why, &found.target)),
            Verdict::Ask(question) => question,
        };
        if let Some(yes) = agreed {
            let passed = found.at.saturating_duration_since(yes.asked_at);
            if !same_question(&yes.given, &question, &found.target, passed) {
                return end(not(Trouble::Failed(CHANGED.into())));
            }
        } else if self.have_refused(&question) {
            return end(Fate::Refused(REFUSED_BEFORE));
        } else if let Some(answer) = self.unasked(&question) {
            if let Some(fate) = self.stays_undone(answer, &question, &found.target) {
                return end(fate);
            }
        } else {
            let fate = self.asks(action, question, found, agreed)?;
            return Ok(ControlFlow::Break(fate));
        }
        Ok(ControlFlow::Continue(Allowed {
            deed: counted(&question),
            title: Some(answers::what(&question)),
            approved: question.person_said_yes(),
            asked: true,
        }))
    }

    /// A no holds until they say something new, also in YOLO mode. To want no more questions is not yet to want this.
    fn have_refused(&mut self, question: &Question) -> bool {
        let asks = !self.worker.person.wants_no_questions();
        let for_an_agent = self.is_for_an_agent();
        let answers = &mut self.memory.answers;
        answers.have_refused(question, for_an_agent, asks)
    }

    /// After a yes, everything is looked up once more. Without one, the step ends here.
    fn asks(
        &mut self,
        action: &Action,
        question: Question,
        found: Found,
        agreed: &mut Option<Yes>,
    ) -> Result<Option<Fate>, Outcome> {
        if self.limit.is_some_and(|it| self.is_late(it.question)) {
            return Ok(Some(Fate::Late));
        }
        let doing = found.doing;
        let again = self.memory.ran.contains(&doing);
        if again {
            self.begin(format!("{doing} again"));
        }
        let (person, signal) = (&mut self.worker.person, self.worker.signal);
        match person.allows(&question, again, signal) {
            Consent::Yes => {}
            Consent::No => return Ok(Some(self.refuses(&question, No::Said))),
            Consent::NoAnswer => return Ok(Some(self.refuses(&question, No::NoAnswer))),
            Consent::Instead => {
                // What they said is no yes, not even if it names this step. So the rules ask again.
                if found.risky.is_some() && can_commit(action) {
                    self.memory.risky.push(doing);
                }
                self.is_corrected();
                return Ok(Some(Fate::Corrected));
            }
        }
        // The app comes back to the front, because the question had the focus.
        self.settle()?;
        self.waited = true;
        self.away.until = Some(Instant::now());
        if !self.sees_the_same(action, &found.target)? {
            return Ok(Some(not(Trouble::Failed(CHANGED.into()))));
        }
        *agreed = Some(Yes {
            given: (question, found.target),
            asked_at: found.at,
        });
        Ok(None)
    }

    /// That is no end. The AI goes on with the rest, and the person hears at the end what is missing.
    fn refuses(&mut self, question: &Question, no: No) -> Fate {
        let for_an_agent = self.is_for_an_agent();
        self.memory.answers.refuse(question, no, for_an_agent);
        if no == No::Said {
            self.memory.record.correct();
        }
        Fate::Refused(match no {
            No::Said => REFUSED,
            No::NoAnswer => NOT_ANSWERED,
        })
    }

    /// Hands it to the desktop. Nothing if it was not done and begins anew, because the person had gone to another window.
    fn runs(
        &mut self,
        action: &Action,
        allowed: Allowed,
        (doing, risky): (String, Option<Risky>),
        agreed: Option<&(Question, Target)>,
    ) -> Result<Option<Fate>, Outcome> {
        let Allowed {
            approved,
            deed,
            asked,
            title,
        } = allowed;
        let whose = Whose::of(approved.target());
        let memory = &self.memory;
        let deletes = memory.told.agreed_to_delete.clone();
        let answers = memory.answers.clone();
        let before = (memory.risky.len(), memory.record.clone(), deletes, answers);
        // Whatever comes of it, from now on every risky step needs a yes of its own.
        if risky.is_some() && can_commit(action) {
            self.memory.risky.push(doing.clone());
        }
        self.remember_the_yes(action, agreed);
        let question = agreed.map(|(question, _)| question);
        if !action.only_looks() {
            let memory = &mut self.memory;
            let title = title.as_deref();
            memory.answers.goes_on(question, title, &memory.told);
        }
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
        // A yes counts from now on, so a saved task needs none of its own.
        memory
            .record
            .begin(action, approved.target(), look, asked, foreign);
        let places = page::painted(action, approved.target(), &memory.newest.look);
        self.memory.touched.extend(places);
        self.reply.ran = true;
        self.reply.risky = risky.is_some();
        let begun = Begun {
            painted: self.painted_by(action, approved.target(), asked),
            to: approved.target().clone(),
            doing,
            risky,
            deed,
        };
        self.picking.hears_of_a_press(action, &self.shown.look);
        let result = self.worker.desktop.act(approved, self.worker.signal);
        self.remember_what_ran(action, begun, &result);
        Ok(Some(match result {
            Ok(text) => Fate::Ran(text),
            Err(Trouble::Paused | Trouble::Locked) => Fate::Interrupted,
            Err(Trouble::Unclear) => Fate::Unclear(whose),
            // The app may still do it when it comes back.
            Err(Trouble::NoAnswer) if risky.is_some() || !harmless => Fate::Unclear(whose),
            Err(Trouble::Slow) => {
                self.memory.answers.is_not_done(question);
                failed(Trouble::Slow)?
            }
            Err(trouble @ (Trouble::LostFocus(_) | Trouble::Held)) => {
                self.memory.answers = before.3;
                if let Some(question) = question {
                    self.memory.answers.is_not_done(Some(question));
                }
                let Some(fate) = self.not_begun(action, trouble)? else {
                    // And nothing is remembered of it.
                    self.memory.risky.truncate(before.0);
                    self.memory.record = before.1;
                    self.memory.told.agreed_to_delete = before.2;
                    return Ok(None);
                };
                in_part(fate)
            }
            Err(trouble) => in_part(failed(trouble)?),
        }))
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

    /// What the rules say. If they let a risky step pass only because the request names it, the request is the yes to it. That
    /// counts only for the first risky step. Before a later one, what the request names may have happened already, perhaps with
    /// another button, so then they judge as if nobody had said anything.
    ///
    /// A step of a saved task that needed a yes before needs one every time, whatever the request names.
    ///
    /// Also gives back whether the step is risky.
    fn verdict(&self, action: &Action, target: &Target) -> (Verdict, Option<Risky>) {
        let asked = self.expected.as_ref().is_some_and(|e| e.asked);
        let asks = !self.worker.person.wants_no_questions();
        let answers = &self.memory.answers;
        // What only safe mode asks about is a step like any other in YOLO mode. But a no to it still holds.
        let is_usual = |question: &Question| {
            !asks && !asked && question.is_only_for_safe_mode() && !answers.leave_out(question)
        };
        let judge = |told: &Told| match (self.worker.judge)(action, target, told) {
            Verdict::Ask(question) if is_usual(&question) => {
                Verdict::Go(question.person_said_yes())
            }
            verdict => verdict,
        };
        let verdict = judge(&self.memory.told);
        if !matches!(verdict, Verdict::Go(_)) {
            let risky = Risky::of(&verdict);
            return (verdict, Some(risky));
        }
        if !can_commit(action) && !asked {
            return (verdict, None);
        }
        let told = &self.memory.told;
        let nobody_said = match asked {
            true => Told {
                read_foreign_text: true,
                ..Told::default()
            },
            false => told.without_the_order(),
        };
        let stricter = judge(&nobody_said);
        let risky = Some(Risky::of(&stricter));
        // In safe mode an order is what the question is about, and not the answer to it.
        let is_asked = |question: &Question| {
            question.settled(asks, told).is_none() || answers.leave_out(question)
        };
        match stricter {
            Verdict::Go(_) if asked => (Verdict::Never(NO_QUESTION.into()), risky),
            Verdict::Go(_) => (verdict, None),
            stricter if asked || !self.memory.risky.is_empty() => (stricter, risky),
            Verdict::Ask(question) if is_asked(&question) => (Verdict::Ask(question), risky),
            _ => (verdict, risky),
        }
    }
}
