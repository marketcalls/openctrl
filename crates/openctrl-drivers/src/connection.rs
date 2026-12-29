//! One way to an AI: a service, a key and a model.

use crate::bill::{self, Bill};
use crate::network::{Line, Network};
use crate::provider::{Prices, Provider, Speaks};
use crate::reading::{News, Reading};
use crate::talk;
use crate::thinking::{Original, Originals};
use crate::trouble::{self, Failure};
use futures_util::future::{Either, select};
use futures_util::{Stream, StreamExt};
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
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::oneshot;
use tokio::time::timeout;

/// How often the stop signal is looked at while nothing arrives.
const LOOK: Duration = Duration::from_millis(20);
/// A model on this computer may first have to be loaded from the disk.
const SILENCE: Duration = Duration::from_secs(60);
const SILENCE_HERE: Duration = Duration::from_secs(300);
/// How long a reply that nobody needs any more is read on, and how long the service may say nothing in that time. Usually
/// only the end is missing, which takes some thousandths of a second. More words would only cost more.
const READ_ON: Duration = Duration::from_secs(2);
const READ_ON_SILENCE: Duration = Duration::from_millis(500);

const COMMON: Dialect = Dialect::gateway("openai-compatible", "", "");

/// A service, the person's key for it, and a model.
pub struct Connection {
    /// Its address can turn out to lack its end.
    provider: Mutex<Provider>,
    key: String,
    model: String,
    /// How long the service may say nothing at all before openctrl gives up.
    silence: Duration,
    wants_thinking: bool,
    /// Whether it understands pictures, until it refuses one.
    sees: AtomicBool,
    /// Of every request so far, also of those that failed.
    bills: Mutex<Vec<Bill>>,
    /// The replies in the talk that is going on, with what the AI thought.
    originals: Mutex<Originals>,
}

impl Connection {
    /// An empty key is fine for a model server that needs none.
    pub fn new(provider: Provider, key: &str, model: &str) -> Connection {
        Connection {
            silence: match provider.is_local() {
                true => SILENCE_HERE,
                false => SILENCE,
            },
            wants_thinking: provider.wants_thinking(),
            sees: AtomicBool::new(!provider.is_near()),
            provider: Mutex::new(provider),
            key: key.trim().into(),
            model: model.trim().into(),
            bills: Mutex::default(),
            originals: Mutex::default(),
        }
    }

    pub(crate) fn provider(&self) -> Provider {
        self.its_provider().clone()
    }

