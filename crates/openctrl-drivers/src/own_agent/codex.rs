//! Codex: how it is started, what it is sent and what its lines mean. From the documentation of its app server, read on 2026-12-30.

use super::pool::{How, Running, Wire};
use super::words::Part;
use super::{AgentKind, Heard, NotReady, PATIENCE, effort, in_its_words};
use crate::Offer;
use openctrl_core::ai::{AiTrouble, Thought, Usage};
use serde_json::{Map, Value, json};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

const HELLO: u64 = 1;
const THREAD: u64 = 2;
const TURN: u64 = 3;
const ACCOUNT: u64 = 4;
const MODELS: u64 = 5;
const CONFIG: u64 = 6;
const ENOUGH: u64 = 7;
const SIGN_IN: u64 = 8;
const A_PAUSE: Duration = Duration::from_secs(5);

/// Its own tools, and what fills the request with things that openctrl does not need.
const OFF: [&str; 19] = [
    "shell_tool",
    "unified_exec",
    "apps",
    "plugins",
    "remote_plugin",
    "browser_use",
    "browser_use_external",
    "in_app_browser",
    "computer_use",
    "image_generation",
    "multi_agent",
    "goals",
    "view_image",
    "tool_suggest",
    "sleep_tool",
    "hooks",
    "memories",
    "model_catalog_lookup",
    "skill_mcp_dependency_install",
];

fn hello() -> [Value; 2] {
    let version = env!("CARGO_PKG_VERSION");
    let client = json!({"name": "openctrl", "title": "openctrl", "version": version});
    // Without the second one, it does not know `environments`.
    let params = json!({"clientInfo": client, "capabilities": {"experimentalApi": true}});
    [
        json!({"id": HELLO, "method": "initialize", "params": params}),
        json!({"method": "initialized"}),
    ]
}

pub(super) fn start(mut command: Command, how: &How, folder: &Path) -> Result<Running, String> {
    command.args(SERVES);
    let mut first = hello().to_vec();
    first.push(whose());
    first.push(json!({"id": CONFIG, "method": "config/read", "params": {"includeLayers": false}}));
    Running::start(command, Codex::new(how, folder), first)
}

/// The person may have a program that hears about every reply. It must not hear about these.
const SERVES: [&str; 3] = ["app-server", "-c", "notify=[]"];

/// Asks who is signed in.
fn whose() -> Value {
    json!({"id": ACCOUNT, "method": "account/read", "params": {"refreshToken": false}})
}

/// Whether a plan pays.
fn has_a_plan(account: &Value) -> Result<(), NotReady> {
    match account["account"]["type"].as_str() {
        Some("chatgpt") => Ok(()),
        Some(_) => Err(NotReady::Failed(AgentKind::Codex.pays_by_use())),
        None => Err(NotReady::NotSignedIn),
    }
}

/// Whether nobody hears about its replies.
fn tells_nobody(config: &Value) -> bool {
    let notify = &config["notify"];
    notify.is_null() || notify.as_array().is_some_and(Vec::is_empty)
}

/// Whether it has no place where it could run or read anything.
fn has_no_place(thread: &Value) -> bool {
    let places = thread["environments"].as_array();
    places.is_some_and(Vec::is_empty)
}

/// Waits for its settings, begins a thread, and then takes one request.
pub(super) struct Codex {
    begin: Value,
    thread: Option<String>,
    turn: Option<String>,
}

