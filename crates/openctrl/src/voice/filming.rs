//! For whom a sentence is while a recording has the voice of the person in it. Then what they say is for their video, and not a command:
//! only the few words for the recording itself count, and whatever begins with the name of openctrl.
//!
//! What this part may rely on:
//!
//! - [`Body::recording`](super::Body::recording) is asked as soon as a sentence begins. Without a voice in the recording it gives nothing,
//!   and then everything is as always. One that ended by itself is still heard for a while, see [`after`].
//! - The recorder knows the time of each sound by the same clock, so it cuts out exactly what [`RunningFilm::said`] and
//!   [`RunningFilm::own_command`] tell it. Both times are counted from the samples of the microphone, see [`Spoken`]. That the words are
//!   recognized later, or that somebody has waited for an answer meanwhile, changes nothing.
//! - Without a key and with the bar closed, [`wake`](super::wake) listens for the same words, and recognizes them only on this computer.
//! - Beside sound from another program or a call less counts, see [`counts_beside`].
//!
//! What the others rely on:
//!
//! - Nothing that was for the video gets to the bar or onto the screen, not even for a moment.
//! - Whatever is not surely for openctrl is for the video.

use super::after::{self, may_not_know};
use super::aside::Besides;
use openctrl_core::film::{During, during};
use openctrl_core::name::{Called, calls, without_name};
use openctrl_core::short::{Short, is_enough, short};
use openctrl_core::spoken::plain_words;
use openctrl_speech::SAMPLES_A_SECOND;
use openctrl_ui::{Aside, Films, RunningFilm};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The first letters of a word are often too quiet to be taken for a voice, such as an "s" or an "h".
const FIRST_LETTERS: Duration = Duration::from_millis(100);
/// The last ones fade away.
const LAST_LETTERS: Duration = Duration::from_millis(150);

/// From when to when somebody spoke, counted from the samples of the microphone. When the words were recognized does not matter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spoken {
    pub began: Instant,
    pub ended: Instant,
}

impl Spoken {
    /// The voice began `ago` samples before the one that was heard at `until`. It has not ended yet.
    pub fn since(until: Instant, ago: usize) -> Spoken {
        let voice = earlier(until, ago);
        let began = voice.checked_sub(FIRST_LETTERS).unwrap_or(voice);
        Spoken {
            began,
            ended: began,
        }
    }

    /// Whether it began soon after the other one.
    pub fn follows(self, other: Spoken, within: Duration) -> bool {
        self.began.saturating_duration_since(other.ended) < within
    }

    /// Counted in the same way.
    pub fn ends(&mut self, until: Instant, ago: usize) {
        // Not later than now, because nobody knows what comes next.
        let ended = (earlier(until, ago) + LAST_LETTERS).min(until);
        self.ended = ended.max(self.began);
    }
}

fn earlier(until: Instant, samples: usize) -> Instant {
    let ago = Duration::from_secs_f64(samples as f64 / SAMPLES_A_SECOND as f64);
    until.checked_sub(ago).unwrap_or(until)
}

/// The words of one sentence.
#[derive(Clone, Copy, Debug, Default)]
pub struct Said<'a> {
    /// As they were said, also with the name of openctrl.
    pub words: &'a str,
    /// What they mean, if something has translated them.
    pub english: Option<&'a str>,
    /// It was for openctrl, and nobody has to find its name in these words: another model has heard it, or they said it just before.
    pub is_called: bool,
}

impl Said<'_> {
    fn is_for_openctrl(self) -> bool {
        let calls = |text| calls(text) == Some(Called::Surely);
        self.is_called || calls(self.words) || self.english.is_some_and(calls)
    }
}

/// A sentence that the recording hears as well.
pub struct Recorded {
    pub film: Arc<dyn RunningFilm>,
}

/// The recording with the voice of the person in it that runs, or the last one until the next begins.
pub fn last_with_my_voice(films: &dyn Films) -> Option<Arc<dyn RunningFilm>> {
    films.running().filter(|film| film.record().with.my_voice)
}

/// The one that hears the person right now. Nothing once it is over, or if they did not want their voice in it.
pub fn with_my_voice(films: &dyn Films) -> Option<Arc<dyn RunningFilm>> {
    last_with_my_voice(films).filter(runs)
}

pub fn runs(film: &Arc<dyn RunningFilm>) -> bool {
    film.became().is_none()
}

