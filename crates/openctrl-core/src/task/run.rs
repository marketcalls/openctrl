//! From turn to turn: look, ask the AI and let its steps run while they arrive.

mod ending;
mod looking;
mod picking;

use self::picking::{FirstOf, Picking};
use super::alive::When;
use super::back::Away;
use super::earlier;
use super::memory::{Key, Last, Rest};
use super::no_questions;
use super::page::{self, CONTROLS, Hidden, Seen};
use super::picture;
use super::plain::plain;
use super::questions;
use super::rounds::ANOTHER_WAY;
use super::sketching::Stands;
use super::step::Page;
use super::visit::Limit;
use super::words;
use super::{Budget, Outcome, Report, SoFar, Worker};
use crate::Wish;
use crate::action::{Action, Dial};
use crate::ai::{AiTrouble, Reply, Request, Step, Turn, Until, Usage};
use crate::indian::language;
use crate::learned::Expected;
use crate::leftover::only_names_a_step;
use crate::local;
use crate::privacy::{Masked, MaskedPicture};
use crate::safety::{
    Gave, Told, Verdict, Wanted, asks_for_the_system, orders_to_pay, orders_to_pay_again, place_of,
};
use crate::scene::{self, Scene, State};
use crate::screen::{
    Control, ControlId, Desktop, Look, Place, Running, Settled, Target, Trouble, Window, WindowId,
    Word,
};
use crate::slides::Kept;
use crate::spoken::joined;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

/// There is no highest number of turns, because a long job is not wrong. What ends a task by itself is that it gets nowhere: so many
/// turns in a row led only to where it was before. One in which nothing changed at all counts twice. After half of them, the AI hears
/// that it needs another way.
const LOST: u32 = 12;
/// So many replies in a row may be of no use.
const USELESS: u32 = 3;
const ENDLESS: &str = "You thought for so long without sending a step that your reply was ended. Think less, and send the next step \
    now.";

/// After every step, at most 4 seconds. In parts, so that Stop is noticed in between.
pub(super) const SETTLE: Duration = Duration::from_millis(500);
const SETTLES: u32 = 8;

pub(super) struct Run<'w, 'a> {
    pub(super) worker: &'w mut Worker<'a>,
    pub(super) memory: Rest,
    /// For this task until now, and by this connection until now, also for other tasks.
    paid_before: Usage,
    used_before: Usage,
    /// What the AI was shown. Its numbers count until the next turn.
    pub(super) shown: Seen,
    /// The picture that came with it.
    pub(super) picture: Option<MaskedPicture>,
    /// What the computer recognized in it, or in a newer one. It holds what is private, too, and is only for the rules.
    pub(super) words: Vec<Vec<Word>>,
    pub(super) reply: Heard,
    about: Option<Place>,
    pub(super) began: Instant,
    /// What the next step has to reach, if a saved task does it.
    pub(super) expected: Option<Expected>,
    /// openctrl waited for the person or asked them something since the last look of a saved task.
    pub(super) waited: bool,
    /// The window whose page did not tell its address in time.
    gave_up_on: Option<WindowId>,
    /// Only a coding agent has one.
    pub(super) limit: Option<Limit>,
    pub(super) stands: Stands,
    /// The keys come one after the other, and the bar shows all of them as one step.
    pub(super) types_a_sum: bool,
    pub(super) away: Away,
    pub(super) picking: Picking,
}

/// What came so far of the reply that is just arriving.
#[derive(Default)]
pub(super) struct Heard {
    /// Those that ran, and those that were passed over because they had run before.
    pub(super) steps: Vec<Key>,
    /// Something was done in this reply.
    pub(super) ran: bool,
    /// The last step that ran was one that needs a yes.
    pub(super) risky: bool,
    /// The names that this reply wrote into To, Cc or Bcc. The AI has not seen yet what the app made of them.
    pub(super) recipients: Vec<String>,
    /// The fields that this reply has written into, as long as the same thing is open.
    pub(super) wrote: Vec<Key>,
    /// This reply opened a chat or something like that, and nobody knows whether it is there.
    pub(super) may_be_elsewhere: bool,
    /// A step was left out, because it looked like one from the reply before.
    pub(super) passed_over: bool,
    said: Vec<String>,
    /// What the last answer is about.
    about: Option<Place>,
    /// From the person, to questions of the AI.
    pub(super) answers: Vec<Turn>,
    /// Nothing came after the last answer of the AI.
    ends_with_answer: bool,
    done: Option<String>,
    /// The last words only say that the answer right before them was given.
    only_closes: bool,
    /// It asked for more of a text, and whatever else it sends knows nothing of that.
    reads_on: bool,
    /// Only after the reply, because no connection stays open that long.
    watches: Option<(Until, Duration)>,
    /// The same.
    listens: Option<Duration>,
    /// Whatever else arrives does not count.
    closed: bool,
    pub(super) end: Option<Outcome>,
}

