//! What the AI asks and says, and whether that was the end of the task.

use super::super::drafts::{is_only_to_hear, is_text};
use super::*;
use crate::safety::{Slides, Wanted};

impl Run<'_, '_> {
    /// The answer is new for the AI, so the reply ends here. It is no word of the request: the AI must not be able to ask for a
    /// yes in its own words.
    pub(super) fn ask_person(&mut self, question: &str, choices: &[String]) -> Result<(), Outcome> {
        self.memory.record.spoil();
        let is_for_an_agent = self.memory.told.words.is_none();
        let wanted = self.is_asked_about(question);
        // A presentation is made without a question in every mode, because it sends, pays and deletes nothing.
        let wants_none = self.worker.person.wants_no_questions() || wanted == Wanted::Slides;
        // In a task, the words of the person tell whether that is up to the AI.
        let is_for_the_agent = is_for_an_agent && questions::asks_for_the_looks(question);
        if wants_none && (is_for_the_agent || !self.is_for_them(question, choices, wanted)) {
            let is_to_come = is_for_an_agent || self.memory.drafts.has_typed_nothing();
            let why = match wanted == Wanted::Slides && is_to_come {
                true => no_questions::NOT_ABOUT_SLIDES,
                false => self.hints().not_shown,
            };
            self.note(why.into());
            return Ok(());
        }
        if !self.memory.unanswered.is_empty() {
            return self.ask_no_more(question);
        }
        let masker = &self.memory.masker;
        let for_the_person = |text: &str| masker.for_the_person(&plain(text));
        let question = for_the_person(question);
        let choices: Vec<_> = choices.iter().map(|it| for_the_person(it)).collect();
        // It belongs to the question, and whoever has seen it there does not need it at the end.
        let about = std::mem::take(&mut self.reply.said).join("\n");
        let about = masker.for_the_person(&about);
        let place = self.memory.place();
        let person = &mut self.worker.person;
        let answer = person.answers(&question, &about, &choices, self.worker.signal);
        // The question is over, and whatever is said from now on is no answer to it.
        self.show();
        self.settle()?;
        match answer {
            Some(answer) => {
                self.memory.told.gave.push(Gave {
                    place,
                    words: answer.words.clone(),
                    is_answer: true,
                });
                let masker = &mut self.memory.masker;
                let known = masker.person_answered(&question, &answer.words);
                // What is private in one language is private in the other.
                let english = answer.english.as_deref();
                let english = english.filter(|_| known.as_str() == answer.words);
                let from = answer.translated_from.as_deref();
                let text = with_remarks(known.as_str(), english, from, answer.spoken);
                let text = format!("My answer to your question: {text}");
                self.reply.answers.push(Turn::Person(masker.mask(&text)));
                self.memory.learned = true;
                self.away.has_answered = true;
            }
            None => {
                self.memory.unanswered = question;
                self.note(NOT_ANSWERED.into());
            }
        }
        Ok(())
    }

    /// Whether a question gets through to somebody who wants none. Nobody has to know how a story goes on that they ordered, or how a
    /// presentation is to be. So while nothing of it is there, the words of the question do not count, unless it can only be about
    /// them.
    fn is_for_them(&mut self, question: &str, choices: &[String], wanted: Wanted) -> bool {
        let memory = &mut self.memory;
        let is_about_them = questions::is_about_them(question, memory.request(), wanted);
        let is_made_up = match wanted {
            Wanted::Story => true,
            Wanted::Slides => memory.shelf.ordered == Slides::Makes,
            Wanted::Text | Wanted::Nothing => false,
        };
        let is_held = is_made_up && !is_about_them && memory.drafts.holds_a_question_back();
        let is_about_slides = wanted == Wanted::Slides && is_about_them;
        !is_held && (is_about_slides || questions::needs_the_person(question, choices, wanted))
    }

