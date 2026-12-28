//! How each service writes a reply, event by event, as its official documentation shows it on 2026-12-28:
//! - Anthropic: `build-with-claude/streaming` and `api/errors` at platform.claude.com/docs
//! - OpenAI: `guides/function-calling` and the reference of the Responses streaming events at developers.openai.com/api
//! - OpenRouter: `api_reference/streaming` and `api_reference/errors-and-debugging` at openrouter.ai/docs, and what
//!   the AI thought in `guides/best-practices/reasoning-tokens`
//! - The common format: the reference of the Chat Completions streaming events at developers.openai.com/api, and what the AI
//!   thought in `guides/thinking_mode` at api-docs.deepseek.com

use crate::provider::Speaks;
use serde_json::{Value, json};

pub const ALL: [Speaks; 4] = [
    Speaks::Anthropic,
    Speaks::OpenAi,
    Speaks::OpenRouter,
    Speaks::Common,
];

/// What the AI thought, signed or encrypted. Nobody can read it, and nobody may change it.
pub const THOUGHT: &str = "EqQBCgIYAhIM1gbcDa9GJwZA2b3h";

/// Why the reply ends.
#[derive(Clone, Copy, PartialEq)]
pub enum End {
    Finished,
    TooLong,
}

/// A reply whose tool call arrives in these pieces.
pub fn steps(speaks: Speaks, pieces: &[&str], end: End) -> Vec<String> {
    match speaks {
        Speaks::Anthropic => anthropic(Part::Call(pieces), end),
        Speaks::OpenAi => openai(Part::Call(pieces), end),
        _ => chat(speaks, Part::Call(pieces), end),
    }
}

/// A reply in words, without a tool call.
pub fn words(speaks: Speaks, pieces: &[&str], end: End) -> Vec<String> {
    match speaks {
        Speaks::Anthropic => anthropic(Part::Words(pieces), end),
        Speaks::OpenAi => openai(Part::Words(pieces), end),
        _ => chat(speaks, Part::Words(pieces), end),
    }
}

/// A reply in words that also calls the tool.
pub fn beside(speaks: Speaks, said: &str, list: &str) -> Vec<String> {
    let mut events = steps(speaks, &[list], End::Finished);
    // Its place in the reply. The common format has none for words.
    let place = match speaks {
        Speaks::Anthropic => "\"index\":1",
        Speaks::OpenAi => "\"output_index\":1",
        _ => said,
    };
    let call = match speaks {
        Speaks::OpenRouter | Speaks::Common => "\"tool_calls\":[",
        _ => place,
    };
    let at = events.iter().position(|event| event.contains(call));
    let at = at.expect("a call");
    for event in &mut events {
        *event = event.replace(place, &place.replace('1', "2"));
    }
    let said = words(speaks, &[said], End::Finished).into_iter();
    events.splice(at..at, said.filter(|event| event.contains(place)));
    events
}

/// How it gives up in the middle of a reply.
pub fn failed(speaks: Speaks) -> String {
    let event = match speaks {
        Speaks::Anthropic => {
            json!({"type": "error", "error": {"type": "overloaded_error", "message": "Overloaded"}})
        }
        Speaks::OpenAi => json!({"type": "response.failed", "sequence_number": 4, "response": {
            "id": "resp_123", "object": "response", "created_at": 1740855869, "status": "failed",
            "error": {"code": "server_error", "message": "Overloaded"}, "incomplete_details": null,
            "model": "gpt-6-luna", "output": [], "usage": null}}),
        _ => {
            let chunk = json!({"id": "cmpl-abc123", "object": "chat.completion.chunk", "created": 1234567890,
                "model": "maker/model", "error": {"code": 502, "message": "Overloaded"},
                "choices": [{"index": 0, "delta": {"content": ""}, "finish_reason": "error"}]});
            return format!("data: {chunk}\n\n");
        }
    };
    named(&event)
}

/// The same reply from a service that never says what was used, or always says zero.
pub fn untold(events: Vec<String>, zero: bool) -> Vec<String> {
    let change = |event: String| {
        let Some((head, data)) = event.split_once("data: ") else {
            return event;
        };
        let Ok(mut data) = serde_json::from_str::<Value>(data) else {
            return event;
        };
        for place in ["/usage", "/message/usage", "/response/usage"] {
            if let Some(usage) = data.pointer_mut(place) {
                *usage = match zero {
                    true => json!({"input_tokens": 0, "output_tokens": 0, "prompt_tokens": 0,
                        "completion_tokens": 0, "total_tokens": 0}),
                    false => Value::Null,
                };
            }
        }
        format!("{head}data: {data}\n\n")
    };
    events.into_iter().map(change).collect()
}