pub(super) const CONTINUE: ControlFlow<()> = ControlFlow::Continue(());
pub(super) const BREAK: ControlFlow<()> = ControlFlow::Break(());

/// So long openctrl waits in all for the answer to one request, because often nobody is there who could say "go on". Then only the
/// person knows whether it is worth it.
const PATIENCE: Duration = Duration::from_mins(10);
/// Of that, so long for tries that reached the service. Each of them can cost money, also if nothing comes back.
const PATIENCE_PAID: Duration = Duration::from_mins(4);
/// The longest pause without internet. Such a try costs nothing, and the line can be back at any moment.
const PAUSE_OFFLINE: u64 = 16;
/// The same while the service itself is in trouble. Whoever asks too often only makes that worse.
const PAUSE: u64 = 60;
/// How often to ask again whether the computer is locked.
const STILL_LOCKED: Duration = Duration::from_secs(1);

/// The pauses between the tries of one request.
#[derive(Default)]
pub(super) struct Waits {
    offline: Tries,
    /// Somebody can be reached, but there is no answer.
    online: Tries,
}

#[derive(Default)]
struct Tries {
    count: u32,
    so_far: Duration,
    /// Of that, what the tries themselves needed.
    asking: Duration,
}

impl Waits {
    /// Each one is longer than the one before, and never shorter than the service asks. Nothing if it would take too long.
    /// `took` is what the last try needed. The first one does not count, so that a service that says nothing gets another.
    pub(super) fn next(&mut self, trouble: &AiTrouble, took: Duration) -> Option<Duration> {
        let (tries, longest) = match trouble {
            AiTrouble::NoInternet => (&mut self.offline, PAUSE_OFFLINE),
            _ => (&mut self.online, PAUSE),
        };
        let longer = Duration::from_secs((1 << tries.count.min(6)).min(longest));
        let pause = trouble.waits()?.max(longer);
        if tries.count > 0 {
            tries.so_far += took;
            tries.asking += took;
        }
        tries.count += 1;
        tries.so_far += pause;
        (tries.so_far <= PATIENCE && tries.asking < PATIENCE_PAID).then_some(pause)
    }
}

/// Whether the person can let it go on after that.
fn goes_on(outcome: &Outcome) -> bool {
    matches!(outcome, Outcome::TooExpensive | Outcome::AiFailed(_))
}

pub(super) fn is_about_windows(action: &Action) -> bool {
    matches!(
        action,
        Action::OpenApp(_)
            | Action::CloseApp(_)
            | Action::OpenUrl(_)
            | Action::OpenFolder(_)
            | Action::FocusWindow(_)
            | Action::Arrange(..)
            | Action::Menu(_)
            | Action::Adjust(Dial::OpenScreenshot)
    )
}

/// "Now also write a poem below it", but not "make it longer"
fn orders_another_text(added: &Wish) -> bool {
    let told = Told {
        words: Some(added.words.clone()),
        english: added.english.clone(),
        ..Told::default()
    };
    told.wanted() != Wanted::Nothing && !told.is_about_an_earlier_text()
}

/// By the AI and by the decision model, as far as it is known.
fn used(worker: &Worker) -> Usage {
    let decisions = worker.decisions.as_ref().map(|it| it.used());
    worker.ai.used() + decisions.unwrap_or_default()
}

/// For the AI. The rules tell it what each of them is for.
fn with_remarks(
    words: &str,
    english: Option<&str>,
    translated_from: Option<&str>,
    spoken: bool,
) -> String {
    let english = english.map(|it| format!("\n(In English: {it})"));
    let translated = translated_from.map(|language| {
        format!(
            "\n(This is only a translation from {language}, because my own words got lost. Write texts for others in that \
             language, and ask me which one it is if you do not know.)"
        )
    });
    let aloud = if spoken { "\n(I said this aloud.)" } else { "" };
    let language = translated_from.map_or_else(|| language::remark(words), |_| None);
    let [english, translated, language] =
        [english, translated, language].map(Option::unwrap_or_default);
    format!("{words}{english}{translated}{language}{aloud}")
}

