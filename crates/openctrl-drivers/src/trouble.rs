//! What went wrong, in words that help a person, and whether it is worth another try.

use crate::network::LineTrouble;
use crate::provider::{Provider, Speaks};
use openctrl_core::ai::AiTrouble;
use rig_core::{ErrorKind, ErrorReport};
use serde_json::Value;
use std::time::{Duration, SystemTime};

/// Nobody notices a wait that is shorter than this. Every longer one is a matter of the task, which can show it and be stopped.
const LONGEST_MOMENT: Duration = Duration::from_secs(3);
/// If the service does not say how long it needs.
const A_MOMENT: Duration = Duration::from_millis(500);
/// Who has to wait longer than this has to come back another time.
const LONGEST_PAUSE: Duration = Duration::from_secs(5 * 60);
/// Some services ask for no time at all, again and again.
const SHORTEST_PAUSE: Duration = Duration::from_secs(1);
/// If a service with a problem does not say how long it needs.
const A_PAUSE: Duration = Duration::from_secs(5);
/// If a service that was asked too often does not say it. Most of them count per minute.
const A_LONG_PAUSE: Duration = Duration::from_secs(15);
const MOST_LETTERS: usize = 300;

const TOO_LONG: &str = "Your reply was too long, so its end was cut off. Send fewer steps in one reply, and go on in the next one. \
    If a single text was too long, divide it: type only its next part, a few hundred words, and send the one after it in the next \
    reply.";
const EMPTY: &str = "Your reply was empty. If everything that the person asked for is done, answer with done. If not, send the \
    next steps.";
const NO_STEPS: &str = "You called do_steps without any steps, so nothing ran. Send the steps with it, or answer the person in \
    words without calling it.";
const CALLED_TWICE: &str = "You called do_steps more than once in one reply, and nothing after the first call ran. The person has \
    not seen your answer yet. Put all steps into one list, also say and done.";
const NO_SUCH_TOOL: &str = "You called a tool that does not exist, so nothing from there on ran. do_steps is the only one. Put \
    everything that you want to do into its list of steps.";
const UNREADABLE_CALL: &str = "Your call of a tool could not be read, so nothing from there on ran. Call do_steps once more. What \
    you send with it has to be whole and valid JSON that fits its description.";
const STEPS_AS_WORDS: &str = "You wrote steps into the text of your reply. There they do not count, so nothing ran, and the \
    person did not see your reply. Call the tool do_steps with them. If you only wanted to answer, do it without them.";

#[derive(Debug)]
pub(crate) struct Failure {
    pub(crate) trouble: AiTrouble,
    /// After which moment the same request may be sent once more. Nothing if that would not help, or if it takes longer.
    pub(crate) again: Option<Duration>,
    /// The service answered, and something in the request itself is not to its liking.
    pub(crate) refused: bool,
    /// Somebody answered who does not know such requests, so the address may lack its end.
    pub(crate) no_service: bool,
}

impl Failure {
    pub(crate) fn last(trouble: AiTrouble) -> Failure {
        Failure {
            trouble,
            again: None,
            refused: false,
            no_service: false,
        }
    }

    /// The reply broke off on its way here.
    pub(crate) fn broken() -> Failure {
        Failure {
            again: Some(Duration::ZERO),
            ..Failure::last(AiTrouble::BrokenReply)
        }
    }

    /// The AI hears what was wrong, because the same request would only bring the same again.
    pub(crate) fn useless(why: String) -> Failure {
        Failure::last(AiTrouble::UselessReply(why))
    }

    /// Some models write one call for every step.
    pub(crate) fn called_twice() -> Failure {
        Failure::useless(CALLED_TWICE.into())
    }

    pub(crate) fn endless() -> Failure {
        Failure::last(AiTrouble::Endless)
    }

    pub(crate) fn too_long() -> Failure {
        Failure::useless(TOO_LONG.into())
    }

    /// AI models end a turn without a word when they take their work for done.
    pub(crate) fn empty() -> Failure {
        Failure::useless(EMPTY.into())
    }

    pub(crate) fn no_steps() -> Failure {
        Failure::useless(NO_STEPS.into())
    }