enum Part<'a> {
    Call(&'a [&'a str]),
    Words(&'a [&'a str]),
}

fn named(event: &Value) -> String {
    format!(
        "event: {}\ndata: {event}\n\n",
        event["type"].as_str().unwrap()
    )
}

fn anthropic(part: Part, end: End) -> Vec<String> {
    let (block, kind, pieces) = match part {
        Part::Call(pieces) => (
            json!({"type": "tool_use", "id": "toolu_01T1x1fJ34qAmk2tNTrN7Up6", "name": "do_steps", "input": {}}),
            "input_json_delta",
            pieces,
        ),
        Part::Words(pieces) => (json!({"type": "text", "text": ""}), "text_delta", pieces),
    };
    let field = if kind == "text_delta" {
        "text"
    } else {
        "partial_json"
    };
    let reason = match (end, field) {
        (End::TooLong, _) => "max_tokens",
        (_, "text") => "end_turn",
        _ => "tool_use",
    };
    let mut events = vec![
        json!({"type": "message_start", "message": {
            "id": "msg_01p4x", "type": "message", "role": "assistant", "content": [], "model": "claude-haiku-5-5",
            "stop_reason": null, "stop_sequence": null,
            "usage": {"input_tokens": 100, "cache_creation_input_tokens": 200, "cache_read_input_tokens": 1000,
                "output_tokens": 1}}}),
        json!({"type": "content_block_start", "index": 0,
            "content_block": {"type": "thinking", "thinking": "", "signature": ""}}),
        json!({"type": "ping"}),
        json!({"type": "content_block_delta", "index": 0,
            "delta": {"type": "signature_delta", "signature": THOUGHT}}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "content_block_start", "index": 1, "content_block": block}),
    ];
    for piece in pieces {
        let mut delta = json!({"type": kind});
        delta[field] = (*piece).into();
        events.push(json!({"type": "content_block_delta", "index": 1, "delta": delta}));
    }
    events.extend([
        json!({"type": "content_block_stop", "index": 1}),
        json!({"type": "message_delta", "delta": {"stop_reason": reason, "stop_sequence": null},
            "usage": {"input_tokens": 100, "cache_creation_input_tokens": 200, "cache_read_input_tokens": 1000,
                "output_tokens": 89}}),
        json!({"type": "message_stop"}),
    ]);
    events.iter().map(named).collect()
}

fn openai(part: Part, end: End) -> Vec<String> {
    let response = |status: &str, output: Value, usage: Value| {
        json!({"id": "resp_123", "object": "response", "created_at": 1740855869, "status": status, "error": null,
            "incomplete_details": if status == "incomplete" { json!({"reason": "max_output_tokens"}) } else { Value::Null },
            "instructions": null, "max_output_tokens": null, "model": "gpt-6-luna", "output": output,
            "parallel_tool_calls": false, "previous_response_id": null, "store": false, "temperature": 1,
            "text": {"format": {"type": "text"}}, "tool_choice": "auto", "tools": [], "top_p": 1,
            "truncation": "disabled", "usage": usage, "user": null, "metadata": {}})
    };
    let reasoning =
        json!({"id": "rs_1", "type": "reasoning", "summary": [], "encrypted_content": THOUGHT});
    let mut events = vec![
        json!({"type": "response.created", "response": response("in_progress", json!([]), Value::Null)}),
        json!({"type": "response.in_progress", "response": response("in_progress", json!([]), Value::Null)}),
        json!({"type": "response.output_item.added", "output_index": 0, "item": reasoning}),
        json!({"type": "response.output_item.done", "output_index": 0, "item": reasoning}),
    ];
    let done = if end == End::TooLong {
        "incomplete"
    } else {
        "completed"
    };
    let item = match part {
        Part::Call(pieces) => {
            let item = |arguments: &str, status: &str| {
                json!({"id": "fc_1234xyz", "type": "function_call", "status": status, "call_id": "call_1234xyz",
                    "name": "do_steps", "arguments": arguments})
            };
            events.push(
                json!({"type": "response.output_item.added", "output_index": 1,
                "item": item("", "in_progress")}),
            );
            for piece in pieces {
                events.push(json!({"type": "response.function_call_arguments.delta", "item_id": "fc_1234xyz",
                    "output_index": 1, "delta": piece}));
            }
            events.push(
                json!({"type": "response.function_call_arguments.done", "item_id": "fc_1234xyz",
                "output_index": 1, "arguments": pieces.concat()}),
            );
            item(&pieces.concat(), done)
        }
        Part::Words(pieces) => {
            let content =
                |text: &str| json!({"type": "output_text", "text": text, "annotations": []});
            let item = |status: &str, content: Value| {
                json!({"id": "msg_123", "type": "message", "status": status, "role": "assistant",
                    "content": content})
            };
            events.push(
                json!({"type": "response.output_item.added", "output_index": 1,
                "item": item("in_progress", json!([]))}),
            );
            events.push(json!({"type": "response.content_part.added", "item_id": "msg_123", "output_index": 1,
                "content_index": 0, "part": content("")}));
            for piece in pieces {
                events.push(json!({"type": "response.output_text.delta", "item_id": "msg_123", "output_index": 1,
                    "content_index": 0, "delta": piece}));
            }
            events.push(
                json!({"type": "response.output_text.done", "item_id": "msg_123", "output_index": 1,
                "content_index": 0, "text": pieces.concat()}),
            );
            events.push(json!({"type": "response.content_part.done", "item_id": "msg_123", "output_index": 1,
                "content_index": 0, "part": content(&pieces.concat())}));
            item(done, json!([content(&pieces.concat())]))
        }
    };
    events.push(json!({"type": "response.output_item.done", "output_index": 1, "item": item}));
    let usage = json!({"input_tokens": 1300, "input_tokens_details": {"cached_tokens": 1000, "cache_write_tokens": 200},
        "output_tokens": 89, "output_tokens_details": {"reasoning_tokens": 20}, "total_tokens": 1389});
    events.push(json!({"type": format!("response.{done}"),
        "response": response(done, json!([reasoning, item]), usage)}));
    for (number, event) in events.iter_mut().enumerate() {
        event["sequence_number"] = number.into();
    }
    events.iter().map(named).collect()
}