/// The next command would happen in the wrong place if this one did not work, and only the AI can tell.
fn what_waits(next: &[String]) -> Option<String> {
    let quoted: Vec<_> = next.iter().map(|it| format!("\"{}\"", it.trim())).collect();
    (!quoted.is_empty()).then(|| {
        format!(
            "\n(I have already said what comes after this: {}. openctrl does that itself as soon as you say done, so do nothing of \
             it. If you do not find what I mean or cannot do it, end with say instead of done.)",
            quoted.join(", then ")
        )
    })
}

impl<'w, 'a> Run<'w, 'a> {
    pub(super) fn new(worker: &'w mut Worker<'a>, mut memory: Rest) -> Run<'w, 'a> {
        // Something was done for the order, and its notes are for the AI.
        let has_begun = memory.turns > 0 || !memory.notes.is_empty();
        if memory.talk.is_empty()
            && let Some(words) = &memory.told.words
        {
            let told = &memory.told;
            let (english, from) = (told.english.as_deref(), told.translated_from.as_deref());
            let mut words = with_remarks(words, english, from, told.spoken);
            words.extend(what_waits(&memory.next));
            let words = earlier::with(&memory.earlier, words);
            let words = memory.masker.mask(&words);
            memory.talk.push(Turn::Person(words));
            let shown = earlier::from_the_screen(&memory.earlier, &mut memory.masker);
            memory.notes.extend(shown);
        }
        // The person wants it to go on.
        memory.idle = 0;
        memory.useless = 0;
        memory.rounds.brings_news(memory.turns);
        let (paid_before, used_before) = (memory.usage, used(worker));
        let picking = Picking::new(worker, has_begun);
        let has_words = matches!(memory.talk.last(), Some(Turn::Person(_)));
        Run {
            paid_before,
            used_before,
            worker,
            memory,
            shown: Seen::default(),
            picture: None,
            words: Vec::new(),
            reply: Heard::default(),
            about: None,
            began: Instant::now(),
            expected: None,
            waited: false,
            gave_up_on: None,
            limit: None,
            stands: Stands::default(),
            types_a_sum: false,
            away: Away::after_words(has_words),
            picking,
        }
    }

    /// Counted anew each time, because the provider tells the last numbers of a reply only after it.
    fn count(&mut self) {
        self.memory.usage = self.paid_before + used(self.worker).since(self.used_before);
    }

    pub(super) fn work(mut self) -> Report {
        let outcome = if self.memory.talk.is_empty() {
            Outcome::Stuck(Trouble::Failed("Nobody said what to do.".into()))
        } else {
            self.show();
            loop {
                match self.turn() {
                    Ok(()) => {}
                    // Whatever else was the reason, the person hears that Stop worked.
                    Err(_) if self.worker.signal.check() == Err(Trouble::Stopped) => {
                        self.sketch_leaves();
                        break Outcome::Stopped;
                    }
                    // They saw it going wrong and said what to do. It gets stuck only without them.
                    Err(Outcome::Stuck(_)) if self.hear_added() => {}
                    Err(outcome) => {
                        if goes_on(&outcome) {
                            self.hear_added(); // it goes on from here, and then nobody else knows them
                        }
                        break outcome;
                    }
                }
            }
        };
        if self.memory.masker.hid_something() {
            self.memory.record.spoil();
        }
        let (outcome, where_it_is) = self.with_what_it_wrote(outcome);
        self.count();
        self.memory.bring_back_the_draft();
        let goes_on = goes_on(&outcome);
        let said = match outcome {
            Outcome::Stopped => Vec::new(),
            _ => self.memory.said.clone(),
        };
        let found_out: Vec<_> = said.into_iter().chain(where_it_is).collect();
        let found_out = Some(found_out.join("\n")).filter(|text| !text.is_empty());
        let was = self.memory.what_was_there();
        let tried = match outcome {
            Outcome::Stuck(_) => std::mem::take(&mut self.memory.tried),
            _ => Vec::new(),
        };
        let masker = &self.memory.masker;
        let for_later = match outcome {
            Outcome::Done(_) | Outcome::Said(_) => self.memory.for_later.clone(),
            _ => found_out.as_deref().map(|text| masker.in_plain_words(text)),
        };
        let found_out = found_out.map(|text| masker.for_the_person(&text));
        Report {
            read_in: self.memory.told.read_in.clone(),
            painted: self.memory.painted.clone(),
            ended_in: self.memory.ended_in.clone(),
            about: self.about.filter(|_| matches!(outcome, Outcome::Said(_))),
            so_far: SoFar {
                did: self.memory.did(),
                for_good: self.memory.for_good.clone(),
                was,
                found_out,
                tried,
            },
            outcome,
            for_later,
            must_be_read: self.memory.must_be_read,
            turns: self.memory.turns,
            decided: self.picking.decided(self.worker),
            usage: self.memory.usage,
            record: self.memory.record.clone(),
            rest: goes_on.then_some(self.memory),
        }
    }