    /// Whoever did not answer once is away or does not want to. The AI goes on with what is most likely, and if it only asks once
    /// more, the task ends with the question, which the person can still answer then.
    fn ask_no_more(&mut self, question: &str) -> Result<(), Outcome> {
        if self.memory.asks_again {
            let text = self.memory.masker.for_the_person(&plain(question));
            self.memory.must_be_read = true;
            self.memory.for_later = Some(self.memory.masker.in_plain_words(&text));
            return Err(Outcome::Said(text));
        }
        self.memory.asks_again = true;
        self.note(format!("Your question was not shown. {NOT_ANSWERED}"));
        Ok(())
    }

    pub(super) fn broke_off(&mut self) {
        let steps = std::mem::take(&mut self.reply.steps);
        if !steps.is_empty() {
            self.note(BROKE_OFF.into());
        }
        self.memory.broke_off_after(steps);
        self.memory.shelf.broke_off = true;
        if self.reply.ran {
            self.memory.said.append(&mut self.reply.said);
        }
    }

    /// Decides whether a reply that has ended was the end of the task.
    pub(super) fn weigh(&mut self, reply: Reply) -> Result<(), Outcome> {
        let mut heard = std::mem::take(&mut self.reply);
        self.picking.has_heard(&heard);
        let memory = &mut self.memory;
        memory.broken.clear();
        memory.shelf.broke_off = false;
        memory.useless = 0;
        if !reply.text.is_empty() {
            memory.talk.push(Turn::Ai(memory.masker.mask(&reply.text)));
        }
        let had_answers = !heard.answers.is_empty();
        memory.talk.extend(heard.answers);
        if let Some((until, time)) = heard.watches {
            memory.remember(heard.said);
            return self.watch(&until, time);
        }
        if let Some(time) = heard.listens {
            memory.remember(heard.said);
            return self.listen(time);
        }
        // Whoever only wanted to know something gets the answer in a reply of its own, after a look.
        let is_comment = heard.ran && heard.ends_with_answer && heard.done.is_none();
        if is_comment {
            let comment = heard.said.pop();
            if let Some(comment) = comment.filter(|_| memory.wants_a_text()) {
                memory.drafts.keeps(&comment);
            }
            memory.remember(heard.said);
            self.note(ONLY_A_COMMENT.into());
            return Ok(());
        }
        if heard.done.is_some() && heard.passed_over {
            memory.remember(heard.said);
            self.note(PASSED_OVER.into());
            return Ok(());
        }
        if heard.done.is_none() && !heard.ends_with_answer {
            memory.set_aside(heard.said);
            if memory.notes.is_empty() && !had_answers {
                self.note("Your reply had no steps.".into());
            }
            return Ok(());
        }
        if self.hear_added() {
            if !heard.said.is_empty() {
                self.note(NOT_SEEN.into());
            }
            return Ok(());
        }
        let announces = heard.said.last().is_some_and(|said| words::announces(said));
        if heard.done.is_none() && announces && !self.memory.announced {
            self.memory.announced = true;
            self.note(ONLY_ANNOUNCED.into());
            return Ok(());
        }
        if let Some(why) = self.is_no_end(heard.done.as_deref(), &mut heard.said) {
            self.memory.set_aside(heard.said);
            self.note(why);
            return Ok(());
        }
        // It may have answered only what the person asked in between.
        let added_between = std::mem::take(&mut self.memory.added_between);
        if heard.done.is_none() && added_between {
            self.memory.remember(heard.said);
            self.note(ANSWERED_BETWEEN.into());
            return Ok(());
        }
        self.about = heard.about;
        self.finish(heard.said, heard.done, heard.only_closes)
    }

