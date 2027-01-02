//! What the service understands and what it says.

use crate::Way;
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use openctrl_speech::{Lost, SAMPLES_A_SECOND};
use serde_json::{Value, json};

/// Those that the service knows, as it calls them and as people do.
pub const LANGUAGES: [(&str, &str); 23] = [
    ("en-IN", "English"),
    ("hi-IN", "Hindi"),
    ("as-IN", "Assamese"),
    ("bn-IN", "Bengali"),
    ("brx-IN", "Bodo"),
    ("doi-IN", "Dogri"),
    ("gu-IN", "Gujarati"),
    ("kn-IN", "Kannada"),
    ("ks-IN", "Kashmiri"),
    ("kok-IN", "Konkani"),
    ("mai-IN", "Maithili"),
    ("ml-IN", "Malayalam"),
    ("mni-IN", "Manipuri"),
    ("mr-IN", "Marathi"),
    ("ne-IN", "Nepali"),
    ("or-IN", "Odia"),
    ("pa-IN", "Punjabi"),
    ("sa-IN", "Sanskrit"),
    ("sat-IN", "Santali"),
    ("sd-IN", "Sindhi"),
    ("ta-IN", "Tamil"),
    ("te-IN", "Telugu"),
    ("ur-IN", "Urdu"),
];

pub fn knows(language: &str) -> bool {
    LANGUAGES.iter().any(|(code, _)| *code == language)
}

/// The settings of one recording stand in its address. Nothing about the person does.
pub fn address(service: &str, way: &Way) -> String {
    let language = way.language.as_deref().unwrap_or("auto");
    let mode = match way.translates {
        true => "translate",
        false => "codemix",
    };
    // "codemix" writes English words as English, such as the name of an app within a Tamil sentence. We tell where a sentence
    // ends, because the person sees it here first.
    format!(
        "{service}?model=saaras:v4&language_code={language}&mode={mode}&stream_type=fast&endpointing=manual&encoding=linear16\
         &sample_rate={SAMPLES_A_SECOND}"
    )
}

pub fn begin() -> String {
    json!({"event": "speech_start"}).to_string()
}

pub fn sound(samples: &[i16]) -> String {
    let bytes: Vec<u8> = samples.iter().flat_map(|one| one.to_le_bytes()).collect();
    json!({"event": "audio_input", "audio": BASE64_STANDARD.encode(bytes)}).to_string()
}

pub fn end() -> [String; 2] {
    ["speech_end", "end"].map(|event| json!({ "event": event }).to_string())
}

#[derive(Debug, PartialEq)]
pub enum Answer {
    /// It listens.
    Ready,
    SoFar(String),
    Final {
        words: String,
        /// As a code, if the service noticed it by itself and is sure enough.
        language: Option<String>,
    },
    /// Everything has been said.
    Over,
    Lost(Lost),
    /// Nothing that matters here.
    Other,
}

/// One short word such as "stop" sounds alike in several languages.
const SURE: f64 = 0.8;

pub fn read(text: &str) -> Answer {
    let Ok(message) = serde_json::from_str::<Value>(text) else {
        return Answer::Other;
    };
    let words = || one_line(message["text"].as_str().unwrap_or_default());
    match message["event"].as_str().unwrap_or_default() {
        "session.begin" => Answer::Ready,
        "transcript.partial" => Answer::SoFar(words()),
        "transcript.final" => {
            let is_sure = message["language_confidence"].as_f64() >= Some(SURE);
            let language = message["language"].as_str().filter(|_| is_sure);
            Answer::Final {
                words: words(),
                language: language.map(str::to_owned),
            }
        }
        "session.end" => Answer::Over,
        // The others are only warnings.
        "error" if message["is_fatal"].as_bool() != Some(false) => Answer::Lost(why(&message)),
        _ => Answer::Other,
    }
}

fn why(error: &Value) -> Lost {
    let status = error["status_code"].as_u64();
    let status = status.and_then(|status| u16::try_from(status).ok());
    reason(status, error["code"].as_str().unwrap_or_default())
}

/// By the status of its answer and the text in it. That may also come from something in between, such as the page of a hotel.
pub fn refused(status: u16, text: &str) -> Lost {
    let answer = serde_json::from_str::<Value>(text).unwrap_or_default();
    let code = answer["error"]["code"].as_str().or(answer["code"].as_str());
    reason(Some(status), code.unwrap_or_default())
}

/// The code comes first, because one status stands for an empty account and for too many at once.
fn reason(status: Option<u16>, code: &str) -> Lost {
    let says = |word| code.contains(word);
    match status {
        _ if says("quota") || says("credit") => Lost::NoCredit,
        _ if says("rate_limit") || says("too_many") => Lost::TooMany,
        _ if says("auth") || says("api_key") || says("subscription_key") => Lost::KeyRefused,
        Some(401 | 403) => Lost::KeyRefused,
        Some(402) => Lost::NoCredit,
        Some(429) => Lost::TooMany,
        _ => Lost::Broken,
    }
}

/// A line break would send a message in some apps, and other control characters could do anything.
fn one_line(text: &str) -> String {
    let text = text.replace(|one: char| one.is_control(), " ");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