    /// An error is the end of the task, also a good one.
    fn turn(&mut self) -> Result<(), Outcome> {
        let mut seen = self.look_at_its_window()?;
        self.hear_added();
        self.check_progress(&seen)?;
        let notes = self.memory.notes.len();
        let opened = self.tell_what_is_open(&seen);
        self.look_who_came_up(&seen, opened);
        let is_clear = self.memory.notes.len() == notes;
        if self.picks(&seen, is_clear)? {
            return Ok(());
        }
        self.tell(&seen);
        if self.picture.is_none() {
            seen.look.picture = None;
        }
        self.shown = seen.clone();
        self.memory.see(seen);
        self.memory.unfinished = None; // now it sees that itself
        if self.shown.hidden.is_none() {
            self.memory.pages.extend(Page::of(&self.shown.look));
        }
        self.ask()
    }

    /// What openctrl opened while they were still speaking is the first step of the task, and nobody is to do it again. Whether
    /// there is such a thing.
    fn tell_what_is_open(&mut self, seen: &Seen) -> bool {
        let opened = std::mem::take(&mut self.memory.opened);
        let mut names = Vec::new();
        for action in &opened {
            names.push(match action {
                Action::OpenApp(name) => format!("\"{}\"", name.replace('"', "")),
                Action::OpenUrl(address) => address.as_str().to_owned(),
                _ => continue,
            });
            let record = &mut self.memory.record;
            match self.worker.desktop.find(action, &seen.look) {
                Ok(target) => record.begin(action, &target, &seen.look, false, false),
                Err(_) => record.spoil(),
            }
        }
        if !names.is_empty() {
            self.note(format!(
                "openctrl has already opened {} while they were still speaking. If the request begins with that, do not open it \
                 again and go on with what comes after it. If it is not in front yet, wait for it.",
                names.join(" and ")
            ));
        }
        !names.is_empty()
    }

    /// Whoever says "answer this" means what was in front when they began to speak, and windows come to the front by themselves.
    /// If openctrl has `opened` something for them since, they can also mean that.
    fn look_who_came_up(&mut self, seen: &Seen, opened: bool) {
        let told = &mut self.memory.told;
        let Some(before) = told.said_to.take() else {
            return;
        };
        let Some(now) = self.worker.desktop.in_front() else {
            return;
        };
        let look = &seen.look;
        let asks = look.window.as_ref().is_some_and(|window| window.dialog);
        // Its next window often comes from a click of their own.
        if now.pid == before.pid && (now.window == before.window || !asks) {
            return;
        }
        let mut theirs = look.others.iter().filter(|it| it.app.pid == before.pid);
        let window = theirs.next();
        let only = window.filter(|_| theirs.next().is_none());
        let place = only.and_then(|window| place_of(&window.app, Some(window)));
        told.began_in = Some(place.unwrap_or_default());
        if opened && window.is_none() {
            return;
        }
        let meant = match window {
            Some(window) => {
                let app = window.app.name.replace('"', "");
                // The list goes from the front to the back. A private one is missing in it, so this is not certain.
                let which = match window.minimized {
                    true => String::new(),
                    false => {
                        let title = page::quote(&window.title, page::NAME, &mut self.memory.masker);
                        format!(", most likely [window {}] {title}", window.id.0)
                    }
                };
                let means = if opened { "may mean" } else { "mean" };
                format!(
                    "With \u{201c}this\u{201d} and \u{201c}here\u{201d} they {means} the window of \"{app}\" that was in front \
                     before{which}."
                )
            }
            None => "What was in front before is not open any more, or it is private. If they speak of \u{201c}this\u{201d} or \
                     \u{201c}here\u{201d}, end with done, tell them so, and do nothing in the window that came up."
                .into(),
        };
        self.note(match opened {
            true => meant,
            false => format!("The window in front came up while they spoke. {meant}"),
        });
    }

