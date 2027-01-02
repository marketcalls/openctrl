//! What else the microphone hears, and the few words that still count then. In a film people say many things, so each word here
//! does no harm if nobody meant it. A yes does, and so it needs a number that no loudspeaker knows.

use super::filming::{about_the_recording, ends_the_recording};
use super::{Body, LOOK_AGAIN};
use openctrl_core::action::Dial;
use openctrl_core::answer::{ByVoice, Said, answer_about_going_on};
use openctrl_core::film::{During, during};
use openctrl_core::indian;
use openctrl_core::local::Local;
use openctrl_core::short::Short;
use openctrl_core::{Choice, Meaning, Weight, Wish, meant};
use openctrl_speech::SAMPLES_A_SECOND;
use openctrl_ui::{Aside, Open};

/// The words of the list are short, also with the pause behind them. A song and most of a film are longer, and nobody has to
/// recognize those.
pub const LONGEST: usize = 4 * SAMPLES_A_SECOND;
/// Samples in silence between two looks, so that the bar tells soon why it does not listen.
const LOOK_AT_REST: usize = 2 * SAMPLES_A_SECOND;

const SILENCE: usize = 5 * SAMPLES_A_SECOND;

/// Why what is heard may not be for openctrl.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Besides {
    /// The computer plays sound.
    Plays,
    /// Only the window for cutting does, see `player`.
    Own,
    /// Another program records, so the person may be talking to somebody else.
    Call,
}

impl Besides {
    /// In a call less counts, so it stays one until the sentence is over.
    pub fn with(self, other: Besides) -> Besides {
        if self == Besides::Call { self } else { other }
    }

    /// What of it counts. Some of it only if they said the name of openctrl before it.
    pub fn counts(self, wish: &Wish, is_called: bool) -> Option<Aside> {
        if let Some(ends) = ends_the_recording(wish.in_english(), is_called, self) {
            return Some(ends);
        }
        match self {
            Besides::Own | Besides::Plays => read(wish, is_called),
            Besides::Call => read(wish, is_called).filter(|aside| {
                matches!(
                    aside,
                    Aside::Stop | Aside::NeverMind(_) | Aside::Recording(During::Stop)
                )
            }),
        }
    }
}

/// Asks the system now and then, because each time takes a few thousandths of a second.
#[derive(Default)]
pub struct Around {
    /// Samples since the last look.
    since: usize,
    pub besides: Option<Besides>,
    /// Samples since a look has found that something plays.
    silent: usize,
}

impl Around {
    pub fn hear(&mut self, samples: &[f32]) {
        self.since += samples.len();
        self.silent += samples.len();
    }

    /// Whether nothing has played for longer than a film is quiet.
    pub fn was_silent(&self) -> bool {
        self.silent >= SILENCE
    }

    pub fn is_due(&self, speaks: bool) -> bool {
        let is_soon = speaks || self.besides.is_some();
        self.since >= if is_soon { LOOK_AGAIN } else { LOOK_AT_REST }
    }

    pub fn look(&mut self, body: &mut impl Body, open: &mut Open) {
        self.since = 0;
        self.besides = if body.in_a_call() {
            Some(Besides::Call)
        } else if body.plays() {
            Some(Besides::Plays)
        } else {
            body.own_plays().then_some(Besides::Own)
        };
        open.plays = self.besides == Some(Besides::Plays);
        open.taken = self.besides == Some(Besides::Call);
        if self.besides.is_some() && !open.taken {
            self.silent = 0;
        }
    }
}

/// Nothing if anything else was said, or anything more.
fn read(wish: &Wish, is_called: bool) -> Option<Aside> {
    if let Some(what) = about_the_recording(wish.in_english(), is_called) {
        return Some(Aside::Recording(what));
    }
    let sound = sound(wish);
    match wish.short() {
        Some(Short::Stop) if ends_everything(wish) => Some(Aside::Stop),
        Some(Short::Stop) => Some(Aside::NeverMind(wish.clone())),
        // A film says that, too, and nobody wants it to go on with what they have halted.
        Some(Short::GoOn) if is_called => Some(Aside::GoOn),
        Some(Short::Wait) if sound.is_some() => Some(Aside::Pause),
        Some(Short::Wait) => Some(Aside::Wait),
        _ if has_yes_and_number(wish) => Some(Aside::Yes(wish.clone())),
        _ => sound.map(Aside::Sound),
    }
}

/// "Never mind" and "stop the task" have nothing to do with a recording.
fn ends_everything(wish: &Wish) -> bool {
    let mut texts = std::iter::once(&wish.words).chain(&wish.english);
    texts.any(|text| during(text) == Some(During::Stop))
}

