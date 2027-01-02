//! One sentence that somebody says without a key, from its first sound to what came of it. Who speaks when and what else can be heard
//! meanwhile is known by `hands_free`.

use super::aside::{Besides, LONGEST};
use super::filming::{self, Left, Meanwhile, Recorded, Said, Spoken};
use super::hands_free::is_over;
use super::{
    Body, Change, Heard, Listening, Lost, Moment, Recognizer, STEP, rescued, tells_with_the_name,
};
use openctrl_core::Wish;
use openctrl_core::name::{after_name, calls, without_name};
use openctrl_ui::{Aside, NotDone, Spoke};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

pub(super) struct Sentence {
    pub(super) recognizer: Box<dyn Recognizer>,
    heard: Receiver<Heard>,
    /// What the recognizer has heard, but not much more than a few words need.
    pub(super) sound: Vec<f32>,
    /// The recognizer gave up before the end.
    pub(super) lost: Option<Lost>,
    pub(super) now: Listening,
    english: Option<String>,
    translated_from: Option<String>,
    /// Nothing before the first word. A running task stops for words, but not for a door.
    pub(super) shown: Option<Listening>,
    pub(super) length: usize,
    /// The length it had when the last new word came.
    pub(super) new_since: usize,
    /// What the voice sounded like in this pause.
    pub(super) finished: Option<bool>,
    /// Nothing had played for a while, nor in the first moment.
    pub(super) began_in_silence: bool,
    /// The length it had when something was first found to play.
    pub(super) first_sound: Option<usize>,
    /// Since it began, a film or a call has begun too.
    pub(super) besides: Option<Besides>,
    /// openctrl's own player played when it began. That became silent, and hears what was said.
    pub(super) beside_player: bool,
    /// Another model has heard the name in it, so the words are only those behind that.
    has_name: bool,
    /// The name was the sentence before, so all of this is for openctrl.
    follows_name: bool,
    /// All that was recognized, also with the name.
    said: String,
    pub(super) spoken: Spoken,
    /// The voice is in a recording, so nobody sees these words before it is clear for whom they are.
    pub(super) recorded: Option<Recorded>,
}

pub(super) enum Caught {
    Nothing,
    Words,
    /// One of the few words that count without the service. The bar has it already, see `unheard`.
    Told,
    Lost(Lost),
}

type Tell = Box<dyn FnMut(Heard) + Send>;

/// What is known of a sentence before its first word.
#[derive(Clone, Copy, Default)]
pub(super) struct First {
    /// Another model has heard the name of openctrl in it.
    pub(super) has_name: bool,
    /// They have just said the name, and nothing else.
    pub(super) follows_name: bool,
    pub(super) beside_player: bool,
}

impl Sentence {
    pub(super) fn begin(
        body: &mut impl Body,
        first: First,
        spoken: Spoken,
    ) -> Result<Sentence, Lost> {
        Sentence::begin_with(body, first, spoken, |body, tell| body.recognize(tell))
    }

    pub(super) fn begin_with<B: Body>(
        body: &mut B,
        First {
            has_name,
            follows_name,
            beside_player,
        }: First,
        spoken: Spoken,
        recognize: impl FnOnce(&mut B, Tell) -> Option<Box<dyn Recognizer>>,
    ) -> Result<Sentence, Lost> {
        let (tell, heard) = channel();
        let recorded = Recorded::of(body.recording(), spoken.began);
        let recognizer = recognize(body, tells_with_the_name(body.usual_sites(), tell));
        Ok(Sentence {
            recognizer: recognizer.ok_or(Lost::CannotLoad)?,
            heard,
            sound: Vec::new(),
            lost: None,
            now: Listening {
                began: Some(spoken.began),
                ..Listening::default()
            },
            english: None,
            translated_from: None,
            shown: None,
            length: 0,
            new_since: 0,
            finished: None,
            began_in_silence: false,
            first_sound: None,
            besides: None,
            beside_player,
            has_name,
            follows_name,
            said: String::new(),
            spoken,
            recorded,
        })
    }

    /// Whoever explains something does not wait until the recorder is there, and the whole sentence is for their video. Whether words were on
    /// the screen that are gone now.
    pub(super) fn is_recorded_by_now(
        &mut self,
        body: &impl Body,
        show: &mut dyn FnMut(Moment),
    ) -> bool {
        if self.recorded.is_some() {
            return false;
        }
        let film = body.recording().filter(filming::runs);
        self.recorded = film.map(|film| Recorded { film });
        let had_words = self.recorded.is_some() && self.shown.take().is_some();
        if had_words {
            show(Moment::Over(Wish::default()));
        }
        had_words
    }