    /// Stops the task when it stands still or goes round in circles, and only after the AI has heard that it needs another way.
    fn check_progress(&mut self, seen: &Seen) -> Result<(), Outcome> {
        let is_theirs = self.is_theirs(seen);
        let memory = &mut self.memory;
        let before = memory.before.replace(seen.clone());
        let painted = std::mem::take(&mut memory.touched);
        memory.rounds.sees(seen, When::BeforeTheAiThinks);
        let is_same = |before: &Seen| memory.rounds.same(before, seen, &painted);
        let changed = before.as_ref().is_none_or(|before| !is_same(before));
        let late = match memory.last {
            Last::Unchanged | Last::Repainted => !is_same(&memory.newest),
            Last::Unseen => changed && seen.hidden.is_none() && !is_theirs,
            _ => false,
        };
        if late {
            memory.last = Last::Changed;
            memory.is_another_screen();
        }
        let learned = std::mem::take(&mut memory.learned);
        // A photo that was turned, or a move of the other side.
        let repainted = before.is_some_and(|before| seen.is_repainted(&before));
        memory.idle = match changed || learned || repainted {
            true => 0,
            false => memory.idle + 1,
        };
        if learned || repainted || late || (changed && !memory.rounds.knows(seen)) {
            memory.rounds.brings_news(memory.turns);
        }
        let round = memory.rounds.without_news(memory.turns);
        if memory.idle == 0 && round == 0 {
            memory.tried.clear();
        }
        let lost = round.max(2 * memory.idle);
        let in_a_circle = std::mem::take(&mut memory.rounds.in_a_circle) || lost >= LOST / 2;
        let stumbled = memory.last == Last::Failed
            || memory.idle > 0
            || memory.useless > 0
            || memory.doubted
            || in_a_circle;
        memory.troubles += u32::from(stumbled);
        let why = match memory.idle > 0 {
            true => "Nothing changed on the screen any more.",
            false => "I kept coming back to the same place.",
        };
        if lost >= LOST {
            let why = || Trouble::Failed(why.into());
            return Err(Outcome::Stuck(seen.in_the_way().unwrap_or_else(why)));
        }
        if lost == LOST / 2 {
            self.note(ANOTHER_WAY.into());
        }
        Ok(())
    }

    /// Words that the person added are words of the request from now on, also for the safety rules.
    pub(super) fn hear_added(&mut self) -> bool {
        let added = self.take_added();
        let heard = !added.is_empty();
        self.memory.talk.extend(added);
        heard
    }

    /// For the talk with the AI.
    pub(super) fn take_added(&mut self) -> Vec<Turn> {
        let added = self.worker.person.added();
        let place = self.memory.place();
        let memory = &mut self.memory;
        memory.added_between |= !added.is_empty() && memory.last != Last::Nothing;
        if let Some(last) = added.last() {
            memory.progress.title = words::title(&last.words);
            memory.progress.said = None;
            memory.known.append(&mut memory.shown);
            memory.unanswered.clear(); // they are there again
            memory.asks_again = false;
            memory.answers.may_be_different();
            self.away.has_spoken = true;
        }
        let mut turns = Vec::new();
        for wish in &added {
            let Wish {
                words,
                english,
                spoken,
                translated_from,
            } = wish;
            let mut masked = memory.masker.person_said(words);
            if english.is_some() || *spoken {
                let from = translated_from.as_deref();
                let words = with_remarks(words, english.as_deref(), from, *spoken);
                masked = memory.masker.mask(&words);
            }
            turns.push(Turn::Person(masked));
            memory.told.gave.push(Gave {
                place: place.clone(),
                words: words.clone(),
                is_answer: false,
            });
            if orders_another_text(wish) {
                memory.drafts.begin_anew();
                memory.shelf.gives_way(wish);
                memory.wished = false;
            }
            // To openctrl itself, "pay the electricity bill" is an order that it carries out. Beside an agent, which may have paid
            // another bill, it is only a word about it.
            let pays = match memory.told.words {
                Some(_) => orders_to_pay(wish.in_english()),
                None => orders_to_pay_again(wish.in_english()),
            };
            if pays {
                memory.deeds.clear();
                memory.paid.clear();
            }
            let told = &mut memory.told;
            if let Some(known) = &mut told.words {
                // All of it, or the rules would only see one half of the request.
                if told.english.is_some() || english.is_some() {
                    let before = told.english.take().unwrap_or_else(|| known.clone());
                    told.english = Some(joined(&before, wish.in_english()));
                }
                *known = joined(known, words);
            }
            memory.learned = true;
            memory.record.correct();
        }
        turns
    }

