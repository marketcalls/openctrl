//! For whom a sentence is while a recording has the voice of the person in it. Then what they say is for their video, and not a command:
//! only the few words for the recording itself count, and whatever begins with the name of openctrl.
//!
//! What this part may rely on:
//!
//! - [`Body::recording`](super::Body::recording) is asked as soon as a sentence begins, and not again until its end. Without a voice in
//!   the recording it gives nothing, and then everything is as always.
//! - The recorder knows the time of each sound by the same clock, so it cuts out exactly what [`RunningFilm::said`] and
//!   [`RunningFilm::own_command`] tell it. A sentence begins with its first sound, and that is before anybody recognized a word.
//!
//! - Without a key, the ears listen only as long as the bar is open, see `Order::HandsFree` in `ears.rs`. A recording does not open it.
//! - Beside sound from another program or a call, only the short words of `aside.rs` count, and the bar gets them as always. The
//!   recorder does not hear then when they began.
//!
//! What the others rely on:
//!
//! - Nothing that was for the video gets to the bar or onto the screen, not even for a moment.
//! - Whatever is not surely for openctrl is for the video.

use openctrl_core::film::{During, during};
use openctrl_core::name::{Called, calls, without_name};
use openctrl_ui::{Films, RunningFilm};
use std::sync::Arc;
use std::time::Instant;

/// A sentence that the recording hears as well.
pub struct Recorded {
    pub film: Arc<dyn RunningFilm>,
    /// When its first sound was there.
    pub began: Instant,
    /// Another model has heard the name of openctrl in it, so these are only the words behind that.
    pub is_called: bool,
}

/// The recording that hears the person right now. Nothing once it is over, or if they did not want their voice in it.
pub fn with_my_voice(films: &dyn Films) -> Option<Arc<dyn RunningFilm>> {
    let film = films.running()?;
    (film.record().with.my_voice && film.became().is_none()).then_some(film)
}

#[derive(Debug, PartialEq, Eq)]
enum For {
    Recording(During),
    /// What they want from it.
    Openctrl(String),
    Video,
}

impl Recorded {
    /// The whole sentence, and the name before it if that is there. Gives back what openctrl should do now.
    pub fn ends(&self, words: &str) -> Option<String> {
        match whose(words, self.is_called) {
            For::Recording(what) => {
                self.film.said(what, self.began, Instant::now());
                None
            }
            For::Openctrl(words) => {
                self.film.own_command(self.began, Instant::now());
                Some(words)
            }
            For::Video => None,
        }
    }
}

fn whose(words: &str, is_called: bool) -> For {
    if words.trim().is_empty() {
        return For::Video; // also if the name that another model has heard is not there
    }
    let is_called = is_called || calls(words) == Some(Called::Surely);
    let rest = if is_called {
        without_name(words)
    } else {
        words
    };
    match during(rest) {
        Some(what) => For::Recording(what),
        None if is_called => For::Openctrl(rest.trim().into()),
        None => For::Video,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::films::tests::{Recorder, Running};
    use openctrl_core::film::{Record, What, With};
    use openctrl_ui::Became;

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
            assert_eq!(whose(words, false), For::Video, "{words}");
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
            assert_eq!(whose(words, false), For::Recording(what), "{words}");
        }
    }

    #[test]
    fn its_name_makes_it_a_command() {
        for words in [
            "openctrl, open the calculator",
            "Hey openctrl, open the calculator",
        ] {
            assert_eq!(
                whose(words, false),
                For::Openctrl("open the calculator".into()),
                "{words}"
            );
        }
        assert_eq!(whose("openctrl", false), For::Openctrl(String::new()));
        assert_eq!(whose("", true), For::Video);
        assert_eq!(
            whose("open the mail", true),
            For::Openctrl("open the mail".into())
        );
    }

    #[test]
    fn the_recorder_hears_what_was_not_for_the_video() {
        let film = Arc::new(Running::new(Record::of(What::Screen)));
        let sentence = Recorded {
            film: film.clone(),
            began: Instant::now(),
            is_called: false,
        };
        assert_eq!(sentence.ends("and now we open the mail"), None);
        assert!(film.told().is_empty());
        assert_eq!(sentence.ends("pause"), None);
        assert_eq!(film.told(), ["Pause"]);
        let wanted = sentence.ends("openctrl, open the mail");
        assert_eq!(wanted.as_deref(), Some("open the mail"));
        assert_eq!(film.told(), ["openctrl was meant"]);
    }
}
