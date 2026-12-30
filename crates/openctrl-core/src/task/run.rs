//! From turn to turn: look, ask the AI, let its steps run while they arrive, and decide whether that was the end.

use super::earlier;
use super::memory::{Key, Last, Rest};
use super::no_questions;
use super::page::{self, CONTROLS, Hidden, Seen};
use super::picture;
use super::plain::plain;
use super::sketching::Stands;
use super::visit::Limit;
use super::words;
use super::{Hands, Outcome, Report, SoFar, Worker};
use crate::Wish;
use crate::action::{Action, Dial};
use crate::ai::{AiTrouble, Reply, Request, Step, Turn, Until, Usage};
use crate::learned::Expected;
use crate::local;
use crate::privacy::{Masked, MaskedPicture};
use crate::safety::{Gave, Verdict, asks_for_the_system, orders_to_pay, place_of};
use crate::scene::{self, Scene, State};
use crate::screen::{
    Control, ControlId, Desktop, Look, Place, Running, Settled, Target, Trouble, Window, WindowId,
    Word,
};
use crate::spoken::joined;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

/// Then the person decides whether it goes on.
const TURNS: u32 = 30;
/// For a person who wants no questions. Somewhere it has to end, because not every provider says what it costs.
const TURNS_WITHOUT_QUESTIONS: u32 = 120;

/// So many turns in a row may change nothing.
const IDLE: u32 = 3;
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
    /// The number of turns at which the person is asked.
    until: u32,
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
    /// The person had the mouse or was asked something since the last look of a saved task.
    pub(super) waited: bool,
    /// The window whose page did not tell its address in time.
    gave_up_on: Option<WindowId>,
    /// Only a coding agent has one.
    pub(super) limit: Option<Limit>,
    pub(super) stands: Stands,
    /// The keys come one after the other, and the bar shows all of them as one step.
    pub(super) types_a_sum: bool,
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

/// So long openctrl waits in all for the answer to one request. Then only the person knows whether it is worth it.
const PATIENCE: Duration = Duration::from_secs(60);
/// How often to ask again whether the computer is locked.
const STILL_LOCKED: Duration = Duration::from_secs(1);
/// A browser that was just asked for its controls has told the address of its page within some seconds.
const PAGE_COMES: Duration = Duration::from_millis(300);
const MOST_LOOKS_FOR_A_PAGE: u32 = 10;

/// The pauses between the tries of one request.
#[derive(Default)]
pub(super) struct Waits {
    tries: u32,
    so_far: Duration,
}

impl Waits {
    /// Each one is longer than the one before, and never shorter than the service asks. Nothing if it would take too long.
    /// `took` is what the last try needed. The first one does not count, so that a service that says nothing gets another.
    pub(super) fn next(&mut self, trouble: &AiTrouble, took: Duration) -> Option<Duration> {
        let longer = Duration::from_secs(1 << self.tries.min(4));
        let pause = trouble.waits()?.max(longer);
        if self.tries > 0 {
            self.so_far += took;
        }
        self.tries += 1;
        self.so_far += pause;
        (self.so_far <= PATIENCE).then_some(pause)
    }
}

/// Whether the person can let it go on after that.
fn goes_on(outcome: &Outcome) -> bool {
    matches!(
        outcome,
        Outcome::TooLong | Outcome::TooExpensive | Outcome::AiFailed(_)
    )
}

