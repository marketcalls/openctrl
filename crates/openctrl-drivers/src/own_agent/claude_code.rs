//! Claude Code: how it is started, what it is sent and what its lines mean. From its documentation, read on 2026-12-30.

use super::pool::{How, Running, Wire};
use super::words::Part;
use super::{AgentKind, Heard, NotReady, PATIENCE, effort, home};
use crate::Offer;
use openctrl_core::ai::{AiTrouble, Thought, Usage};
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

/// For everything that is started: it reads lines, writes lines, and keeps nothing.
const ALWAYS: [&str; 10] = [
    "--print",
    "--verbose",
    "--input-format=stream-json",
    "--output-format=stream-json",
    "--include-partial-messages",
    "--no-session-persistence",
    "--strict-mcp-config",
    // No settings and no commands of the person. They are for their projects, and some of them start programs.
    "--setting-sources",
    "",
    "--disable-slash-commands",
];
/// With one of these, it would leave the plan alone and use the key, which costs money.
const KEYS: [&str; 2] = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"];
/// If its service is overloaded and does not say for how long.
const A_PAUSE: Duration = Duration::from_secs(5);
/// It tries again by itself, and says nothing to the person while it does.
const TRIES: u64 = 2;

pub(super) fn start(mut command: Command, how: &How, folder: &Path) -> Result<Running, String> {
    let rules = home::text_file(folder, &how.rules)?;
    always(&mut command)
        .arg("--system-prompt-file")
        .arg(rules)
        .args(["--model", &how.model])
        .args(["--effort", effort(how.thought)]);
    Running::start(command, ClaudeCode, vec![])
}

pub(super) fn always(command: &mut Command) -> &mut Command {
    for key in KEYS {
        command.env_remove(key);
    }
    command.args(ALWAYS).args(["--tools", ""])
}

pub(super) struct ClaudeCode;

impl Wire for ClaudeCode {
    fn answer(&mut self, _: &Value) -> Option<Value> {
        None
    }

    fn request(&mut self, parts: &[Part], _: Thought) -> Option<Value> {
        let parts: Vec<Value> = parts
            .iter()
            .map(|part| match part {
                Part::Text(text) => json!({"type": "text", "text": text}),
                Part::Picture(kind, file) => json!({
                    "type": "image",
                    "source": {"type": "base64", "media_type": kind, "data": file},
                }),
            })
            .collect();
        Some(json!({"type": "user", "message": {"role": "user", "content": parts}}))
    }

    fn enough(&self) -> Vec<Value> {
        vec![json!({
            "type": "control_request",
            "request_id": "enough",
            "request": {"subtype": "interrupt"},
        })]
    }

    fn used(&mut self, line: &Value) -> Option<Usage> {
        let usage = match (line["type"].as_str()?, line["event"]["type"].as_str()) {
            ("result", _) => &line["usage"],
            ("stream_event", Some("message_start")) => &line["event"]["message"]["usage"],
            _ => return None,
        };
        let number = |name: &str| usage[name].as_u64().unwrap_or_default();
        let known = number("cache_read_input_tokens");
        let sent = number("input_tokens") + number("cache_creation_input_tokens") + known;
        // After an early end it tells nothing.
        (sent > 0).then(|| Usage {
            sent_tokens: sent,
            known_tokens: known,
            received_tokens: number("output_tokens"),
            dollars: None,
        })
    }
}

pub(super) fn hear(line: &Value) -> Heard {
    match line["type"].as_str() {
        Some("stream_event") => event(&line["event"]),
        // Its own words about something that went wrong come as a message of the AI.
        Some("assistant") => match line["error"].as_str() {
            Some(error) => Heard::Trouble(trouble(error, &words_in(line))),
            None => Heard::Nothing,
        },
        // At the start it tells what it has. A rule of a company could still have given it something.
        Some("system") if line["subtype"] == "init" => {
            let kind = AgentKind::ClaudeCode;
            let is_empty = |what: &str| line[what].as_array().is_some_and(Vec::is_empty);
            let has_a_key = line["apiKeySource"].as_str().is_some_and(|it| it != "none");
            if !is_empty("tools") || !is_empty("mcp_servers") {
                return Heard::Trouble(AiTrouble::WrongChoice(kind.keeps_its_tools()));
            }
            match has_a_key {
                true => Heard::Trouble(AiTrouble::WrongChoice(kind.pays_by_use())),
                false => Heard::Nothing,
            }
        }
        Some("system") if line["subtype"] == "api_retry" => {
            let error = line["error"].as_str().unwrap_or_default();
            match line["attempt"].as_u64().unwrap_or_default() {
                ..TRIES => Heard::Nothing,
                _ if line["error_status"].is_null() => Heard::Trouble(AiTrouble::Unreachable(
                    "Claude Code gets no answer from its service. Is there an internet connection?"
                        .into(),
                )),
                _ => Heard::Trouble(trouble(error, "")),
            }
        }
        Some("rate_limit_event") if line["rate_limit_info"]["status"] == "rejected" => {
            Heard::Trouble(AiTrouble::Limit(LIMIT.into()))
        }
        Some("result") => result(line),
        _ => Heard::Nothing,
    }
}

