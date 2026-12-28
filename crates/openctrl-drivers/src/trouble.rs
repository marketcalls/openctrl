//! What went wrong, in words that help a person, and whether it is worth another try.

use crate::network::LineTrouble;
use crate::provider::{Provider, Speaks};
use openctrl_core::ai::AiTrouble;
use rig_core::{ErrorKind, ErrorReport};
use serde_json::Value;
use std::time::{Duration, SystemTime};

/// Somebody waits, so a service that asks for more than this is told to the person at once.
const LONGEST_WAIT: Duration = Duration::from_secs(3);
/// If the service does not say how long it needs.
const A_MOMENT: Duration = Duration::from_millis(500);
const MOST_LETTERS: usize = 300;

const TOO_LONG: &str = "Your reply was too long, so its end was cut off. Send fewer steps in one reply, and go on in the next one.";
const EMPTY: &str = "Your reply was empty. If everything that the person asked for is done, answer with done. If not, send the \
    next steps.";

#[derive(Debug)]
pub(crate) struct Failure {
    pub(crate) trouble: AiTrouble,
    /// After which time the same request may be sent once more. Nothing if that would not help.
    pub(crate) again: Option<Duration>,
    /// The service answered, and something in the request itself is not to its liking.
    pub(crate) refused: bool,
}

impl Failure {
    pub(crate) fn last(trouble: AiTrouble) -> Failure {
        Failure {
            trouble,
            again: None,
            refused: false,
        }
    }

    /// The reply broke off on its way here.
    pub(crate) fn broken() -> Failure {
        Failure {
            trouble: AiTrouble::BrokenReply,
            again: Some(Duration::ZERO),
            refused: false,
        }
    }

    /// The AI hears what was wrong, because the same request would only bring the same again.
    pub(crate) fn useless(why: String) -> Failure {
        Failure::last(AiTrouble::UselessReply(why))
    }

    pub(crate) fn too_long() -> Failure {
        Failure::useless(TOO_LONG.into())
    }

    /// AI models end a turn without a word when they take their work for done.
    pub(crate) fn empty() -> Failure {
        Failure::useless(EMPTY.into())
    }

    pub(crate) fn declined() -> Failure {
        Failure::last(AiTrouble::Other("The AI declined to answer this.".into()))
    }

    fn told(words: String) -> Failure {
        Failure::last(AiTrouble::Other(words))
    }
}

/// `began` says that a part of the reply was already here.
pub(crate) fn understand(
    report: &ErrorReport,
    line: Option<LineTrouble>,
    provider: &Provider,
    key: &str,
    began: bool,
) -> Failure {
    let name = &provider.name;
    if let Some(trouble) = line {
        return no_answer(trouble, provider);
    }
    if report.provider_response.is_some() {
        return answer(&Said::by(report, key), provider);
    }
    match report.kind {
        ErrorKind::Timeout if began => Failure::last(AiTrouble::BrokenReply),
        ErrorKind::Timeout => Failure::told(format!("{name} did not answer in time.")),
        ErrorKind::Request => Failure::told("openctrl could not put this request together.".into()),
        ErrorKind::Http if !report.retryable => Failure::last(no_service(provider)),
        _ => Failure::broken(),
    }
}

/// Something else than what was asked for, with its number.
pub(crate) fn refusal(status: u16, body: &[u8], provider: &Provider, key: &str) -> Failure {
    let body = serde_json::from_slice(body).unwrap_or_default();
    let said = Said {
        status,
        words: words(&body, key),
        ..Said::default()
    };
    answer(&said, provider)
}

/// It answered as if all were well, but not in the way of such a service.
pub(crate) fn no_service(provider: &Provider) -> AiTrouble {
    let name = &provider.name;
    AiTrouble::Other(format!(
        "What {name} sent is not the reply of an AI. Check the address, and whether this network wants you to sign in."
    ))
}

pub(crate) fn no_answer(trouble: LineTrouble, provider: &Provider) -> Failure {
    let name = &provider.name;
    if trouble == LineTrouble::Unsafe {
        return Failure::told(format!(
            "There is no safe connection to {name}, because its certificate is not valid here. Nothing was sent."
        ));
    }
    let words = match provider.is_local() {
        true => AiTrouble::Other(format!(
            "No model server answers at {}. Is it running?",
            provider.address
        )),
        false => AiTrouble::NoInternet,
    };
    Failure {
        trouble: words,
        again: (trouble == LineTrouble::Nobody).then_some(Duration::ZERO),
        refused: false,
    }
}

/// An error in the middle of a reply.
pub(crate) fn gave_up(error: &Value, provider: &Provider, key: &str) -> Failure {
    let said = Said {
        status: error.pointer("/error/code").and_then(number).unwrap_or(500),
        words: words(error, key),
        ..Said::default()
    };
    answer(&said, provider)
}