impl Codex {
    pub(super) fn new(how: &How, folder: &Path) -> Codex {
        let mut config: Map<String, Value> = OFF
            .iter()
            .map(|what| (format!("features.{what}"), json!(false)))
            .collect();
        let others = [
            ("web_search", json!("disabled")),
            ("notify", json!([])),
            ("project_doc_max_bytes", json!(0)),
            ("include_apps_instructions", json!(false)),
            ("include_environment_context", json!(false)),
            ("include_permissions_instructions", json!(false)),
            ("skills.include_instructions", json!(false)),
            // Its helpers stay on the list of tools with anything less.
            (
                "features.multi_agent_v2",
                json!({"enabled": false, "disable_native_tools": true}),
            ),
            (
                "tools.experimental_request_user_input.enabled",
                json!(false),
            ),
        ];
        config.extend(others.map(|(name, value)| (name.into(), value)));
        let begin = json!({
            "model": how.model,
            "cwd": folder.join("empty"),
            // It has no place to run something. If it finds one: it may change nothing, and nobody is asked.
            "environments": [],
            "sandbox": "read-only",
            "approvalPolicy": "never",
            "ephemeral": true,
            "baseInstructions": how.rules,
            "config": config,
        });
        Codex {
            begin,
            thread: None,
            turn: None,
        }
    }
}

impl Wire for Codex {
    fn answer(&mut self, line: &Value) -> Option<Value> {
        let result = &line["result"];
        let id = |of: &Value| of["id"].as_str().map(String::from);
        match line["id"].as_u64() {
            Some(CONFIG) if tells_nobody(&result["config"]) && !result.is_null() => {
                // Each one by its name. An empty list changes nothing.
                let servers = result["config"]["mcp_servers"].as_object();
                let names = servers.into_iter().flat_map(Map::keys);
                let off: Map<String, Value> = names
                    .map(|name| (name.clone(), json!({"enabled": false})))
                    .collect();
                self.begin["config"]["mcp_servers"] = Value::Object(off);
                let params = self.begin.take();
                return Some(json!({"id": THREAD, "method": "thread/start", "params": params}));
            }
            Some(THREAD) if has_no_place(&result["thread"]) => self.thread = id(&result["thread"]),
            Some(TURN) => self.turn = id(&result["turn"]),
            _ => {}
        }
        None
    }

    fn request(&mut self, parts: &[Part], thought: Thought) -> Option<Value> {
        let thread = self.thread.as_ref()?;
        let parts: Vec<Value> = parts
            .iter()
            .map(|part| match part {
                Part::Text(text) => json!({"type": "text", "text": text}),
                Part::Picture(kind, file) => {
                    json!({"type": "image", "url": format!("data:{kind};base64,{file}")})
                }
            })
            .collect();
        Some(json!({
            "id": TURN,
            "method": "turn/start",
            "params": {"threadId": thread, "input": parts, "effort": effort(thought), "environments": []},
        }))
    }

    fn enough(&self) -> Vec<Value> {
        let (Some(thread), Some(turn)) = (&self.thread, &self.turn) else {
            return vec![];
        };
        vec![json!({
            "id": ENOUGH,
            "method": "turn/interrupt",
            "params": {"threadId": thread, "turnId": turn},
        })]
    }

    fn used(&mut self, line: &Value) -> Option<Usage> {
        if line["method"] != "thread/tokenUsage/updated" {
            return None;
        }
        let usage = line.pointer("/params/tokenUsage/last")?;
        let number = |name: &str| usage[name].as_u64().unwrap_or_default();
        Some(Usage {
            sent_tokens: number("inputTokens"),
            known_tokens: number("cachedInputTokens"),
            received_tokens: number("outputTokens"),
            dollars: None,
        })
    }
}

fn keeps_something(line: &Value) -> bool {
    match line["id"].as_u64() {
        Some(CONFIG) => !tells_nobody(&line["result"]["config"]),
        Some(THREAD) => !has_no_place(&line["result"]["thread"]),
        _ => false,
    }
}

/// It has read the settings of the person just before this. So what it refuses here are the ones from openctrl.
fn does_not_know_the_settings(line: &Value) -> bool {
    let words = line["error"]["message"].as_str().unwrap_or_default();
    line["id"] == THREAD && words.starts_with("failed to load configuration")
}

const TOO_OLD: &str = "This Codex does not know a setting that openctrl needs to keep you safe. It is probably too old: type \
                       “codex update” in a terminal. Or choose another AI in the settings.";

fn keeps_its_tools() -> Heard {
    Heard::Trouble(AiTrouble::WrongChoice(AgentKind::Codex.keeps_its_tools()))
}

