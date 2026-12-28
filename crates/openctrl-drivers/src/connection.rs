//! One way to an AI: a service, a key and a model.

use crate::network::{Line, Network};
use crate::provider::{Provider, Speaks};
use crate::reading::{News, Reading};
use crate::talk;
use crate::trouble::{self, Failure};
use futures_util::StreamExt;
use openctrl_core::ai::{Ai, AiTrouble, Reply, Request, Step, Usage};
use openctrl_core::screen::{Signal, Trouble};
use rig_core::catalog::Catalog;
use rig_core::completion::CompletionRequest;
use rig_core::operation::Completion;
use rig_core::providers::anthropic::AnthropicConfig;
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::wire::{Auth, Dialect, OPENROUTER};
use rig_core::streaming::Relayed;
use rig_core::{DynModel, ErrorReport};
use std::fmt;
use std::ops::ControlFlow;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};
use tokio::task::AbortHandle;

/// How often the stop signal is looked at while nothing arrives.
const LOOK: Duration = Duration::from_millis(20);
/// A model on this computer may first have to be loaded from the disk.
const SILENCE: Duration = Duration::from_secs(60);
const SILENCE_HERE: Duration = Duration::from_secs(300);

const COMMON: Dialect = Dialect::gateway("openai-compatible", "", "");

/// A service, the person's key for it, and a model.
pub struct Connection {
    provider: Provider,
    key: String,
    model: String,
    /// How long the service may say nothing at all before openctrl gives up.
    silence: Duration,
}

impl Connection {
    /// An empty key is fine for a model server that needs none.
    pub fn new(provider: Provider, key: &str, model: &str) -> Connection {
        Connection {
            silence: match provider.is_local() {
                true => SILENCE_HERE,
                false => SILENCE,
            },
            provider,
            key: key.trim().into(),
            model: model.trim().into(),
        }
    }

    #[cfg(test)]
    pub(crate) fn provider(&self) -> &Provider {
        &self.provider
    }

    #[cfg(test)]
    pub(crate) fn silent_for(mut self, silence: Duration) -> Connection {
        self.silence = silence;
        self
    }

    fn check_key(&self) -> Result<(), AiTrouble> {
        if self.key.is_empty() && self.provider.speaks != Speaks::Common {
            return Err(AiTrouble::KeyMissing);
        }
        // Such a key could not even be sent, and the message about it might repeat it.
        match self.key.bytes().all(|letter| letter.is_ascii_graphic()) {
            true => Ok(()),
            false => Err(AiTrouble::KeyRefused),
        }
    }

    pub(crate) fn model(&self, line: Line) -> DynModel<Completion> {
        let address = self.provider.address.as_str().trim_end_matches('/');
        let key = self.key.as_str();
        let model = self.model.as_str();
        let silence = Some(self.silence);
        match self.provider.speaks {
            Speaks::Anthropic => {
                let service = AnthropicConfig::new(key)
                    .with_base_url(address)
                    .connect(line);
                service.completion(model).with_idle_timeout(silence).erase()
            }
            Speaks::OpenAi => {
                let service = OpenAIConfig::new(key).with_base_url(address).connect(line);
                let mut model = service.responses(model).with_idle_timeout(silence);
                // Otherwise the service keeps every reply for 30 days.
                model.wire = model.wire.with_store(false);
                // The place that the service has for rules is paid in full every time. As a message, it knows them again.
                model.wire = model.wire.with_system_instructions_as_messages();
                model.erase()
            }
            Speaks::OpenRouter | Speaks::Common => {
                let dialect = match self.provider.speaks {
                    Speaks::OpenRouter => &OPENROUTER,
                    _ => &COMMON,
                };
                let service = OpenAIConfig::with_key(dialect, key)
                    .with_base_url(address)
                    .with_auth(Auth::OptionalBearer)
                    .connect(line);
                service.chat(model).with_idle_timeout(silence).erase()
            }
        }
    }

    /// One request, and everything that comes back.
    pub(crate) fn once(
        &self,
        request: CompletionRequest,
        signal: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
        so_far: &mut SoFar,
    ) -> Result<String, Failure> {
        let network = Network::get().map_err(Failure::last)?;
        let line = network.line(self.provider.is_local());
        let model = self.model(line.clone());
        let (pieces, _running) = send(network, model, request);
        let reading = &mut so_far.reading;
        loop {
            go_on(signal)?;
            let piece = match pieces.recv_timeout(LOOK) {
                Err(RecvTimeoutError::Timeout) => continue,
                Ok(Ok(piece)) => reading.take(piece),
                // The line is gone. That does not matter if everything was here before.
                Ok(Err(_)) | Err(_) if reading.whole().is_some() => {
                    return Ok(reading.first(so_far.handed));
                }
                Ok(Err(report)) => {
                    let line = line.trouble();
                    return Err(trouble::understand(
                        &report,
                        line,
                        &self.provider,
                        &self.key,
                        reading.began,
                    ));
                }
                Err(RecvTimeoutError::Disconnected) => return Err(Failure::broken()),
            };
            let (steps, end) = match piece {
                News::Nothing => continue,
                News::Steps(steps) => (steps, None),
                News::StepsAndFailure(steps, failure) => (steps, Some(Err(failure))),
                News::GaveUp(error) => {
                    return Err(trouble::gave_up(&error, &self.provider, &self.key));
                }
                News::Whole(step, text) => (step.into_iter().collect(), Some(Ok(text))),
            };
            for step in steps {
                go_on(signal)?;
                so_far.handed += 1;
                if each(step).is_break() {
                    return Ok(reading.first(so_far.handed));
                }
            }
            if let Some(end) = end {
                return end;
            }
        }
    }
}

