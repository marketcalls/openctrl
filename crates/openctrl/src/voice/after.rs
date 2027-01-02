//! The time right after a recording that ended by itself: what it recorded was closed, the hour was over, or the disk was full.
//!
//! Whoever explains something looks at that, and not at the sign. So they go on for a while, and then "now we delete all of them" would
//! be a command. Until they show that they know, or were quiet for a while, what they say is still for their video. They read in the
//! bar that it is over, and what they can do.
//!
//! When it ended, and until when they went on, is kept by the recording itself, see [`RunningFilm::unnoticed`]. The bar opens to show the
//! video, and that begins the listening anew.

use super::filming::{For, Left, Meanwhile, Said, Spoken, whose};
use openctrl_core::album::{self, Does, Which};
use openctrl_core::film::{During, Order, Said as Meant, Seen, Use, understand};
use openctrl_ui::{Aside, AtWork, NotDone, RunningFilm};
use std::time::{Duration, Instant};

/// Nobody who explains something is quiet for so long and has still not looked.
const GOES_ON: Duration = Duration::from_secs(20);

/// Whether somebody who began to speak then may still believe that it records.
pub fn may_not_know(film: &dyn RunningFilm, began: Instant) -> bool {
    let goes_on = |last| began.saturating_duration_since(last) < GOES_ON;
    film.unnoticed().is_some_and(goes_on)
}

/// What is left to do after a sentence in this time.
pub fn ends(film: &dyn RunningFilm, said: Said, spoken: Spoken, at_work: &AtWork) -> Left {
    let now = Meanwhile {
        besides: None,
        at_work,
    };
    let left = match whose(said, now) {
        For::Recording { what, also } => match what {
            // "Stop recording" gets an answer, or they would not know whether anything was kept.
            During::Stop => Left::Tell(also.unwrap_or(Aside::Recording(what))),
            During::ThrowAway => Left::Tell(Aside::Recording(what)),
            // The recording is no more, but a task can still wait or go on.
            During::Pause | During::GoOn | During::Mark => also.map_or_else(is_over, Left::Tell),
        },
        For::Task(end) => Left::Tell(Aside::NeverMind(end)),
        For::Openctrl(words) => Left::Do(words),
        For::Video if said.words.trim().is_empty() => return Left::Nothing, // a noise tells nothing
        For::Video if is_about_what_was_kept(said) => Left::Do(said.words.into()),
        For::Video => is_over(),
    };
    let goes_on = left == is_over() && !said.is_called;
    film.set_unnoticed(goes_on.then_some(spoken.ended));
    left
}

fn is_over() -> Left {
    Left::Tell(Aside::NotDone(NotDone::RecordingIsOver))
}

/// "Open it", "copy it" and "save it" are what the bar offers now. None of them does harm if it was for the video after all.
fn is_about_what_was_kept(said: Said) -> bool {
    let opens = |text: &str| album::read(text).is_some_and(|it| it.does == Does::Open(Which::It));
    let makes_a_file = |text: &str| {
        let Meant::Orders(orders) = understand(text, &Seen::default()) else {
            return false;
        };
        let makes = |used: &Use| matches!(used, Use::Copy | Use::Save(..) | Use::SaveAs(..));
        matches!(&orders[..], [Order::Use(used)] if makes(used))
    };
    let is_it = |text: &str| opens(text) || makes_a_file(text);
    is_it(said.words) || said.english.is_some_and(is_it)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::films::tests::Running;
    use openctrl_core::film::{Record, What};

    fn at(begin: Instant, seconds: u64) -> Spoken {
        let began = begin + Duration::from_secs(seconds);
        let ended = began + Duration::from_secs(1);
        Spoken { began, ended }
    }

    /// What comes of these words, and whether the next ones are still for the video.
    fn said(words: &str, is_called: bool) -> (Left, bool) {
        let begin = Instant::now();
        let film = Running::new(Record::of(What::Screen));
        film.ends_by_itself(begin);
        let said = Said {
            words,
            english: None,
            is_called,
        };
        let left = ends(&film, said, at(begin, 5), &AtWork::default());
        assert!(film.told().is_empty(), "it is over, and hears nothing");
        (left, may_not_know(&film, at(begin, 10).began))
    }

    #[test]
    fn whoever_explains_hears_that_it_is_over() {
        for words in [
            "now we delete all of them",
            "delete it",
            "send it to Mara",
            "open the calculator",
            "wait",
            "remember this place",
        ] {
            assert_eq!(said(words, false), (is_over(), true), "{words}");
        }
        assert_eq!(said(" ", false), (Left::Nothing, true), "only a noise");
    }

    #[test]
    fn whoever_knows_is_understood_as_always() {
        for words in ["open it", "Copy it.", "save it", "save it as a gif"] {
            assert_eq!(said(words, false), (Left::Do(words.into()), false));
        }
        let wanted = Left::Do("open the calculator".into());
        assert_eq!(
            said("openctrl, open the calculator", false),
            (wanted, false)
        );
        assert_eq!(said("stop", false), (Left::Tell(Aside::Stop), false));
        let stops = Left::Tell(Aside::Recording(During::Stop));
        assert_eq!(said("stop recording", false), (stops, false));
        let throws = Left::Tell(Aside::Recording(During::ThrowAway));
        assert_eq!(said("throw it away", false), (throws, false));
        assert_eq!(
            said("pause", true),
            (is_over(), false),
            "they spoke to openctrl"
        );
    }

    #[test]
    fn a_task_waits_and_goes_on_also_after_the_end() {
        let at_work = AtWork {
            task: true,
            ..AtWork::default()
        };
        for (words, hears) in [("wait", Aside::Wait), ("go on", Aside::GoOn)] {
            let begin = Instant::now();
            let film = Running::new(Record::of(What::Screen));
            film.ends_by_itself(begin);
            let said = Said {
                words,
                ..Said::default()
            };
            let left = ends(&film, said, at(begin, 5), &at_work);
            assert_eq!(left, Left::Tell(hears), "{words}");
        }
    }

    #[test]
    fn it_lasts_as_long_as_they_go_on() {
        let begin = Instant::now();
        let film = Running::new(Record::of(What::Screen));
        film.ends_by_itself(begin);
        let knows = |seconds| !may_not_know(&film, at(begin, seconds).began);
        assert!(!knows(19) && knows(20));
        let explains = Said {
            words: "and then this one",
            english: None,
            is_called: false,
        };
        ends(&film, explains, at(begin, 15), &AtWork::default());
        assert!(!knows(35) && knows(36));
    }
}