pub(super) fn hear(line: &Value) -> Heard {
    let params = &line["params"];
    let Some(method) = line["method"].as_str() else {
        return match line["error"].as_object() {
            // The end of a reply that was over by itself.
            Some(_) if line["id"] == ENOUGH => Heard::Nothing,
            Some(_) if does_not_know_the_settings(line) => {
                Heard::Trouble(AiTrouble::WrongChoice(TOO_OLD.into()))
            }
            Some(_) => Heard::Trouble(trouble(&line["error"])),
            None if keeps_something(line) => keeps_its_tools(),
            None if line["id"] == ACCOUNT => match has_a_plan(&line["result"]) {
                Ok(()) => Heard::Nothing,
                Err(NotReady::NotSignedIn) => {
                    Heard::Trouble(AiTrouble::WrongChoice(AgentKind::Codex.not_signed_in()))
                }
                Err(NotReady::Failed(why)) => Heard::Trouble(AiTrouble::WrongChoice(why)),
            },
            None => Heard::Nothing,
        };
    };
    if line.get("id").is_some() {
        // It wants to be allowed something, or that openctrl does something for it.
        return Heard::OwnTool;
    }
    match method {
        // Of the servers that are switched off, it says nothing.
        "mcpServer/startupStatus/updated" => match params["status"].as_str() {
            Some("failed" | "cancelled") => Heard::Nothing,
            _ => keeps_its_tools(),
        },
        "item/started" => match params["item"]["type"].as_str() {
            Some("agentMessage") => Heard::Message,
            Some("userMessage" | "reasoning" | "plan" | "contextCompaction") | None => {
                Heard::Nothing
            }
            Some(_) => Heard::OwnTool,
        },
        "item/agentMessage/delta" => match params["delta"].as_str() {
            Some(words) => Heard::Words(words.into()),
            None => Heard::Nothing,
        },
        "error" if params["willRetry"] != true => Heard::Trouble(trouble(&params["error"])),
        "turn/completed" => match params["turn"]["status"].as_str() {
            Some("completed") => Heard::End,
            Some("failed") => Heard::Trouble(trouble(&params["turn"]["error"])),
            _ => Heard::Trouble(AiTrouble::BrokenReply),
        },
        _ => Heard::Nothing,
    }
}

fn trouble(error: &Value) -> AiTrouble {
    let kind = AgentKind::Codex;
    let info = &error["codexErrorInfo"];
    let name = info
        .as_str()
        .or_else(|| info.as_object()?.keys().next().map(String::as_str));
    match name.unwrap_or_default() {
        "contextWindowExceeded" => AiTrouble::TooLong(
            "It was more than this model can read at once. Another model may read more.".into(),
        ),
        "usageLimitExceeded" => AiTrouble::Limit(
            "Your ChatGPT plan has reached its limit for now. Codex shows when it goes on. Until then you can choose another AI \
             in the settings."
                .into(),
        ),
        "unauthorized" => AiTrouble::WrongChoice(kind.not_signed_in()),
        "modelNotFound" => AiTrouble::WrongChoice(kind.no_such_model()),
        "serverOverloaded" | "internalServerError" => {
            AiTrouble::Wait(A_PAUSE, "The service of Codex has a problem.".into())
        }
        "httpConnectionFailed" | "responseStreamConnectionFailed" => AiTrouble::Unreachable(
            "Codex gets no answer from its service. Is there an internet connection?".into(),
        ),
        "responseStreamDisconnected" => AiTrouble::BrokenReply,
        _ => in_its_words(kind, error["message"].as_str().unwrap_or_default()),
    }
}

/// Which models there are. Only if somebody is signed in, because it has a list for nobody too.
pub(super) struct Asks;

impl Wire for Asks {
    fn answer(&mut self, line: &Value) -> Option<Value> {
        let is_fine = line["id"] == ACCOUNT && has_a_plan(&line["result"]).is_ok();
        is_fine.then(|| json!({"id": MODELS, "method": "model/list", "params": {"limit": 50}}))
    }

    fn request(&mut self, _: &[Part], _: Thought) -> Option<Value> {
        None
    }

