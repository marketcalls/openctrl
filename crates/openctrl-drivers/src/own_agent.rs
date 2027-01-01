//! The person's own coding agent as the AI: its program answers, under its own sign-in, which openctrl never sees.
//!
//! Its own tools are off, because whatever they do never comes past the safety rules. Some agents only think, and get every request
//! of a task anew. Others carry out the task in their own loop, and openctrl is the one tool that they have.

mod acp;
mod antigravity;
mod claude_code;
mod codex;
mod home;
mod lead;
#[cfg(test)]
mod lead_tests;
mod open_code;
mod pool;
mod said;
mod sign_in;
#[cfg(test)]
mod tests;
mod tool;
mod words;

use crate::Offer;
use crate::level::LONG_SILENCE;
use crate::trouble::Failure;
use lead::Live;
use openctrl_core::ai::{Ai, AiTrouble, Reply, Request, Step, Thought, Usage};
use openctrl_core::screen::{Signal, Trouble, shortened};
use openctrl_core::steps;
use pool::{How, Pool, Running};
use said::Said;
use serde_json::Value;
use std::fmt;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use words::Mark;

/// How often the stop signal is looked at while nothing arrives.
const LOOK: Duration = Duration::from_millis(20);
/// For as long as an agent may say nothing at all. What it thinks is not always told, and that can take a while.
const SILENCE: Duration = Duration::from_secs(120);
/// To say which models there are. A person waits in front of the settings.
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AgentKind {
    ClaudeCode,
    Codex,
    Antigravity,
    OpenCode,
}

/// What a line of the agent means.
#[derive(Debug, PartialEq)]
enum Heard {
    Nothing,
    /// It begins a new message. What it wrote before was not its answer yet.
    Message,
    Words(String),
    /// It begins to call the tool of openctrl.
    Calls,
    /// Not all of them can be switched off.
    OwnTool,
    Trouble(AiTrouble),
    /// The reply ended early, because it was too long.
    TooLong,
    Declined,
    End,
}

/// Why an agent cannot be used now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotReady {
    NotSignedIn,
    /// In words for the person.
    Failed(String),
}

impl AgentKind {
    pub const ALL: [AgentKind; 4] = [
        AgentKind::ClaudeCode,
        AgentKind::Codex,
        AgentKind::Antigravity,
        AgentKind::OpenCode,
    ];

    pub fn name(self) -> &'static str {
        match self {
            AgentKind::ClaudeCode => "Claude Code",
            AgentKind::Codex => "Codex",
            AgentKind::Antigravity => "Antigravity",
            AgentKind::OpenCode => "OpenCode",
        }
    }

    /// Whether a plan pays for everything. In OpenCode the person can also connect services that cost money for every use, and it
    /// says too late what they cost.
    pub fn is_on_a_plan(self) -> bool {
        self != AgentKind::OpenCode
    }

    /// What a person should know before they choose it.
    pub fn about(self) -> &'static str {
        match self {
            AgentKind::ClaudeCode | AgentKind::Codex => {
                "openctrl thinks with it, on the plan that you have. No API key is needed."
            }
            AgentKind::Antigravity => {
                "openctrl lets it do your tasks, on the plan that you have. No API key is needed. Google keeps what it is \
                 sent, also from your screen, and may improve its products with it, unless you switch that off in Antigravity."
            }
            AgentKind::OpenCode => {
                "openctrl lets it do your tasks, with the services that you connected there. No API key is needed here. Some \
                 of its free models learn from what they are sent, also from your screen."
            }
        }
    }

    /// Whether it carries out a task in its own loop. Google does not allow that Antigravity is used as a mere way to its models.
    fn leads(self) -> bool {
        matches!(self, AgentKind::Antigravity | AgentKind::OpenCode)
    }

    pub fn named(name: &str) -> Option<AgentKind> {
        AgentKind::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// Where its program is on this computer. Nothing if it is not there.
    pub fn find(self) -> Option<PathBuf> {
        home::find(self)
    }

    /// The models of the person's plan, the best one for openctrl first. Blocks for a second or two, and costs nothing.
    pub fn offers(self, program: &Path, folder: &Path) -> Result<Vec<Offer>, NotReady> {
        let failed = |why: String| NotReady::Failed(why);
        let program = home::command(program, folder).map_err(failed)?;
        match self {
            AgentKind::ClaudeCode => claude_code::offers(program),
            AgentKind::Codex => codex::offers(program),
            _ => acp::offers_of(self, program, folder),
        }
    }

    /// Whether openctrl may start its sign-in. Anthropic lets no other app offer that.
    pub fn starts_sign_in(self) -> bool {
        self == AgentKind::Codex
    }

    /// The page on which the person signs in. Its own program makes it, and waits there until they are done. openctrl learns that
    /// from [`AgentKind::offers`]. Blocks for a moment.
    pub fn sign_in(self, program: &Path, folder: &Path) -> Result<String, String> {
        if !self.starts_sign_in() {
            return Err(self.not_signed_in());
        }
        let cannot = |error| format!("{} could not start its sign-in: {error}.", self.name());
        sign_in::start(home::command(program, folder)?).map_err(cannot)
    }

    fn hear(self, line: &Value) -> Heard {
        match self {
            AgentKind::ClaudeCode => claude_code::hear(line),
            AgentKind::Codex => codex::hear(line),
            _ => acp::hear(self, line),
        }
    }

    /// Whoever is not signed in does that in the program itself.
    fn not_signed_in(self) -> String {
        let name = self.name();
        format!("{name} is not signed in. Open {name} once, sign in there, and try again.")
    }

    /// openctrl does not learn what its replies cost then, and could not hold the limit for a day.
    fn pays_by_use(self) -> String {
        let name = self.name();
        let service = match self {
            AgentKind::ClaudeCode => "Anthropic",
            AgentKind::Codex => "OpenAI",
            AgentKind::Antigravity => "Google Gemini",
            AgentKind::OpenCode => "a service",
        };
        format!(
            "{name} does not use a plan here, but something that costs money for every use. Sign in there with your plan. Or \
             choose {service} in the settings and enter your key, and I keep to your limit for a day."
        )
    }

    fn keeps_its_tools(self) -> String {
        let name = self.name();
        format!(
            "{name} does not switch its own tools off here, so openctrl can’t keep you safe with it. Update {name}, or choose \
             another AI in the settings."
        )
    }

    fn no_such_model(self) -> String {
        format!(
            "{} does not offer this model with your plan. Choose another one.",
            self.name()
        )
    }
}

