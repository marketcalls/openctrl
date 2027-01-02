//! Whether the speech service that the person chose can be asked right now, and whether they have read why not.
//!
//! This outlives one time of listening. Otherwise everybody who opens the bar would wait for the same refusal once more, and read about it
//! once more.

use super::Lost;
use openctrl_ui::NoService;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// A connection can be back at any moment, and a busy service has room again soon.
const SOON: Duration = Duration::from_secs(60);
/// Another key, or more credit. That takes the person, and a while.
const LATER: Duration = Duration::from_secs(5 * 60);

/// All copies are the same one.
#[derive(Clone, Default)]
pub struct Reach(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    trouble: Option<Trouble>,
    /// The connection broke in the middle of the last sentence. That happens, and the next one may come through.
    broke: bool,
    /// How often the person has changed something, such as the key.
    changes: u64,
}

struct Trouble {
    why: Lost,
    since: Instant,
    told: bool,
    /// Something has changed since, so the next sentence tries it.
    may_be_over: bool,
}

/// In the words of the bar. Nothing if that says nothing about the service.
pub fn no_service(why: Lost) -> Option<NoService> {
    Some(match why {
        Lost::Offline => NoService::Unreachable,
        Lost::TooMany => NoService::TooMany,
        Lost::Broken => NoService::Broken,
        Lost::KeyRefused => NoService::KeyRefused,
        Lost::NoCredit => NoService::NoCredit,
        Lost::NoKey => NoService::NoKey,
        Lost::KeyLocked => NoService::KeyLocked,
        Lost::CannotLoad | Lost::Crashed | Lost::NoAnswer => return None,
    })
}

impl Reach {
    /// Why nobody asks it for what was begun `now`.
    pub fn why_not(&self, now: Instant) -> Option<Lost> {
        let state = self.state();
        let trouble = state.trouble.as_ref().filter(|it| !it.may_be_over)?;
        let wait = match trouble.why {
            Lost::KeyRefused | Lost::NoCredit => LATER,
            Lost::NoKey | Lost::KeyLocked => return Some(trouble.why),
            _ => SOON,
        };
        (now.saturating_duration_since(trouble.since) < wait).then_some(trouble.why)
    }

    /// What is wrong with it, also if it is to be tried again by now.
    pub fn trouble(&self) -> Option<Lost> {
        self.state().trouble.as_ref().map(|it| it.why)
    }

    /// It did not recognize what was begun `now`.
    pub fn fails(&self, why: Lost, now: Instant) {
        let mut state = self.state();
        let why = match no_service(why) {
            Some(_) => why,
            None if !std::mem::replace(&mut state.broke, true) => return,
            None => Lost::Broken,
        };
        let before = state.trouble.take().filter(|it| it.why == why);
        state.trouble = Some(Trouble {
            why,
            since: now,
            told: before.is_some_and(|it| it.told),
            may_be_over: false,
        });
    }

    pub fn works(&self) {
        let mut state = self.state();
        (state.trouble, state.broke) = (None, false);
    }

    /// There is a key again. Whether the service takes it is another question.
    pub fn has_key(&self) {
        let mut state = self.state();
        let had_none = |it: &mut Trouble| matches!(it.why, Lost::NoKey | Lost::KeyLocked);
        state.trouble.take_if(had_none);
    }

    /// The person has changed something in the settings, or a key came late. The next sentence tries it again, and only that.
    pub fn has_changed(&self) {
        let mut state = self.state();
        state.changes += 1;
        if let Some(trouble) = &mut state.trouble {
            trouble.may_be_over = true;
        }
    }

    pub fn changes(&self) -> u64 {
        self.state().changes
    }

    /// What to tell the person, once for each trouble, if this computer `hears` them instead.
    pub fn tells(&self, hears: impl FnOnce() -> bool) -> Option<NoService> {
        let mut state = self.state();
        let trouble = state.trouble.as_mut().filter(|it| !it.told)?;
        trouble.told = hears();
        no_service(trouble.why).filter(|_| trouble.told)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn it_is_tried_again_only_now_and_then() {
        let now = Instant::now();
        for (why, wait) in [
            (Lost::Offline, SOON),
            (Lost::TooMany, SOON),
            (Lost::Broken, SOON),
            (Lost::KeyRefused, LATER),
            (Lost::NoCredit, LATER),
        ] {
            let reach = Reach::default();
            assert_eq!(reach.why_not(now), None);
            reach.fails(why, now);
            assert_eq!(reach.why_not(now), Some(why));
            assert_eq!(reach.why_not(now + wait - SECOND), Some(why));
            assert_eq!(reach.why_not(now + wait), None, "{why:?}");
            reach.fails(why, now + wait);
            assert_eq!(reach.why_not(now + wait + SECOND), Some(why), "{why:?}");
            reach.works();
            assert_eq!((reach.why_not(now), reach.trouble()), (None, None));
        }
    }

    /// Without one there is nothing to try, however long it takes.
    #[test]
    fn a_missing_key_is_not_tried_until_there_is_one() {
        let now = Instant::now();
        for why in [Lost::NoKey, Lost::KeyLocked] {
            let reach = Reach::default();
            reach.fails(why, now);
            assert_eq!(reach.why_not(now + LATER * 100), Some(why));
            reach.has_key();
            assert_eq!(reach.why_not(now), None);
        }
        let reach = Reach::default();
        reach.fails(Lost::KeyRefused, now);
        reach.has_key();
        assert_eq!(reach.why_not(now), Some(Lost::KeyRefused), "the same key");
    }

    #[test]
    fn another_key_is_tried_with_the_next_sentence() {
        let (reach, now) = (Reach::default(), Instant::now());
        reach.fails(Lost::KeyRefused, now);
        let before = reach.changes();
        reach.has_changed();
        assert_ne!(reach.changes(), before);
        assert_eq!(reach.why_not(now), None);
        reach.fails(Lost::KeyRefused, now);
        assert_eq!(reach.why_not(now), Some(Lost::KeyRefused), "only that one");
    }

    #[test]
    fn a_connection_that_breaks_once_says_nothing_about_the_next_sentence() {
        for why in [Lost::Crashed, Lost::NoAnswer] {
            let (reach, now) = (Reach::default(), Instant::now());
            reach.fails(why, now);
            assert_eq!((reach.why_not(now), reach.tells(|| true)), (None, None));
            reach.works();
            reach.fails(why, now);
            assert_eq!(reach.trouble(), None, "one came through in between");
            reach.fails(why, now);
            assert_eq!(reach.why_not(now), Some(Lost::Broken));
        }
    }

    #[test]
    fn each_trouble_is_told_once() {
        let (reach, now) = (Reach::default(), Instant::now());
        reach.fails(Lost::Offline, now);
        assert_eq!(
            reach.tells(|| false),
            None,
            "the bar says it in another way"
        );
        assert_eq!(reach.tells(|| true), Some(NoService::Unreachable));
        assert_eq!(reach.tells(|| true), None);
        reach.fails(Lost::Offline, now + SOON);
        reach.has_changed();
        reach.fails(Lost::Offline, now + SOON);
        assert_eq!(reach.tells(|| true), None, "it is still the same one");
        reach.fails(Lost::NoCredit, now + SOON);
        assert_eq!(reach.tells(|| true), Some(NoService::NoCredit));
        reach.works();
        reach.fails(Lost::NoCredit, now + SOON);
        assert_eq!(reach.tells(|| true), Some(NoService::NoCredit), "a new one");
    }
}
