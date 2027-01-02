//! What "mute" means while others hear the person.

use super::{Touch, said};
use crate::action::Dial;
use crate::command::{self, Meaning};
use crate::indian;
use crate::local::Local;
use crate::spoken::plain_words;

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
        _ => indian::everyday::turns_microphone(text).or_else(|| mutes(text))?,
    };
    Some(Touch::Microphone(on, apps))
}

/// "I'm in a meeting, mute" and "call aa raha hai mute karo", which mean the loudspeaker everywhere else.
fn mutes(text: &str) -> Option<bool> {
    let on = match command::understand(text, &[]) {
        Meaning::Do(Local::Adjust(Dial::SoundOff)) => false,
        Meaning::Do(Local::Adjust(Dial::SoundOn)) => true,
        _ => return None,
    };
    (!names_the_sound(text) && !is_about_everybody(text)).then_some(on)
}

/// "Mute the sound" leaves the microphone as it is, and so does "mute the computer".
fn names_the_sound(text: &str) -> bool {
    const OF_THE_COMPUTER: [&str; 9] = [
        "audio",
        "speaker",
        "speakers",
        "loudspeaker",
        "loudspeakers",
        "computer",
        "laptop",
        "mac",
        "pc",
    ];
    let words = plain_words(text);
    words.iter().any(|it| OF_THE_COMPUTER.contains(&&**it))
        || indian::everyday::names_one_of(text, &["sound", "song", "video"])
}

/// "Mute all" is a button for the others in many apps for calls, and can be the sound of everything as well. In a call, only the AI
/// can see which one.
pub fn is_about_everybody(text: &str) -> bool {
    let all = ["all", "everything", "everybody", "everyone"];
    matches!(&said(text)[..], [mute, whom] if ["mute", "unmute"].contains(&&**mute) && all.contains(&&**whom))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turns(text: &str) -> Option<bool> {
        match in_a_call(text, vec![])? {
            Touch::Microphone(on, _) => Some(on),
            touch => panic!("{text}: {touch:?}"),
        }
    }

    /// Everything else that says "mute", too. The others would go silent, and still hear everything.
    #[test]
    fn also_everyday_words_mean_the_own_microphone() {
        for text in [
            "I'm in a meeting, mute",
            "mute, I'm in a meeting",
            "I got a call, mute",
            "my phone is ringing, mute it",
            "call aa raha hai mute karo",
            "call varudhu mute pannu",
        ] {
            assert_eq!(turns(text), Some(false), "{text}");
        }
        for text in [
            "turn off mute",
            "turn mute off",
            "take off mute",
            "unmute again",
            "mute off karo",
            "mute off pannu",
            "mute बंद करो",
        ] {
            assert_eq!(turns(text), Some(true), "{text}");
        }
    }

    #[test]
    fn whoever_names_the_sound_means_the_sound() {
        for text in [
            "mute the sound completely",
            "mute the whole computer",
            "silence the laptop",
            "the volume is too loud, mute",
            "sound back on",
            "unmute the audio again",
            "call aa raha hai, awaaz mute karo",
            "sound mute karo",
            "volume mute pannu",
            "ஒலி mute பண்ணு",
        ] {
            assert_eq!(turns(text), None, "{text}");
            assert!(!is_about_everybody(text), "{text}");
        }
    }

    #[test]
    fn all_can_be_the_others_in_the_call() {
        for text in ["mute all", "Mute everything.", "unmute everything"] {
            assert!(is_about_everybody(text), "{text}");
            assert_eq!(turns(text), None, "{text}");
        }
        for text in [
            "mute",
            "mute everything except Sam",
            "mute all sound",
            "louder",
        ] {
            assert!(!is_about_everybody(text), "{text}");
        }
    }
}