    pub(crate) fn no_such_tool() -> Failure {
        Failure::useless(NO_SUCH_TOOL.into())
    }

    /// The service read the call itself, and could not.
    fn unreadable_call() -> Failure {
        Failure::useless(UNREADABLE_CALL.into())
    }

    pub(crate) fn steps_as_words() -> Failure {
        Failure::useless(STEPS_AS_WORDS.into())
    }

    /// A model server read only so many tokens, and left out the rest without a word.
    pub(crate) fn cut(tokens: u64) -> Failure {
        let thousands = (tokens + 500) / 1000;
        Failure::last(AiTrouble::TooLong(format!(
            "Your model server reads only about {thousands},000 tokens at once and leaves out the rest without a word, so the AI \
             may not know what you asked for. Set the \u{201c}context length\u{201d} of the server to 32,000 or more, and start \
             the model again."
        )))
    }

    pub(crate) fn declined() -> Failure {
        Failure::told("The AI declined to answer this.".into())
    }

    fn told(words: String) -> Failure {
        Failure::last(AiTrouble::Other(words))
    }

    fn wrong_choice(words: String) -> Failure {
        Failure::last(AiTrouble::WrongChoice(words))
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
        ErrorKind::Timeout => {
            let words = format!("{name} did not answer in time.");
            match provider.is_local() {
                // It had minutes, and there is no line that could have been lost.
                true => Failure::told(words),
                false => Failure::last(AiTrouble::Unreachable(words)),
            }
        }
        ErrorKind::Request => Failure::told("openctrl could not put this request together.".into()),
        ErrorKind::Http if !report.retryable => no_service(provider),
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
pub(crate) fn no_service(provider: &Provider) -> Failure {
    let name = &provider.name;
    let words = format!(
        "What {name} sent is not the reply of an AI. Check the address, and whether this network wants you to sign in."
    );
    Failure {
        no_service: true,
        ..match provider.is_own() {
            true => Failure::wrong_choice(words),
            false => Failure::told(words),
        }
    }
}

pub(crate) fn no_answer(trouble: LineTrouble, provider: &Provider) -> Failure {
    let name = &provider.name;
    let words = match trouble {
        LineTrouble::Unsafe => {
            return Failure::told(format!(
                "There is no safe connection to {name}. If this Wi-Fi has a sign-in page, open it in the browser first. If the \
                 date of this computer is wrong, set it. Nothing was sent."
            ));
        }
        _ if provider.is_local() => {
            let address = &provider.address;
            format!("No model server answers at {address}. Is it running?")
        }
        _ if provider.is_own() => {
            format!("I cannot reach {name}. Check the address, or whether you are online.")
        }
        LineTrouble::Offline => return Failure::last(AiTrouble::NoInternet),
        LineTrouble::Nobody | LineTrouble::Cut => {
            format!("I cannot reach {name}. It may be down, or you are not online.")
        }
    };
    Failure {
        // Whoever was not there is not there in the next moment either.
        again: (trouble == LineTrouble::Cut).then_some(Duration::ZERO),
        ..Failure::last(AiTrouble::Unreachable(words))
    }
}

/// An error in the middle of a reply.
pub(crate) fn gave_up(error: &Value, provider: &Provider, key: &str) -> Failure {
    let code = error.pointer("/error/code");
    let status = code.and_then(number).unwrap_or_default();
    let code = code.and_then(Value::as_str).unwrap_or_default();
    let said = Said {
        status,
        code: code.into(),
        words: words(error, key),
        too_long: is_too_long(status, code, &error.to_string()),
        ..Said::default()
    };
    answer(&said, provider)
}

/// What a service says instead of a reply.
#[derive(Default)]
struct Said {
    /// Nothing if it never gave one.
    status: u16,
    code: String,
    words: String,
    /// The request, for this model.
    too_long: bool,
    /// How long it wants to be left alone.
    wait: Option<Duration>,
    /// It says itself that the same request will never work.
    hopeless: bool,
}

impl Said {
    fn by(report: &ErrorReport, key: &str) -> Said {
        let said = report.provider_response_body().unwrap_or(&report.message);
        let body: Value = serde_json::from_str(said).unwrap_or_default();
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
            too_long: is_too_long(status, &code, said),
            code,
            words: words(&body, key),
            wait: report.retry_after(SystemTime::now()),
            hopeless: repeat.is_some_and(|value| value == "false"),
        }
    }

    fn says(&self, any: &[&str]) -> bool {
        let words = self.words.to_lowercase();
        any.iter().any(|some| words.contains(some))
    }

    fn is_called(&self, any: &[&str]) -> bool {
        any.iter().any(|some| self.code.contains(some))
    }

    /// It takes money or a new month to go on.
    fn is_empty_account(&self) -> bool {
        let codes = [
            "insufficient_quota",
            "billing",
            "credit_balance",
            "spend_limit",
            "usage_limit",
        ];
        // Anthropic has no number of its own for an empty account.
        let words = ["credit balance", "usage limit", "spend limit"];
        self.status == 402
            || (matches!(self.status, 0 | 429) && self.is_called(&codes))
            || (matches!(self.status, 400 | 429) && self.says(&words))
    }

    fn is_asked_too_often(&self) -> bool {
        self.status == 429 || (self.status == 0 && self.is_called(&["rate_limit"]))
    }

    /// Nobody waits for the next day. Who means a shorter time usually says how long it is.
    fn is_limit_for_long(&self) -> bool {
        let long = [
            "per day",
            "per-day",
            "daily",
            "per month",
            "per-month",
            "monthly",
        ];
        let money = ["credit", "billing", "quota"];
        let short = ["per min", "per-min", "/min", "per second", "per-second"];
        self.wait.is_none() && (self.says(&long) || self.says(&money) && !self.says(&short))
    }

    /// Some services check what the AI writes, and send an error instead of a call that they cannot read.
    fn is_about_the_call(&self) -> bool {
        matches!(self.status, 0 | 400 | 422)
            && (self.is_called(&["tool_use_failed"]) || self.says(&["failed to call a function"]))
    }

    /// OpenRouter found no host for the settings that openctrl insists on.
    fn is_about_hosts(&self) -> bool {
        let about = ["no endpoints", "data policy", "routing requirements"];
        matches!(self.status, 404 | 503) && self.says(&about)
    }

    /// Without tools, an AI cannot take a single step.
    fn is_about_tools(&self) -> bool {
        let tools = ["tool calling", "tool use", "function calling"];
        let not = ["not support", "not enabled", "not available", "unsupported"];
        matches!(self.status, 400 | 404 | 422)
            && (self.says(&["support tool"]) || self.says(&tools) && self.says(&not))
    }

    /// Google says so with the number for a wrong request.
    fn is_about_the_key(&self) -> bool {
        let wrong = ["not valid", "invalid", "incorrect", "expired"];
        self.status == 400 && self.says(&["api key", "api_key"]) && self.says(&wrong)
    }

    /// The service does not have it, does not have it any more, or not for this. Many say so with the number for a wrong
    /// request.
    fn is_about_the_model(&self) -> bool {
        let codes = [
            "model_not_found",
            "model_decommissioned",
            "model_terms_required",
            "invalid_model",
            "unknown_model",
        ];
        let certain = [
            "model not exist",
            "invalid model:",
            "invalid model id",
            "invalid model name",
            "valid model id",
        ];
        let gone = [
            "not exist",
            "not found",
            "no longer",
            "decommissioned",
            "deprecated",
            "retired",
            "not supported with this model",
            "not support chat",
            "terms acceptance",
        ];
        matches!(self.status, 400 | 410 | 422)
            && (self.is_called(&codes)
                || self.says(&certain)
                || self.says(&["model"]) && self.says(&gone))
    }

    /// There is no such page, whatever the model is called.
    fn is_about_the_page(&self) -> bool {
        let page = ["not found", "invalid url", "endpoint", "route"];
        self.words.is_empty() || (self.says(&page) && !self.says(&["model"]))
    }

    /// For a second try at once.
    fn moment(&self, usual: Option<Duration>) -> Option<Duration> {
        let wait = self.wait.or(usual).filter(|wait| *wait <= LONGEST_MOMENT);
        wait.filter(|_| !self.hopeless)
    }

    /// Nothing if it does not help to wait, or takes too long.
    fn pause(&self, usual: Duration) -> Option<Duration> {
        let wait = self.wait.unwrap_or(usual).max(SHORTEST_PAUSE);
        (wait <= LONGEST_PAUSE && !self.hopeless).then_some(wait)
    }
}

/// `said` is everything, because a router puts the words of the real service deep into its own.
fn is_too_long(status: u16, code: &str, said: &str) -> bool {
    let report = ErrorReport::new(ErrorKind::Provider, said)
        .with_retryable(status == 429)
        .with_http_status(status)
        .with_code(code);
    // Some requests are more than the service takes in a whole minute. It does not help to wait for the next one.
    report.is_context_overflow() || said.to_lowercase().contains("request too large")
}

/// The service answered, but not with a reply.
fn answer(said: &Said, provider: &Provider) -> Failure {
    let name = &provider.name;
    let quoted = match said.words.as_str() {
        "" => String::new(),
        words => format!(" It says: {words}"),
    };
    let limit = || match said.words.as_str() {
        "" => format!("{name} takes no more requests right now."),
        words => words.into(),
    };
    if said.is_empty_account() {
        return Failure::last(AiTrouble::Limit(limit()));
    }
    if said.too_long {
        return Failure::last(AiTrouble::TooLong(format!(
            "This task has become too long for this model. Another one may read more at once.{quoted}"
        )));
    }
    if said.is_asked_too_often() {
        let pause = said.pause(A_LONG_PAUSE);
        return Failure {
            again: said.moment(None),
            ..Failure::last(match pause.filter(|_| !said.is_limit_for_long()) {
                Some(time) => AiTrouble::Wait(time, limit()),
                None => AiTrouble::Limit(limit()),
            })
        };
    }
    if provider.speaks == Speaks::Gemini && said.is_about_the_key() {
        return Failure::last(AiTrouble::KeyRefused);
    }
    if said.is_about_the_call() {
        return Failure::unreadable_call();
    }
    if said.is_about_tools() {
        return Failure::wrong_choice(format!(
            "This model cannot use tools, so it cannot work your apps. Choose another one in Settings.{quoted}"
        ));
    }
    if provider.speaks == Speaks::OpenRouter && said.is_about_hosts() {
        return Failure::wrong_choice(format!(
            "No service that keeps no data offers this model right now. openctrl does not use another one by itself, so \
             choose another model in Settings.{quoted}"
        ));
    }
    if said.is_about_the_model() {
        return Failure {
            refused: true, // if it was about something else after all
            ..Failure::wrong_choice(format!(
                "{name} cannot work with this model. Choose another one in Settings.{quoted}"
            ))
        };
    }
    match said.status {
        401 => Failure::last(AiTrouble::KeyRefused),
        403 if provider.speaks == Speaks::Anthropic => Failure::last(AiTrouble::KeyRefused),
        404 | 405 if provider.is_own() && !said.says(&["model"]) => Failure {
            no_service: said.is_about_the_page(),
            ..Failure::wrong_choice(format!(
                "Nobody at {} knows this model. Check the address, which often ends in /v1, and the name of the model.{quoted}",
                provider.address
            ))
        },
        404 => Failure::wrong_choice(format!(
            "{name} does not know this model. Choose another one in Settings.{quoted}"
        )),
        300..=399 => {
            let words = format!(
                "{name} wants the request to go to another address. openctrl sends your key only to the one that you chose."
            );
            match provider.is_own() {
                true => Failure::wrong_choice(words),
                false => Failure::told(words),
            }
        }
        408 | 409 | 500.. | 0 => {
            let words = format!("{name} has a problem right now.{quoted}");
            match said.pause(A_PAUSE) {
                Some(time) => Failure {
                    again: said.moment(Some(A_MOMENT)),
                    ..Failure::last(AiTrouble::Wait(time, words))
                },
                None => Failure::told(words),
            }
        }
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