/// An agent on this computer, and one of the models of its plan.
pub struct OwnAgent {
    kind: AgentKind,
    model: String,
    pool: Arc<Pool>,
    silence: Duration,
    /// So that nothing on the screen can pretend to be the person. New for every task.
    mark: Mark,
    /// The one that carries out the task, between two requests.
    live: Mutex<Option<Live>>,
    used: Mutex<Vec<Arc<Mutex<Usage>>>>,
}

impl OwnAgent {
    /// `folder` belongs to openctrl. The agent works there, so that it finds no project and no instructions of the person.
    pub fn new(kind: AgentKind, program: &Path, folder: &Path, model: &str) -> OwnAgent {
        OwnAgent::with(kind, model, Pool::of(kind, program, folder))
    }

    fn with(kind: AgentKind, model: &str, pool: Arc<Pool>) -> OwnAgent {
        OwnAgent {
            kind,
            model: model.trim().into(),
            pool,
            silence: SILENCE,
            mark: Mark::new(),
            live: Mutex::default(),
            used: Mutex::default(),
        }
    }

    /// Starts one for the next request, if it is known by now what that one needs. Returns at once.
    pub fn warm_up(&self) {
        self.pool.prepare_again(&self.model);
    }

    fn how(&self, request: &Request) -> How {
        let leads = self.kind.leads();
        How {
            model: self.model.clone(),
            thought: request.thought,
            rules: words::rules(request, self.sees(), leads),
            steps: match leads {
                true => steps::list_at_once(self.sees(), request.hears, request.presents),
                false => Value::Null,
            },
        }
    }

    /// Everything that this one uses, beginning with a guess.
    fn count(&self, running: &Running, guess: Usage) {
        let used = running.used();
        *used.lock().unwrap_or_else(PoisonError::into_inner) = guess;
        self.used().push(used);
    }

    fn ask_once(
        &self,
        request: &Request,
        signal: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
        handed: &mut usize,
    ) -> Result<String, Failure> {
        go_on(signal)?;
        let how = self.how(request);
        let running = self.pool.take(&how).map_err(|why| self.gone(&why))?;
        self.count(&running, words::guess(request, &how.rules));
        self.pool.prepare(how);
        self.listen(&running, request, signal, each, handed)
    }

    fn listen(
        &self,
        running: &Running,
        request: &Request,
        signal: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
        handed: &mut usize,
    ) -> Result<String, Failure> {
        let parts = words::parts(request, &self.mark, false);
        let mut asked = false;
        let mut said = Said::after(crate::talk::last_number(request));
        let mut heard = Instant::now();
        let silence = silence(request.thought, self.silence);
        loop {
            go_on(signal)?;
            asked = asked || running.ask(&parts, request.thought);
            let line = match running.lines.recv_timeout(LOOK) {
                Ok(line) => line,
                Err(RecvTimeoutError::Timeout) if heard.elapsed() < silence => continue,
                Err(RecvTimeoutError::Timeout) => return Err(self.is_silent()),
                Err(RecvTimeoutError::Disconnected) => return Err(self.gone(ENDED)),
            };
            heard = Instant::now();
            let news = match self.kind.hear(&line) {
                Heard::Nothing => continue,
                Heard::Message => {
                    said.next_message();
                    continue;
                }
                Heard::Words(words) => said.add(&words),
                Heard::OwnTool | Heard::Calls => return Err(Failure::useless(OWN_TOOL.into())),
                Heard::Trouble(trouble) => return Err(self.trouble(trouble)),
                Heard::TooLong => return Err(Failure::too_long()),
                Heard::Declined => return Err(Failure::declined()),
                Heard::End => said.end(),
            };
            for step in news.steps {
                go_on(signal)?;
                *handed += 1;
                if each(step).is_break() {
                    return Ok(said.first(*handed));
                }
            }
            match news.end {
                Some(Ok(())) => return Ok(said.text()),
                Some(Err(failure)) => return Err(failure),
                None => {}
            }
        }
    }

