//! Asks a decision model: which control fits an order, and whether one press is all of it.
//!
//! Three services have such models, each with an address and a form of its own. A request holds the masked order, what was done for it,
//! and the names of the controls, and never a picture. Nothing that the service writes is ever passed on, because it could repeat what
//! was sent: whoever gets a trouble from here finds only words of openctrl in it.

mod question;
mod service;
#[cfg(test)]
mod tests;

use crate::network::{LineTrouble, Network};
use crate::offers;
use crate::provider::Provider;
use crate::trouble;
use openctrl_core::ai::{
    AiTrouble, DecisionModel, DecisionRequest, Entry, Goal, LONGEST_DECISION, Pick, Picked, Sorted,
    Sure, Usage, Who,
};
use openctrl_core::decisions::{DecisionsFrom, KeyOf};
use openctrl_core::privacy::Masked;
use openctrl_core::screen::{ControlId, Signal, Trouble};
use question::{Asked, fits, pick, which_press, who, who_and_press};
use rig_reqwest::reqwest::header::CONTENT_TYPE;
use rig_reqwest::reqwest::{Error, RequestBuilder};
use serde_json::Value;
use service::Said;
use std::fmt;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How often the stop signal is looked at while nothing arrives.
const LOOK: Duration = Duration::from_millis(20);
/// An answer that came too late is of no use any more, but it was paid, and only it says how much it was.
const FOR_THE_BILL: Duration = Duration::from_secs(5);
/// For a new key. A person waits for it, and the first request of a connection takes longer.
const TO_TRY_A_KEY: Duration = Duration::from_secs(15);
/// An answer has a few thousand letters at most.
const LONGEST_ANSWER: usize = 1_000_000;
/// Fewer than in most texts, because an estimate should rather be too high.
const LETTERS_IN_A_TOKEN: usize = 3;

impl Provider {
    /// The company that a key belongs to. Somebody who has a key there for their AI needs no second one, because both have the same name
    /// in the key store.
    pub fn of_key(key: KeyOf) -> Provider {
        let name = match key {
            KeyOf::Google => "Google Gemini",
            KeyOf::OpenAi => "OpenAI",
            KeyOf::OpenRouter => "OpenRouter",
        };
        Provider::known(name).expect("all three are in the list of services")
    }
}

/// A decision model at one of the services, with the person's key for it.
pub struct DecisionService {
    from: DecisionsFrom,
    company: Provider,
    key: String,
    /// How long anybody waits for an answer, with everything that it takes to get there.
    patience: Duration,
    tally: Arc<Tally>,
}

/// Without the key.
impl fmt::Debug for DecisionService {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "DecisionService({})", self.from.name())
    }
}

/// What each request used. Until the service has told it, this is an estimate.
#[derive(Default)]
struct Tally(Mutex<Vec<Usage>>);

impl Tally {
    fn entries(&self) -> MutexGuard<'_, Vec<Usage>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn sum(&self) -> Usage {
        let add = |all: Usage, one: &Usage| Usage {
            sent_tokens: all.sent_tokens + one.sent_tokens,
            known_tokens: all.known_tokens + one.known_tokens,
            received_tokens: all.received_tokens + one.received_tokens,
            dollars: match (all.dollars, one.dollars) {
                (None, None) => None,
                (all, one) => Some(all.unwrap_or_default() + one.unwrap_or_default()),
            },
        };
        self.entries().iter().fold(Usage::default(), add)
    }
}

/// The place of one request in it.
struct Bill {
    tally: Arc<Tally>,
    place: usize,
}

type Received = Result<(u16, Vec<u8>), Error>;

impl Bill {
    fn new(tally: &Arc<Tally>, estimate: Usage) -> Bill {
        let mut entries = tally.entries();
        entries.push(estimate);
        Bill {
            tally: tally.clone(),
            place: entries.len() - 1,
        }
    }

    /// What this request used after all. Without news from the service, the estimate stays.
    fn settle(&self, from: DecisionsFrom, received: &Received) -> Usage {
        let mut entries = self.tally.entries();
        let Some(entry) = entries.get_mut(self.place) else {
            return Usage::default();
        };
        if let Some(usage) = used(from, received) {
            *entry = usage;
        }
        *entry
    }
}

/// Nothing if nobody knows. Whoever refuses takes no money, and what never left costs nothing.
fn used(from: DecisionsFrom, received: &Received) -> Option<Usage> {
    match received {
        Ok((200..300, body)) => {
            let json: Value = serde_json::from_slice(body).ok()?;
            let is_refused = json["error"].is_object();
            service::usage(from, &json).or(is_refused.then(Usage::default))
        }
        Ok(_) => Some(Usage::default()),
        Err(error) => (error.is_connect() || error.is_builder()).then(Usage::default),
    }
}

