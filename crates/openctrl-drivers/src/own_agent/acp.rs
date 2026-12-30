//! The common way in which many agents let another program start them and give them a task: the Agent Client Protocol.
//! Such an agent carries out the task in its own loop. openctrl only gives it the task and the one tool that it needs for it.

use super::pool::{How, Running, Wire};
use super::tool;
use super::words::Part;
use super::{
    AgentKind, EFFORTS, Heard, MOST_LETTERS, NotReady, PATIENCE, antigravity, effort, in_its_words,
    open_code, sum,
};
use crate::Offer;
use crate::level::nearest;
use openctrl_core::ai::{AiTrouble, Thought, Usage};
use openctrl_core::screen::shortened;
use serde_json::{Value, json};
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

const HERE: &str = "127.0.0.1";

const HELLO: u64 = 1;
const SESSION: u64 = 2;
const WHO: u64 = 3;
const MODEL: u64 = 4;
const THOUGHT: u64 = 5;
const TASK: u64 = 6;
const FORGET: u64 = 7;

/// What it answers if nobody is signed in.
const NOT_SIGNED_IN: i64 = -32000;
/// What it may be without openctrl having asked for it.
const TELLS: &str = "session/update";
const ASKS: &str = "session/request_permission";

fn line(id: u64, method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

fn hello() -> Value {
    let client =
        json!({"name": "openctrl", "title": "openctrl", "version": env!("CARGO_PKG_VERSION")});
    // It gets no files and no terminal from openctrl.
    let can = json!({"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false});
    line(
        HELLO,
        "initialize",
        json!({"protocolVersion": 1, "clientCapabilities": can, "clientInfo": client}),
    )
}

pub(super) fn start(
    kind: AgentKind,
    command: Command,
    how: &How,
    folder: &Path,
) -> Result<Running, String> {
    let cannot = |error: std::io::Error| format!("could not get its tool: {error}");
    let tool = tool::Tool::open(how.steps.clone()).map_err(cannot)?;
    let ready = prepare(kind, command, folder, &how.rules)?;
    let session = Session::new(kind, how, folder, &tool);
    let mut running = begin(ready, session)?;
    running.kind = Some(kind);
    running.tool = Some(tool);
    Ok(running)
}

/// A program with settings of openctrl's own, so that nothing of the person's comes along.
pub(super) struct Prepared {
    pub(super) command: Command,
    /// The folder with them. It also writes down there what it does.
    pub(super) leaves: PathBuf,
}

fn begin(ready: Prepared, wire: impl Wire + 'static) -> Result<Running, String> {
    let running = Running::start(ready.command, wire, vec![hello()]);
    match running {
        Ok(mut running) => {
            running.leaves = Some(ready.leaves);
            Ok(running)
        }
        Err(why) => {
            let _ = std::fs::remove_dir_all(ready.leaves);
            Err(why)
        }
    }
}

fn prepare(
    kind: AgentKind,
    mut command: Command,
    folder: &Path,
    rules: &str,
) -> Result<Prepared, String> {
    // The way to the tool never leaves this computer, also if everything else goes another way.
    for name in ["NO_PROXY", "no_proxy"] {
        let others = env::var(name).ok().filter(|others| !others.is_empty());
        let here = others.map_or(HERE.into(), |others| format!("{others},{HERE}"));
        command.env(name, here);
    }
    let cannot = |error: std::io::Error| format!("could not get settings of its own: {error}");
    match kind {
        AgentKind::OpenCode => open_code::prepare(command, folder, rules),
        _ => antigravity::prepare(command, folder),
    }
    .map_err(cannot)
}

/// Begins a session, chooses the model, and then takes the task.
pub(super) struct Session {
    kind: AgentKind,
    begin: Value,
    model: String,
    thought: Thought,
    number: Option<String>,
    is_ready: bool,
    /// Whether it is the agent that openctrl described, with no tools but the one of openctrl. Nothing if it has not said it yet.
    is_ours: Option<bool>,
    /// Of the requests in this session that are over.
    before: Usage,
    now: Usage,
}

impl Session {
    pub(super) fn new(kind: AgentKind, how: &How, folder: &Path, tool: &tool::Tool) -> Session {
        let mut begin = json!({"cwd": folder.join("empty"), "mcpServers": [tool.place()]});
        if kind == AgentKind::Antigravity {
            begin["_meta"] = antigravity::about_session(&how.rules);
        }
        Session {
            kind,
            begin,
            model: how.model.clone(),
            thought: how.thought,
            number: None,
            is_ready: false,
            is_ours: None,
            before: Usage::default(),
            now: Usage::default(),
        }
    }

    fn choose(&self, id: u64, what: &str, value: &str) -> Option<Value> {
        let params = json!({"sessionId": self.number.as_ref()?, "configId": what, "value": value});
        Some(line(id, "session/set_config_option", params))
    }

    fn next(&mut self, after: u64, options: &Value) -> Option<Value> {
        match after {
            SESSION if self.kind == AgentKind::OpenCode => {
                // Its own agents have tools.
                let ours = open_code::AGENT;
                self.is_ours = Some(offers(options, "mode").any(|(value, _)| value == ours));
                self.choose(WHO, "mode", ours)
            }
            SESSION | WHO => self.choose(MODEL, "model", &self.model),
            MODEL => {
                let wanted = thinks(options, self.thought);
                self.is_ready = wanted.is_none();
                let (what, value) = wanted?;
                self.choose(THOUGHT, &what, &value)
            }
            THOUGHT => {
                self.is_ready = true;
                None
            }
            _ => None,
        }
    }
}

/// The values of one of its choices, with their names.
fn offers<'a>(options: &'a Value, what: &str) -> impl Iterator<Item = (&'a str, &'a str)> {
    let options = options["configOptions"].as_array().into_iter().flatten();
    let what = what.to_string();
    let one = options.filter(move |option| option["id"] == what.as_str());
    let values = one.flat_map(|option| option["options"].as_array().into_iter().flatten());
    values.filter_map(|offer| {
        let value = offer["value"].as_str()?;
        Some((value, offer["name"].as_str().unwrap_or(value)))
    })
}

/// How long it thinks, if this model lets somebody choose that.
pub(super) fn thinks(options: &Value, thought: Thought) -> Option<(String, String)> {
    let mut all = options["configOptions"].as_array()?.iter();
    let option = all.find(|option| option["category"] == "thought_level")?;
    let what = option["id"].as_str()?;
    let is_there = |level: &str| offers(options, what).any(|(value, _)| value == level);
    let level = nearest(&EFFORTS, effort(thought), is_there)?;
    Some((what.into(), level.into()))
}

impl Wire for Session {
    fn answer(&mut self, said: &Value) -> Option<Value> {
        if said["method"] == ASKS {
            return Some(allow(self.kind, said));
        }
        if said["method"] == TELLS {
            let update = &said["params"]["update"];
            if self.kind == AgentKind::Antigravity
                && let Some(ours) = antigravity::is_ours(update)
            {
                self.is_ours = Some(ours && self.is_ours != Some(false));
            }
            return None;
        }
        let result = said.get("result")?;
        match said["id"].as_u64()? {
            HELLO => Some(line(SESSION, "session/new", self.begin.take())),
            SESSION => {
                self.number = result["sessionId"].as_str().map(String::from);
                self.next(SESSION, result)
            }
            TASK => {
                self.before = sum(self.before, self.now);
                self.now = Usage::default();
                None
            }
            id => self.next(id, result),
        }
    }

    fn request(&mut self, parts: &[Part], _: Thought) -> Option<Value> {
        if !self.is_ready || self.is_ours != Some(true) {
            return None;
        }
        let parts = parts.iter().map(|part| match part {
            Part::Text(text) => json!({"type": "text", "text": text}),
            Part::Picture(kind, file) => json!({"type": "image", "mimeType": kind, "data": file}),
        });
        let parts: Vec<_> = parts.collect();
        let params = json!({"sessionId": self.number.as_ref()?, "prompt": parts});
        Some(line(TASK, "session/prompt", params))
    }

    fn enough(&self) -> Vec<Value> {
        let Some(number) = &self.number else {
            return vec![];
        };
        let session = json!({"sessionId": number});
        let mut all =
            vec![json!({"jsonrpc": "2.0", "method": "session/cancel", "params": session})];
        if self.kind == AgentKind::OpenCode {
            // Otherwise it stays in the person's own list, with everything that was on the screen.
            all.push(line(FORGET, "session/delete", session));
        }
        all
    }

    fn used(&mut self, said: &Value) -> Option<Usage> {
        let update = &said["params"]["update"];
        if said["method"] != TELLS || update["sessionUpdate"] != "usage_update" {
            return None;
        }
        let number = |of: &Value, name: &str| of[name].as_u64().unwrap_or_default();
        let turn = &update["_meta"]["antigravity"]["turnUsage"];
        self.now = match turn.is_object() {
            true => Usage {
                sent_tokens: number(turn, "inputTokens"),
                known_tokens: number(turn, "cachedReadTokens"),
                received_tokens: number(turn, "outputTokens"),
                dollars: None,
            },
            // What the session holds, and what all of it has cost.
            false => Usage {
                sent_tokens: self.now.sent_tokens.max(number(update, "used")),
                dollars: update["cost"]["amount"]
                    .as_f64()
                    .map(|all| all - self.before.dollars.unwrap_or_default()),
                ..self.now
            },
        };
        let any = self.now.sent_tokens > 0 || self.now.dollars.is_some();
        any.then(|| sum(self.before, self.now))
    }
}

/// Only for the tool of openctrl, and each time anew.
fn allow(kind: AgentKind, asked: &Value) -> Value {
    let params = &asked["params"];
    let wanted = match is_ours(kind, &params["toolCall"]) {
        true => "allow_once",
        false => "reject_once",
    };
    let mut choices = params["options"].as_array().into_iter().flatten();
    let choice = choices.find(|choice| choice["kind"] == wanted);
    let outcome = match choice {
        Some(choice) => json!({"outcome": "selected", "optionId": choice["optionId"]}),
        None => json!({"outcome": "cancelled"}),
    };
    json!({"jsonrpc": "2.0", "id": asked["id"], "result": {"outcome": outcome}})
}

/// Whether it calls the tool of openctrl. Each of them puts something else before its name.
fn is_ours(kind: AgentKind, call: &Value) -> bool {
    let name = match kind {
        AgentKind::OpenCode => format!("openctrl_{}", tool::NAME),
        _ => format!("mcp_openctrl_{}", tool::NAME),
    };
    call["name"] == name.as_str()
}

pub(super) fn hear(kind: AgentKind, said: &Value) -> Heard {
    let params = &said["params"];
    match said["method"].as_str() {
        Some(TELLS) => return told(kind, &params["update"]),
        // It has got its answer already.
        Some(ASKS) if is_ours(kind, &params["toolCall"]) => return Heard::Nothing,
        // It wants to be allowed something, or that openctrl does something for it.
        Some(_) if said.get("id").is_some() => return Heard::OwnTool,
        Some(_) => return Heard::Nothing,
        None => {}
    }
    let id = said["id"].as_u64();
    if let Some(error) = said.get("error") {
        return match id {
            Some(FORGET) => Heard::Nothing,
            Some(MODEL) => Heard::Trouble(AiTrouble::WrongChoice(kind.no_such_model())),
            _ => Heard::Trouble(trouble(kind, error)),
        };
    }
    let result = &said["result"];
    match id {
        Some(SESSION) if kind == AgentKind::OpenCode => {
            let ours = offers(result, "mode").any(|(value, _)| value == open_code::AGENT);
            match ours {
                true => Heard::Nothing,
                false => keeps_its_tools(kind),
            }
        }
        Some(TASK) => match result["stopReason"].as_str() {
            Some("max_tokens") => Heard::TooLong,
            Some("refusal") => Heard::Declined,
            Some("cancelled") => Heard::Trouble(AiTrouble::BrokenReply),
            _ => Heard::End,
        },
        _ => Heard::Nothing,
    }
}

fn keeps_its_tools(kind: AgentKind) -> Heard {
    Heard::Trouble(AiTrouble::WrongChoice(kind.keeps_its_tools()))
}

fn told(kind: AgentKind, update: &Value) -> Heard {
    match update["sessionUpdate"].as_str().unwrap_or_default() {
        "agent_message_chunk" => match update["content"]["text"].as_str() {
            // It says so in words when it could not begin at all.
            Some(words) if words.trim_start().starts_with('\u{26a0}') => {
                let words = words.trim_start().trim_start_matches('\u{26a0}');
                Heard::Trouble(in_its_words(kind, words))
            }
            Some(words) => Heard::Words(words.into()),
            None => Heard::Nothing,
        },
        "tool_call" if is_ours(kind, update) => Heard::Calls,
        "tool_call" => Heard::OwnTool,
        "available_commands_update"
            if kind == AgentKind::Antigravity && antigravity::is_ours(update) == Some(false) =>
        {
            keeps_its_tools(kind)
        }
        _ => Heard::Nothing,
    }
}

fn trouble(kind: AgentKind, error: &Value) -> AiTrouble {
    if error["code"] == NOT_SIGNED_IN {
        return AiTrouble::WrongChoice(kind.not_signed_in());
    }
    let words = error["message"].as_str().unwrap_or_default();
    let words = words.trim_start_matches("Internal error: ");
    let small = words.to_lowercase();
    let is_limit = [
        "resource_exhausted",
        "quota",
        "limit reached",
        "usage limit",
    ];
    if error["data"]["errorName"] == "provider.free-limit"
        || is_limit.iter().any(|limit| small.contains(limit))
    {
        let words = in_its_words(kind, words);
        return match words {
            AiTrouble::Other(words) => AiTrouble::Limit(words),
            other => other,
        };
    }
    let is_long = [
        "context window",
        "context length",
        "maximum context",
        "too long",
    ];
    if is_long.iter().any(|long| small.contains(long)) {
        return AiTrouble::TooLong(shortened(words, MOST_LETTERS));
    }
    if error["data"]["status"] == 429 {
        return AiTrouble::Wait(A_PAUSE, format!("The service of {} is busy.", kind.name()));
    }
    in_its_words(kind, words)
}

const A_PAUSE: Duration = Duration::from_secs(5);

/// Begins a session without a task, only to learn which models it can choose.
pub(super) struct Asks {
    kind: AgentKind,
    folder: Arc<Path>,
    number: Option<String>,
}

impl Wire for Asks {
    fn answer(&mut self, said: &Value) -> Option<Value> {
        let result = said.get("result")?;
        match said["id"].as_u64()? {
            HELLO => {
                let params = json!({"cwd": self.folder.join("empty"), "mcpServers": []});
                Some(line(SESSION, "session/new", params))
            }
            SESSION => {
                self.number = result["sessionId"].as_str().map(String::from);
                None
            }
            _ => None,
        }
    }

    fn request(&mut self, _: &[Part], _: Thought) -> Option<Value> {
        None
    }

    fn enough(&self) -> Vec<Value> {
        let forget = self
            .number
            .as_ref()
            .filter(|_| self.kind == AgentKind::OpenCode);
        let forget =
            forget.map(|number| line(FORGET, "session/delete", json!({"sessionId": number})));
        forget.into_iter().collect()
    }

    fn used(&mut self, _: &Value) -> Option<Usage> {
        None
    }
}

pub(super) fn offers_of(
    kind: AgentKind,
    command: Command,
    folder: &Path,
) -> Result<Vec<Offer>, NotReady> {
    let name = kind.name();
    let failed = |why: String| NotReady::Failed(format!("{name} {why}"));
    let ready = prepare(kind, command, folder, "").map_err(failed)?;
    let asks = Asks {
        kind,
        folder: folder.into(),
        number: None,
    };
    let running = begin(ready, asks).map_err(failed)?;
    let end = Instant::now() + PATIENCE;
    while let Some(rest) = end.checked_duration_since(Instant::now())
        && let Ok(said) = running.lines.recv_timeout(rest)
    {
        if let Some(answer) = offered(kind, &said) {
            return answer;
        }
    }
    Err(NotReady::Failed(format!("{name} did not answer.")))
}

/// Nothing if this line does not say it yet.
pub(super) fn offered(kind: AgentKind, said: &Value) -> Option<Result<Vec<Offer>, NotReady>> {
    let id = said["id"].as_u64()?;
    if let Some(error) = said.get("error") {
        if error["code"] == NOT_SIGNED_IN {
            return Some(Err(NotReady::NotSignedIn));
        }
        let why = format!(
            "{} could not say which models it has. Is it up to date?",
            kind.name()
        );
        return Some(Err(NotReady::Failed(why)));
    }
    if id != SESSION {
        return None;
    }
    let result = &said["result"];
    let mut models = result["configOptions"].as_array().into_iter().flatten();
    let now = models.find(|option| option["id"] == "model");
    let now = now.and_then(|option| option["currentValue"].as_str());
    let mut all: Vec<Offer> = offers(result, "model")
        .map(|(id, name)| Offer {
            id: id.into(),
            name: name.into(),
            sees: sees(kind, id),
            uses_tools: Some(true),
            price: None,
        })
        .collect();
    // The one that the person uses there comes first.
    all.sort_by_key(|offer| Some(offer.id.as_str()) != now);
    if all.is_empty() {
        let why = format!(
            "{} has no model that it can use. Set one up there first.",
            kind.name()
        );
        return Some(Err(NotReady::Failed(why)));
    }
    Some(Ok(all))
}

/// Whether a model understands pictures, if somebody knows it.
pub(super) fn sees(kind: AgentKind, model: &str) -> Option<bool> {
    match kind {
        AgentKind::OpenCode => open_code::sees(model),
        _ => Some(true),
    }
}