    /// What the AI hears if its answer only holds or offers what the person wanted done.
    fn is_no_end(&mut self, done: Option<&str>, said: &mut Vec<String>) -> Option<String> {
        let answer = done.or(said.last().map(String::as_str))?.to_owned();
        self.hears_an_outline(&answer);
        let wants_none = self.worker.person.wants_no_questions();
        let memory = &mut self.memory;
        let wanted = memory.wanted();
        let wants_none = wants_none || wanted == Wanted::Slides;
        // What the AI changes in a presentation of somebody else, it does in the app.
        let is_there = wanted == Wanted::Slides
            && memory.shelf.ordered != Slides::Makes
            && !memory.drafts.waits_for_more();
        let is_missing =
            wanted != Wanted::Nothing && !is_there && memory.drafts.is_missing(&answer);
        let request = memory.request();
        // Nobody has to know how a story goes on, or how a presentation is to be.
        let is_made_up = matches!(wanted, Wanted::Story | Wanted::Slides);
        let asks_about_it = is_missing && is_made_up && words::asks(&answer);
        let is_open = asks_about_it || questions::offers(&answer, request, wanted, is_missing);
        // A text in an answer is not in the app, whatever they think of questions. A few words can be one.
        let is_question = || match asks_about_it && wants_none {
            true => questions::is_about_them(&answer, request, wanted),
            false => !wants_none || questions::ends_with_a_question_for_them(&answer, wanted),
        };
        let can_end = memory.left_out.is_some() || is_question();
        let why = if is_missing
            && (is_text(&answer) || !can_end)
            && let Some(why) = memory.drafts.holds_back(&answer, is_open, wanted)
        {
            // That was the reason for doubt, and nobody needs two of them.
            memory.doubted = true;
            why.to_owned()
        } else {
            let gives_up = is_missing && memory.drafts.has_given_up();
            if memory.wished || gives_up || !wants_none || !is_open {
                return None;
            }
            memory.wished = true;
            format!("{} {}", self.hints().not_shown, no_questions::ONLY_ASKED)
        };
        if done.is_none() {
            said.pop();
        }
        Some(why)
    }

    /// Nobody hears "done" while there is a reason for doubt that the AI has not looked at.
    pub(super) fn finish(
        &mut self,
        mut said: Vec<String>,
        mut done: Option<String>,
        only_closes: bool,
    ) -> Result<(), Outcome> {
        // Whoever has looked is believed. So this is only for the AI, and only once for each step.
        if let Some(why) = self.memory.unfinished.take() {
            self.memory.remember(said);
            self.note(format!("{why} {NOT_DONE}"));
            return Ok(());
        }
        self.shows_what_is_there()?;
        if self.forgets_to_send() {
            self.memory.remember(said);
            return Ok(());
        }
        let has_said =
            !said.is_empty() || !self.memory.said.is_empty() || self.memory.drafts.has_kept_one();
        let doubt = self.doubt(done.is_some() && !has_said);
        let memory = &mut self.memory;
        if let Some((why, _)) = doubt
            && !memory.doubted
        {
            memory.doubted = true;
            // It says again what it said last. What it found out on the way stays.
            if done.is_none() {
                said.pop();
            }
            memory.remember(said);
            let what_now = match memory.last {
                Last::Repainted => SAY_AGAIN,
                _ => NOT_DONE,
            };
            self.note(format!("{why} {what_now}"));
            return Ok(());
        }
        let is_done = done.is_some();
        if self.claims_too_much(&mut said, &mut done) {
            return Ok(());
        }
        let memory = &mut self.memory;
        let ends = done.as_ref().or(said.last()).cloned().unwrap_or_default();
        if let Some(text) = memory.drafts.take(&ends) {
            if is_only_to_hear(&ends) && done.take().is_none() {
                said.pop();
            }
            said.insert(0, text);
        }
        memory.remember(said);
        let not_shown = memory.shelf.not_shown.take();
        let not_shown = not_shown.into_iter().chain(memory.shelf.stays_closed());
        // Whoever wanted something drawn has it.
        let is_drawn = memory.last == Last::Nothing && self.stands != Stands::Nothing;
        let has_changed = is_drawn || matches!(memory.last, Last::Changed | Last::Repainted);
        let is_done = is_done && has_changed;
        // An AI that only insists does not count as sure.
        memory
            .record
            .end(is_done && doubt.is_none() && !memory.doubted);
        let notice = doubt.and_then(|(_, notice)| Some(notice?.to_owned()));
        let notices = notice.into_iter().chain(memory.left_out.take());
        let notices: Vec<_> = notices.chain(not_shown).collect();
        let asks = done.as_deref().is_some_and(words::asks);
        memory.must_be_read = asks || !notices.is_empty() || !memory.said.is_empty();
        let said = std::mem::take(&mut memory.said);
        let done = done.filter(|_| said.is_empty() || !only_closes);
        let ends: Vec<_> = done.into_iter().chain(notices).collect();
        let all = [&said[..], &ends].concat().join("\n");
        memory.for_later = Some(memory.masker.in_plain_words(&all));
        // What they went on from would look like the answer to what they said last.
        let new = said.iter().filter(|it| !memory.known.contains(it));
        let new: Vec<_> = new.chain(&ends).map(String::as_str).collect();
        let text = match new.is_empty() {
            true => all,
            false => new.join("\n"),
        };
        let text = memory.masker.for_the_person(&text);
        Err(match is_done {
            true => Outcome::Done(text),
            false => Outcome::Said(text),
        })
    }

