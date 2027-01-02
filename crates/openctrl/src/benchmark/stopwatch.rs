//! Where the time goes between an order and the first thing that openctrl does for it. It knows moments, and no words.
//!
//! openctrl cannot know whether the first step is the right one. The runner sees that from the result.

use openctrl_core::ai::Step;
use serde_json::{Value, json};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Belongs to one engine, and begins anew with every order.
#[derive(Default)]
pub struct Stopwatch(Mutex<Marks>);

#[derive(Clone, Copy, Default)]
struct Marks {
    /// When the last new word of the person was there.
    word: Option<Instant>,
    /// The same for the order that runs, and when that began.
    last_word: Option<Instant>,
    ordered: Option<Instant>,
    looks: Option<Instant>,
    asks: Option<Instant>,
    takes_over: Option<Instant>,
    hears: Option<Instant>,
    acts: Option<Instant>,
}

/// What happens for the first time in an order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// At the screen
    Looks,
    /// The AI
    Asks,
    /// The AI was asked before the order, and its reply is carried out now.
    TakesOver,
    /// The first step of a reply
    Hears,
    /// Something happens on the screen.
    Acts,
}

/// The stretches one after the other. Together they are the time from the last word to the first step. One that there was not is
/// nothing, and then its time belongs to the next one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FirstStep {
    /// Only for an order that was spoken: from the last new word until all of it was there. The pause after which openctrl knows that
    /// nobody goes on is in it, and a translation, too.
    pub hears: Option<Duration>,
    /// From the order to the first look at the screen
    pub begins: Option<Duration>,
    /// From there until the request to the AI goes out
    pub looks: Option<Duration>,
    /// Until its first step
    pub thinks: Option<Duration>,
    /// Until something happens on the screen
    pub acts: Option<Duration>,
    /// It came from the AI. If that had begun to think before the order, no stretch says so.
    pub with_ai: bool,
}

impl Stopwatch {
    /// A new word of the person is there.
    pub fn word(&self, at: Instant) {
        self.marks().word = Some(at);
    }

    pub fn order(&self, spoken: bool, at: Instant) {
        let mut marks = self.marks();
        *marks = Marks {
            last_word: marks.word.filter(|_| spoken),
            ordered: Some(at),
            ..Marks::default()
        };
    }

    /// Counts only the first time, and after the first step nothing more does.
    pub fn mark(&self, mark: Mark, at: Instant) {
        let mut marks = self.marks();
        if marks.ordered.is_none() || marks.acts.is_some() {
            return;
        }
        let moment = match mark {
            Mark::Looks => &mut marks.looks,
            Mark::Asks => &mut marks.asks,
            Mark::TakesOver => &mut marks.takes_over,
            Mark::Hears => &mut marks.hears,
            Mark::Acts => &mut marks.acts,
        };
        moment.get_or_insert(at);
    }

    /// Nothing if nothing was done on the screen.
    pub fn first_step(&self) -> Option<FirstStep> {
        let marks = *self.marks();
        let acts = marks.acts?;
        let mut from = marks.ordered?;
        let mut until = |mark: Option<Instant>| {
            let stretch = mark?.saturating_duration_since(from);
            from = from.max(mark?);
            Some(stretch)
        };
        Some(FirstStep {
            hears: (marks.last_word)
                .and_then(|word| Some(marks.ordered?.saturating_duration_since(word))),
            begins: until(marks.looks),
            looks: until(marks.asks),
            thinks: until(marks.hears),
            acts: until(Some(acts)),
            with_ai: marks.asks.or(marks.takes_over).is_some(),
        })
    }

    fn marks(&self) -> MutexGuard<'_, Marks> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl FirstStep {
    pub fn json(&self) -> Value {
        let ms = |stretch: Option<Duration>| stretch.map(in_ms);
        json!({
            "hears_ms": ms(self.hears),
            "begins_ms": ms(self.begins),
            "looks_ms": ms(self.looks),
            "thinks_ms": ms(self.thinks),
            "acts_ms": ms(self.acts),
            "with_ai": self.with_ai,
        })
    }
}

/// How one request to the AI went.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Call {
    /// Without the time in which openctrl carried out the steps that were there already
    pub waited: Duration,
    /// It brought nothing but the word that the task is done.
    pub only_done: bool,
}

