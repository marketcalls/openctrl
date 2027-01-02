//! What is different with each service: the name of the model, the form of a request, and the form of an answer.
//!
//! From the public documentation of the three, read on 2027-01-02. OpenRouter was tried with a real key, but without asking for hosts
//! that keep nothing. OpenAI and Google themselves were never tried with one.

use super::question::{Asked, Question};
use crate::provider::Prices;
use openctrl_core::ai::Usage;
use openctrl_core::decisions::{DecisionsFrom, KeyOf};
use serde_json::{Map, Value, json};

/// Two shares of one whole can differ by so much because they were rounded.
const ROUNDED: f64 = 0.001;

/// What the service calls the model.
pub(super) fn model(from: DecisionsFrom) -> &'static str {
    match from {
        DecisionsFrom::Gemini => "gemini-decision-2",
        // The only one there that decides. It has the name of the model that also writes.
        DecisionsFrom::OpenAi => "gpt-6-luna",
        DecisionsFrom::GeminiOverOpenRouter => "google/gemini-decision-2",
        DecisionsFrom::OpenAiOverOpenRouter => "openai/gpt-6-luna-decisions",
        DecisionsFrom::JevOverOpenRouter => "typesafe/jev-1.16",
    }
}

/// What they publish. Nothing that they write costs anything.
fn prices(from: DecisionsFrom) -> Prices {
    let per_million = match from {
        DecisionsFrom::JevOverOpenRouter => 0.042,
        _ => 0.1,
    };
    let is_open_ai = from == DecisionsFrom::OpenAi;
    Prices {
        sent: per_million,
        known: if is_open_ai { 0.01 } else { per_million },
        kept: if is_open_ai { 0.125 } else { per_million },
        received: 0.0,
        long: is_open_ai.then_some((272_000, 2.0, 1.0)),
    }
}

/// Behind the address of the service.
pub(super) fn path(from: DecisionsFrom) -> &'static str {
    match from.key() {
        KeyOf::Google => "v1beta/decisions",
        KeyOf::OpenAi | KeyOf::OpenRouter => "decisions",
    }
}

pub(super) fn body(from: DecisionsFrom, asked: &Asked) -> Value {
    let model = model(from);
    let input = &asked.input;
    match from.key() {
        KeyOf::Google => json!({
            "model": model,
            "input": input,
            "questions": by_name(&asked.questions),
        }),
        KeyOf::OpenAi => {
            let questions: Vec<_> = asked.questions.iter().map(listed).collect();
            json!({ "model": model, "input": input, "questions": questions })
        }
        // The same wish as for an AI over OpenRouter: only hosts that keep nothing and do not learn from it. If there is none, it
        // refuses.
        KeyOf::OpenRouter => json!({
            "model": model,
            "state": input,
            "questions": by_name(&asked.questions),
            "provider": { "zdr": true, "data_collection": "deny" },
        }),
    }
}

fn by_name(questions: &[Question]) -> Map<String, Value> {
    let entry = |it: &Question| {
        let options = it.options.iter();
        let options = options.map(|(name, text)| (name.clone(), text.as_str().into()));
        let question = json!({
            "type": "choice",
            "instructions": it.instructions,
            "criteria": options.collect::<Map<_, _>>(),
        });
        (it.name.to_owned(), question)
    };
    questions.iter().map(entry).collect()
}

fn listed(question: &Question) -> Value {
    let options = question.options.iter();
    let options = options.map(|(name, text)| json!({ "value": name, "description": text }));
    json!({
        "type": "choice",
        "name": question.name,
        "instructions": question.instructions,
        "choices": options.collect::<Vec<_>>(),
    })
}

/// What it says to one question.
#[derive(Debug, PartialEq)]
pub(super) enum Said {
    Chosen {
        option: String,
        certainty: f64,
    },
    /// The model did not want to answer this one.
    Declined,
}