    /// Somebody wrote what stands in the window in front, and mostly nobody knows who.
    /// `slides` are those of openctrl that stand there.
    pub(super) fn has_read_in(&mut self, look: &Look, slides: Option<&Kept>) {
        let place = place_of(&look.front, look.window.as_ref());
        match slides.is_some_and(|kept| self.has_read_slides(kept)) {
            true => self.memory.told.has_read_none_of_others(place),
            false => self.memory.told.has_read(place),
        }
    }

    /// Adds what happened and what is on the screen to the conversation.
    pub(super) fn tell(&mut self, seen: &Seen) {
        let slides = self.own_slides(&seen.look);
        let described = page::describe(seen, &mut self.memory.masker);
        let about_picture = self.cover(seen);
        let words = self.memory.told.words.as_deref().unwrap_or_default();
        // Nobody can say who wrote or painted what is in a picture.
        if self.picture.is_some() || page::foreign(&seen.look, words) {
            self.has_read_in(&seen.look, slides.as_ref());
        }
        let memory = &mut self.memory;
        let brief = memory.brief();
        let mut text = String::new();
        // Again if a task goes on the next day.
        let today = &self.worker.computer.today;
        if memory.today != *today {
            let itself = &self.worker.computer.itself;
            text = format!("Today is {today}.\n{itself}").trim_end().to_owned() + "\n\n";
            memory.today.clone_from(today);
        }
        if !memory.notes.is_empty() {
            text += &format!("What happened:\n- {}\n\n", memory.notes.join("\n- "));
            memory.report = std::mem::take(&mut memory.notes);
        }
        text += &described;
        if let Some(about) = about_picture {
            text += &format!("\n\n{about}");
        }
        memory.briefs.push((memory.talk.len(), brief));
        memory.talk.push(Turn::Screen(memory.masker.mask(&text)));
    }

    fn ask(&mut self) -> Result<(), Outcome> {
        self.hears_of_slides();
        let asks = !self.worker.person.wants_no_questions();
        let presents = self.worker.presenter.is_some();
        let mut request = Request {
            rules: Some(Masked::fixed(self.worker.computer.rules(asks, presents))),
            turns: self.memory.talk.clone(),
            picture: self.picture.clone(),
            kept: self.memory.kept.clone().filter(|_| self.worker.ai.sees()),
            thought: (self.worker.computer.thinks).unwrap_or_else(|| self.memory.thought()),
            hears: self.worker.hears.is_some(),
            presents,
        };
        let mut broke_off = false;
        let mut waits = Waits::default();
        let mut is_first = true;
        loop {
            // The turn has just heard them.
            let may_say_more = !std::mem::take(&mut is_first);
            if (self.hold()? || may_say_more) && self.hear_added() {
                return Ok(()); // the request does not know it yet
            }
            self.may_ask()?;
            self.memory.turns += 1;
            self.reply = Heard::default();
            let sent_at = Instant::now();
            let result = match self.asks_for_steps(&request) {
                FirstOf::Ai(result) => result,
                FirstOf::Decisions(control) => return self.presses(control).map(|_| ()),
            };
            let took = sent_at.elapsed();
            if let Some(outcome) = self.reply.end.take() {
                return Err(outcome);
            }
            self.hold()?;
            let trouble = match result {
                Ok(reply) => return self.weigh(reply),
                // It was openctrl that ended it.
                Err(_) if self.reply.closed => return self.weigh(Reply::default()),
                Err(trouble) => trouble,
            };
            let ran = self.reply.ran;
            self.broke_off();
            let had_picture = request.picture.is_some() || request.kept.is_some();
            if had_picture && !self.worker.ai.sees() {
                self.note(picture::REFUSED.into());
                self.memory.learned = true;
                return Ok(());
            }
            match trouble {
                AiTrouble::TooLong(_) if self.memory.shorten() => {
                    if ran {
                        return Ok(());
                    }
                    request.turns.clone_from(&self.memory.talk);
                }
                AiTrouble::UselessReply(why) => {
                    // Whoever did something is on the way.
                    let useless = if ran { 0 } else { self.memory.useless + 1 };
                    self.memory.useless = useless;
                    if self.memory.useless >= USELESS {
                        return Err(Outcome::AiFailed(AiTrouble::UselessReply(why)));
                    }
                    self.note(why);
                    self.memory.learned = true;
                    return Ok(());
                }
                // Each one takes minutes.
                AiTrouble::Endless if ran || self.memory.useless == 0 => {
                    self.memory.useless = u32::from(!ran);
                    self.note(ENDLESS.into());
                    self.memory.learned = true;
                    return Ok(());
                }
                _ if trouble.is_final() => return Err(Outcome::AiFailed(trouble)),
                // The same request would do things twice. With what it did, the next one is another.
                AiTrouble::BrokenReply | AiTrouble::Stopped if ran => return Ok(()),
                // It ended because the person spoke.
                AiTrouble::Stopped => {}
                // Mostly that was an accident, and the next one is whole.
                AiTrouble::BrokenReply if !std::mem::replace(&mut broke_off, true) => {}
                _ => {
                    let Some(pause) = waits.next(&trouble, took) else {
                        return Err(Outcome::AiFailed(trouble));
                    };
                    self.memory.rounds.does_not_count(); // nobody has worked on it
                    self.wait(words::waiting(&trouble, pause), pause);
                    if ran {
                        return Ok(());
                    }
                }
            }
        }
    }

