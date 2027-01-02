//! The few words for a recording while the bar is closed, such as "wait", "remember this place" and "stop". The words that wake
//! openctrl are looked for at the same time, see `wake`, and everything else is for the video and forgotten.
//!
//! Whoever explains something says these words as well: "Wait, this one is wrong." So they count only if nothing else was said for a
//! moment before them and after them. Waiting for that costs nothing, because the recorder cuts out the sentence by the time at which it
//! was said.

use super::aside::Besides;
use super::filming::{Left, Meanwhile, Recorded, Said, Spoken};
use openctrl_ui::{AtWork, RunningFilm};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// From the end of one sentence to the beginning of the next. Both have a little silence of their own, so together it is as long as the
/// pause that ends a sentence for the bar.
const ALONE: Duration = Duration::from_millis(450);

pub struct Alone {
    recorded: Recorded,
    /// When somebody was heard last.
    before: Option<Instant>,
    waits: Option<Words>,
}

/// A sentence that may be one of these. The next moment tells.
struct Words {
    words: String,
    spoken: Spoken,
    besides: Option<Besides>,
}

impl Alone {
    pub fn new(film: Arc<dyn RunningFilm>) -> Alone {
        Alone {
            recorded: Recorded { film },
            before: None,
            waits: None,
        }
    }

    /// Whether the recording has ended.
    pub fn is_over(&self) -> bool {
        !self.recorded.runs()
    }

    /// Somebody spoke until then, whatever they said.
    pub fn was_spoken(&mut self, spoken: Spoken) {
        self.before = Some(spoken.ended);
        self.waits = None;
    }

    /// The same with all of the words. None of them was the name.
    pub fn was_said(&mut self, words: String, spoken: Spoken, besides: Option<Besides>) {
        let follows = |before| spoken.began.saturating_duration_since(before) < ALONE;
        let is_alone = !self.before.is_some_and(follows);
        self.was_spoken(spoken);
        self.waits = is_alone.then_some(Words {
            words,
            spoken,
            besides,
        });
    }

    /// The same with the name before them, which makes them for openctrl also if more was said around them.
    pub fn was_called(
        &mut self,
        words: &str,
        spoken: Spoken,
        besides: Besides,
        at_work: &AtWork,
    ) -> Left {
        self.was_spoken(spoken);
        let said = Said {
            words,
            english: None,
            is_called: true,
        };
        let now = Meanwhile {
            besides: Some(besides),
            at_work,
        };
        self.recorded.ends(said, spoken, now)
    }

    /// Somebody speaks since then.
    pub fn begins(&mut self, spoken: Spoken) {
        // They go on after a breath, so what came before was a part of it.
        self.waits
            .take_if(|it| spoken.began.saturating_duration_since(it.spoken.ended) < ALONE);
    }

    /// Nobody speaks at this moment. The recorder hears of the words as soon as it is clear that they were alone.
    pub fn is_quiet(&mut self, now: Instant, at_work: &AtWork) -> Left {
        let is_alone = |it: &mut Words| now.saturating_duration_since(it.spoken.ended) >= ALONE;
        match self.waits.take_if(is_alone) {
            Some(it) => {
                let said = Said {
                    words: &it.words,
                    ..Said::default()
                };
                let now = Meanwhile {
                    besides: it.besides,
                    at_work,
                };
                self.recorded.ends(said, it.spoken, now)
            }
            None => Left::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::films::tests::Running;
    use openctrl_core::film::{Record, What};

    /// What the recorder heard of these sentences, each with its words and from when to when it was said, in tenths of a second.
    fn told(said: &[(&str, u64, u64)]) -> Vec<String> {
        let film = Arc::new(Running::new(Record::of(What::Screen)));
        let begin = Instant::now();
        let at = |tenths: u64| begin + Duration::from_millis(100 * tenths);
        let mut alone = Alone::new(film.clone());
        let mut now = 0;
        for (words, from, to) in said {
            while now < *from {
                alone.is_quiet(at(now), &AtWork::default());
                now += 1;
            }
            let spoken = Spoken {
                began: at(*from),
                ended: at(*to),
            };
            alone.begins(spoken);
            now = *to + 2; // the ears know a little later that it is over
            alone.was_said((*words).into(), spoken, None);
        }
        for now in now..now + 20 {
            alone.is_quiet(at(now), &AtWork::default());
        }
        film.told()
    }

    #[test]
    fn a_word_counts_only_if_it_is_alone() {
        assert_eq!(told(&[("wait", 10, 14)]), ["Pause"]);
        let goes_on = ("this one is wrong", 17, 30);
        assert!(told(&[("wait", 10, 14), goes_on]).is_empty());
        let before = ("and here they say", 0, 8);
        assert!(told(&[before, ("stop", 10, 14)]).is_empty());
        let all = [before, ("wait", 20, 24), ("go on", 40, 44), ("and", 60, 62)];
        assert_eq!(told(&all), ["Pause", "GoOn"]);
        // Somebody hesitates in the middle.
        assert!(told(&[("wait", 10, 14), ("wait", 16, 20), ("no", 22, 24)]).is_empty());
    }
}
