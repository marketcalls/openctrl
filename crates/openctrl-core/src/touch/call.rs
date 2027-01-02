//! What "mute" means while others hear the person.

use super::{Touch, said};
use crate::indian;

/// In a call, "mute" means the own microphone, and never the sound of the others. `apps` are the ids of those that use one.
pub fn in_a_call(text: &str, apps: Vec<String>) -> Option<Touch> {
    let words = said(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let on = match words[..] {
        [verb @ ("mute" | "unmute")]
        | [verb @ ("mute" | "unmute"), "it" | "me" | "myself"]
        | [verb @ ("mute" | "unmute"), "my", "mic" | "microphone"] => verb == "unmute",
        ["mic" | "microphone", on @ ("on" | "off")]
        | [
            "turn" | "switch",
            "my",
            "mic" | "microphone",
            on @ ("on" | "off"),
        ]
        | [
            "turn" | "switch",
            on @ ("on" | "off"),
            "my",
            "mic" | "microphone",
        ] => on == "on",
        _ => indian::everyday::turns_microphone(text)?,
    };
    Some(Touch::Microphone(on, apps))
}