    /// Something that is over in a moment may be tried once more.
    fn trouble(&self, trouble: AiTrouble) -> Failure {
        match trouble {
            AiTrouble::BrokenReply => Failure::broken(),
            trouble => Failure::last(trouble),
        }
    }

    fn is_silent(&self) -> Failure {
        let words = format!("{} did not answer in time.", self.kind.name());
        Failure::last(AiTrouble::Unreachable(words))
    }

    fn gone(&self, why: &str) -> Failure {
        let words = format!("{} {why}", self.kind.name());
        Failure {
            again: Some(Duration::ZERO),
            ..Failure::last(AiTrouble::Other(words))
        }
    }

    fn used(&self) -> std::sync::MutexGuard<'_, Vec<Arc<Mutex<Usage>>>> {
        self.used.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn sum(&self) -> Usage {
        let used = self.used();
        let each = used
            .iter()
            .map(|used| *used.lock().unwrap_or_else(PoisonError::into_inner));
        each.fold(Usage::default(), sum)
    }
}

fn sum(one: Usage, other: Usage) -> Usage {
    let dollars = [one.dollars, other.dollars];
    Usage {
        sent_tokens: one.sent_tokens + other.sent_tokens,
        known_tokens: one.known_tokens + other.known_tokens,
        received_tokens: one.received_tokens + other.received_tokens,
        dollars: (dollars.iter().any(Option::is_some)).then(|| dollars.iter().flatten().sum()),
    }
}

/// What came on top. A guess can turn out too high, and nothing is ever given back.
fn since(before: Usage, now: Usage) -> Usage {
    Usage {
        sent_tokens: now.sent_tokens.saturating_sub(before.sent_tokens),
        known_tokens: now.known_tokens.saturating_sub(before.known_tokens),
        received_tokens: now.received_tokens.saturating_sub(before.received_tokens),
        dollars: now
            .dollars
            .map(|all| (all - before.dollars.unwrap_or_default()).max(0.0)),
    }
}

const OWN_TOOL: &str = "You began to use a tool, so your reply was ended there. You have none here, and openctrl allows none. Reply \
    with the JSON object alone: openctrl carries out the steps in it.";
const ENDED: &str = "ended before it had answered. Open it once and see whether it works there.";

/// A pause does not end the reply. Whoever gets the steps waits with them.
fn go_on(signal: &Signal) -> Result<(), Failure> {
    match signal.check() {
        Err(Trouble::Stopped) => Err(Failure::last(AiTrouble::Stopped)),
        _ => Ok(()),
    }
}

impl Ai for OwnAgent {
    fn ask(
        &self,
        request: &Request,
        signal: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Result<Reply, AiTrouble> {
        if request.turns.is_empty() {
            return Err(AiTrouble::Other("Nothing was asked.".into()));
        }
        let before = self.sum();
        let mut handed = 0;
        let ask = match self.kind.leads() {
            true => OwnAgent::lead,
            false => OwnAgent::ask_once,
        };
        let mut end = ask(self, request, signal, each, &mut handed);
        if handed == 0 && matches!(&end, Err(failure) if failure.again.is_some()) {
            end = ask(self, request, signal, each, &mut handed);
        }
        let text = end.map_err(|failure| failure.trouble)?;
        let usage = since(before, self.sum());
        Ok(Reply { text, usage })
    }

    /// Without a price if a plan pays for it.
    fn used(&self) -> Usage {
        self.sum()
    }

    fn sees(&self) -> bool {
        match self.kind {
            AgentKind::OpenCode => open_code::sees(&self.model) == Some(true),
            _ => true, // all the models of these plans do
        }
    }
}

impl fmt::Debug for OwnAgent {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.debug_struct("OwnAgent")
            .field("kind", &self.kind)
            .field("model", &self.model)
            .finish()
    }
}

const MOST_LETTERS: usize = 300;

/// Something that openctrl has no words for.
fn in_its_words(kind: AgentKind, words: &str) -> AiTrouble {
    let name = kind.name();
    let words = words.trim();
    AiTrouble::Other(match words {
        "" => format!("{name} had a problem and did not say which."),
        words => format!("{name} says: {}", shortened(words, MOST_LETTERS)),
    })
}

const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// How long the agent may say nothing at all while it thinks.
fn silence(thought: Thought, usual: Duration) -> Duration {
    match thought >= Thought::VeryMuch {
        true => usual.max(LONG_SILENCE),
        false => usual,
    }
}

/// How long the agent may think, in the word that all of them use.
fn effort(thought: Thought) -> &'static str {
    match thought {
        Thought::Little => "low",
        Thought::More => "medium",
        Thought::Much => "high",
        Thought::VeryMuch => "xhigh",
        Thought::Most => "max",
    }
}