/// What is left to do after the recorder knows about a sentence.
#[derive(Debug, PartialEq)]
pub enum Left {
    Nothing,
    /// This is for the bar. They said only "stop", and that ends whatever else openctrl does as well.
    Tell(Aside),
    /// What they want from openctrl.
    Do(String),
}

impl Recorded {
    /// For a sentence that began then. `film` is the last one that heard the person, and it may be over by now.
    pub fn of(film: Option<Arc<dyn RunningFilm>>, began: Instant) -> Option<Recorded> {
        let film = film.filter(|film| runs(film) || may_not_know(&**film, began))?;
        Some(Recorded { film })
    }

    pub fn runs(&self) -> bool {
        runs(&self.film)
    }

    /// The whole sentence. `besides` is what else the microphone hears: then less counts.
    pub fn ends(&self, said: Said, spoken: Spoken, besides: Option<Besides>) -> Left {
        if !self.runs() {
            return after::ends(&*self.film, said, spoken);
        }
        let Spoken { began, ended } = spoken;
        match whose(said, besides) {
            For::Recording { what, is_all } => {
                if what == During::Stop && besides.is_some() && !said.is_for_openctrl() {
                    // A loudspeaker may have said it, and then nobody knows that it is over.
                    self.film.set_unnoticed(Some(ended));
                }
                self.film.said(what, began, ended);
                match is_all {
                    true => Left::Tell(Aside::Stop),
                    false => Left::Nothing,
                }
            }
            For::Openctrl(words) => {
                self.film.own_command(began, ended);
                Left::Do(words)
            }
            For::Video => Left::Nothing,
        }
    }