fn go_on(signal: &Signal) -> Result<(), AiTrouble> {
    match signal.check() {
        Err(Trouble::Stopped) => Err(AiTrouble::Stopped),
        _ => Ok(()),
    }
}

/// What came back, and what it cost.
struct Answer {
    json: Value,
    usage: Usage,
}

impl DecisionModel for DecisionService {
    fn from(&self) -> DecisionsFrom {
        self.from
    }

    fn pick(
        &self,
        request: &DecisionRequest,
        goal: Goal,
        signal: &Signal,
    ) -> Result<Picked, AiTrouble> {
        let nothing_to_press = goal == Goal::Whole && request.controls.is_empty();
        if nothing_to_press || !fits(request) {
            return Ok(Picked {
                pick: Sure::new(Pick::Nothing, 1.0),
                usage: Usage::default(),
            });
        }
        let asked = which_press(request, goal);
        let answer = self.ask(&asked, self.patience, signal)?;
        let press = asked.questions.first().ok_or(AiTrouble::BrokenReply)?;
        Ok(Picked {
            pick: self.read(&answer, press.name, Pick::Nothing, |chosen| {
                pick(request, goal, chosen)
            })?,
            usage: answer.usage,
        })
    }

    fn sort(&self, request: &DecisionRequest, signal: &Signal) -> Result<Sorted, AiTrouble> {
        if request.controls.is_empty() || !fits(request) {
            return Ok(Sorted {
                who: Sure::new(Who::Ai, 1.0),
                pick: Sure::new(Pick::Nothing, 1.0),
                usage: Usage::default(),
            });
        }
        let asked = who_and_press(request);
        let answer = self.ask(&asked, self.patience, signal)?;
        let [kind, press] = &asked.questions[..] else {
            return Err(AiTrouble::BrokenReply);
        };
        Ok(Sorted {
            who: self.read(&answer, kind.name, Who::Ai, who)?,
            pick: self.read(&answer, press.name, Pick::Nothing, |chosen| {
                pick(request, Goal::Whole, chosen)
            })?,
            usage: answer.usage,
        })
    }

    fn used(&self) -> Usage {
        self.tally.sum()
    }
}

impl DecisionService {
    pub fn new(from: DecisionsFrom, key: &str) -> DecisionService {
        DecisionService {
            from,
            company: Provider::of_key(from.key()),
            key: key.trim().into(),
            patience: LONGEST_DECISION,
            tally: Arc::default(),
        }
    }

    #[cfg(test)]
    fn at(mut self, address: &str, patience: Duration) -> DecisionService {
        self.company.address = url::Url::parse(address).unwrap();
        self.patience = patience;
        self
    }

    /// Whether the service answers with this key. One small question with made-up words, which costs far less than a cent. Blocks for some
    /// seconds.
    pub fn try_key(&self) -> Result<(), AiTrouble> {
        let entry = |number, text| Entry {
            control: ControlId(number),
            text: Masked::fixed(text),
        };
        let request = DecisionRequest {
            order: Masked::fixed("open the calendar"),
            done: vec![],
            controls: vec![
                entry(1, "Button \"Calendar\""),
                entry(2, "Button \"Notes\""),
            ],
        };
        let asked = which_press(&request, Goal::Whole);
        let answer = self.ask(&asked, TO_TRY_A_KEY, &Signal::default())?;
        let is_read = |it: &question::Question| service::said(self.from, &answer.json, it.name);
        match asked.questions.iter().all(|it| is_read(it).is_some()) {
            true => Ok(()),
            false => Err(AiTrouble::BrokenReply),
        }
    }

    /// `otherwise` is what it means that the model did not want to answer. Nobody is sure of that.
    fn read<T>(
        &self,
        answer: &Answer,
        question: &str,
        otherwise: T,
        meaning: impl Fn(&str) -> Option<T>,
    ) -> Result<Sure<T>, AiTrouble> {
        let said = service::said(self.from, &answer.json, question);
        match said.ok_or(AiTrouble::BrokenReply)? {
            Said::Declined => Ok(Sure::new(otherwise, 0.0)),
            Said::Chosen { option, certainty } => {
                let meaning = meaning(&option).ok_or(AiTrouble::BrokenReply)?;
                Ok(Sure::new(meaning, certainty))
            }
        }
    }