/// Nothing if nobody can make sense of it.
pub(super) fn said(from: DecisionsFrom, answer: &Value, question: &str) -> Option<Said> {
    let answers = &answer["answers"];
    let answer = match from.key() {
        KeyOf::OpenAi => {
            let mut list = answers.as_array()?.iter();
            list.find(|it| it["name"] == question)?
        }
        KeyOf::Google | KeyOf::OpenRouter => answers.get(question)?,
    };
    match answer["type"].as_str()? {
        "refusal" => return Some(Said::Declined),
        "choice" => {}
        _ => return None,
    }
    let option = answer["choice"].as_str()?;
    let shares = shares(&answer["probabilities"]);
    let own = shares.iter().find(|(name, _)| *name == option);
    let certainty = own.map(|(_, share)| *share);
    let certainty = certainty.or_else(|| answer["confidence"].as_f64())?;
    // It names one and is surer of another. Nobody knows which of the two it means.
    let is_surer = |&(name, share): &(&str, f64)| name != option && share > certainty + ROUNDED;
    if shares.iter().any(is_surer) {
        return None;
    }
    Some(Said::Chosen {
        option: option.into(),
        certainty,
    })
}

/// How likely each answer is. OpenAI sends a list, and the others an object.
fn shares(probabilities: &Value) -> Vec<(&str, f64)> {
    match probabilities {
        Value::Object(all) => {
            let shares = all.iter();
            shares
                .filter_map(|(name, share)| Some((name.as_str(), share.as_f64()?)))
                .collect()
        }
        Value::Array(all) => {
            let share = |it: &Value| it["probability"].as_f64();
            let shares = all.iter();
            shares
                .filter_map(|it| Some((it["value"].as_str()?, share(it)?)))
                .collect()
        }
        _ => vec![],
    }
}

/// Before the service has told it. Rather too much than too little.
pub(super) fn estimate(from: DecisionsFrom, tokens: u64) -> Usage {
    priced(from, tokens, 0, 0)
}

/// Nothing if it does not say what was used.
pub(super) fn usage(from: DecisionsFrom, answer: &Value) -> Option<Usage> {
    let told = &answer["usage"];
    let number = |place: &str| told.pointer(place).and_then(Value::as_u64);
    let (sent, known) = match from.key() {
        KeyOf::Google => ("/total_input_tokens", "/total_cached_tokens"),
        KeyOf::OpenAi | KeyOf::OpenRouter => {
            ("/input_tokens", "/input_tokens_details/cached_tokens")
        }
    };
    let sent = number(sent).filter(|tokens| *tokens > 0)?;
    let known = number(known).unwrap_or_default();
    // Only OpenAI tells this, and only there it has a price of its own.
    let kept = number("/input_tokens_details/cache_write_tokens").unwrap_or_default();
    let usage = priced(from, sent, known, kept);
    Some(Usage {
        dollars: cost(from, told).or(usage.dollars),
        ..usage
    })
}

/// What OpenRouter takes, and what the company behind it takes besides if the person has a key of their own there.
fn cost(from: DecisionsFrom, told: &Value) -> Option<f64> {
    if from.key() != KeyOf::OpenRouter {
        return None;
    }
    let cost = told["cost"].as_f64().filter(|cost| *cost >= 0.0)?;
    let behind = told.pointer("/cost_details/upstream_inference_cost");
    let behind = behind.and_then(Value::as_f64).filter(|cost| *cost >= 0.0);
    let pays_both = told["is_byok"] == true;
    Some(cost + behind.filter(|_| pays_both).unwrap_or_default())
}

fn priced(from: DecisionsFrom, sent: u64, known: u64, kept: u64) -> Usage {
    let usage = Usage {
        sent_tokens: sent,
        known_tokens: known,
        ..Usage::default()
    };
    Usage {
        dollars: Some(prices(from).of(&usage, kept)),
        ..usage
    }
}