    /// They explain something for longer than anybody needs for a command.
    pub fn goes_on(&self, until: Instant) {
        if !self.runs() {
            self.film.set_unnoticed(Some(until));
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum For {
    Recording {
        what: During,
        /// They did not say what has to stop.
        is_all: bool,
    },
    /// What they want from it.
    Openctrl(String),
    Video,
}

pub(super) fn whose(said: Said, besides: Option<Besides>) -> For {
    let words = said.words;
    let is_called = said.is_for_openctrl();
    let rest = match is_called {
        true => without_name(words),
        false => words,
    };
    // The words themselves are certain, and a translation is asked only if nobody here knows them.
    let own = during(rest).map(|what| (what, rest));
    let found = own.or_else(|| in_translation(said, is_called));
    match found {
        Some((what, text)) if besides.is_none_or(|it| counts_beside(what, is_called, it)) => {
            let is_all = what == During::Stop && short(text) == Some(Short::Stop);
            For::Recording { what, is_all }
        }
        // In a call they may say all of that to somebody else, and a film says many things.
        Some(_) => For::Video,
        None if is_called => For::Openctrl(rest.trim().into()),
        None => For::Video,
    }
}

/// The same in English, and the text that says so. What somebody explains is translated as well, and then "enough" or "that's all" stands
/// there for many everyday words. So the end has to be named, and only who says the name of openctrl throws something away like this.
fn in_translation(said: Said<'_>, is_called: bool) -> Option<(During, &str)> {
    const ENDS: [&str; 7] = ["stop", "end", "finish", "cancel", "halt", "abort", "off"];
    let text = without_name(said.english?);
    let what = during(text)?;
    let counts = match what {
        During::Stop => {
            let words = plain_words(text);
            words.iter().any(|word| ENDS.contains(&word.as_str())) && !is_enough(said.words)
        }
        During::ThrowAway => is_called,
        During::Pause | During::GoOn | During::Mark => true,
    };
    counts.then_some((what, text))
}

/// Whether this counts although somebody else may have said it. What was recorded is kept after "stop", and a pause ends with one word.
/// But a film may not end a pause, however it says so: the microphone, the camera and the screen would record again without the person.
/// Nor may it throw anything away. Both need the name of openctrl.
fn counts_beside(what: During, is_called: bool, besides: Besides) -> bool {
    match (besides, what) {
        (_, During::Stop) => true,
        (Besides::Call, _) => false,
        (Besides::Plays | Besides::Own, During::Pause | During::Mark) => true,
        (Besides::Plays | Besides::Own, During::GoOn | During::ThrowAway) => is_called,
    }
}

/// "Stop recording", "pause the recording". One without the voice of the person hears these beside sound, too. "Stop the video" is about
/// the one that plays.
pub fn about_the_recording(words: &str, is_called: bool) -> Option<During> {
    let what = during(words).filter(|_| names_the_recording(words))?;
    counts_beside(what, is_called, Besides::Plays).then_some(what)
}

fn names_the_recording(words: &str) -> bool {
    let names = |word: &String| matches!(word.as_str(), "record" | "recording");
    plain_words(words).iter().any(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::films::tests::{Recorder, Running};
    use openctrl_core::film::{Record, What, With};
    use openctrl_ui::Became;

    fn for_whom(words: &str, is_called: bool, besides: Option<Besides>) -> For {
        let said = Said {
            words,
            english: None,
            is_called,
        };
        whose(said, besides)
    }

    #[test]
    fn without_my_voice_everything_is_as_always() {
        let films = Recorder::default();
        let hears = |my_voice| {
            let with = With {
                my_voice,
                ..With::default()
            };
            let film = Running::new(Record {
                with,
                ..Record::of(What::Screen)
            });
            *films.running.lock().unwrap() = Some(Arc::new(film));
            with_my_voice(&films).is_some()
        };
        assert!(!hears(false));
        assert!(hears(true));
        let film = films.running.lock().unwrap().clone().unwrap();
        *film.became.lock().unwrap() = Some(Became::Nothing(None));
        assert!(with_my_voice(&films).is_none(), "it is over");
    }

    #[test]
    fn what_is_said_in_a_video_is_no_command() {
        for words in [
            "open the calculator",
            "and now we delete all of them",
            "never mind",
            "then you open control panel",
            "",
        ] {
            assert_eq!(for_whom(words, false, None), For::Video, "{words}");
        }
    }

    #[test]
    fn the_few_words_for_the_recording_count() {
        use During::{GoOn, Mark, Pause, Stop, ThrowAway};
        for (words, what) in [
            ("Pause.", Pause),
            ("Wait!", Pause),
            ("go on", GoOn),
            ("Stop.", Stop),
            ("remember this place", Mark),
            ("throw it away", ThrowAway),
            ("openctrl, stop", Stop),
        ] {
            let For::Recording { what: heard, .. } = for_whom(words, false, None) else {
                panic!("{words}");
            };
            assert_eq!(heard, what, "{words}");
        }
    }

    #[test]
    fn its_name_makes_it_a_command() {
        for words in [
            "openctrl, open the calculator",
            "Hey openctrl, open the calculator",
        ] {
            assert_eq!(
                for_whom(words, false, None),
                For::Openctrl("open the calculator".into()),
                "{words}"
            );
        }
        assert_eq!(
            for_whom("openctrl", false, None),
            For::Openctrl(String::new())
        );
        assert_eq!(for_whom("", true, None), For::Openctrl(String::new()));
        assert_eq!(
            for_whom("open the mail", true, None),
            For::Openctrl("open the mail".into())
        );
    }

    fn translated(words: &str, english: &str) -> For {
        let said = Said {
            words,
            english: Some(english),
            is_called: false,
        };
        whose(said, None)
    }

    /// For some languages only the small words are known here, and the service for speech says what the rest means.
    #[test]
    fn the_few_words_count_in_their_translation_too() {
        use During::{Mark, Pause, Stop};
        for (words, english, what) in [
            ("రికార్డింగ్ ఆపండి", "Stop recording.", Stop),
            ("ఈ చోటు గుర్తుంచుకో", "Remember this place.", Mark),
            (
                "രെക്കോർഡിംഗ് താൽക്കാലികമായി നിർത്തുക",
                "Pause the recording.",
                Pause,
            ),
        ] {
            let heard = translated(words, english);
            assert!(
                matches!(heard, For::Recording { what: heard, .. } if heard == what),
                "{words}"
            );
        }
        for (words, english) in [
            ("ఇప్పుడు అన్నీ తొలగిద్దాం", "Now we delete all of them."),
            // A model that translates makes short sentences sound like orders, and this one takes the most away.
            ("దీన్ని పారేయండి", "Throw it away."),
            // "Enough" and "not needed" are everyday words in every language.
            ("చాలు", "Enough."),
            ("போதும்", "That's enough."),
            ("వద్దు", "No need, leave it."),
        ] {
            assert_eq!(translated(words, english), For::Video, "{words}");
        }
        let called = translated("ఓపెన్‌కంట్రోల్ దీన్ని పారేయండి", "openctrl, throw it away.");
        let throws = matches!(
            called,
            For::Recording {
                what: During::ThrowAway,
                ..
            }
        );
        assert!(throws, "{called:?}");
    }

    /// Whoever wants everything to end says no more than that.
    #[test]
    fn stop_alone_is_for_everything() {
        let is_all =
            |words| matches!(for_whom(words, false, None), For::Recording { is_all, .. } if is_all);
        assert!(is_all("Stop.") && is_all("openctrl, stop"));
        assert!(!is_all("stop recording") && !is_all("that's all") && !is_all("pause"));
    }

    #[test]
    fn beside_a_film_or_a_call_only_what_does_no_harm_counts() {
        let counts =
            |words, besides| matches!(for_whom(words, false, Some(besides)), For::Recording { .. });
        for words in [
            "stop",
            "wait",
            "remember this place",
            "openctrl, go on",
            "openctrl, go on recording",
            "openctrl, throw it away",
        ] {
            assert!(counts(words, Besides::Plays), "{words}");
        }
        // A video about recording says these as well, and then the microphone and the screen would be recorded again.
        for words in [
            "go on",
            "go on recording",
            "resume recording",
            "throw it away",
            "delete the recording",
        ] {
            assert!(!counts(words, Besides::Plays), "{words}");
            assert!(!counts(words, Besides::Own), "{words}");
        }
        assert!(counts("stop", Besides::Call) && counts("stop recording", Besides::Call));
        for words in ["wait", "go on recording", "openctrl, throw it away"] {
            assert!(!counts(words, Besides::Call), "{words}");
        }
    }

    #[test]
    fn words_that_name_the_recording_mean_only_that() {
        let stop = about_the_recording("stop recording", false);
        assert_eq!(stop, Some(During::Stop));
        let pause = about_the_recording("Pause the recording.", false);
        assert_eq!(pause, Some(During::Pause));
        let go_on = about_the_recording("resume recording", true);
        assert_eq!(go_on, Some(During::GoOn), "they said the name");
        for words in [
            "stop",
            "pause",
            "go on",
            "resume recording",
            "delete the recording",
            "stop the video",
        ] {
            assert_eq!(about_the_recording(words, false), None, "{words}");
        }
    }

    #[test]
    fn the_recorder_hears_what_was_not_for_the_video() {
        let film = Arc::new(Running::new(Record::of(What::Screen)));
        let sentence = Recorded { film: film.clone() };
        let until = Instant::now();
        let mut spoken = Spoken::since(until, 2 * SAMPLES_A_SECOND);
        spoken.ends(until, SAMPLES_A_SECOND);
        let ends = |words| {
            let said = Said {
                words,
                ..Said::default()
            };
            sentence.ends(said, spoken, None)
        };
        assert_eq!(ends("and now we open the mail"), Left::Nothing);
        assert!(film.told().is_empty());
        assert_eq!(ends("pause"), Left::Nothing);
        assert_eq!(film.told(), ["Pause"]);
        assert_eq!(ends("stop"), Left::Tell(Aside::Stop));
        assert_eq!(film.told(), ["Stop"]);
        let wanted = Left::Do("open the mail".into());
        assert_eq!(ends("openctrl, open the mail"), wanted);
        assert_eq!(film.told(), ["openctrl was meant"]);
        // From a little before the voice to a little after it.
        let second = Duration::from_secs(1);
        let time = (
            until - 2 * second - FIRST_LETTERS,
            until - second + LAST_LETTERS,
        );
        assert_eq!(*film.times.lock().unwrap(), [time; 3]);
    }

    /// Beside sound somebody else may have said it, and then the person goes on explaining. Their own "stop" they know.
    #[test]
    fn a_stop_from_a_loudspeaker_goes_unnoticed() {
        let now = Instant::now();
        let spoken = Spoken {
            began: now,
            ended: now,
        };
        let is_unnoticed = |words, besides| {
            let film = Arc::new(Running::new(Record::of(What::Screen)));
            let said = Said {
                words,
                ..Said::default()
            };
            Recorded { film: film.clone() }.ends(said, spoken, besides);
            assert_eq!(film.told(), ["Stop"]);
            *film.became.lock().unwrap() = Some(Became::Nothing(None));
            film.unnoticed().is_some()
        };
        assert!(is_unnoticed("stop", Some(Besides::Plays)));
        assert!(is_unnoticed("stop recording", Some(Besides::Call)));
        assert!(!is_unnoticed("openctrl, stop", Some(Besides::Plays)));
        assert!(!is_unnoticed("stop", None));
    }

    #[test]
    fn a_sentence_never_ends_before_it_began_or_in_the_future() {
        let until = Instant::now();
        let mut spoken = Spoken::since(until, 0);
        spoken.ends(until, 0);
        assert_eq!(spoken.ended, until);
        spoken.ends(until, 10 * SAMPLES_A_SECOND);
        assert_eq!(spoken.ended, spoken.began);
    }
}