    /// One request, and never a second one.
    fn ask(&self, asked: &Asked, patience: Duration, signal: &Signal) -> Result<Answer, AiTrouble> {
        self.company.check_key(&self.key)?;
        go_on(signal)?;
        let until = Instant::now() + patience;
        let network = Network::get()?;
        let body = service::body(self.from, asked).to_string();
        let tokens = body.len().div_ceil(LETTERS_IN_A_TOKEN) as u64;
        let bill = Bill::new(&self.tally, service::estimate(self.from, tokens));
        let request = self.request(network, body, patience + FOR_THE_BILL);
        let (send, received) = channel();
        let from = self.from;
        let asks = network.runtime.spawn(async move {
            let received = offers::read(request, LONGEST_ANSWER).await;
            let usage = bill.settle(from, &received);
            let _ = send.send((received, usage));
        });
        let (received, usage) = loop {
            if let Err(stopped) = go_on(signal) {
                asks.abort();
                return Err(stopped);
            }
            let rest = until.saturating_duration_since(Instant::now());
            if rest.is_zero() {
                let words = format!("{} did not answer in time.", self.company.name);
                return Err(AiTrouble::Unreachable(words));
            }
            match received.recv_timeout(LOOK.min(rest)) {
                Ok(received) => break received,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err(AiTrouble::BrokenReply),
            }
        };
        let (status, body) = received.map_err(|error| {
            network.lost();
            let line = LineTrouble::of(&error).unwrap_or(LineTrouble::Nobody);
            trouble::no_answer(line, &self.company).trouble
        })?;
        let json = self.answer(status, &body)?;
        Ok(Answer { json, usage })
    }

    fn request(&self, network: &Network, body: String, longest: Duration) -> RequestBuilder {
        let address = self.company.address.as_str().trim_end_matches('/');
        let path = service::path(self.from);
        let request = network
            .client(self.company.is_local())
            .post(format!("{address}/{path}"))
            .header(CONTENT_TYPE, "application/json")
            .timeout(longest)
            .body(body);
        match self.from.key() {
            KeyOf::Google => request.header("x-goog-api-key", &self.key),
            KeyOf::OpenAi | KeyOf::OpenRouter => request.bearer_auth(&self.key),
        }
    }

    fn answer(&self, status: u16, body: &[u8]) -> Result<Value, AiTrouble> {
        let json: Value = serde_json::from_slice(body).unwrap_or_default();
        let failure = match status {
            200..300 if json["answers"].is_null() && json["error"].is_object() => {
                trouble::gave_up(&json, &self.company, &self.key)
            }
            200..300 => return Ok(json),
            _ => trouble::refusal(status, body, &self.company, &self.key),
        };
        Err(self.in_own_words(failure.trouble, status))
    }

    /// The words of the service are left out. They are about models and requests, and could repeat what was sent.
    fn in_own_words(&self, trouble: AiTrouble, status: u16) -> AiTrouble {
        let company = &self.company.name;
        let is_over_another = self.from.key() == KeyOf::OpenRouter;
        match trouble {
            // There it means that somebody did not like the words.
            AiTrouble::Other(_) | AiTrouble::WrongChoice(_)
                if status == 403 && !is_over_another =>
            {
                AiTrouble::WrongChoice(format!(
                    "This key may not use the model of {company} that decides."
                ))
            }
            AiTrouble::WrongChoice(_) if is_over_another => AiTrouble::WrongChoice(format!(
                "{company} has nobody for {} who keeps nothing of what is sent.",
                self.from.name()
            )),
            AiTrouble::WrongChoice(_) => AiTrouble::WrongChoice(format!(
                "{company} does not offer the model that decides to this key."
            )),
            AiTrouble::Limit(_) => AiTrouble::Limit(format!(
                "The credit at {company} is used up, or a limit is reached."
            )),
            AiTrouble::Wait(time, _) if status == 429 => {
                AiTrouble::Wait(time, format!("{company} takes no more requests right now."))
            }
            AiTrouble::Wait(time, _) => {
                AiTrouble::Wait(time, format!("{company} has a problem right now."))
            }
            AiTrouble::TooLong(_) => {
                AiTrouble::TooLong(format!("This was more than {company} reads at once."))
            }
            AiTrouble::Other(_) | AiTrouble::Unreachable(_) => {
                AiTrouble::Other(format!("{company} did not take this question."))
            }
            AiTrouble::UselessReply(_) | AiTrouble::Endless => AiTrouble::BrokenReply,
            AiTrouble::KeyMissing
            | AiTrouble::KeyRefused
            | AiTrouble::NoInternet
            | AiTrouble::BrokenReply
            | AiTrouble::Stopped => trouble,
        }
    }
}