fn is_about_windows(action: &Action) -> bool {
    matches!(
        action,
        Action::OpenApp(_)
            | Action::CloseApp(_)
            | Action::OpenUrl(_)
            | Action::FocusWindow(_)
            | Action::Arrange(..)
            | Action::Menu(_)
            | Action::Adjust(Dial::OpenScreenshot)
    )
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
    let [english, translated] = [english, translated].map(Option::unwrap_or_default);
    format!("{words}{english}{translated}{aloud}")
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
        let turns = match worker.person.wants_no_questions() {
            true => TURNS_WITHOUT_QUESTIONS,
            false => TURNS,
        };
        let (paid_before, used_before) = (memory.usage, worker.ai.used());
        Run {
            paid_before,
            used_before,
            worker,
            until: memory.turns + turns,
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
        }
    }

    /// Counted anew each time, because the provider tells the last numbers of a reply only after it.
    fn count(&mut self) {
        let (paid, before, now) = (self.paid_before, self.used_before, self.worker.ai.used());
        let dollars = now
            .dollars
            .map(|it| (it - before.dollars.unwrap_or_default()).max(0.0));
        let sum = paid.dollars.unwrap_or_default() + dollars.unwrap_or_default();
        self.memory.usage = Usage {
            sent_tokens: paid.sent_tokens + now.sent_tokens.saturating_sub(before.sent_tokens),
            known_tokens: paid.known_tokens + now.known_tokens.saturating_sub(before.known_tokens),
            received_tokens: paid.received_tokens
                + now.received_tokens.saturating_sub(before.received_tokens),
            dollars: paid.dollars.or(dollars).map(|_| sum),
        };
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
        self.count();
        let goes_on = goes_on(&outcome);
        let found_out = Some(self.memory.said.join("\n"))
            .filter(|text| !text.is_empty() && outcome != Outcome::Stopped);
        let was = self.memory.what_was_there();
        let masker = &self.memory.masker;
        let for_later = match outcome {
            Outcome::Done(_) | Outcome::Said(_) => self.memory.for_later.clone(),
            _ => found_out.as_deref().map(|text| masker.in_plain_words(text)),
        };
        let found_out = found_out.map(|text| masker.for_the_person(&text));
        Report {
            read_in: self.memory.told.read_in.clone(),
            painted: self.memory.painted.clone(),
            about: self.about.filter(|_| matches!(outcome, Outcome::Said(_))),
            so_far: SoFar {
                did: self.memory.did(),
                for_good: self.memory.for_good.clone(),
                was,
                found_out,
            },
            outcome,
            for_later,
            must_be_read: self.memory.must_be_read,
            turns: self.memory.turns,
            usage: self.memory.usage,
            record: self.memory.record.clone(),
            rest: goes_on.then_some(self.memory),
        }
    }

    /// An error is the end of the task, also a good one.
    fn turn(&mut self) -> Result<(), Outcome> {
        let mut seen = self.look_for_ai()?;
        self.hear_added();
        self.check_progress(&seen)?;
        let opened = self.tell_what_is_open(&seen);
        self.look_who_came_up(&seen, opened);
        self.tell(&seen);
        if self.picture.is_none() {
            seen.look.picture = None;
        }
        self.shown = seen.clone();
        self.memory.see(seen);
        self.memory.unfinished = None; // now it sees that itself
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

    /// Stops the task when it stands still.
    fn check_progress(&mut self, seen: &Seen) -> Result<(), Outcome> {
        let memory = &mut self.memory;
        let before = memory.before.replace(seen.clone());
        let painted = std::mem::take(&mut memory.touched);
        let is_same = |before: &Seen| before.same(seen, &painted);
        let changed = before.as_ref().is_none_or(|before| !is_same(before));
        let late = match memory.last {
            Last::Unchanged | Last::Repainted => !is_same(&memory.newest),
            Last::Unseen => changed && seen.hidden.is_none(),
            _ => false,
        };
        if late {
            memory.last = Last::Changed;
            memory.is_another_screen();
        }
        let learned = std::mem::take(&mut memory.learned);
        // A photo that was turned, or a move of the other side.
        let repainted = || before.is_some_and(|before| seen.is_repainted(&before));
        memory.idle = if changed || learned || repainted() {
            0
        } else {
            memory.idle + 1
        };
        let stumbled =
            memory.last == Last::Failed || memory.idle > 0 || memory.useless > 0 || memory.doubted;
        memory.troubles += u32::from(stumbled);
        if memory.idle < IDLE {
            return Ok(());
        }
        let still = || Trouble::Failed("Nothing changed on the screen any more.".into());
        Err(Outcome::Stuck(seen.in_the_way().unwrap_or_else(still)))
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
            if orders_to_pay(wish.in_english()) {
                memory.unasked.clear();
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

    /// Adds what happened and what is on the screen to the conversation.
    pub(super) fn tell(&mut self, seen: &Seen) {
        let described = page::describe(seen, &mut self.memory.masker);
        let about_picture = self.cover(seen);
        let memory = &mut self.memory;
        let words = memory.told.words.as_deref().unwrap_or_default();
        // Nobody can say who wrote or painted what is in a picture.
        if self.picture.is_some() || page::foreign(&seen.look, words) {
            let look = &seen.look;
            memory
                .told
                .has_read(place_of(&look.front, look.window.as_ref()));
        }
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
            memory.notes.clear();
        }
        text += &described;
        if let Some(about) = about_picture {
            text += &format!("\n\n{about}");
        }
        memory.briefs.push((memory.talk.len(), brief));
        memory.talk.push(Turn::Screen(memory.masker.mask(&text)));
    }

    fn ask(&mut self) -> Result<(), Outcome> {
        let asks = !self.worker.person.wants_no_questions();
        let mut request = Request {
            rules: Some(Masked::fixed(self.worker.computer.rules(asks))),
            turns: self.memory.talk.clone(),
            picture: self.picture.clone(),
            kept: self.memory.kept.clone().filter(|_| self.worker.ai.sees()),
            thought: (self.worker.computer.thinks).unwrap_or_else(|| self.memory.thought()),
            hears: self.worker.hears.is_some(),
        };
        let mut tried = false;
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
            let (ai, signal) = (self.worker.ai, self.worker.signal);
            let sent_at = Instant::now();
            let result = ai.ask(&request, signal, &mut |step| self.hear(step));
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
                _ if trouble.waits().is_some() => {
                    let Some(pause) = waits.next(&trouble, took) else {
                        return Err(Outcome::AiFailed(trouble));
                    };
                    self.until += 1; // nobody has worked on it
                    self.wait(words::waiting(&trouble, pause), pause);
                    if ran {
                        return Ok(());
                    }
                }
                // From here on, the same request would do things twice.
                _ if ran => return Ok(()),
                // It ended because the person took the mouse.
                AiTrouble::Stopped => {}
                _ if tried => return Err(Outcome::AiFailed(trouble)),
                _ => tried = true,
            }
        }
    }

    /// The bar says why nothing happens. Whoever presses Stop does not have to wait for the end of it.
    fn wait(&mut self, why: String, time: Duration) {
        let steps = &mut self.memory.progress.steps;
        steps.push(scene::Step {
            text: why,
            state: State::Now,
        });
        self.show();
        self.worker.person.waits(time, self.worker.signal);
        self.memory.progress.steps.pop();
        self.show();
    }

    /// A moment at a time, because nothing tells when the person is back.
    pub(super) fn wait_while_locked(&mut self) {
        self.wait(words::LOCKED.into(), STILL_LOCKED);
        self.waited = true;
    }

    fn may_ask(&mut self) -> Result<(), Outcome> {
        self.count();
        let budget = self.worker.budget;
        let spent = self.memory.usage.dollars.unwrap_or_default();
        if spent >= budget.per_command || budget.spent_today + spent >= budget.per_day {
            return Err(Outcome::TooExpensive);
        }
        if self.memory.turns >= self.until {
            return Err(Outcome::TooLong);
        }
        Ok(())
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
        let ended_with_answer = std::mem::take(&mut self.reply.ends_with_answer);
        if ended_with_answer
            && matches!(
                step,
                Step::Do(_) | Step::Project(_) | Step::Ask(..) | Step::Done(_)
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
            Step::Done(text) => self.reply.done = Some(plain(&text)),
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

    /// The answer is new for the AI, so the reply ends here. It is no word of the request: the AI must not be able to ask for a
    /// yes in its own words.
    fn ask_person(&mut self, question: &str, choices: &[String]) -> Result<(), Outcome> {
        self.memory.record.spoil();
        if self.worker.person.wants_no_questions() && no_questions::is_yes_or_no(question, choices)
        {
            self.note(no_questions::NOT_SHOWN.into());
            return Ok(());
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
            }
            None => self.note("The person did not answer your question.".into()),
        }
        Ok(())
    }

    fn broke_off(&mut self) {
        let steps = std::mem::take(&mut self.reply.steps);
        if !steps.is_empty() {
            self.note(BROKE_OFF.into());
        }
        self.memory.broke_off_after(steps);
        if self.reply.ran {
            self.memory.said.append(&mut self.reply.said);
        }
    }

    /// Decides whether a reply that has ended was the end of the task.
    fn weigh(&mut self, reply: Reply) -> Result<(), Outcome> {
        let mut heard = std::mem::take(&mut self.reply);
        let memory = &mut self.memory;
        memory.broken.clear();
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
            heard.said.pop();
        }
        if is_comment {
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
            memory.remember(heard.said);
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
        let answer = heard.done.as_ref().or(heard.said.last());
        let wishes = answer.is_some_and(|answer| no_questions::wishes_for_a_yes(answer));
        if wishes && !self.memory.wished && self.worker.person.wants_no_questions() {
            self.memory.wished = true;
            if heard.done.is_none() {
                heard.said.pop();
            }
            self.memory.remember(heard.said);
            self.note(format!(
                "{} {}",
                no_questions::NOT_SHOWN,
                no_questions::ONLY_ASKED
            ));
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
        self.finish(heard.said, heard.done)
    }

    /// Nobody hears "done" while there is a reason for doubt that the AI has not looked at.
    fn finish(&mut self, mut said: Vec<String>, done: Option<String>) -> Result<(), Outcome> {
        // Whoever has looked is believed. So this is only for the AI, and only once for each step.
        if let Some(why) = self.memory.unfinished.take() {
            self.memory.remember(said);
            self.note(format!("{why} {NOT_DONE}"));
            return Ok(());
        }
        let has_said = !said.is_empty() || !self.memory.said.is_empty();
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
        memory.remember(said);
        // Whoever wanted something drawn has it.
        let is_drawn = memory.last == Last::Nothing && self.stands != Stands::Nothing;
        let is_done = is_drawn || matches!(memory.last, Last::Changed | Last::Repainted);
        let is_done = is_done && done.is_some();
        // An AI that only insists does not count as sure.
        memory
            .record
            .end(is_done && doubt.is_none() && !memory.doubted);
        let notice = doubt.and_then(|(_, notice)| Some(notice?.to_owned()));
        let notices: Vec<_> = notice.into_iter().chain(memory.left_out.take()).collect();
        let asks = done.as_deref().is_some_and(words::asks);
        memory.must_be_read = asks || !notices.is_empty() || !memory.said.is_empty();
        let said = std::mem::take(&mut memory.said);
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
    fn doubt(&self, only_done: bool) -> Option<(&'static str, Option<&'static str>)> {
        let window = |seen: &Seen| seen.look.window.clone();
        let new_dialog = window(&self.memory.newest)
            .filter(|new| new.dialog && window(&self.shown).is_none_or(|old| old.id != new.id));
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

    pub(super) fn note(&mut self, text: String) {
        self.memory.notes.push(text);
    }

    pub(super) fn show(&mut self) {
        let progress = self.memory.progress.clone();
        self.worker.person.show(Scene::Working(progress));
    }

    /// Waits while the person has the mouse or speaks, and gives back whether they did. The end if they pressed Stop.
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
                    let desktop = &mut *self.worker.desktop;
                    let left = &mut || desktop.person_left();
                    self.worker.person.wait_until_back(self.worker.signal, left);
                    paused = true;
                    self.waited = true;
                }
                Err(_) => return Err(Outcome::Stopped),
            }
        }
    }

    pub(super) fn settle(&mut self) -> Result<Settled, Outcome> {
        self.hold()?;
        for _ in 0..SETTLES {
            let settled = self.worker.desktop.settle(SETTLE);
            self.hold()?;
            if settled == Settled::Quiet {
                return Ok(settled);
            }
        }
        Ok(Settled::StillMoving)
    }

    pub(super) fn look(&mut self, picture: bool) -> Result<Seen, Outcome> {
        self.read(|desktop| desktop.look(picture))
    }

    /// After a step. Asking all apps for their windows takes time, and the AI gets a new list with its next request. So this is
    /// the list from before, unless the step may have changed it.
    pub(super) fn look_after(&mut self, action: &Action) -> Result<Seen, Outcome> {
        // What an app paints is in no list.
        let picture = self.picture.is_some();
        // A saved task may go on in any of these windows, and no AI looks again.
        if self.expected.is_some() || is_about_windows(action) {
            return self.look(picture);
        }
        let mut seen = self.read(|desktop| desktop.look_at_front(picture))?;
        if matches!(
            seen.hidden,
            Some(Hidden::Unreadable(_) | Hidden::OutOfReach(_))
        ) {
            return Ok(seen);
        }
        let before = &self.memory.newest;
        let front = |seen: &Seen| seen.look.window.as_ref().map(|window| window.id);
        seen.look.others.clone_from(&before.look.others);
        // "Nothing changed" would be wrong if a window has opened behind this one, and the AI would do it once more.
        let is_known = front(&seen).is_some() && front(&seen) == front(before);
        if is_known && !seen.same_after(before, action, &self.memory.touched) {
            return Ok(seen);
        }
        self.look(picture)
    }

    fn read(
        &mut self,
        look: impl Fn(&mut dyn Desktop) -> Result<Look, Trouble>,
    ) -> Result<Seen, Outcome> {
        let mut tried = false;
        let mut looks = 0;
        loop {
            self.hold()?;
            match look(&mut *self.worker.desktop) {
                Ok(look) if self.waits_for_its_page(&look, &mut looks) => {}
                // A person left it open. See `local::without_menu`.
                Ok(look) if !look.menu.is_empty() && !tried => {
                    tried = true;
                    self.close_menu(&look)?;
                }
                Ok(look) => return Ok(self.without_private(look)),
                Err(Trouble::Paused) => {}
                Err(Trouble::Locked) => self.wait_while_locked(),
                Err(Trouble::Stopped) => return Err(Outcome::Stopped),
                Err(trouble @ Trouble::NotPermitted(_)) => return Err(Outcome::Stuck(trouble)),
                Err(Trouble::OutOfReach(why)) => {
                    return Ok(Seen {
                        hidden: Some(Hidden::OutOfReach(why)),
                        ..Seen::default()
                    });
                }
                Err(trouble) if tried => {
                    return Ok(Seen {
                        hidden: Some(Hidden::Unreadable(trouble)),
                        ..Seen::default()
                    });
                }
                Err(_) => {
                    tried = true;
                    self.settle()?;
                }
            }
        }
    }

    /// Waits a moment if the page in front has not told its address yet. Each window gets this time only once, or a page that
    /// never tells it would hold up every step.
    fn waits_for_its_page(&mut self, look: &Look, looks: &mut u32) -> bool {
        let window = look.window.as_ref().filter(|it| has_no_address(it));
        let late = window.map(|it| it.id);
        if late.is_none() || late == self.gave_up_on {
            return false;
        }
        if *looks == MOST_LOOKS_FOR_A_PAGE {
            self.gave_up_on = late;
            return false;
        }
        *looks += 1;
        self.wait(words::PAGE_IS_LATE.into(), PAGE_COMES);
        true
    }

    fn close_menu(&mut self, look: &Look) -> Result<(), Outcome> {
        let mut hands = Hands {
            desktop: &mut *self.worker.desktop,
            person: &mut *self.worker.person,
            judge: self.worker.judge,
            signal: self.worker.signal,
            did: false,
            entered: false,
        };
        let close = Action::ShowMenu(vec![]);
        match local::step(&close, look, &self.memory.told, &mut hands) {
            Err(Outcome::Stopped) => Err(Outcome::Stopped),
            // Then the next steps fail and say why.
            _ => self.settle().map(|_| ()),
        }
    }

    /// Nothing of a window that is out of reach for openctrl gets any further than here.
    fn without_private(&self, mut look: Look) -> Seen {
        let front = self.private(&look.front, look.window.as_ref());
        let is_of_the_system = asks_for_the_system(&look.front.id);
        let is_without_address = look.window.as_ref().is_some_and(has_no_address);
        look.menu.clear();
        look.others
            .retain(|w| self.private(&w.app, Some(w)).is_none());
        if front.is_some() {
            // Whoever stands on a closed page of the system settings can still leave it.
            let window = look.window.as_ref().filter(|w| w.address.is_none());
            look.controls
                .retain(|c| window.is_some() && self.leads_out(&look.front, window, c));
            look = Look {
                number: look.number,
                window: window
                    .filter(|_| !look.controls.is_empty())
                    .map(|w| Window {
                        title: String::new(),
                        address: None,
                        ..w.clone()
                    }),
                controls: look.controls,
                others: look.others,
                ..Look::default()
            };
        }
        if look.controls.len() > CONTROLS {
            // Scrolling an open menu changes nothing in the list, so there it would never see the rest.
            match look.controls.iter().filter(|it| it.in_menu).count() > CONTROLS {
                true => look.controls.retain(|it| it.in_menu),
                false => look.controls.truncate(CONTROLS),
            }
            look.cut = true;
        }
        Seen {
            look,
            hidden: front.map(|why| match is_of_the_system {
                true => Hidden::Asks(why),
                false if is_without_address => Hidden::NoAddress,
                false => Hidden::Private(why),
            }),
            at: Some(Instant::now()),
        }
    }

    fn leads_out(&self, app: &Running, window: Option<&Window>, control: &Control) -> bool {
        let target = Target {
            app: app.clone(),
            window: window.cloned(),
            control: Some(control.clone()),
            ..Target::default()
        };
        let verdict = (self.worker.judge)(&Action::Press(control.id), &target, &self.memory.told);
        matches!(verdict, Verdict::Go(_))
    }

    /// If the rules would not even let openctrl go to this window, the AI must not see it either.
    pub(super) fn private(&self, app: &Running, window: Option<&Window>) -> Option<String> {
        if window.is_some_and(has_no_address) {
            return Some(words::NO_ADDRESS.into());
        }
        let action = Action::FocusWindow(window.map(|w| w.id).unwrap_or_default());
        let target = Target {
            app: app.clone(),
            window: window.cloned(),
            ..Target::default()
        };
        match (self.worker.judge)(&action, &target, &self.memory.told) {
            Verdict::Never(why) => Some(why),
            Verdict::Go(_) | Verdict::Ask(_) => None,
        }
    }
}

/// A browser whose page can be any.
fn has_no_address(window: &Window) -> bool {
    matches!(window.address, Some(Err(_)))
}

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
const NOT_ASKED: &str =
    "Your question was not asked, because the person has just added something. Read it first.";
const NOT_SEEN: &str = "The person has not seen your answer, because they added something at the same moment. Answer all of it \
    anew.";
const BROKE_OFF: &str = "Your reply broke off here. The steps above have run. Send only what is left. If your next reply \
    begins with the same steps again, they are passed over.";
