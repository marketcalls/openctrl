//! Asks a service for its models.

use crate::network::{LineTrouble, Network};
use crate::provider::{Provider, Speaks};
use crate::trouble::{self, Failure};
use openctrl_core::ai::AiTrouble;
use rig_reqwest::reqwest::{Error, RequestBuilder};
use serde_json::Value;
use std::sync::mpsc::channel;
use std::time::Duration;

/// A person waits in front of the settings.
const PATIENCE: Duration = Duration::from_secs(15);
/// The longest list today has one million letters.
const LONGEST: usize = 20_000_000;
const MILLION: f64 = 1_000_000.0;
/// Models that nobody can talk to. Every service has its own names for the others, so only these are left out.
const OTHER_KINDS: [&str; 8] = [
    "image",
    "audio",
    "video",
    "embedding",
    "moderation",
    "rerank",
    "transcribe",
    "transcription",
];

/// A model, as far as the service describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub id: String,
    pub name: String,
    /// Whether it can see pictures. Nothing if the service does not say.
    pub sees: Option<bool>,
    pub uses_tools: Option<bool>,
    /// In dollars for a million tokens, sent and received.
    pub price: Option<(f64, f64)>,
}

impl Provider {
    /// Costs nothing, and shows whether the key works. Nothing in it if the service has no such list. Blocks for some seconds.
    pub fn offers(&self, key: &str) -> Result<Vec<Offer>, AiTrouble> {
        let key = key.trim();
        self.check_key(key)?;
        if self.speaks == Speaks::OpenRouter {
            // Its list is open to everybody, so only this shows whether the key is right.
            self.get("key", key).map_err(|failure| failure.trouble)?;
        }
        let list = self.list(key);
        let is_there = match &list {
            Ok(list) => list.is_some(),
            Err(failure) => !failure.no_service,
        };
        if !is_there && let Some(further) = self.further() {
            match further.list(key).map_err(|failure| failure.trouble) {
                Ok(Some(offers)) => return Ok(offers),
                // So there is somebody, who wants another key.
                Err(AiTrouble::KeyRefused) => return Err(AiTrouble::KeyRefused),
                _ => {}
            }
        }
        list.map(Option::unwrap_or_default)
            .map_err(|failure| failure.trouble)
    }

    /// Nothing if the service has no such list.
    fn list(&self, key: &str) -> Result<Option<Vec<Offer>>, Failure> {
        let path = match self.speaks {
            Speaks::Anthropic => "v1/models?limit=1000",
            Speaks::Gemini => "v1beta/models?pageSize=1000",
            _ => "models",
        };
        let Some(list) = self.get(path, key)? else {
            return Ok(None);
        };
        // Some send the list without anything around it.
        let named = ["data", "models"]
            .iter()
            .find_map(|name| list[*name].as_array());
        let list = named.or(list.as_array());
        let list = list.ok_or_else(|| trouble::no_service(self))?;
        let offers = list.iter().filter_map(|model| self.offer(model));
        Ok(Some(offers.collect()))
    }

    fn offer(&self, model: &Value) -> Option<Offer> {
        let text = |place: &str| Some(model.pointer(place)?.as_str()?.to_owned());
        let lists = |place: &str, what: &str| {
            let list = model.pointer(place)?.as_array()?;
            Some(list.iter().any(|entry| entry == what))
        };
        let can = |what: &str| model["capabilities"][what].as_bool();
        let kind = model["type"].as_str().unwrap_or_default();
        if lists("/architecture/output_modalities", "text") == Some(false)
            || can("completion_chat") == Some(false)
            || lists("/supportedGenerationMethods", "generateContent") == Some(false)
            || OTHER_KINDS.contains(&kind)
        {
            return None;
        }
        let name = match self.speaks {
            // Its name is its place, such as "models/small", and the requests want only the end.
            Speaks::Gemini => text("/displayName"),
            _ => text("/display_name").or_else(|| text("/name")),
        };
        let id = match self.speaks {
            Speaks::Gemini => text("/name")?.trim_start_matches("models/").to_owned(),
            _ => text("/id")?,
        };
        let sees = model.pointer("/capabilities/image_input/supported");
        let price = |place| {
            let price: f64 = text(place)?.parse().ok()?;
            (price >= 0.0).then_some(price * MILLION)
        };
        Some(Offer {
            name: name.unwrap_or_else(|| id.clone()),
            id,
            sees: sees
                .and_then(Value::as_bool)
                .or_else(|| lists("/architecture/input_modalities", "image"))
                .or_else(|| can("vision")),
            uses_tools: match self.speaks {
                Speaks::Anthropic => Some(true),
                _ => lists("/supported_parameters", "tools").or_else(|| can("function_calling")),
            },
            price: price("/pricing/prompt").zip(price("/pricing/completion")),
        })
    }

    /// Nothing if the service knows no such page.
    fn get(&self, path: &str, key: &str) -> Result<Option<Value>, Failure> {
        let network = Network::get().map_err(Failure::last)?;
        let address = self.address.as_str().trim_end_matches('/');
        let mut request = network
            .client(self.is_local())
            .get(format!("{address}/{path}"))
            .timeout(PATIENCE);
        if self.speaks == Speaks::Anthropic {
            request = request
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01");
        } else if self.speaks == Speaks::Gemini {
            request = request.header("x-goog-api-key", key);
        } else if !key.is_empty() {
            request = request.bearer_auth(key);
        }
        let (send, answer) = channel();
        network.runtime.spawn(async move {
            let _ = send.send(read(request, LONGEST).await);
        });
        let (status, body) = answer
            .recv()
            .map_err(|_| trouble::no_service(self))?
            .map_err(|error| {
                network.lost();
                let line = LineTrouble::of(&error).unwrap_or(LineTrouble::Nobody);
                trouble::no_answer(line, self)
            })?;
        match status {
            200..300 => {
                let answer = serde_json::from_slice(&body);
                answer.map(Some).map_err(|_| trouble::no_service(self))
            }
            404 | 405 if self.speaks == Speaks::Common => Ok(None),
            _ => Err(trouble::refusal(status, &body, self, key)),
        }
    }
}

/// Its number and what is in it. What is too long is cut, and then nobody can read it any more.
pub(crate) async fn read(request: RequestBuilder, longest: usize) -> Result<(u16, Vec<u8>), Error> {
    let mut answer = request.send().await?;
    let status = answer.status().as_u16();
    let mut body = vec![];
    while let Some(piece) = answer.chunk().await? {
        body.extend_from_slice(&piece);
        if body.len() > longest {
            break;
        }
    }
    Ok((status, body))
}