impl Call {
    /// Runs one request. `ask` gets what each step has to go through.
    pub fn of<T, R>(
        mut next: impl FnMut(Step) -> T,
        ask: impl FnOnce(&mut dyn FnMut(Step) -> T) -> R,
    ) -> (Call, R) {
        let begin = Instant::now();
        let mut at_work = Duration::ZERO;
        let (mut has_done, mut has_others) = (false, false);
        let reply = ask(&mut |step| {
            let at = Instant::now();
            match step {
                Step::Done(_) => has_done = true,
                _ => has_others = true,
            }
            let result = next(step);
            at_work += at.elapsed();
            result
        });
        let call = Call {
            waited: begin.elapsed().saturating_sub(at_work),
            only_done: has_done && !has_others,
        };
        (call, reply)
    }
}

/// As a whole number, and what has begun counts.
pub fn in_ms(time: Duration) -> u64 {
    u64::try_from(time.as_micros().div_ceil(1_000)).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// At these moments, in this order.
    fn marked(spoken: bool, marks: &[(Mark, u64)]) -> Stopwatch {
        let (watch, zero) = (Stopwatch::default(), Instant::now());
        watch.word(zero);
        watch.word(zero + ms(100));
        watch.order(spoken, zero + ms(800));
        for (mark, at) in marks {
            watch.mark(*mark, zero + ms(*at));
        }
        watch
    }

    const ALL: [(Mark, u64); 8] = [
        (Mark::Looks, 805),
        (Mark::Looks, 850),
        (Mark::Asks, 900),
        (Mark::Hears, 2_100),
        (Mark::Hears, 2_200),
        (Mark::Asks, 2_300),
        (Mark::Acts, 2_400),
        (Mark::Acts, 9_000),
    ];

    #[test]
    fn each_stretch_goes_from_one_moment_to_the_next() {
        let expected = FirstStep {
            hears: Some(ms(700)),
            begins: Some(ms(5)),
            looks: Some(ms(95)),
            thinks: Some(ms(1_200)),
            acts: Some(ms(300)),
            with_ai: true,
        };
        assert_eq!(marked(true, &ALL).first_step(), Some(expected));
        // Typed, and the words are from before.
        let typed = FirstStep {
            hears: None,
            ..expected
        };
        assert_eq!(marked(false, &ALL).first_step(), Some(typed));
    }

    #[test]
    fn what_there_was_not_leaves_its_time_to_the_next_stretch() {
        let without_ai = marked(false, &[(Mark::Looks, 810), (Mark::Acts, 840)]);
        let expected = FirstStep {
            begins: Some(ms(10)),
            acts: Some(ms(30)),
            ..FirstStep::default()
        };
        assert_eq!(without_ai.first_step(), Some(expected));
        let at_once = marked(false, &[(Mark::Acts, 812)]);
        let expected = FirstStep {
            acts: Some(ms(12)),
            ..FirstStep::default()
        };
        assert_eq!(at_once.first_step(), Some(expected));
    }

    /// An AI that only answers, and a look before anybody ordered something, such as while they still speak.
    #[test]
    fn without_an_order_or_a_step_there_is_nothing_to_tell() {
        assert_eq!(marked(false, &ALL[..5]).first_step(), None);
        let watch = Stopwatch::default();
        watch.mark(Mark::Acts, Instant::now());
        assert_eq!(watch.first_step(), None);
        // And the next order begins anew.
        let watch = marked(true, &ALL);
        watch.order(true, Instant::now());
        assert_eq!(watch.first_step(), None);
    }

    /// The steps run while the reply is still coming. That time is none in which openctrl waited for the AI.
    #[test]
    fn the_work_between_two_steps_is_no_waiting_for_the_ai() {
        let start = Instant::now();
        let (call, ()) = Call::of(
            |_| thread::sleep(ms(150)),
            |each| {
                thread::sleep(ms(40));
                each(Step::Say("Zebra".into()));
                thread::sleep(ms(30));
                each(Step::Done(String::new()));
            },
        );
        let all = start.elapsed();
        // Some systems wake up a little early.
        assert!(call.waited >= ms(65), "{call:?}");
        // So this holds on a busy computer, too.
        assert!(call.waited + ms(295) <= all, "{call:?} in {all:?}");
        assert!(!call.only_done);
    }

    #[test]
    fn a_reply_with_nothing_but_done_is_told_apart() {
        let only_done = |steps: Vec<Step>| {
            let (call, ()) = Call::of(|_| (), |each| steps.into_iter().for_each(each));
            call.only_done
        };
        let done = || Step::Done("Zebra".into());
        assert!(only_done(vec![done()]));
        assert!(!only_done(vec![Step::Say("Zebra".into()), done()]));
        assert!(!only_done(vec![]), "a reply that broke off");
    }
}