    /// Nobody else can be meant, neither somebody in a call nor whoever watches the video later, and no video can have said it.
    pub(super) fn is_for_the_bar(&self) -> bool {
        self.besides.is_none() && self.recorded.is_none() && !self.beside_player
    }

    pub(super) fn makes_silent(&self, show: &mut dyn FnMut(Moment)) {
        if self.beside_player {
            show(Moment::Aside(Aside::Speaks(self.spoken.began)));
        }
    }

    /// It is over for the player, which hears of each of them once. So the video goes on if it was nothing.
    fn is_for_player(&mut self, wish: Wish, by_name: bool, show: &mut dyn FnMut(Moment)) {
        if std::mem::take(&mut self.beside_player) {
            show(Moment::Aside(Aside::Spoke(Spoke {
                since: self.spoken.began,
                wish,
                by_name,
            })));
        }
    }

    pub(super) fn is_nothing_for_player(&mut self, show: &mut dyn FnMut(Moment)) {
        self.is_for_player(Wish::default(), false, show);
    }

    pub(super) fn end_beside(
        &mut self,
        besides: Besides,
        body: &impl Body,
        changes: &Receiver<Change>,
        show: &mut dyn FnMut(Moment),
    ) -> Option<Caught> {
        if let Caught::Lost(why) = self.end(changes)? {
            return Some(Caught::Lost(why));
        }
        let mut not_done = None;
        // One that is over hears nothing any more, and then these words count as always.
        if let Some(recorded) = self.recorded.take_if(|it| it.runs()) {
            let now = Meanwhile {
                besides: Some(besides),
                at_work: &body.at_work(),
            };
            match recorded.ends(self.for_recording(), self.spoken, now) {
                Left::Nothing => return Some(Caught::Nothing),
                Left::Tell(aside) => {
                    show(Moment::Aside(aside));
                    return Some(Caught::Words);
                }
                Left::Do(words) => {
                    let why = match besides {
                        Besides::Plays => Some(NotDone::BesideSound),
                        Besides::Call => Some(NotDone::InACall),
                        Besides::Own => None, // the window with the player does it
                    };
                    not_done = why.filter(|_| !words.is_empty()).map(Aside::NotDone);
                    self.now.words = words;
                    self.beside_player = besides == Besides::Own;
                }
            }
        }
        if self.beside_player {
            self.is_for_player(self.wish(), true, show);
            return Some(Caught::Words);
        }
        let counts = besides.counts(&self.wish(), self.is_called());
        Some(match counts.or(not_done) {
            Some(aside) => {
                show(Moment::Aside(aside));
                Caught::Words
            }
            None => Caught::Nothing,
        })
    }

    /// Takes the words that were recognized meanwhile.
    pub(super) fn catch_up(&mut self) -> Caught {
        let mut caught = Caught::Nothing;
        while let Ok(heard) = self.heard.try_recv() {
            match heard {
                Heard::Ready => {}
                Heard::Pause { finished } => self.finished = Some(finished),
                Heard::English(text) => self.english = Some(text),
                Heard::Translated(language) => self.translated_from = Some(language),
                Heard::SoFar(words) | Heard::Final(words) => {
                    self.is_told(words);
                    caught = Caught::Words;
                }
                Heard::Lost(why) => return Caught::Lost(why),
            }
        }
        caught
    }

    /// All of it so far. The bar gets it without the name of openctrl.
    fn is_told(&mut self, said: String) {
        let words = match self.has_name {
            // If the name is not found any more, nothing of it counts, or a piece of the name would become part of the order.
            true => after_name(&said).unwrap_or_default(),
            false => without_name(&said),
        };
        if self.now.words != words {
            self.new_since = self.length;
            self.now.words = words.into();
        }
        self.said = said;
    }

    /// Whether they said the name of openctrl before it. To be asked as soon as all words are there, because "open control" can still
    /// become a panel.
    fn is_called(&self) -> bool {
        self.follows_name
            || match self.has_name {
                true => after_name(&self.said).is_some(),
                false => calls(&self.said).is_some(),
            }
    }

    /// "Openctrl", and then they wait for a moment.
    pub(super) fn is_only_the_name(&self) -> bool {
        self.is_called() && !self.follows_name && !self.has_words()
    }