    fn enough(&self) -> Vec<Value> {
        vec![]
    }

    fn used(&mut self, _: &Value) -> Option<Usage> {
        None
    }
}

pub(super) fn offers(mut command: Command) -> Result<Vec<Offer>, NotReady> {
    command.args(SERVES);
    let mut first = hello().to_vec();
    first.push(whose());
    let running = Running::start(command, Asks, first)
        .map_err(|why| NotReady::Failed(format!("Codex {why}")))?;
    let end = Instant::now() + PATIENCE;
    while let Some(rest) = end.checked_duration_since(Instant::now())
        && let Ok(line) = running.lines.recv_timeout(rest)
    {
        if let Some(answer) = offered(&line) {
            return answer;
        }
    }
    Err(NotReady::Failed("Codex did not answer.".into()))
}

/// Nothing if this line does not say it yet.
pub(super) fn offered(line: &Value) -> Option<Result<Vec<Offer>, NotReady>> {
    let result = &line["result"];
    match line["id"].as_u64()? {
        ACCOUNT | MODELS if line.get("error").is_some() => {
            let why = "Codex could not say which models it has. Is it up to date?";
            Some(Err(NotReady::Failed(why.into())))
        }
        ACCOUNT => Some(Err(has_a_plan(result).err()?)),
        MODELS => Some(Ok(models(&result["data"]))),
        _ => None,
    }
}

/// Waits until the person has signed in in the browser.
struct SignsIn {
    number: Option<String>,
}

impl Wire for SignsIn {
    fn answer(&mut self, line: &Value) -> Option<Value> {
        if line["id"] == SIGN_IN {
            self.number = line["result"]["loginId"].as_str().map(String::from);
        }
        None
    }

    fn request(&mut self, _: &[Part], _: Thought) -> Option<Value> {
        None
    }

    fn enough(&self) -> Vec<Value> {
        let cancel = |number: &String| {
            let params = json!({"loginId": number});
            json!({"id": ENOUGH, "method": "account/login/cancel", "params": params})
        };
        self.number.iter().map(cancel).collect()
    }

    fn used(&mut self, _: &Value) -> Option<Usage> {
        None
    }
}

/// With its own service, because its command for this opens the browser itself. On Windows, that browser would end with it.
pub(super) fn sign_in(mut command: Command) -> Result<Running, String> {
    command.args(SERVES);
    let mut first = hello().to_vec();
    let params = json!({"type": "chatgpt"});
    first.push(json!({"id": SIGN_IN, "method": "account/login/start", "params": params}));
    Running::start(command, SignsIn { number: None }, first)
}

/// Where its pages for this are.
const ITS_HOSTS: [&str; 2] = ["auth.openai.com", "chatgpt.com"];

/// Nothing if this line does not say it.
pub(super) fn page(line: &Value) -> Option<Result<String, String>> {
    if line["id"] != SIGN_IN {
        return None;
    }
    let page = line["result"]["authUrl"].as_str().filter(|page| {
        let host = page
            .strip_prefix("https://")
            .and_then(|it| it.split_once('/'));
        host.is_some_and(|(host, _)| ITS_HOSTS.contains(&host))
    });
    Some(
        page.map(String::from)
            .ok_or("it gave no page for it".into()),
    )
}

pub(super) fn is_signed_in(line: &Value) -> bool {
    line["method"] == "account/login/completed"
}

pub(super) fn models(list: &Value) -> Vec<Offer> {
    let models = list.as_array().into_iter().flatten();
    models
        .filter(|model| model["hidden"] != true)
        .filter_map(|model| {
            let id = model["id"].as_str()?;
            let takes = model["inputModalities"].as_array();
            // Older versions do not say it, and all of their models see.
            let sees = takes.is_none_or(|takes| takes.contains(&json!("image")));
            Some(Offer {
                id: id.into(),
                name: model["displayName"].as_str().unwrap_or(id).into(),
                sees: Some(sees),
                uses_tools: Some(true),
                price: None,
            })
        })
        .collect()
}