    fn its_provider(&self) -> MutexGuard<'_, Provider> {
        self.provider.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(test)]
    pub(crate) fn silent_for(mut self, silence: Duration) -> Connection {
        self.silence = silence;
        self
    }

    #[cfg(test)]
    pub(crate) fn that_sees(self) -> Connection {
        self.sees.store(true, Ordering::Relaxed);
        self
    }

    #[cfg(test)]
    pub(crate) fn that_wants_thinking(mut self) -> Connection {
        self.wants_thinking = true;
        self
    }

    fn check_key(&self) -> Result<(), AiTrouble> {
        self.its_provider().check_key(&self.key)
    }

    fn prices(&self) -> Option<Prices> {
        self.its_provider().prices(&self.model)
    }

    fn originals(&self) -> MutexGuard<'_, Originals> {
        self.originals
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn bills(&self) -> MutexGuard<'_, Vec<Bill>> {
        self.bills.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn model(&self, provider: &Provider, line: Line) -> DynModel<Completion> {
        let address = provider.address.as_str().trim_end_matches('/');
        let key = self.key.as_str();
        let model = self.model.as_str();
        let silence = Some(self.silence);
        match provider.speaks {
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
                let dialect = match provider.speaks {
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
        go_on(signal)?;
        let network = Network::get().map_err(Failure::last)?;
        let aside = so_far.aside.clone();
        aside.bill.about(&request);
        self.bills().push(aside.bill.clone());
        let provider = self.provider();
        let line = network.line(provider.is_local(), aside.bill.clone());
        let model = self.model(&provider, line.clone());
        let (pieces, _listener) = send(network, model, request, aside, signal.clone());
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
                    if line.is_some() {
                        network.lost();
                    }
                    return Err(trouble::understand(
                        &report,
                        line,
                        &provider,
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
                    return Err(trouble::gave_up(&error, &provider, &self.key));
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

    /// Once more, if the first try broke off at once.
    fn ask_here(
        &self,
        request: &Request,
        signal: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Result<Reply, Failure> {
        let provider = self.provider();
        let speaks = provider.speaks;
        // One service and the templates of some local models insist on it, and the others with this format do not mind. Whoever
        // takes back what the AI thought would miss it in a reply that it never wrote.
        let in_turn = speaks == Speaks::Common && !self.wants_thinking;
        let plain = talk::request(request, speaks, in_turn, self.sees())
            .ok_or_else(|| Failure::last(AiTrouble::Other("Nothing was asked.".into())))?;
        self.check_key().map_err(Failure::last)?;
        let mut ready = plain.clone();
        let mut with_thinking = self.wants_thinking
            && self
                .originals()
                .put_back(&mut ready, &talk::replies(request), speaks);
        // A second try is paid for too.
        let mut bills = vec![];
        let mut first_try = true;
        loop {
            let mut so_far = SoFar::default();
            let end = self.once(ready.clone(), signal, each, &mut so_far);
            bills.push(so_far.aside.bill);
            match end {
                Ok(text) => {
                    let last = bills.last().filter(|_| provider.is_local());
                    if let Some(tokens) = last.and_then(Bill::cut_at) {
                        return Err(Failure::cut(tokens));
                    }
                    self.originals()
                        .add(plain.chat_history, &text, so_far.aside.original);
                    let usage = bill::sum(&bills, self.prices());
                    return Ok(Reply { text, usage });
                }
                Err(failure) if failure.refused && with_thinking && so_far.handed == 0 => {
                    self.originals().forget();
                    ready = plain.clone();
                    with_thinking = false;
                }
                Err(Failure {
                    again: Some(time), ..
                }) if first_try && so_far.handed == 0 => {
                    wait(time, signal)?;
                    first_try = false;
                }
                Err(failure) => {
                    let about_it = matches!(
                        failure.trouble,
                        AiTrouble::WrongChoice(_) | AiTrouble::Other(_)
                    );
                    // No service says it in the same way. If it was about something else, the next request says so again.
                    let had_picture = request.picture.is_some() || request.kept.is_some();
                    if had_picture && about_it && so_far.handed == 0 {
                        self.sees.store(false, Ordering::Relaxed);
                    }
                    return Err(failure);
                }
            }
        }
    }
}

/// What came of one request, also if it failed.
#[derive(Default)]
pub(crate) struct SoFar {
    reading: Reading,
    handed: usize,
    aside: Aside,
}

/// What a reply brings besides its steps. The network fills it in, also after nobody listens any more.
#[derive(Clone, Default)]
struct Aside {
    bill: Bill,
    original: Original,
}

impl Aside {
    fn take(&self, piece: &Relayed) {
        self.bill.take(piece);
        self.original.take(piece);
    }
}

type Piece = Result<Relayed, ErrorReport>;

/// Without the second part, nobody listens any more.
fn send(
    network: &Network,
    model: DynModel<Completion>,
    request: CompletionRequest,
    aside: Aside,
    signal: Signal,
) -> (Receiver<Piece>, oneshot::Receiver<()>) {
    let (pieces, receiver) = channel();
    let (listener, listening) = oneshot::channel();
    network.runtime.spawn(async move {
        match model.stream(request) {
            Ok(reply) => pass_on(reply.into_relay(), pieces, listener, aside, signal).await,
            Err(error) => {
                let _ = pieces.send(Err(error.report()));
            }
        }
    });
    (receiver, listening)
}

/// Reads a reply for as long as somebody listens.
async fn pass_on(
    mut reply: impl Stream<Item = Piece> + Unpin,
    pieces: Sender<Piece>,
    mut listener: oneshot::Sender<()>,
    aside: Aside,
    signal: Signal,
) {
    let mut nobody = pin!(listener.closed());
    loop {
        match select(&mut nobody, reply.next()).await {
            Either::Left(_) => return read_on(reply, aside, signal).await,
            Either::Right((None, _)) => return,
            Either::Right((Some(piece), _)) => {
                if let Ok(piece) = &piece {
                    aside.take(piece);
                }
                let _ = pieces.send(piece);
            }
        }
    }
}

/// Most services tell only at the very end what was used, so this reads the end of a reply that nobody needs any more.
async fn read_on(mut reply: impl Stream<Item = Piece> + Unpin, aside: Aside, signal: Signal) {
    let begin = Instant::now();
    let mut heard = begin;
    while begin.elapsed() < READ_ON && heard.elapsed() < READ_ON_SILENCE && go_on(&signal).is_ok() {
        match timeout(LOOK, reply.next()).await {
            Ok(Some(Ok(piece))) => {
                heard = Instant::now();
                aside.take(&piece);
            }
            Ok(_) => return,
            Err(_) => {}
        }
    }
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
        let provider = self.provider();
        let local = provider.is_local();
        let mut address = provider.address;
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
        let first = match self.ask_here(request, signal, each) {
            Err(failure) if failure.no_service => failure,
            end => return end.map_err(|failure| failure.trouble),
        };
        let here = self.provider();
        let Some(further) = here.further() else {
            return Err(first.trouble);
        };
        *self.its_provider() = further;
        let end = self.ask_here(request, signal, each);
        if end.is_err() {
            *self.its_provider() = here;
        }
        end.map_err(|failure| match failure.no_service {
            // There is nothing either, and the person knows only the first address.
            true => first.trouble,
            false => failure.trouble,
        })
    }

    fn used(&self) -> Usage {
        bill::sum(&self.bills(), self.prices())
    }

    /// Nearly all models of the services do. Many on a computer do not, and some of their servers leave the picture out without a
    /// word. Then the AI would make up what is in it.
    fn sees(&self) -> bool {
        self.sees.load(Ordering::Relaxed)
    }
}

impl fmt::Debug for Connection {
    /// Without the key. Only whether there is one.
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let provider = self.provider();
        f.debug_struct("Connection")
            .field("provider", &provider.name)
            .field("address", &provider.address.as_str())
            .field("model", &self.model)
            .field("has_key", &!self.key.is_empty())
            .finish()
    }
}