/// In words that mean only this. "Play" or "next" alone could be a button for the AI that works on a page.
fn sound(wish: &Wish) -> Option<&'static str> {
    let is_next = |text: &str| {
        let words = text.split(|c: char| !c.is_alphanumeric());
        let mut words =
            words.filter(|word| !word.is_empty() && !word.eq_ignore_ascii_case("please"));
        words
            .next()
            .is_some_and(|word| word.eq_ignore_ascii_case("next"))
            && words.next().is_none()
    };
    if is_next(wish.in_english()) {
        return Some("next song");
    }
    // Only here, where something plays for certain. The key for it begins to play in silence.
    if stops_what_plays(wish.in_english()) || indian::stops_what_plays(&wish.words) {
        return Some("play or pause the music");
    }
    let Meaning::Do(Local::Adjust(dial)) = meant(wish, &[]) else {
        return None;
    };
    match dial {
        Dial::PlayOrPause => Some("play or pause the music"),
        Dial::NextTrack => Some("next song"),
        Dial::Louder => Some("turn up the volume"),
        Dial::Quieter => Some("turn down the volume"),
        Dial::SoundOff => Some("mute the sound"),
        // Or nobody could take that back.
        Dial::SoundOn => Some("turn on the sound"),
        _ => None,
    }
}

fn stops_what_plays(text: &str) -> bool {
    const NOTHING: [&str; 8] = [
        "please", "the", "this", "that", "now", "can", "could", "you",
    ];
    const PLAYS: [&str; 8] = [
        "music", "song", "track", "video", "film", "movie", "playback", "it",
    ];
    let text = text.to_lowercase();
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words: Vec<_> = words
        .filter(|word| !word.is_empty() && !NOTHING.contains(word))
        .collect();
    match words[..] {
        ["stop", "playing"] | ["music" | "song" | "track", "off"] => true,
        ["stop" | "pause" | "halt", what]
        | ["stop" | "pause", "playing", what]
        | ["turn" | "switch", "off", what]
        | ["turn" | "switch", what, "off"] => PLAYS.contains(&what),
        _ => false,
    }
}