/// As OpenRouter passes on what the AI thought.
pub fn thought() -> Value {
    json!([{"type": "reasoning.text", "text": "Save it.", "signature": THOUGHT, "format": "anthropic-claude-v1",
        "index": 0}])
}

fn chat(speaks: Speaks, part: Part, end: End) -> Vec<String> {
    let chunk = |delta: Value, reason: Value| {
        json!({"id": "gen-abc123", "object": "chat.completion.chunk", "created": 1694268190, "model": "maker/model",
            "choices": [{"index": 0, "delta": delta, "finish_reason": reason}]})
    };
    let router = speaks == Speaks::OpenRouter;
    let mut chunks = vec![chunk(
        json!({"role": "assistant", "content": ""}),
        Value::Null,
    )];
    chunks.push(chunk(
        match router {
            true => json!({"reasoning": "Save it.", "reasoning_details": thought()}),
            false => json!({"reasoning_content": "Save it."}),
        },
        Value::Null,
    ));
    let reason = match part {
        Part::Call(pieces) => {
            chunks.push(chunk(
                json!({"tool_calls": [{"index": 0, "id": "call_1234xyz", "type": "function",
                    "function": {"name": "do_steps", "arguments": ""}}]}),
                Value::Null,
            ));
            for piece in pieces {
                chunks.push(chunk(
                    json!({"tool_calls": [{"index": 0, "function": {"arguments": piece}}]}),
                    Value::Null,
                ));
            }
            "tool_calls"
        }
        Part::Words(pieces) => {
            for piece in pieces {
                chunks.push(chunk(json!({"content": piece}), Value::Null));
            }
            "stop"
        }
    };
    let reason = if end == End::TooLong {
        "length"
    } else {
        reason
    };
    chunks.push(chunk(json!({}), reason.into()));
    let mut usage = json!({"prompt_tokens": 1300, "completion_tokens": 89, "total_tokens": 1389,
        "prompt_tokens_details": {"cached_tokens": 1000, "cache_write_tokens": 200}});
    let mut last = chunk(json!({"role": "assistant", "content": ""}), reason.into());
    if router {
        usage["cost"] = 0.00095.into();
    } else {
        last["choices"] = json!([]);
    }
    last["usage"] = usage;
    chunks.push(last);
    let mut events: Vec<String> = chunks
        .iter()
        .map(|chunk| format!("data: {chunk}\n\n"))
        .collect();
    if router {
        events.insert(0, ": OPENROUTER PROCESSING\n\n".into());
        events.insert(3, ": OPENROUTER PROCESSING\n\n".into());
    }
    events.push("data: [DONE]\n\n".into());
    events
}