const LIMIT: &str = "Your Claude plan has reached its limit for now. Claude Code shows when it goes on. Until then you can choose \
                     another AI in the settings.";

fn event(event: &Value) -> Heard {
    match event["type"].as_str() {
        Some("content_block_start") => match event["content_block"]["type"].as_str() {
            Some("text") => Heard::Message,
            Some("thinking" | "redacted_thinking") | None => Heard::Nothing,
            Some(_) => Heard::OwnTool,
        },
        Some("content_block_delta") => match event["delta"]["text"].as_str() {
            Some(words) if event["delta"]["type"] == "text_delta" => Heard::Words(words.into()),
            _ => Heard::Nothing,
        },
        _ => Heard::Nothing,
    }
}

fn result(line: &Value) -> Heard {
    if line["is_error"] == true || line["subtype"] != "success" {
        let words = line["result"].as_str().unwrap_or_default();
        return Heard::Trouble(match words {
            "" => AiTrouble::BrokenReply,
            words => trouble("", words),
        });
    }
    match line["stop_reason"].as_str() {
        Some("refusal") => Heard::Declined,
        Some("max_tokens") => Heard::TooLong,
        _ => Heard::End,
    }
}

fn words_in(line: &Value) -> String {
    let parts = line["message"]["content"].as_array();
    let words = parts.into_iter().flatten();
    let words: Vec<&str> = words.filter_map(|part| part["text"].as_str()).collect();
    words.join(" ")
}

fn trouble(error: &str, words: &str) -> AiTrouble {
    let kind = AgentKind::ClaudeCode;
    match error {
        "authentication_failed" | "oauth_org_not_allowed" => {
            AiTrouble::WrongChoice(kind.not_signed_in())
        }
        "rate_limit" => AiTrouble::Limit(LIMIT.into()),
        "billing_error" | "account_on_hold" => AiTrouble::Limit(
            "Claude Code cannot use your account now. Open Claude Code to see why.".into(),
        ),
        "overloaded" | "server_error" => {
            AiTrouble::Wait(A_PAUSE, "The service of Claude has a problem.".into())
        }
        "model_not_found" => AiTrouble::WrongChoice(kind.no_such_model()),
        "invalid_request" if words.contains("too long") => AiTrouble::TooLong(
            "It was more than this model can read at once. Another model may read more.".into(),
        ),
        "max_output_tokens" => AiTrouble::BrokenReply,
        _ => super::in_its_words(kind, words),
    }
}

/// The models, and whether somebody is signed in.
pub(super) fn offers(mut command: Command) -> Result<Vec<Offer>, NotReady> {
    always(&mut command);
    let ask = json!({
        "type": "control_request",
        "request_id": "models",
        "request": {"subtype": "initialize"},
    });
    let running = Running::start(command, ClaudeCode, vec![ask])
        .map_err(|why| NotReady::Failed(format!("Claude Code {why}")))?;
    let end = Instant::now() + PATIENCE;
    while let Some(rest) = end.checked_duration_since(Instant::now())
        && let Ok(line) = running.lines.recv_timeout(rest)
    {
        if line["type"] == "control_response" {
            return about(&line["response"]["response"]);
        }
    }
    Err(NotReady::Failed("Claude Code did not answer.".into()))
}

/// The quickest that is still clever comes first, because most of what openctrl does is many small steps.
const FIRST: [&str; 4] = ["sonnet", "haiku", "opus", "fable"];

pub(super) fn about(answer: &Value) -> Result<Vec<Offer>, NotReady> {
    let account = &answer["account"];
    let says = |what: &str| account[what].as_str().filter(|it| !it.is_empty());
    let has = |what: &str| says(what).is_some_and(|it| it != "none");
    if has("apiKeySource") || says("apiProvider").is_some_and(|it| it != "firstParty") {
        return Err(NotReady::Failed(AgentKind::ClaudeCode.pays_by_use()));
    }
    // It also tells something about an account when nobody is signed in.
    if !has("subscriptionType") && !has("tokenSource") {
        return Err(NotReady::NotSignedIn);
    }
    let models = answer["models"].as_array().into_iter().flatten();
    let mut offers: Vec<Offer> = models
        // The person chooses one here, and "the usual one" says nothing.
        .filter(|model| model["value"] != "default")
        .filter_map(|model| {
            Some(Offer {
                id: model["value"].as_str()?.into(),
                name: model["displayName"].as_str()?.into(),
                sees: Some(true),
                uses_tools: Some(true),
                price: None,
            })
        })
        .collect();
    offers.sort_by_key(|offer| {
        let place = FIRST.iter().position(|first| offer.id == *first);
        place.unwrap_or(FIRST.len())
    });
    Ok(offers)
}