    pub(super) fn for_recording(&self) -> Said<'_> {
        let is_called = self.is_called();
        Said {
            words: if is_called {
                &self.now.words
            } else {
                &self.said
            },
            english: self.english.as_deref(),
            is_called,
        }
    }

    pub(super) fn show(&mut self, show: &mut dyn FnMut(Moment)) {
        if !self.is_for_the_bar() {
            return;
        }
        if !self.now.words.trim().is_empty() && self.shown.as_ref() != Some(&self.now) {
            show(Moment::Listening(self.now.clone()));
            self.shown = Some(self.now.clone());
        }
    }

    pub(super) fn hears(&mut self, sound: &[f32]) {
        self.recognizer.hear(sound);
        if self.sound.len() <= LONGEST {
            self.sound.extend(sound);
        }
    }

    /// Nothing if the person closed the bar meanwhile. The recognizer has its own limits, so an answer always comes.
    pub(super) fn end(&mut self, changes: &Receiver<Change>) -> Option<Caught> {
        self.recognizer.finish();
        self.last_words(changes)
    }

    pub(super) fn last_words(&mut self, changes: &Receiver<Change>) -> Option<Caught> {
        let caught = self.last_words_within(Duration::MAX, changes)?;
        Some(caught.unwrap_or(Caught::Lost(Lost::NoAnswer)))
    }

    /// The same, but the inner one is nothing if it takes longer than that.
    pub(super) fn last_words_within(
        &mut self,
        limit: Duration,
        changes: &Receiver<Change>,
    ) -> Option<Option<Caught>> {
        if let Some(why) = self.lost {
            return Some(Some(Caught::Lost(why)));
        }
        let since = Instant::now();
        loop {
            if is_over(changes) {
                return None;
            }
            match self.heard.recv_timeout(STEP) {
                Ok(Heard::Final(words)) => {
                    self.is_told(words);
                    let is_empty = !self.has_words() && self.shown.is_none();
                    return Some(Some(if is_empty {
                        Caught::Nothing
                    } else {
                        Caught::Words
                    }));
                }
                Ok(Heard::SoFar(words)) => self.is_told(words),
                Ok(Heard::English(text)) => self.english = Some(text),
                Ok(Heard::Translated(language)) => self.translated_from = Some(language),
                Ok(Heard::Ready | Heard::Pause { .. }) => {}
                Err(RecvTimeoutError::Timeout) if since.elapsed() >= limit => return Some(None),
                Err(RecvTimeoutError::Timeout) => {}
                Ok(Heard::Lost(why)) => return Some(Some(Caught::Lost(why))),
                Err(RecvTimeoutError::Disconnected) => {
                    return Some(Some(Caught::Lost(Lost::Crashed)));
                }
            }
        }
    }

    pub(super) fn is_over(&mut self, body: &impl Body, show: &mut dyn FnMut(Moment)) {
        if let Some(recorded) = self.recorded.take() {
            let now = Meanwhile {
                besides: None,
                at_work: &body.at_work(),
            };
            match recorded.ends(self.for_recording(), self.spoken, now) {
                Left::Nothing => return self.is_nothing_for_player(show),
                Left::Tell(aside) => {
                    show(Moment::Aside(aside));
                    return self.is_nothing_for_player(show);
                }
                Left::Do(words) => self.now.words = words,
            }
        }
        if self.beside_player {
            return self.is_for_player(self.wish(), self.is_called(), show);
        }
        let wish = self.wish();
        self.now.words.clone_from(&wish.words);
        self.now.rests = false; // nothing is to begin early any more
        self.show(show);
        if self.shown.is_some() {
            show(Moment::Over(wish));
        }
    }

    /// The person does not have to say them again. Whether there were any for the bar.
    pub(super) fn rescues_words(&mut self, why: Lost, show: &mut dyn FnMut(Moment)) -> bool {
        let has_words = self.has_words() && self.is_for_the_bar();
        self.is_nothing_for_player(show);
        if has_words {
            show(rescued(self.now.words.clone(), why));
        }
        has_words
    }

    pub(super) fn wish(&self) -> Wish {
        let english = self.english.as_deref().and_then(|it| match self.has_name {
            true => after_name(it), // the words alone are understood as well
            false => Some(without_name(it)),
        });
        let wish = Wish::spoken(&self.now.words, english);
        wish.translated_from(self.translated_from.clone())
    }

    /// The bar has got what they meant in another way, and nobody waits for these any more.
    pub(super) fn forgets_its_words(&mut self, show: &mut dyn FnMut(Moment)) {
        self.now.words.clear();
        self.said.clear();
        self.english = None;
        if self.shown.take().is_some() {
            show(Moment::Over(Wish::default()));
        }
    }

    pub(super) fn has_words(&self) -> bool {
        !self.now.words.trim().is_empty()
    }
}