/// What a service says instead of a reply.
#[derive(Default)]
struct Said {
    status: u16,
    code: String,
    words: String,
    too_long: bool,
    /// How long it wants to be left alone.
    wait: Option<Duration>,
    /// It says itself that the same request will never work.
    hopeless: bool,
}

impl Said {
    fn by(report: &ErrorReport, key: &str) -> Said {
        let body: Value = report
            .provider_response_body()
            .and_then(|body| serde_json::from_str(body).ok())
            .unwrap_or_default();
        let code = report.code.clone().unwrap_or_default();
        // An error in the middle of a reply has its number only in the text, if at all.
        let status = report
            .http_status
            .filter(|status| !(200..300).contains(status))
            .or(code.parse().ok())
            .unwrap_or_default();
        let repeat = report
            .provider_response_headers()
            .and_then(|head| head.get("x-should-retry"));
        Said {
            status,
            code,
            words: words(&body, key),
            too_long: status == 413 || report.is_context_overflow(),
            wait: report.retry_after(SystemTime::now()),
            hopeless: repeat.is_some_and(|value| value == "false"),
        }
    }

    fn is_limit(&self) -> bool {
        let words = self.words.to_lowercase();
        let codes = [
            "rate_limit",
            "insufficient_quota",
            "billing",
            "credit_balance",
            "spend_limit",
            "usage_limit",
        ];
        // Anthropic has no number of its own for an empty account.
        let empty = ["credit balance", "usage limit", "spend limit"];
        matches!(self.status, 402 | 429)
            || (self.status == 0 && codes.iter().any(|limit| self.code.contains(limit)))
            || (self.status == 400 && empty.iter().any(|limit| words.contains(limit)))
    }

    /// OpenRouter found no host for the settings that openctrl insists on.
    fn is_about_hosts(&self) -> bool {
        let words = self.words.to_lowercase();
        let about = ["no endpoints", "data policy", "routing requirements"];
        matches!(self.status, 404 | 503) && about.iter().any(|about| words.contains(about))
    }

    fn wait_or(&self, usual: Option<Duration>) -> Option<Duration> {
        let wait = self.wait.or(usual).filter(|wait| *wait <= LONGEST_WAIT);
        wait.filter(|_| !self.hopeless)
    }
}

/// The service answered, but not with a reply.
fn answer(said: &Said, provider: &Provider) -> Failure {
    let name = &provider.name;
    let quoted = match said.words.as_str() {
        "" => String::new(),
        words => format!(" It says: {words}"),
    };
    if said.is_limit() {
        return Failure {
            trouble: AiTrouble::Limit(match said.words.as_str() {
                "" => format!("{name} takes no more requests right now."),
                words => words.into(),
            }),
            again: said.wait_or(None),
            refused: false,
        };
    }
    if provider.speaks == Speaks::OpenRouter && said.is_about_hosts() {
        return Failure::told(format!(
            "No service that keeps no data offers this model right now. openctrl does not use another one by itself.{quoted}"
        ));
    }
    if said.too_long {
        return Failure::told(format!(
            "This task has become too long for this model.{quoted}"
        ));
    }
    match said.status {
        401 => Failure::last(AiTrouble::KeyRefused),
        403 if provider.speaks == Speaks::Anthropic => Failure::last(AiTrouble::KeyRefused),
        404 => Failure::told(format!(
            "{name} does not know this model. Choose another one in Settings.{quoted}"
        )),
        300..=399 => Failure::told(format!(
            "{name} wants the request to go to another address. openctrl sends your key only to the one that you chose."
        )),
        408 | 409 | 500.. | 0 => Failure {
            trouble: AiTrouble::Other(format!("{name} has a problem right now.{quoted}")),
            again: said.wait_or(Some(A_MOMENT)),
            refused: false,
        },
        _ => Failure {
            refused: matches!(said.status, 400 | 422),
            ..Failure::told(format!(
                "{name} says that something is wrong with this request.{quoted}"
            ))
        },
    }
}

/// Some services write the number as a text.
fn number(code: &Value) -> Option<u16> {
    match code {
        Value::String(code) => code.parse().ok(),
        code => code.as_u64()?.try_into().ok(),
    }
}

/// What the service says about it, if that is meant for people. Never the key, which some services repeat.
fn words(body: &Value, key: &str) -> String {
    let places = [
        "/error/message",
        "/response/error/message",
        "/message",
        "/error",
    ];
    let mut found = places
        .iter()
        .filter_map(|place| body.pointer(place)?.as_str());
    let words = found.next().unwrap_or_default().trim();
    let words = match key {
        "" => words.into(),
        key => words.replace(key, "…"),
    };
    match words.char_indices().nth(MOST_LETTERS) {
        Some((end, _)) => format!("{}…", &words[..end]),
        None => words,
    }
}
