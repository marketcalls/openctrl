//! Which sources work. One that refuses the key or has no credit is left alone for a while, so that no order waits for it, and the person
//! hears of each trouble once.

use openctrl_core::ai::{AiTrouble, DecisionModel, DecisionRequest, Goal, Picked, Sorted, Usage};
use openctrl_core::decisions::{DecisionsFrom, KeyOf};
use openctrl_core::screen::Signal;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// A key that is refused, or has no credit, stays like that for longer. Whoever adds credit in the meantime only waits so long, or says
/// once more how openctrl should decide.
const LONG_REST: Duration = Duration::from_secs(60 * 60);
/// For a service that is slow or has a problem.
const SHORT_REST: Duration = Duration::from_secs(5 * 60);
/// The first time that it stays silent. Each order that asks it again waits a second for nothing.
const FIRST_REST: Duration = Duration::from_secs(60);
/// An answer that takes so long is there in time, and no help any more.
const SLOW: Duration = Duration::from_millis(800);
/// Of a shorter one, the person would hear that something else decides now, and by then it is over.
const WORTH_TELLING: Duration = Duration::from_secs(60);
/// So often in a row. Until then each order asks it again, because one odd or slow answer says little.
const MOST_IN_A_ROW: u32 = 3;
const TOO_SLOW: &str = "It answers so slowly that it saves no time.";

/// Each window and each task has the same one, because a key that works again can come from any of them.
static SHARED: LazyLock<Arc<Health>> = LazyLock::new(Arc::default);

#[derive(Default)]
pub struct Health(Mutex<State>);

#[derive(Default)]
struct State {
    sources: Vec<(DecisionsFrom, OfOne)>,
    /// Why the key store gives no key away, until it does so again. The person has heard it, or hears it next.
    closed: Option<String>,
    news: Option<News>,
}

#[derive(Default)]
struct OfOne {
    rests_until: Option<Instant>,
    /// Why it rests, or did so the last time.
    trouble: Option<AiTrouble>,
    failed_in_a_row: u32,
    slow_in_a_row: u32,
    told: Vec<Kind>,
}

/// What the person has not heard yet.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum News {
    Trouble {
        from: DecisionsFrom,
        trouble: AiTrouble,
        /// It is not asked for a good while.
        rests: bool,
    },
    KeyStore(String),
}

/// The person hears of each kind once, until it worked again in between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Key,
    Credit,
    NotOffered,
    Slow,
    NoInternet,
    Odd,
}

impl Kind {
    /// Nothing if it says nothing about the service.
    fn of(trouble: &AiTrouble) -> Option<Kind> {
        Some(match trouble {
            AiTrouble::Stopped => return None,
            AiTrouble::NoInternet => Kind::NoInternet,
            AiTrouble::KeyMissing | AiTrouble::KeyRefused => Kind::Key,
            AiTrouble::Limit(_) => Kind::Credit,
            AiTrouble::WrongChoice(_) => Kind::NotOffered,
            AiTrouble::Unreachable(_) | AiTrouble::Wait(..) => Kind::Slow,
            AiTrouble::TooLong(_)
            | AiTrouble::BrokenReply
            | AiTrouble::UselessReply(_)
            | AiTrouble::Endless
            | AiTrouble::Other(_) => Kind::Odd,
        })
    }

    /// Then it is the same for each model that is asked with this key. They are all at the same company.
    fn is_about_the_company(self) -> bool {
        matches!(self, Kind::Key | Kind::Credit | Kind::Slow)
    }

    /// So once for each start of openctrl is enough, and nobody hears of it when it is over.
    fn comes_and_goes(self) -> bool {
        matches!(self, Kind::Slow | Kind::NoInternet)
    }
}

impl News {
    fn comes_and_goes(&self) -> bool {
        match self {
            News::Trouble { trouble, .. } => Kind::of(trouble).is_some_and(Kind::comes_and_goes),
            News::KeyStore(_) => false,
        }
    }
}