/// A question shows one from 22 to 98. In a film somebody may say "yes, two", and after two wrong numbers only a hand counts.
/// Whether it fits the question decides the bar. "Go on 47" is a yes to only one of them.
pub fn has_yes_and_number(wish: &Wish) -> bool {
    let is_it = |words: &str| {
        ["", "Go on"].into_iter().any(|label| {
            let choices = [Choice {
                label: label.into(),
                weight: Weight::Main,
            }];
            let with = |yes, number| answer_about_going_on(words, &choices, yes, number);
            with(ByVoice::Never, 0) == Said::HandMissing
                && (20..100).any(|number| with(ByVoice::WithNumber, number) == Said::Choice(0))
        })
    };
    is_it(&wish.words) || wish.english.as_deref().is_some_and(is_it)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(words: &str) -> Option<Aside> {
        read(&Wish::spoken(words, None), false)
    }

    #[test]
    fn a_few_words_count_if_nothing_else_is_said() {
        let louder = Some(Aside::Sound("turn up the volume"));
        let quieter = Some(Aside::Sound("turn down the volume"));
        let play = Some(Aside::Sound("play or pause the music"));
        for (aside, all) in [
            (
                Some(Aside::Stop),
                &["Stop.", "stop it", "Cancel", "रुको।", "நிறுத்து."][..],
            ),
            (
                Some(Aside::Wait),
                &["Wait.", "Wait a second", "Hold on", "एक मिनट"],
            ),
            (Some(Aside::Pause), &["Pause.", "pause", "Pause, please."]),
            (play, &["Play.", "Pause the music."]),
            (
                louder,
                &["Louder!", "Louder, please.", "make it louder", "volume up"],
            ),
            (quieter, &["Quieter.", "a bit quieter"]),
            (
                Some(Aside::Sound("mute the sound")),
                &["Mute.", "mute the sound"],
            ),
            (Some(Aside::Sound("turn on the sound")), &["Unmute."]),
            (
                Some(Aside::Sound("next song")),
                &["Next.", "Next, please.", "Next song"],
            ),
        ] {
            for words in all {
                assert!(said(words) == aside, "{words}");
            }
        }
    }

    /// A recording without the voice of the person most likely has the sound that plays in it, and has to end with a word as well.
    #[test]
    fn a_recording_hears_what_names_it() {
        let stop = Some(Aside::Recording(During::Stop));
        assert!(said("Stop recording.") == stop && said("end the recording") == stop);
        assert!(said("pause the recording") == Some(Aside::Recording(During::Pause)));
        assert!(said("delete the recording").is_none());
        // A video may not end a pause.
        assert!(said("resume recording").is_none());
        let called = read(&Wish::spoken("resume recording", None), true);
        assert!(called == Some(Aside::Recording(During::GoOn)));
        assert!(said("stop the video") == Some(Aside::Sound("play or pause the music")));
        let in_a_call = |words| Besides::Call.counts(&Wish::spoken(words, None), false);
        assert!(in_a_call("stop recording") == stop);
        assert!(in_a_call("pause the recording").is_none());
        // What they want with the video needs the name.
        let wish = Wish::spoken("stop recording and save it", None);
        let save = Some(Aside::EndsAnd(Wish::spoken("save it", None)));
        assert!(Besides::Plays.counts(&wish, false) == stop);
        assert!(Besides::Plays.counts(&wish, true) == save);
        assert!(Besides::Call.counts(&wish, true) == stop);
    }

    /// The phone rings, and the person wants silence.
    #[test]
    fn whatever_plays_can_be_stopped_in_the_words_that_people_use() {
        let play = Some(Aside::Sound("play or pause the music"));
        for words in [
            "Stop the music.",
            "Stop the music, please.",
            "please stop the song",
            "Can you stop the music?",
            "Stop this song",
            "Pause the video.",
            "pause the film",
            "Pause the movie, please",
            "Turn off the music.",
            "Turn the music off.",
            "turn it off",
            "switch off the video",
            "Stop playing.",
            "stop playing the music",
            "Music off.",
            "pause playing the track",
            "stop the playback",
            "halt the music",
            "गाना बंद करो",
            "गाना बंद कर दो।",
            "म्यूज़िक बंद करो",
            "गाना रोको",
            "video band karo",
            "music stop karo",
            "roko gaana",
            "song stop pannu",
            "gaana band karo",
            "गाणं बंद करा",
            "பாட்டை நிறுத்து",
            "மியூசிக்கை நிறுத்து.",
            "music stop பண்ணு",
            "paatu niruthu",
            "పాట ఆపు",
            "ಹಾಡು ನಿಲ್ಲಿಸಿ",
            "പാട്ട് നിർത്തൂ",
            "গান বন্ধ করো",
            "ગીત બંધ કરો",
            "ਗਾਣਾ ਬੰਦ ਕਰੋ",
            "گانا بند کرو",
        ] {
            assert!(said(words) == play, "{words}");
            let wish = Wish::spoken(words, Some("Stop the music."));
            assert!(read(&wish, false) == play, "{words}");
        }
        assert!(
            said("Pause it.") == Some(Aside::Pause),
            "or the task that runs"
        );
        assert!(said("Stop it.") == Some(Aside::Stop));
        // Without a film the same words are a command, and the key could begin to play something. So that command looks first.
        let music = meant(&"stop the music".into(), &[]);
        let stops = openctrl_core::local::Playing::Stops;
        assert_eq!(music, Meaning::Do(Local::Playing(stops)));
        // It goes on already.
        assert!(said("Continue playing.").is_none() && said("resume the music").is_none());
    }

    #[test]
    fn whatever_else_a_film_says_counts_for_nothing() {
        for words in [
            "",
            "Send the report to Sam.",
            "Yes.",
            "No.",
            "Go on.",
            "Continue.",
            "Thank you.",
            "That's all.",
            "Delete it.",
            "Open the calculator.",
            "Close the window.",
            "Press enter.",
            "Take a screenshot.",
            "Brighter.",
            "Volume 100.",
            "Set the volume to one hundred percent.",
            "Turn the volume down to 20.",
            "Brightness zero.",
            "Next to the river",
            "The next one.",
            "Play the video of the attic",
            "Stop the car!",
            "Stop the music and call Sam",
            "I said stop the music",
            "Don't stop the music.",
            "Turn off the light.",
            "Turn off the computer",
            "Turn off",
            "Turn the music on",
            "The music",
            "गाना",
            "गाना बजाओ",
            "दरवाज़ा बंद करो",
            "गाना बंद मत करो",
            "பாட்டு பாடு",
            "Wait for me.",
            "Forget everything.",
            "seven",
            "Show numbers",
            "YOLO mode",
            "Turn on YOLO mode.",
            "Stop asking me.",
            "मुझसे मत पूछो",
        ] {
            assert!(said(words).is_none(), "{words}");
        }
    }

    #[test]
    fn a_yes_counts_only_with_a_number_as_the_question_shows_it() {
        for words in ["Yes 47.", "yes forty seven", "Yes, 4 7", "yeah 47"] {
            let wish = Wish::spoken(words, None);
            assert!(read(&wish, false) == Some(Aside::Yes(wish)), "{words}");
        }
        // "Let “…” go on?" The question decides then whether that is an answer to it.
        for words in [
            "Go on 47.",
            "let it go on, 47",
            "continue 47",
            "जारी रखो 47",
        ] {
            let wish = Wish::spoken(words, None);
            assert!(read(&wish, false) == Some(Aside::Yes(wish)), "{words}");
        }
        for words in [
            "47",
            "Yes, two.",
            "yes 1947",
            "Yes, 47 people came",
            "No 47",
            "go on",
            "go on, two",
            "continue the song 47",
            "send 47",
        ] {
            assert!(said(words).is_none(), "{words}");
        }
    }

    /// If a service listens, it says what the words mean.
    #[test]
    fn the_words_count_in_a_language_that_was_translated() {
        let said = |words, english| read(&Wish::spoken(words, Some(english)), false);
        assert!(said("ಜೋರಾಗಿ", "Louder.") == Some(Aside::Sound("turn up the volume")));
        assert!(said("அடுத்தது", "Next.") == Some(Aside::Sound("next song")));
        assert!(said("ଅଟକାଅ", "Stop.") == Some(Aside::Stop));
        assert!(matches!(said("ஆமாம் 47", "Yes, 47."), Some(Aside::Yes(_))));
        assert!(said("அனுப்பு", "Send it.").is_none());
    }
}