    /// Whoever presses Stop does not have to wait for the end of it.
    fn wait(&mut self, why: String, time: Duration) {
        self.meanwhile(why, |run| {
            run.worker.person.waits(time, run.worker.signal);
        });
    }

    /// The bar says why nothing happens as long as this takes.
    pub(super) fn meanwhile<T>(&mut self, why: String, what: impl FnOnce(&mut Self) -> T) -> T {
        let steps = &mut self.memory.progress.steps;
        steps.push(scene::Step {
            text: why,
            state: State::Now,
        });
        self.show();
        let done = what(self);
        self.memory.progress.steps.pop();
        self.show();
        done
    }

    /// A moment at a time, because nothing tells when the person is back.
    pub(super) fn wait_while_locked(&mut self) {
        self.wait(words::LOCKED.into(), STILL_LOCKED);
        self.waited = true;
    }

    fn may_ask(&mut self) -> Result<(), Outcome> {
        self.count();
        let budget = self.worker.budget;
        let today = self.spent_today();
        if !self.has_money_left() {
            return Err(Outcome::TooExpensive);
        }
        let is_new = budget.spent_today < Budget::WORTH_TELLING && !self.memory.told_the_cost;
        if budget.per_day.is_infinite() && is_new && today >= Budget::WORTH_TELLING {
            self.memory.told_the_cost = true;
            self.memory.progress.said = Some(words::expensive_day());
            self.show();
        }
        Ok(())
    }

    /// As of the last count.
    fn spent_today(&self) -> f64 {
        self.worker.budget.spent_today + self.memory.usage.dollars.unwrap_or_default()
    }

    fn has_money_left(&self) -> bool {
        self.spent_today() < self.worker.budget.per_day
    }

    /// Runs one step as soon as it has arrived.
    pub(super) fn hear(&mut self, step: Step) -> ControlFlow<()> {
        if self.reply.closed {
            return BREAK;
        }
        let next = self.take(step).unwrap_or_else(|outcome| {
            self.reply.end = Some(outcome);
            BREAK
        });
        self.reply.closed = next.is_break();
        next
    }