impl State {
    fn of(&mut self, from: DecisionsFrom) -> &mut OfOne {
        let place = self.sources.iter().position(|(it, _)| *it == from);
        let place = place.unwrap_or_else(|| {
            self.sources.push((from, OfOne::default()));
            self.sources.len() - 1
        });
        &mut self.sources[place].1
    }

    /// The person has not heard it, so they can hear it the next time.
    fn drops_what_comes_and_goes(&mut self) {
        if let Some(News::Trouble { from, .. }) = self.news.take_if(|news| news.comes_and_goes()) {
            self.of(from).told.retain(|kind| !kind.comes_and_goes());
        }
    }
}

impl Health {
    pub fn shared() -> Arc<Health> {
        SHARED.clone()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Those that are not asked for a while.
    pub fn at_rest(&self) -> Vec<DecisionsFrom> {
        self.at_rest_at(Instant::now())
    }

    fn at_rest_at(&self, now: Instant) -> Vec<DecisionsFrom> {
        let state = self.state();
        let rests = |it: &OfOne| it.rests_until.is_some_and(|until| now < until);
        let all = state.sources.iter().filter(|(_, it)| rests(it));
        all.map(|(from, _)| *from).collect()
    }

    /// Why this one is not asked at the moment. Nothing if it is.
    pub(super) fn trouble(&self, from: DecisionsFrom) -> Option<AiTrouble> {
        let rests = self.at_rest().contains(&from);
        rests.then(|| self.state().of(from).trouble.clone())?
    }

    /// It answered, and this took so long.
    fn answered_at(&self, from: DecisionsFrom, took: Duration, now: Instant) {
        let slow = self.worked(from, took);
        if slow >= MOST_IN_A_ROW {
            self.failed_at(from, &AiTrouble::Unreachable(TOO_SLOW.into()), now);
        }
    }

    /// How often it was slow by now, one time after the other.
    fn worked(&self, from: DecisionsFrom, took: Duration) -> u32 {
        let mut state = self.state();
        if matches!(&state.news, Some(News::Trouble { from: it, .. }) if *it == from) {
            state.drops_what_comes_and_goes();
        }
        let it = state.of(from);
        it.rests_until = None;
        it.failed_in_a_row = 0;
        it.slow_in_a_row = match took >= SLOW {
            true => it.slow_in_a_row + 1,
            false => 0,
        };
        it.told.retain(|kind| kind.comes_and_goes());
        it.slow_in_a_row
    }

    pub fn failed(&self, from: DecisionsFrom, trouble: &AiTrouble) {
        self.failed_at(from, trouble, Instant::now());
    }

    fn failed_at(&self, from: DecisionsFrom, trouble: &AiTrouble, now: Instant) {
        let Some(kind) = Kind::of(trouble) else {
            return;
        };
        let mut state = self.state();
        let it = state.of(from);
        // That says nothing about the service.
        it.failed_in_a_row += u32::from(kind != Kind::NoInternet);
        let rest = match (kind, trouble) {
            (Kind::Key | Kind::Credit | Kind::NotOffered, _) => Some(LONG_REST),
            (_, AiTrouble::Wait(time, _)) => Some((*time).min(SHORT_REST)),
            (Kind::NoInternet, _) => None,
            (Kind::Slow, _) if it.failed_in_a_row == 1 && it.slow_in_a_row == 0 => Some(FIRST_REST),
            (Kind::Slow, _) => Some(SHORT_REST),
            _ if it.failed_in_a_row >= MOST_IN_A_ROW => Some(SHORT_REST),
            _ => None,
        };
        let is_known = it.told.contains(&kind);
        let same = |it: &DecisionsFrom| {
            *it == from || (kind.is_about_the_company() && it.key() == from.key())
        };
        for other in DecisionsFrom::ALL.into_iter().filter(same) {
            let it = state.of(other);
            it.rests_until = rest.map(|rest| now + rest).or(it.rests_until);
            it.trouble = Some(trouble.clone());
        }
        // One odd answer helps nobody to know. Only one after the other means that something is wrong.
        if is_known || (kind == Kind::Odd && rest.is_none()) {
            return;
        }
        for other in DecisionsFrom::ALL.into_iter().filter(same) {
            state.of(other).told.push(kind);
        }
        state.news = Some(News::Trouble {
            from,
            trouble: trouble.clone(),
            rests: rest.is_some_and(|rest| rest >= WORTH_TELLING),
        });
    }

    /// The system does not say whether there is a key, or does not give it away.
    pub(super) fn key_store_is_closed(&self, why: String) {
        let mut state = self.state();
        if state.closed.replace(why.clone()).is_none() {
            state.news = Some(News::KeyStore(why));
        }
    }

    pub(super) fn key_was_read(&self) {
        self.state().closed = None;
    }

    /// Why no key could be read the last time. Whether there is one can be known all the same.
    pub(super) fn why_no_key(&self) -> Option<String> {
        self.state().closed.clone()
    }

    /// The person is being told of this trouble right now, so it is no news for them.
    pub(super) fn has_told(&self, from: DecisionsFrom, trouble: &AiTrouble) {
        self.failed(from, trouble);
        self.state().news = None;
    }

    /// What the person has not heard yet. After this they have. If the end of their order has no room for it, it waits, unless it will
    /// be over by then.
    pub(super) fn news(&self, has_room: bool) -> Option<News> {
        let mut state = self.state();
        if !has_room {
            state.drops_what_comes_and_goes();
            return None;
        }
        state.news.take()
    }

    /// There is another key of this company, or none any more. What was wrong with the one before says nothing about it.
    pub fn has_new_key(&self, whose: KeyOf) {
        let mut state = self.state();
        state.sources.retain(|(from, _)| from.key() != whose);
        let is_old =
            |news: &News| matches!(news, News::Trouble { from, .. } if from.key() == whose);
        if state.news.as_ref().is_some_and(is_old) {
            state.news = None;
        }
    }

    /// The person says so, such as after adding credit.
    pub fn is_to_be_tried_again(&self) {
        *self.state() = State::default();
    }

    /// Asks unless this source rests, and remembers how that went.
    fn watch<T>(
        &self,
        from: DecisionsFrom,
        ask: impl FnOnce() -> Result<T, AiTrouble>,
    ) -> Result<T, AiTrouble> {
        if self.at_rest().contains(&from) {
            let why = format!("{} is not asked for a while.", from.name());
            return Err(AiTrouble::Other(why));
        }
        let begin = Instant::now();
        let answer = ask();
        match &answer {
            Ok(_) => self.answered_at(from, begin.elapsed(), Instant::now()),
            Err(trouble) => self.failed(from, trouble),
        }
        answer
    }
}

/// A source of which openctrl remembers whether it works.
pub(super) struct Watched {
    model: Arc<dyn DecisionModel>,
    health: Arc<Health>,
}

impl Watched {
    pub(super) fn new(model: Arc<dyn DecisionModel>, health: Arc<Health>) -> Watched {
        Watched { model, health }
    }
}

impl DecisionModel for Watched {
    fn from(&self) -> DecisionsFrom {
        self.model.from()
    }

    fn pick(
        &self,
        request: &DecisionRequest,
        goal: Goal,
        signal: &Signal,
    ) -> Result<Picked, AiTrouble> {
        let ask = || self.model.pick(request, goal, signal);
        self.health.watch(self.from(), ask)
    }

    fn sort(&self, request: &DecisionRequest, signal: &Signal) -> Result<Sorted, AiTrouble> {
        let ask = || self.model.sort(request, signal);
        self.health.watch(self.from(), ask)
    }

    fn used(&self) -> Usage {
        self.model.used()
    }
}

#[cfg(test)]
mod tests;