    /// Why the task may not be finished: for the AI, and for the person if the AI insists.
    pub(super) fn doubt(&self, only_done: bool) -> Option<(&'static str, Option<&'static str>)> {
        let window = |seen: &Seen| seen.look.window.clone();
        let new_dialog = window(&self.memory.newest)
            .filter(|new| new.dialog && window(&self.shown).is_none_or(|old| old.id != new.id))
            .filter(|new| !self.is_dialog_ordered(new));
        let asks = |seen: &Seen| matches!(seen.hidden, Some(Hidden::Asks(_)));
        let (why, notice) = match self.memory.last {
            Last::Changed if asks(&self.memory.newest) && !asks(&self.shown) => (
                "After the last step the system asked something.",
                "The system asks something that only you can answer.",
            ),
            Last::Nothing if self.stands != Stands::Nothing => return None,
            Last::Nothing if only_done && self.memory.left_out.is_none() => (
                "Nothing has been done in this task yet.",
                "openctrl changed nothing.",
            ),
            // The AI has to look once. The person sees for themselves that something is different.
            Last::Repainted => return Some((ONLY_IN_THE_PICTURE, None)),
            Last::Unchanged => (
                "The last step changed nothing on the screen.",
                "openctrl saw no change on the screen after the last step.",
            ),
            Last::Unseen => (
                "Nobody could see what came of the last step.",
                "openctrl could not see what came of the last step.",
            ),
            Last::Failed => ("The last step did not work.", "The last step did not work."),
            Last::Changed if new_dialog.is_some() => (
                "After the last step a dialog opened that you have not seen.",
                "A dialog is open.",
            ),
            _ => return None,
        };
        Some((why, Some(notice)))
    }
}

const NOT_ANSWERED: &str = "The person did not answer, so ask nothing more in this task. Do what is most likely meant, and say at \
    the end what you took for granted. If a wrong guess would reach somebody else or cost money, leave that step out and end with \
    your question.";
const NOT_DONE: &str = "So this is not finished yet. Look at the screen as it is now and do what is missing. If nothing is \
    missing, say again that it is done.";
const ONLY_IN_THE_PICTURE: &str =
    "What came of the last step shows only in the picture, so look at it.";
const SAY_AGAIN: &str =
    "If something is missing, do that. If nothing is missing, say again that it is done.";
const ONLY_A_COMMENT: &str = "You told the person something after a step, but not that the task is done. They did not see it. Do \
    what is missing. If nothing is missing, answer with done, or with the answer alone if they wanted to know something.";
const ANSWERED_BETWEEN: &str = "The person gets your answer. They added that while you were doing something else for them. If \
    anything of what they asked for before is still missing, do it now. If nothing is missing, answer with done.";
const ONLY_ANNOUNCED: &str = "You only said what comes next, and nothing was done. The person did not see it. Do it now with \
    steps. If that was your answer, give it again.";
const PASSED_OVER: &str = "A step of your last reply was passed over, because the reply before had begun with the same one. Look \
    whether it is missing now, and do it if it is. If nothing is missing, say again that it is done.";
const NOT_SEEN: &str = "The person has not seen your answer, because they added something at the same moment. Answer all of it \
    anew.";
const BROKE_OFF: &str = "Your reply broke off here. The steps above have run. Send only what is left. If your next reply \
    begins with the same steps again, they are passed over.";