/// What came of one request, also if it failed.
#[derive(Default)]
pub(crate) struct SoFar {
    reading: Reading,
    handed: usize,
}

/// Ends the request as soon as nobody listens any more.
pub(crate) struct Running(AbortHandle);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub(crate) fn send(
    network: &Network,
    model: DynModel<Completion>,
    request: CompletionRequest,
) -> (Receiver<Result<Relayed, ErrorReport>>, Running) {
    let (pieces, receiver) = channel();
    let task = network.runtime.spawn(async move {
        let mut reply = match model.stream(request) {
            Ok(reply) => reply.into_relay(),
            Err(error) => {
                let _ = pieces.send(Err(error.report()));
                return;
            }
        };
        while let Some(piece) = reply.next().await {
            if pieces.send(piece).is_err() {
                return;
            }
        }
    });
    (receiver, Running(task.abort_handle()))
}

/// A pause does not end the reply. Whoever gets the steps waits with them.
fn go_on(signal: &Signal) -> Result<(), Failure> {
    match signal.check() {
        Err(Trouble::Stopped) => Err(Failure::last(AiTrouble::Stopped)),
        _ => Ok(()),
    }
}

fn wait(time: Duration, signal: &Signal) -> Result<(), Failure> {
    let end = Instant::now() + time;
    loop {
        go_on(signal)?;
        match end.checked_duration_since(Instant::now()) {
            Some(rest) if !rest.is_zero() => std::thread::sleep(rest.min(LOOK)),
            _ => return Ok(()),
        }
    }
}

impl Ai for Connection {
    /// Asks for the front page of the service, without a key. The answer does not matter, only that the line is open then.
    /// The first use of the network takes some hundredths of a second, so that happens in a thread of its own.
    fn warm_up(&self) {
        if self.check_key().is_err() {
            return;
        }
        let local = self.provider.is_local();
        let mut address = self.provider.address.clone();
        address.set_path("/");
        let warm = move || {
            if let Ok(network) = Network::get() {
                let request = network.client(local).head(address);
                network.runtime.spawn(request.send());
            }
            Catalog::builtin();
        };
        // If there is no thread for it, the first request is a little slower.
        let _ = std::thread::Builder::new().spawn(warm);
    }

    fn ask(
        &self,
        request: &Request,
        signal: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Result<Reply, AiTrouble> {
        let request = talk::request(request, self.provider.speaks)
            .ok_or(AiTrouble::Other("Nothing was asked.".into()))?;
        self.check_key()?;
        let mut usage = Usage::default();
        let mut first_try = true;
        loop {
            let mut so_far = SoFar::default();
            let end = self.once(request.clone(), signal, each, &mut so_far);
            self.add(&so_far.reading.usage, &mut usage);
            match end {
                Ok(text) => return Ok(Reply { text, usage }),
                Err(Failure {
                    again: Some(time), ..
                }) if first_try && so_far.handed == 0 => {
                    wait(time, signal).map_err(|failure| failure.trouble)?;
                    first_try = false;
                }
                Err(failure) => return Err(failure.trouble),
            }
        }
    }
}

impl Connection {
    /// A second try is paid for too.
    fn add(&self, one: &rig_core::completion::Usage, all: &mut Usage) {
        let mut usage = Usage {
            sent_tokens: one.input_tokens.unwrap_or_default(),
            known_tokens: one.cached_input_tokens.unwrap_or_default(),
            received_tokens: one.output_tokens.unwrap_or_default(),
            dollars: None,
        };
        let kept = one.cache_creation_input_tokens.unwrap_or_default();
        usage.dollars = match self.provider.prices(&self.model) {
            Some(prices) if one.is_reported() => Some(prices.of(&usage, kept)),
            // Half a price would look like a whole one.
            _ => one
                .cost
                .filter(|cost| cost.is_complete())
                .map(|cost| cost.total),
        };
        all.sent_tokens += usage.sent_tokens;
        all.known_tokens += usage.known_tokens;
        all.received_tokens += usage.received_tokens;
        if let Some(dollars) = usage.dollars {
            *all.dollars.get_or_insert_default() += dollars;
        }
    }
}

impl fmt::Debug for Connection {
    /// Without the key. Only whether there is one.
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.debug_struct("Connection")
            .field("provider", &self.provider.name)
            .field("address", &self.provider.address.as_str())
            .field("model", &self.model)
            .field("has_key", &!self.key.is_empty())
            .finish()
    }
}