    fn take(&mut self, step: Step) -> Result<ControlFlow<()>, Outcome> {
        self.hold()?;
        if self.reply.reads_on && !matches!(step, Step::ReadOn(_)) {
            self.note(super::step::NOTHING_AFTER.into());
            return Ok(BREAK);
        }
        if let Step::Say(text) | Step::Point(_, text) | Step::Ask(text, _) | Step::Done(text) =
            &step
            && only_names_a_step(self.memory.request(), text)
        {
            self.note(ONLY_A_PIECE.into());
            return Ok(CONTINUE);
        }
        let ended_with_answer = std::mem::take(&mut self.reply.ends_with_answer);
        if ended_with_answer
            && matches!(
                step,
                Step::Do(_) | Step::Project(_) | Step::Slides(_) | Step::Ask(..) | Step::Done(_)
            )
            && let Some(said) = self.reply.said.pop()
        {
            self.reply.said.extend(words::without_promise(&said));
        }
        match step {
            Step::Do(action) => match self.on_screen(action) {
                Ok(action) => {
                    self.marks_leave_before(&action);
                    return self.carry_out(action);
                }
                Err(why) => self.note(why.into()),
            },
            Step::Project(work) => return self.work_on(work),
            Step::Slides(order) => return self.present(order),
            Step::Look => self.look_closer(),
            Step::Keep => return Ok(self.keep_picture()),
            Step::ReadOn(about) => {
                self.reply.reads_on = true;
                self.read_on(about.as_deref());
                return Ok(CONTINUE);
            }
            Step::Watch(until, time) => self.reply.watches = Some((until, time)),
            Step::Listen(time) => self.reply.listens = Some(time),
            Step::Show(sketch) => {
                self.reply.ends_with_answer = ended_with_answer;
                return self.draw(sketch);
            }
            Step::Ask(..) if self.is_corrected() => self.note(NOT_ASKED.into()),
            Step::Ask(question, choices) => self.ask_person(&question, &choices)?,
            Step::Say(text) => {
                self.reply.about = None;
                self.say(&text);
                return Ok(CONTINUE);
            }
            Step::Point(control, text) => {
                self.reply.about = self.place_now(control);
                self.say(&text);
                return Ok(CONTINUE);
            }
            Step::Done(text) => {
                let answer = self.reply.said.last().filter(|_| ended_with_answer);
                self.reply.only_closes = answer.is_some_and(|it| words::only_closes(&text, it));
                self.reply.done = Some(plain(&text));
            }
        }
        Ok(BREAK)
    }

    fn say(&mut self, text: &str) {
        let text = &plain(text);
        self.memory.record.spoil();
        self.memory.known.retain(|it| it != text); // they asked for it once more
        if self.memory.added_between {
            // The task can take minutes, and the person is waiting for this now.
            self.memory.progress.said = Some(self.memory.masker.for_the_person(text));
            self.memory.shown.push(text.into());
            self.show();
        }
        self.reply.said.push(text.into());
        self.reply.ends_with_answer = true;
    }

    /// The person may have scrolled while the AI was thinking. Nothing if it is gone: a note next to something else misleads.
    pub(super) fn place_now(&mut self, control: ControlId) -> Option<Place> {
        let look = &self.shown.look;
        let found = self.worker.desktop.find(&Action::ReadText(control), look);
        found.ok()?.control.map(|control| control.place)
    }

    pub(super) fn note(&mut self, text: String) {
        self.memory.notes.push(text);
    }

    pub(super) fn show(&mut self) {
        let progress = self.memory.progress.clone();
        self.worker.person.show(Scene::Working(progress));
    }

    /// Waits while the person speaks, after their "wait" and while the system hides the keys, and gives back whether it did. The end if
    /// they pressed Stop.
    pub(super) fn hold(&mut self) -> Result<bool, Outcome> {
        let mut paused = false;
        loop {
            match self.worker.signal.check() {
                Ok(()) => {
                    if paused {
                        self.show();
                    }
                    return Ok(paused);
                }
                Err(Trouble::Paused) => {
                    let progress = self.memory.progress.clone();
                    self.worker.person.show(Scene::Paused(progress));
                    let (desktop, signal) = (&mut *self.worker.desktop, self.worker.signal);
                    // A coding agent gives up at some time, and would never hear what was in the way.
                    let end = self.limit.filter(|_| signal.waits_for_keys());
                    let end = end.map(|limit| limit.end);
                    let left = &mut || desktop.person_left();
                    self.worker.person.wait_until_back(signal, end, left);
                    if signal.waits_for_keys() && end.is_some_and(|end| Instant::now() >= end) {
                        return Err(Outcome::Stuck(Trouble::Failed(KEYS_HIDDEN.into())));
                    }
                    paused = true;
                    self.waited = true;
                }
                Err(_) => return Err(Outcome::Stopped),
            }
        }
    }
}

pub(super) const KEYS_HIDDEN: &str = "The person is typing a password, or an app keeps the keyboard for itself. Until that is over, they \
    could not stop openctrl with Esc, so nothing more was done in this call. Try it again in a moment, and tell them if it does not end.";
const ONLY_A_PIECE: &str = "What you wrote for the person was only a piece of a step, so they did not get it. Send the steps that are \
    missing. If nothing is missing, answer them or end with done, in words of their language.";
const NOT_ASKED: &str =
    "Your question was not asked, because the person has just added something. Read it first.";
