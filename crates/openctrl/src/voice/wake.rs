//! Waits for somebody to say the name of openctrl while the bar is closed. What is said without it goes nowhere and is forgotten.
//!
//! While a recording runs, this listens also if they do not want to be waited for otherwise. Without it nobody could end the recording
//! with a word. The few words for it count then as well, see [`Alone`].

use super::alone::Alone;
use super::aside::Besides;
use super::filming::{Left, Spoken};
use super::{Heard, Lost, Microphone, Recognizer, STEP};
use openctrl_core::name::{Called, calls};
use openctrl_core::sentence::{Part, Sentences};
use openctrl_desktop::microphone::{Event, Trouble};
use openctrl_speech::SAMPLES_A_SECOND;
use openctrl_ui::{Aside, AtWork, NotDone, RunningFilm};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError, channel};
use std::time::{Duration, Instant};

/// Shorter than for a command, because whoever turns away from somebody else to call openctrl hardly stops before it.
const PAUSE: Duration = Duration::from_millis(300);
/// Samples of a sentence that are recognized. The name comes at the beginning.
const LONGEST: usize = SAMPLES_A_SECOND * 5 / 2;
/// The same once the name was heard in it, if only the whole sentence tells what to do. Nobody needs longer for a word to a recording.
const LONGEST_CALLED: usize = SAMPLES_A_SECOND * 10;
/// Samples from one question whether anybody may be heard to the next. Each takes a few thousandths of a second.
const LOOK_AGAIN: usize = 2 * SAMPLES_A_SECOND;
/// The same while somebody speaks, to whether the computer plays. Between two words of a film it may just be quiet.
const PLAYS_AGAIN: usize = SAMPLES_A_SECOND / 5;
/// For the rest of the words. The recognizer has its own limits, but nobody should miss the next sentence for that long.
const ANSWER: Duration = Duration::from_secs(2);
/// So many in a row, and the next one would be lost as well.
const MOST_LOST: u32 = 3;

/// What waiting for the name needs from this computer. Tests bring their own.
pub trait Place {
    fn microphone(&mut self) -> Result<Box<dyn Microphone>, Trouble>;
    /// Looks for the name, and only on this computer. The words come to `tell`, on another thread.
    fn recognize_name(&mut self, tell: Box<dyn FnMut(Heard) + Send>)
    -> Option<Box<dyn Recognizer>>;
    /// The computer is locked or dark, or another program records. The microphone is off then. A recording goes on during a call, so
    /// that is no reason as long as one runs.
    fn is_private(&mut self) -> bool;
    /// Whether another program records.
    fn in_a_call(&mut self) -> bool;
    /// What can be heard of this computer right now.
    fn plays(&mut self) -> Option<Besides>;
    /// The one that runs, with the voice of the person or without it.
    fn recording(&self) -> Option<Arc<dyn RunningFilm>>;
    /// What openctrl does besides the recording.
    fn at_work(&self) -> AtWork;
    /// For the bar. They said "stop", and the recording has heard it, but something else may run as well. Or the bar is there because of
    /// the name, and what they said with it was not done.
    fn tells(&mut self, aside: Aside);
}

/// What has ended the waiting.
pub enum Waited {
    Called(Call),
    /// Something else has to be done.
    Over,
    Private,
    NoMicrophone,
    /// Nothing recognizes the words.
    Broken,
}

/// Somebody said the name.
pub struct Call {
    /// The microphone is still on, but not if something else plays that may have said it: then nothing of the sentence is kept, because the
    /// bar would do it as soon as the video is over.
    pub carried: Option<Carried>,
    /// When they began.
    pub since: Instant,
    /// They wanted something with it that is lost for this reason.
    pub wants_more: bool,
}

/// How long it waits for what.
pub struct Waits {
    /// Until the computer is not private any more.
    pub private: Duration,
    pub microphone: Duration,
    /// Until it tries again what was broken.
    pub broken: Duration,
    /// Whoever was called takes the microphone within this.
    pub answer: Duration,
    /// After that, whoever waits has to look after something else as well.
    pub most: Duration,
}

/// The next order, and what was heard if it came because somebody said the name. `called` says that to whoever gives the orders.
/// `has_to_look` is asked now and then, because the microphone should not go off and on for nothing.
pub fn next_or_name<T, P: Place>(
    place: &mut P,
    orders: &Receiver<T>,
    waits: &Waits,
    has_to_look: &mut dyn FnMut() -> bool,
    called: &mut dyn FnMut(Instant),
) -> (Result<T, RecvTimeoutError>, Option<Carried>) {
    let end = Instant::now() + waits.most;
    loop {
        let mut order = None;
        let mut looked = Instant::now();
        let waited = wait_for_name(place, &mut || {
            order = match orders.try_recv() {
                Ok(order) => Some(Ok(order)),
                Err(TryRecvError::Disconnected) => Some(Err(RecvTimeoutError::Disconnected)),
                Err(TryRecvError::Empty) if looked.elapsed() >= waits.most => {
                    looked = Instant::now();
                    has_to_look().then_some(Err(RecvTimeoutError::Timeout))
                }
                Err(TryRecvError::Empty) => None,
            };
            order.is_some()
        });
        let pause = match waited {
            Waited::Called(call) => {
                called(call.since);
                if call.wants_more {
                    place.tells(Aside::NotDone(NotDone::BesideSound));
                }
                return (orders.recv_timeout(waits.answer), call.carried);
            }
            Waited::Over => return (order.unwrap_or(Err(RecvTimeoutError::Timeout)), None),
            Waited::Private => waits.private,
            Waited::NoMicrophone => waits.microphone,
            Waited::Broken => waits.broken,
        };
        match orders.recv_timeout(pause) {
            Err(RecvTimeoutError::Timeout) if Instant::now() < end => {}
            next => return (next, None),
        }
    }
}

/// Asks `is_over` all the time, because a key that is held needs the microphone at once.
pub fn wait_for_name<P: Place>(place: &mut P, is_over: &mut dyn FnMut() -> bool) -> Waited {
    if is_over() {
        return Waited::Over;
    }
    if place.is_private() {
        return Waited::Private;
    }
    let Ok(mut microphone) = place.microphone() else {
        return Waited::NoMicrophone;
    };
    let mut sentences = Sentences::default();
    let (mut since_look, mut until) = (0, Instant::now());
    let mut hears = Hears {
        now: None,
        has_played: None,
        since_played: 0,
        lost_in_a_row: 0,
        alone: place.recording().map(Alone::new),
    };
    loop {
        if is_over() || hears.alone.as_ref().is_some_and(Alone::is_over) {
            return Waited::Over;
        }
        let samples = match microphone.next(STEP) {
            Some(Event::Sound {
                samples,
                until: heard,
                ..
            }) => {
                until = heard;
                samples
            }
            Some(Event::OnlySilence) | None => Vec::new(),
            Some(Event::Ended(_)) => return Waited::NoMicrophone,
        };
        since_look += samples.len();
        let parts = sentences.hear(&samples, PAUSE);
        let begins = parts.iter().any(|part| matches!(part, Part::Begins { .. }));
        if begins || since_look >= LOOK_AGAIN {
            since_look = 0;
            if place.is_private() {
                return Waited::Private;
            }
        }
        // Once more after the last part, because the words come a little later than the sound.
        for part in parts.into_iter().map(Some).chain([None]) {
            match hears.part(part, until, place, is_over) {
                Heeds::Nothing => {}
                Heeds::Ended(waited) => return waited,
                Heeds::Name {
                    sound,
                    began,
                    beside_player,
                    wants_more,
                } => {
                    let carried = sound.map(|sound| Carried {
                        sound: Some((sound, until)),
                        microphone,
                        beside_player,
                    });
                    return Waited::Called(Call {
                        carried,
                        since: began,
                        wants_more,
                    });
                }
            }
        }
        if let Some(alone) = hears.alone.as_mut().filter(|_| !sentences.speaks())
            && let Left::Tell(aside) = alone.is_quiet(until, &place.at_work())
        {
            place.tells(aside);
        }
    }
}

/// What it does next.
enum Heeds {
    /// It goes on.
    Nothing,
    Name {
        /// Of the sentence so far. Nothing if it may have been a video that said it.
        sound: Option<Vec<f32>>,
        began: Instant,
        /// openctrl's own player played.
        beside_player: bool,
        /// See [`Call::wants_more`].
        wants_more: bool,
    },
    Ended(Waited),
}

struct Hears {
    now: Option<Sentence>,
    /// Since this sentence began. Anything else counts more than the own player, see `player`.
    has_played: Option<Besides>,
    since_played: usize,
    lost_in_a_row: u32,
    /// For the recording that runs.
    alone: Option<Alone>,
}

impl Hears {
    /// The last sample was heard at `until`.
    fn part<P: Place>(
        &mut self,
        part: Option<Part>,
        until: Instant,
        place: &mut P,
        is_over: &mut dyn FnMut() -> bool,
    ) -> Heeds {
        let mut ends = false;
        match part {
            Some(Part::Begins { sound, ago }) => {
                (self.has_played, self.since_played) = (place.plays(), 0);
                let spoken = Spoken::since(until, ago);
                if let Some(alone) = &mut self.alone {
                    alone.begins(spoken);
                }
                let Some(sentence) = Sentence::begin(place, sound, spoken) else {
                    return Heeds::Ended(Waited::Broken);
                };
                self.now = Some(sentence);
            }
            Some(Part::GoesOn(sound)) => {
                self.since_played += sound.len();
                if self.now.is_some() && self.since_played >= PLAYS_AGAIN {
                    self.looks(place);
                    self.since_played = 0;
                }
                if let Some(sentence) = &mut self.now {
                    sentence.hear(sound);
                }
            }
            Some(Part::Ends { ago }) => {
                ends = true;
                let mut spoken = Spoken::since(until, ago);
                spoken.ends(until, ago);
                if let Some(sentence) = &mut self.now {
                    sentence.spoken.ends(until, ago);
                } else if let Some(alone) = &mut self.alone {
                    alone.was_spoken(spoken); // the end of a long one
                }
            }
            None => {}
        }
        let is_last = ends || self.now.as_ref().is_some_and(Sentence::is_long);
        let needs_all = is_last && self.beside_recording(place).is_some();
        let Some(sentence) = &mut self.now else {
            return Heeds::Nothing;
        };
        let found = match is_last {
            true => sentence.end(needs_all, is_over),
            false => sentence.catch_up(),
        };
        if let Found::Name(words) = &found
            && let Some(besides) = self.beside_recording(place)
        {
            return self.is_called_beside(words, besides, is_last.then_some(until), ends, place);
        }
        self.found(found, ends, place)
    }

    /// What else the microphone hears while a recording runs. Then the name alone does not tell for whom a sentence is: "openctrl, stop" is
    /// for the recording, and it counts also in a call.
    fn beside_recording(&mut self, place: &mut impl Place) -> Option<Besides> {
        self.alone.as_ref()?;
        match place.in_a_call() {
            true => Some(Besides::Call),
            false => self.looks(place).filter(|it| *it == Besides::Plays),
        }
    }

    /// Somebody said the name then. `is_last` is when the last sound of it was heard, if nothing more of it is recognized.
    fn is_called_beside(
        &mut self,
        words: &str,
        besides: Besides,
        is_last: Option<Instant>,
        ends: bool,
        place: &mut impl Place,
    ) -> Heeds {
        let (Some(alone), Some(sentence)) = (&mut self.alone, &mut self.now) else {
            return Heeds::Nothing;
        };
        let Some(until) = is_last else {
            sentence.is_called = true;
            return Heeds::Nothing;
        };
        self.lost_in_a_row = 0;
        let left = if ends || sentence.is_called {
            if !ends {
                sentence.spoken.ends(until, 0);
            }
            alone.was_called(words, sentence.spoken, besides, &place.at_work())
        } else {
            Left::Do(words.into()) // only its beginning is known
        };
        let began = sentence.spoken.began;
        self.now = None;
        match left {
            Left::Tell(aside) => place.tells(aside),
            // In a call they may say it to somebody else, or somebody says it to them.
            Left::Do(wanted) if besides == Besides::Plays => {
                return Heeds::Name {
                    sound: None,
                    began,
                    beside_player: false,
                    wants_more: !wanted.is_empty(),
                };
            }
            Left::Do(_) | Left::Nothing => {}
        }
        Heeds::Nothing
    }

    /// What has played since the sentence began.
    fn looks(&mut self, place: &mut impl Place) -> Option<Besides> {
        if self.has_played != Some(Besides::Plays) {
            self.has_played = place.plays().or(self.has_played);
        }
        self.has_played
    }

    /// `is_whole` if there is nothing more of the sentence.
    fn found(&mut self, found: Found, is_whole: bool, place: &mut impl Place) -> Heeds {
        match found {
            Found::Nothing => return Heeds::Nothing,
            Found::Interrupted => return Heeds::Ended(Waited::Over),
            Found::Name(_) => {
                let played = self.looks(place);
                let Some(sentence) = self.now.take() else {
                    return Heeds::Nothing;
                };
                return Heeds::Name {
                    sound: (played != Some(Besides::Plays)).then_some(sentence.sound),
                    began: sentence.spoken.began,
                    beside_player: played.is_some(),
                    wants_more: false,
                };
            }
            Found::NoName(words) => {
                self.lost_in_a_row = 0;
                let besides = match place.in_a_call() {
                    true => Some(Besides::Call),
                    false => self.looks(place),
                };
                if let (Some(alone), Some(sentence)) = (&mut self.alone, &self.now)
                    && is_whole
                {
                    alone.was_said(words, sentence.spoken, besides);
                }
            }
            Found::Lost(Lost::CannotLoad) => return Heeds::Ended(Waited::Broken),
            Found::Lost(_) => self.lost_in_a_row += 1,
        }
        if self.lost_in_a_row >= MOST_LOST {
            return Heeds::Ended(Waited::Broken);
        }
        self.now = None; // the rest of it is for nobody
        Heeds::Nothing
    }
}

/// What the words so far say.
enum Found {
    /// Not yet.
    Nothing,
    /// With all words so far.
    Name(String),
    NoName(String),
    /// Something else has to be done, and nobody waits for the words.
    Interrupted,
    Lost(Lost),
}

struct Sentence {
    recognizer: Box<dyn Recognizer>,
    heard: Receiver<Heard>,
    sound: Vec<f32>,
    spoken: Spoken,
    /// The name was heard in it, and the rest decides.
    is_called: bool,
}

impl Sentence {
    fn begin(place: &mut impl Place, sound: Vec<f32>, spoken: Spoken) -> Option<Sentence> {
        let (tell, heard) = channel();
        let tell = move |it| {
            let _ = tell.send(it); // nobody waits for it any more
        };
        let recognizer = place.recognize_name(Box::new(tell))?;
        recognizer.hear(&sound);
        Some(Sentence {
            recognizer,
            heard,
            sound,
            spoken,
            is_called: false,
        })
    }

    /// Nothing more of it is recognized.
    fn is_long(&self) -> bool {
        let most = match self.is_called {
            true => LONGEST_CALLED,
            false => LONGEST,
        };
        self.sound.len() >= most
    }

    fn hear(&mut self, sound: Vec<f32>) {
        self.recognizer.hear(&sound);
        self.sound.extend(sound);
    }

    fn catch_up(&mut self) -> Found {
        while let Ok(heard) = self.heard.try_recv() {
            match heard {
                Heard::SoFar(words) if calls(&words) == Some(Called::Surely) => {
                    return Found::Name(words);
                }
                Heard::Final(words) => return decided(words),
                Heard::Lost(why) => return Found::Lost(why),
                _ => {}
            }
        }
        Found::Nothing
    }

    /// There is no more sound for it. Without `needs_all`, the name is enough, and nobody waits for the last words.
    fn end(&mut self, needs_all: bool, is_over: &mut dyn FnMut() -> bool) -> Found {
        self.recognizer.finish();
        let end = Instant::now() + ANSWER;
        loop {
            match self.heard.recv_timeout(STEP) {
                Ok(Heard::SoFar(words)) if !needs_all && calls(&words) == Some(Called::Surely) => {
                    return Found::Name(words);
                }
                Ok(Heard::Final(words)) => return decided(words),
                Ok(Heard::Lost(why)) => return Found::Lost(why),
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) if is_over() => return Found::Interrupted,
                Err(RecvTimeoutError::Timeout) if Instant::now() < end => {}
                Err(RecvTimeoutError::Timeout) => return Found::Lost(Lost::NoAnswer),
                Err(RecvTimeoutError::Disconnected) => return Found::Lost(Lost::Crashed),
            }
        }
    }
}

fn decided(words: String) -> Found {
    match calls(&words) {
        Some(_) => Found::Name(words),
        None => Found::NoName(words),
    }
}

/// A microphone that begins with what it heard before, so that nothing of the sentence with the name is lost.
pub struct Carried {
    /// And when the last of it was heard.
    sound: Option<(Vec<f32>, Instant)>,
    microphone: Box<dyn Microphone>,
    beside_player: bool,
}

impl Microphone for Carried {
    fn next(&mut self, limit: Duration) -> Option<Event> {
        if let Some((samples, until)) = self.sound.take() {
            return Some(Event::Sound {
                samples,
                level: 0.0,
                until,
            });
        }
        self.microphone.next(limit)
    }

    fn hears(&self) -> bool {
        self.microphone.hears()
    }

    fn begins_with_name(&self) -> bool {
        true
    }

    fn begins_beside_player(&self) -> bool {
        self.beside_player
    }

    fn finish(self: Box<Self>) -> Vec<f32> {
        let mut sound = self.sound.map(|it| it.0).unwrap_or_default();
        sound.extend(self.microphone.finish());
        sound
    }
}

#[cfg(test)]
pub mod tests {
    use super::super::tests::{Next, World, so_far};
    use super::*;
    use crate::films::tests::Running;
    use openctrl_core::film::{Record, What};

    impl Place for World {
        fn microphone(&mut self) -> Result<Box<dyn Microphone>, Trouble> {
            super::super::Body::microphone(self)
        }

        fn recognize_name(
            &mut self,
            tell: Box<dyn FnMut(Heard) + Send>,
        ) -> Option<Box<dyn Recognizer>> {
            super::super::Body::recognize(self, tell)
        }

        fn is_private(&mut self) -> bool {
            let in_a_call = self.recording.is_none() && Place::in_a_call(self);
            super::super::Body::is_locked(self) || in_a_call
        }

        fn in_a_call(&mut self) -> bool {
            super::super::Body::in_a_call(self)
        }

        fn recording(&self) -> Option<Arc<dyn RunningFilm>> {
            super::super::Body::recording(self)
        }

        fn at_work(&self) -> AtWork {
            super::super::Body::at_work(self)
        }

        fn tells(&mut self, aside: Aside) {
            self.does(match aside {
                Aside::Stop => "all stops",
                Aside::NotDone(_) => "says why not",
                Aside::NeverMind(_) => "only the task stops",
                _ => "something else",
            });
        }

        fn plays(&mut self) -> Option<Besides> {
            match super::super::Body::plays(self) {
                true => Some(Besides::Plays),
                false => super::super::Body::own_plays(self).then_some(Besides::Own),
            }
        }
    }

    /// So many tenths of a second.
    fn room(tenths: usize) -> impl Iterator<Item = Next> {
        (0..tenths).map(|_| Next::Room)
    }

    fn voice(tenths: usize) -> impl Iterator<Item = Next> {
        (0..tenths).map(|_| Next::Sound)
    }

    /// `last` is what each sentence turns out to be at its end. It is over when nothing comes any more.
    fn wait(next: impl IntoIterator<Item = Next>, last: &'static str) -> (Waited, World) {
        let mut world = World::new(next);
        world.piece = 1600;
        world.final_words = last;
        wait_in(world)
    }

    pub fn wait_in(mut world: World) -> (Waited, World) {
        world.has_keys();
        let left = world.next.clone();
        let mut is_over = || left.borrow().is_empty();
        let waited = wait_for_name(&mut world, &mut is_over);
        (waited, world)
    }

    /// The microphone with the sentence, if somebody was called and it may go on.
    fn carried(waited: Waited) -> Option<Carried> {
        match waited {
            Waited::Called(call) => call.carried,
            _ => None,
        }
    }

    fn count(world: &World, what: &str) -> usize {
        let did = world.did();
        did.iter().filter(|it| it.starts_with(what)).count()
    }

    /// Samples that were recognized.
    fn recognized(world: &World) -> usize {
        let did = world.did();
        let numbers = did.iter().filter_map(|it| it.strip_prefix("hear "));
        numbers.map(|it| it.parse::<usize>().unwrap()).sum()
    }

    #[test]
    fn the_name_is_enough_and_the_whole_sentence_comes_along() {
        let next = room(10).chain(voice(8)).chain([so_far("Hey openctrl")]);
        let (waited, world) = wait(next.chain(voice(3)), "");
        let mut microphone = carried(waited).expect("nobody was called");
        assert!(microphone.begins_with_name());
        assert_eq!(count(&world, "microphone on"), 1);
        assert_eq!(count(&world, "microphone off"), 0);
        let Some(Event::Sound { samples, .. }) = microphone.next(STEP) else {
            panic!("the sentence is gone");
        };
        let loud = samples.iter().filter(|it| **it > 0.0).count();
        assert_eq!(loud, 8 * 1600);
        assert!(samples.len() > loud, "the first letters are quiet");
        let Some(Event::Sound { samples, .. }) = microphone.next(STEP) else {
            panic!("it does not go on");
        };
        assert_eq!(samples.len(), 1600, "what comes next comes only once");
        assert!(microphone.hears());
        drop(microphone);
        assert_eq!(count(&world, "microphone off"), 1);
    }

    #[test]
    fn what_is_said_without_the_name_wakes_nobody() {
        let sentence = |words| voice(5).chain([so_far(words)]).chain(room(5));
        let next = sentence("see you at five").chain(sentence("tell open control"));
        let (waited, world) = wait(next.chain(room(20)), "see you at five");
        assert!(matches!(waited, Waited::Over));
        assert_eq!(
            (count(&world, "finish"), count(&world, "microphone off")),
            (2, 1)
        );
    }

    /// "Open control" may still become "open control panel".
    #[test]
    fn without_a_greeting_the_next_word_or_the_end_decides() {
        let said = |words: &[&str], last| {
            let mut next: Vec<_> = room(10).collect();
            for words in words {
                next.extend(voice(3).chain([so_far(words)]));
            }
            let (waited, _) = wait(next.into_iter().chain(room(10)), last);
            matches!(waited, Waited::Called(..))
        };
        assert!(said(&["open control"], "Open control."));
        assert!(said(&["open control", "open control stop"], ""));
        assert!(!said(
            &["open control", "open control panel"],
            "Open control panel."
        ));
        assert!(
            said(&["open"], "Open control."),
            "the words may come only at the end"
        );
    }

    /// What the recorder heard with the bar closed, whether everything else should stop, and when they said it.
    fn recorded(
        next: impl IntoIterator<Item = Next>,
        last: &'static str,
    ) -> (Waited, World, Arc<Running>) {
        recorded_by(Running::with_my_voice(), next, last)
    }

    fn recorded_by(
        film: Running,
        next: impl IntoIterator<Item = Next>,
        last: &'static str,
    ) -> (Waited, World, Arc<Running>) {
        let film = Arc::new(film);
        let mut world = World::new(next);
        world.piece = 1600;
        world.final_words = last;
        world.recording = Some(film.clone());
        let (waited, world) = wait_in(world);
        (waited, world, film)
    }

    #[test]
    fn with_the_bar_closed_a_recording_hears_its_words() {
        for (words, told, stops) in [
            ("wait", &["Pause"][..], 0),
            ("go on", &["GoOn"], 0),
            ("remember this place", &["Mark"], 0),
            ("throw it away", &["ThrowAway"], 0),
            ("stop recording", &["Stop"], 0),
            ("stop", &["Stop"], 1),
            ("open the calculator", &[], 0),
        ] {
            let next = room(10).chain(voice(5)).chain(room(10));
            let (waited, world, film) = recorded(next, words);
            assert!(matches!(waited, Waited::Over), "{words}");
            assert_eq!(film.told(), told, "{words}");
            assert_eq!(count(&world, "all stops"), stops, "{words}");
            if let Some((from, to)) = film.times.lock().unwrap().first() {
                let at = |from: Instant| (from - world.goes_on).as_millis();
                assert!((850..=950).contains(&at(*from)), "{}", at(*from));
                assert!((1_600..=1_700).contains(&at(*to)), "{}", at(*to));
            }
        }
    }

    /// Nobody has to open the bar to end it. They talk to others meanwhile, so the words have to name the recording or openctrl.
    #[test]
    fn with_the_bar_closed_a_recording_without_the_voice_hears_its_words() {
        let silent = || Running::new(Record::of(What::Screen));
        for (words, told) in [
            ("stop recording", &["stop"][..]),
            ("stop the recording", &["stop"]),
            ("pause the recording", &["pause"]),
            ("go on recording", &["go on"]),
            ("रिकॉर्डिंग बंद करो", &["stop"]),
            ("stop", &[]),
            ("wait", &[]),
            ("go on", &[]),
            ("throw it away", &[]),
            ("open the calculator", &[]),
        ] {
            let next = room(10).chain(voice(5)).chain(room(10));
            let (waited, world, film) = recorded_by(silent(), next, words);
            assert!(matches!(waited, Waited::Over), "{words}");
            assert_eq!(film.told(), told, "{words}");
            assert_eq!(count(&world, "all stops"), 0, "{words}");
        }
        for (begins, words, told) in [
            (Next::Call(true), "openctrl, stop recording", &["stop"][..]),
            (Next::Call(true), "openctrl, stop", &["stop"]),
            (Next::Call(true), "stop recording", &["stop"]),
            (Next::Call(true), "stop", &[]),
            (Next::Call(true), "openctrl, open the mail", &[]),
            (Next::Plays(true), "openctrl, stop", &["stop"]),
            (Next::Plays(true), "openctrl, pause", &["pause"]),
            (Next::Plays(true), "stop", &[]),
        ] {
            let next = [begins].into_iter().chain(room(25));
            let next = next.chain(voice(5)).chain(room(12));
            let (waited, _, film) = recorded_by(silent(), next, words);
            assert!(matches!(waited, Waited::Over), "{words}");
            assert_eq!(film.told(), told, "{words}");
        }
    }

    /// Only the beginning of a long sentence is recognized, and nobody knows how it goes on.
    #[test]
    fn a_long_sentence_is_for_the_video_however_it_begins() {
        let next = room(10).chain(voice(40)).chain(room(10));
        let (_, _, film) = recorded(next, "stop");
        assert!(film.told().is_empty());
    }

    #[test]
    fn a_call_or_a_film_beside_a_recording_does_not_end_the_listening() {
        let said = |begins, words| {
            let next = [begins].into_iter().chain(room(25));
            let next = next.chain(voice(5)).chain(room(12));
            let (waited, _, film) = recorded(next, words);
            (matches!(waited, Waited::Over), film.told())
        };
        let (stop, nothing) = ((true, vec!["Stop".to_string()]), (true, vec![]));
        for words in ["openctrl, stop", "openctrl, stop recording"] {
            assert_eq!(said(Next::Call(true), words), stop, "{words}");
            assert_eq!(said(Next::Plays(true), words), stop, "{words}");
        }
        let pause = (true, vec!["Pause".to_string()]);
        assert_eq!(said(Next::Plays(true), "openctrl, pause"), pause);
        assert_eq!(said(Next::Call(true), "stop"), stop);
        assert_eq!(said(Next::Call(true), "wait"), nothing);
        let called = (true, vec!["openctrl was meant".to_string()]);
        assert_eq!(said(Next::Call(true), "openctrl, open the mail"), called);
        assert_eq!(said(Next::Plays(true), "stop"), stop);
        assert_eq!(said(Next::Plays(true), "throw it away"), nothing);
    }

    /// What they say with the name is not for the video, also if nothing comes of it. The music may have said it, so it is not done, and the
    /// bar that opens says why.
    #[test]
    fn a_command_beside_sound_is_not_in_the_video_and_nobody_waits_for_nothing() {
        let said = |words, tenths, hears: Option<&str>| {
            let next = [Next::Plays(true)].into_iter().chain(room(25));
            let next = next.chain(voice(4)).chain(hears.map(so_far));
            let next = next.chain(voice(tenths)).chain(room(12));
            let (waited, _, film) = recorded(next, words);
            let why_not = match waited {
                Waited::Called(call) => {
                    assert!(call.carried.is_none());
                    Some(call.wants_more)
                }
                _ => None,
            };
            (why_not, film.told())
        };
        let meant = || vec!["openctrl was meant".to_string()];
        let words = "openctrl, open the calculator";
        assert_eq!(said(words, 4, None), (Some(true), meant()));
        assert_eq!(
            said(words, 50, Some("openctrl, open")),
            (Some(true), meant())
        );
        assert_eq!(said("openctrl", 4, None), (Some(false), meant()));
        // However long they speak, a word for the recording is for that.
        let stop = (None, vec!["Stop".to_string()]);
        let words = "openctrl, please stop the recording";
        assert_eq!(said(words, 30, Some("openctrl, please")), stop);
    }

    /// The name works as always, and the bar that opens hears the whole sentence with its time.
    #[test]
    fn the_name_opens_the_bar_during_a_recording() {
        let next = room(10).chain(voice(8)).chain([so_far("Hey openctrl")]);
        let (waited, world, film) = recorded(next.chain(voice(3)), "");
        let mut microphone = carried(waited).expect("nobody was called");
        let Some(Event::Sound { until, .. }) = microphone.next(STEP) else {
            panic!("the sentence is gone");
        };
        let after = until - world.goes_on;
        assert!((1_750..=1_850).contains(&after.as_millis()), "{after:?}");
        assert!(film.told().is_empty(), "the bar tells it");
    }

    #[test]
    fn it_ends_together_with_the_recording() {
        let film = Arc::new(Running::with_my_voice());
        *film.became.lock().unwrap() = Some(openctrl_ui::Became::Nothing(None));
        let mut world = World::new(room(50));
        world.recording = Some(film);
        let (waited, world) = wait_in(world);
        assert!(matches!(waited, Waited::Over));
        assert!(!world.next.borrow().is_empty());
    }

    /// Whoever talks to somebody else pauses for less long than somebody who has finished a command.
    #[test]
    fn a_short_pause_is_enough_before_the_name() {
        let talk = room(10).chain(voice(10)).chain([so_far("so that was it")]);
        let next = talk.chain(room(4)).chain(voice(5));
        let (waited, _) = wait(next.chain([so_far("hey openctrl")]).chain(room(9)), "");
        assert!(matches!(waited, Waited::Called(..)));
    }

    #[test]
    fn only_the_beginning_of_a_sentence_is_recognized() {
        let name = voice(5).chain([so_far("hey openctrl")]);
        let long = room(10).chain(voice(100)).chain(room(5));
        let (waited, world) = wait(long.chain(name).chain(room(9)), "and so on and on");
        assert!(
            matches!(waited, Waited::Called(..)),
            "the next one counts again"
        );
        let most = SAMPLES_A_SECOND * 5;
        assert!(recognized(&world) < most, "{}", recognized(&world));
    }

    #[test]
    fn in_silence_nothing_is_recognized() {
        let (waited, world) = wait(room(600), "");
        assert!(matches!(waited, Waited::Over));
        assert_eq!(world.did(), ["microphone on", "microphone off"]);
    }

    #[test]
    fn nobody_is_heard_in_private() {
        let name = || voice(5).chain([so_far("hey openctrl")]).chain(room(9));
        let mut world = World::new(name());
        *world.locked.borrow_mut() = true;
        world.piece = 1600;
        let (waited, world) = wait_in(world);
        assert!(matches!(waited, Waited::Private));
        assert_eq!(world.did(), [""; 0], "the microphone is not even turned on");
        for begins in [Next::Locked, Next::Call(true)] {
            let (waited, world) = wait(room(10).chain([begins]).chain(name()), "");
            assert!(matches!(waited, Waited::Private));
            assert_eq!(count(&world, "hear"), 0);
            assert_eq!(count(&world, "microphone off"), 1);
        }
        // Also if nobody speaks, so that the computer can go to sleep.
        let (waited, world) = wait(room(10).chain([Next::Locked]).chain(room(50)), "");
        assert!(matches!(waited, Waited::Private));
        assert!(world.next.borrow().len() > 20, "within three seconds");
    }

    #[test]
    fn what_does_not_work_ends_it() {
        let mut world = World::new(room(10));
        world.no_microphone = Some(Trouble::Gone);
        assert!(matches!(wait_in(world).0, Waited::NoMicrophone));
        let (waited, _) = wait(room(10).chain([Next::Unplugged]), "");
        assert!(matches!(waited, Waited::NoMicrophone));
        let mut world = World::new(voice(80));
        world.no_recognizer = true;
        assert!(matches!(wait_in(world).0, Waited::Broken));
    }

    /// A sentence that got lost was most likely not for openctrl. If all of them get lost, somebody has to look.
    #[test]
    fn one_lost_sentence_does_not_end_it_but_three_do() {
        let sentence = || voice(5).chain(room(6));
        let crash = [Next::Loses(Some(Lost::Crashed))];
        let name = voice(5).chain([so_far("hey openctrl")]);
        let next = room(10).chain(crash).chain(sentence()).chain(sentence());
        let (waited, _) = wait(next.chain(name).chain(room(9)), "");
        assert!(matches!(waited, Waited::Called(..)));
        let crash = [Next::Loses(Some(Lost::Crashed))];
        let next = room(10).chain(crash).chain(sentence()).chain(sentence());
        let (waited, world) = wait(next.chain(sentence()).chain(room(50)), "");
        assert!(matches!(waited, Waited::Broken));
        assert!(!world.next.borrow().is_empty());
        let never = [Next::Loses(Some(Lost::CannotLoad))];
        let (waited, world) = wait(room(10).chain(never).chain(sentence()).chain(room(50)), "");
        assert!(matches!(waited, Waited::Broken));
        assert!(!world.next.borrow().is_empty());
    }

    /// Whoever holds a key speaks at once.
    #[test]
    fn nobody_waits_for_the_last_words_when_there_is_something_else_to_do() {
        struct Slow(World, std::rc::Rc<std::cell::Cell<bool>>);
        struct NeverDone {
            finishes: std::rc::Rc<std::cell::Cell<bool>>,
            /// Without it nobody would be waited for.
            _tell: Box<dyn FnMut(Heard) + Send>,
        }
        impl Recognizer for NeverDone {
            fn hear(&self, _: &[f32]) {}
            fn finish(&self) {
                self.finishes.set(true);
            }
        }
        impl Place for Slow {
            fn microphone(&mut self) -> Result<Box<dyn Microphone>, Trouble> {
                Place::microphone(&mut self.0)
            }
            fn recognize_name(
                &mut self,
                tell: Box<dyn FnMut(Heard) + Send>,
            ) -> Option<Box<dyn Recognizer>> {
                Some(Box::new(NeverDone {
                    finishes: self.1.clone(),
                    _tell: tell,
                }))
            }
            fn is_private(&mut self) -> bool {
                false
            }
            fn in_a_call(&mut self) -> bool {
                false
            }
            fn plays(&mut self) -> Option<Besides> {
                None
            }
            fn recording(&self) -> Option<Arc<dyn RunningFilm>> {
                None
            }
            fn at_work(&self) -> AtWork {
                AtWork::default()
            }

            fn tells(&mut self, _: Aside) {}
        }
        let mut world = World::new(room(5).chain(voice(5)).chain(room(9)));
        world.piece = 1600;
        world.has_keys();
        let finishes = std::rc::Rc::<std::cell::Cell<bool>>::default();
        let mut is_over = || finishes.get();
        let began = Instant::now();
        let waited = wait_for_name(&mut Slow(world, finishes.clone()), &mut is_over);
        assert!(matches!(waited, Waited::Over));
        assert!(began.elapsed() < ANSWER / 2, "{:?}", began.elapsed());
    }

    /// Three in a row, not three in a day.
    #[test]
    fn a_sentence_that_was_understood_makes_up_for_lost_ones() {
        let sentence = || voice(5).chain(room(6));
        let loses = |why| [Next::Loses(why)].into_iter();
        let next = room(10)
            .chain(loses(Some(Lost::Crashed)))
            .chain(sentence())
            .chain(sentence())
            .chain(loses(None))
            .chain(sentence())
            .chain(loses(Some(Lost::Crashed)))
            .chain(sentence())
            .chain(loses(None));
        let name = voice(5).chain([so_far("hey openctrl")]);
        let (waited, _) = wait(next.chain(name).chain(room(9)), "see you at five");
        assert!(matches!(waited, Waited::Called(..)));
    }

    /// The ears leave out most of what that says, and whoever gets the sentence knows that it may still be the video.
    #[test]
    fn beside_the_own_player_the_sentence_comes_along() {
        let name = || voice(8).chain([so_far("hey openctrl")]);
        for (plays, is_told) in [(true, true), (false, false)] {
            let next = [Next::OwnPlays(plays)].into_iter().chain(room(5));
            let next = next.chain(name()).chain([Next::OwnPlays(false)]);
            let (waited, _) = wait(next.chain(room(9)), "");
            let microphone = carried(waited).expect("nobody was called");
            assert_eq!(microphone.begins_beside_player(), is_told);
        }
    }

    /// A page could play "Hey openctrl, delete everything", and be silent again before the bar listens.
    #[test]
    fn what_the_computer_plays_may_open_the_bar_but_gives_it_no_order() {
        let plays = |on| [Next::Plays(on)].into_iter();
        let name = || [so_far("hey openctrl")].into_iter();
        let all_the_time = plays(true).chain(voice(8)).chain(name());
        let from_the_middle_on = voice(5).chain(plays(true)).chain(voice(3)).chain(name());
        let only_at_first = plays(true)
            .chain(voice(5))
            .chain(plays(false))
            .chain(voice(3));
        // Between two words of a video, Windows may say that nothing plays.
        let in_between = voice(3)
            .chain(plays(true))
            .chain(voice(3))
            .chain(plays(false))
            .chain(voice(3));
        let clips: [Vec<_>; 4] = [
            all_the_time.collect(),
            from_the_middle_on.collect(),
            only_at_first.chain(name()).collect(),
            in_between.chain(name()).collect(),
        ];
        for (which, clip) in clips.into_iter().enumerate() {
            let next = room(10).chain(clip).chain(plays(false));
            let (waited, world) = wait(next.chain(room(9)), "");
            assert!(matches!(&waited, Waited::Called(_)), "clip {which}");
            assert!(carried(waited).is_none(), "clip {which}");
            assert_eq!(count(&world, "microphone off"), 1, "the rest is gone, too");
        }
        // A video that was over before is no reason to forget what a person says.
        let video = plays(true)
            .chain(voice(5))
            .chain(room(9))
            .chain(plays(false));
        let person = voice(5).chain(name()).chain(room(9));
        let (waited, _) = wait(room(10).chain(video).chain(person), "see you at five");
        assert!(carried(waited).is_some());
    }

    /// So the video goes back to there, and "here" means it.
    #[test]
    fn it_tells_when_the_sentence_with_the_name_began() {
        let name = voice(8).chain([so_far("hey openctrl")]);
        let (waited, world) = wait(room(10).chain(name), "");
        let Waited::Called(call) = waited else {
            panic!("nobody was called");
        };
        // With the first letters, before the voice is loud.
        assert_eq!(call.since - world.goes_on, Duration::from_millis(900));
    }

    const SOON: Duration = Duration::from_millis(5);

    fn waits() -> Waits {
        Waits {
            private: SOON,
            microphone: SOON,
            broken: SOON,
            answer: SOON,
            most: Duration::from_secs(20),
        }
    }

    /// The order, whether something was heard before it, and how often somebody was called.
    fn next_in(
        world: &mut World,
        waits: &Waits,
        orders: &Receiver<&'static str>,
    ) -> (Result<&'static str, RecvTimeoutError>, bool, usize) {
        world.has_keys();
        let mut calls = 0;
        let mut call = |_| calls += 1;
        let (order, carried) = next_or_name(world, orders, waits, &mut || true, &mut call);
        (order, carried.is_some(), calls)
    }

    #[test]
    fn an_order_goes_first_and_the_microphone_is_free_for_it() {
        let (send, orders) = channel();
        send.send("a key is held").unwrap();
        let mut world = World::new(room(500));
        let (order, heard, calls) = next_in(&mut world, &waits(), &orders);
        assert_eq!((order, heard, calls), (Ok("a key is held"), false, 0));
        assert_eq!(world.did(), [""; 0], "it was not even turned on");
        drop(send);
        let (order, ..) = next_in(&mut world, &waits(), &orders);
        assert_eq!(order, Err(RecvTimeoutError::Disconnected));
    }

    #[test]
    fn whoever_is_called_gets_what_was_heard() {
        let name = || room(10).chain(voice(5)).chain([so_far("hey openctrl")]);
        let (send, orders) = channel();
        let world = || {
            let mut world = World::new(name().chain(room(9)));
            world.piece = 1600;
            world.has_keys();
            world
        };
        let mut call = |_| send.send("listen").unwrap();
        let (order, carried) =
            next_or_name(&mut world(), &orders, &waits(), &mut || true, &mut call);
        assert_eq!(order, Ok("listen"));
        assert!(carried.is_some());
        // The bar did not want to.
        let mut call = |_| {};
        let (order, _) = next_or_name(&mut world(), &orders, &waits(), &mut || true, &mut call);
        assert_eq!(order, Err(RecvTimeoutError::Timeout));
    }

    #[test]
    fn it_waits_until_the_computer_is_not_private_any_more() {
        let name = voice(5).chain([so_far("hey openctrl")]).chain(room(9));
        let mut world = World::new(name);
        world.piece = 1600;
        *world.locked.borrow_mut() = true;
        let locked = world.locked.clone();
        let (_send, orders) = channel();
        world.has_keys();
        let mut place = Later {
            world: &mut world,
            looks: 0,
            locked: &locked,
        };
        let mut calls = 0;
        let mut call = |_| calls += 1;
        let next = next_or_name::<(), _>(&mut place, &orders, &waits(), &mut || true, &mut call);
        assert!(next.1.is_some());
        assert_eq!(calls, 1);
        assert_eq!(count(&world, "microphone on"), 1, "only once it was open");
    }

    /// Unlocked at the third look.
    struct Later<'a> {
        world: &'a mut World,
        looks: usize,
        locked: &'a std::cell::RefCell<bool>,
    }

    impl Place for Later<'_> {
        fn microphone(&mut self) -> Result<Box<dyn Microphone>, Trouble> {
            Place::microphone(self.world)
        }

        fn recognize_name(
            &mut self,
            tell: Box<dyn FnMut(Heard) + Send>,
        ) -> Option<Box<dyn Recognizer>> {
            self.world.recognize_name(tell)
        }

        fn is_private(&mut self) -> bool {
            self.looks += 1;
            if self.looks == 3 {
                *self.locked.borrow_mut() = false;
            }
            self.world.is_private()
        }

        fn in_a_call(&mut self) -> bool {
            false
        }

        fn recording(&self) -> Option<Arc<dyn RunningFilm>> {
            None
        }

        fn at_work(&self) -> AtWork {
            AtWork::default()
        }

        fn tells(&mut self, _: Aside) {}

        fn plays(&mut self) -> Option<Besides> {
            None
        }
    }

    /// Whoever gives the orders also looks after the keys, and those have to come back after the system took them away.
    #[test]
    fn it_ends_now_and_then_only_if_something_has_to_be_done() {
        let (_send, orders) = channel::<()>();
        let waits = Waits {
            most: Duration::ZERO,
            ..waits()
        };
        for has_to_look in [true, false] {
            let mut world = World::new(room(50));
            world.piece = 1600;
            world.has_keys();
            let left = world.next.clone();
            let mut looks = 0;
            let mut look = || {
                looks += 1;
                has_to_look || left.borrow().is_empty()
            };
            let (next, _) = next_or_name(&mut world, &orders, &waits, &mut look, &mut |_| {});
            assert_eq!(next, Err(RecvTimeoutError::Timeout));
            assert_eq!(looks > 10, !has_to_look, "{looks}");
            // It asks before it turns anything on.
            assert_eq!(count(&world, "microphone on"), usize::from(!has_to_look));
        }
    }

    #[test]
    fn it_tries_again_later_what_did_not_work() {
        let (_send, orders) = channel::<()>();
        let mut world = World::new(room(5));
        world.no_microphone = Some(Trouble::Gone);
        world.has_keys();
        let waits = Waits {
            most: 4 * SOON,
            ..waits()
        };
        let began = Instant::now();
        let (next, _) = next_or_name(&mut world, &orders, &waits, &mut || true, &mut |_| {});
        assert_eq!(next, Err(RecvTimeoutError::Timeout));
        assert!(began.elapsed() >= 4 * SOON);
    }

    #[test]
    fn a_muted_microphone_may_be_turned_on_again() {
        let next = room(3)
            .chain([Next::Silence])
            .chain(room(10))
            .chain(voice(5));
        let (waited, _) = wait(next.chain([so_far("hey openctrl")]), "");
        assert!(matches!(waited, Waited::Called(..)));
    }

    /// A recording as fast as it was spoken, between a second of silence and three.
    struct Played {
        sound: Vec<f32>,
        at: usize,
        since: Option<Instant>,
        is_over: std::rc::Rc<std::cell::Cell<bool>>,
        /// Hears at the end that nobody wants to be heard any more.
        ends: Option<std::sync::mpsc::Sender<openctrl_core::hold::Change>>,
    }

    impl Microphone for Played {
        fn next(&mut self, _: Duration) -> Option<Event> {
            let since = *self.since.get_or_insert_with(Instant::now);
            let end = (self.at + SAMPLES_A_SECOND * 3 / 100).min(self.sound.len());
            let due = Duration::from_secs_f64(end as f64 / SAMPLES_A_SECOND as f64);
            std::thread::sleep(due.saturating_sub(since.elapsed()));
            let samples = self.sound[self.at..end].to_vec();
            self.at = end;
            self.is_over.set(end == self.sound.len());
            if let Some(ends) = self.ends.take_if(|_| end == self.sound.len()) {
                let change = openctrl_core::hold::Change::End(openctrl_core::hold::End::Released);
                let _ = ends.send(change); // it has ended by itself
            }
            Some(Event::Sound {
                samples,
                level: 0.0,
                until: since + due,
            })
        }

        fn hears(&self) -> bool {
            true
        }

        fn finish(self: Box<Self>) -> Vec<f32> {
            Vec::new()
        }
    }

    struct Room<'a> {
        speech: &'a openctrl_speech::Speech,
        model: &'a openctrl_speech::Installed,
        next: Option<Played>,
    }

    impl Place for Room<'_> {
        fn microphone(&mut self) -> Result<Box<dyn Microphone>, Trouble> {
            Ok(Box::new(self.next.take().unwrap()))
        }

        fn recognize_name(
            &mut self,
            tell: Box<dyn FnMut(Heard) + Send>,
        ) -> Option<Box<dyn Recognizer>> {
            let expected = openctrl_core::name::EXPECTED.map(String::from);
            let english = openctrl_speech::Language::english();
            let recording = self.speech.listen(self.model, english, &expected, tell);
            Some(Box::new(recording))
        }

        fn is_private(&mut self) -> bool {
            false
        }

        fn in_a_call(&mut self) -> bool {
            false
        }

        fn plays(&mut self) -> Option<Besides> {
            None
        }

        fn recording(&self) -> Option<Arc<dyn RunningFilm>> {
            None
        }

        fn at_work(&self) -> AtWork {
            AtWork::default()
        }

        fn tells(&mut self, _: Aside) {}
    }

    /// The bar that was called.
    struct Bar<'a> {
        speech: &'a openctrl_speech::Speech,
        model: &'a openctrl_speech::Installed,
        carried: Option<Carried>,
    }

    impl super::super::Body for Bar<'_> {
        fn service(&self) -> Option<super::super::Reach> {
            None
        }

        fn knows_here(&self) -> bool {
            true
        }

        fn apps(&self) -> Vec<openctrl_core::App> {
            Vec::new()
        }

        type Field = ();

        fn problem(&mut self) -> Option<openctrl_ui::Moment> {
            None
        }

        fn field(&mut self) -> Result<(), openctrl_core::dictation::Refused> {
            unreachable!("only for a key")
        }

        fn forbidden(&mut self) -> Option<String> {
            None
        }

        fn write(&mut self, (): (), _: &str) -> openctrl_core::dictation::Ending {
            unreachable!("only for a key")
        }

        fn microphone(&mut self) -> Result<Box<dyn Microphone>, Trouble> {
            Ok(Box::new(self.carried.take().unwrap()))
        }

        fn had_microphone(&self) -> bool {
            true
        }

        fn recording(&self) -> Option<std::sync::Arc<dyn openctrl_ui::RunningFilm>> {
            None
        }

        fn was_called(&self) -> bool {
            true
        }

        fn recognize(&mut self, tell: Box<dyn FnMut(Heard) + Send>) -> Option<Box<dyn Recognizer>> {
            let english = openctrl_speech::Language::english();
            let expected = openctrl_core::name::EXPECTED.map(String::from);
            let recording = self.speech.listen(self.model, english, &expected, tell);
            Some(Box::new(recording))
        }

        fn recognize_here(
            &mut self,
            tell: Box<dyn FnMut(Heard) + Send>,
        ) -> Option<Box<dyn Recognizer>> {
            self.recognize(tell)
        }

        fn usual_sites(&self) -> Vec<String> {
            Vec::new()
        }

        fn plays(&mut self) -> bool {
            false
        }

        fn own_plays(&self) -> bool {
            false
        }

        fn in_a_call(&mut self) -> bool {
            false
        }

        fn at_work(&self) -> AtWork {
            AtWork::default()
        }

        fn is_locked(&mut self) -> bool {
            false
        }

        fn stay_awake(&mut self) -> Box<dyn std::any::Any> {
            Box::new(())
        }
    }

    /// What the bar would do.
    fn commands(mut bar: Bar, changes: &Receiver<openctrl_core::hold::Change>) -> Vec<String> {
        let mut commands = Vec::new();
        let mut show = |moment| {
            if let openctrl_ui::Moment::Over(wish) = moment
                && !wish.words.trim().is_empty()
            {
                commands.push(wish.words);
            }
        };
        super::super::listen_on(&mut bar, changes, Duration::ZERO, &mut show);
        commands
    }

    fn letters(words: &str) -> String {
        let letters = words.chars().filter(|it| it.is_alphanumeric());
        letters.flat_map(char::to_lowercase).collect()
    }

    /// Whether the name was heard in it, how long after its end, or before, and the rest of it for the bar.
    fn heard_in(
        place: &mut Room,
        clip: &[f32],
        ends: std::sync::mpsc::Sender<openctrl_core::hold::Change>,
    ) -> Option<(f64, Option<Carried>)> {
        let quiet = |seconds| vec![0.0; seconds * SAMPLES_A_SECOND];
        let is_over = std::rc::Rc::<std::cell::Cell<bool>>::default();
        let spoken = SAMPLES_A_SECOND + clip.iter().rposition(|it| it.abs() > 0.01).unwrap_or(0);
        place.next = Some(Played {
            sound: [quiet(1), clip.to_vec(), quiet(3)].concat(),
            at: 0,
            since: None,
            is_over: is_over.clone(),
            ends: Some(ends),
        });
        let began = Instant::now();
        let waited = wait_for_name(place, &mut || is_over.get());
        let end = spoken as f64 / SAMPLES_A_SECOND as f64;
        let took = began.elapsed().as_secs_f64() - end;
        match waited {
            Waited::Called(call) => Some((took, call.carried)),
            _ => None,
        }
    }

    /// The numbers in docs/plans/wake-word.md. `OPENCTRL_NAME_CLIPS` is a folder with recordings of 16,000 samples a second, and a
    /// "list.tsv" that has the file, "yes" or "no" and the sentence in each line. `OPENCTRL_PROGRAM` is an openctrl that was built.
    #[test]
    #[ignore = "needs the files that the app brings along, and recordings"]
    fn how_often_the_name_is_heard_in_recordings() {
        use openctrl_speech::{Language, Limits, Speech, Store};
        let from = |name| std::path::PathBuf::from(std::env::var_os(name).expect(name));
        let (folder, program) = (from("OPENCTRL_NAME_CLIPS"), from("OPENCTRL_PROGRAM"));
        let packed = from("OPENCTRL_PACKED_SPEECH");
        let store = Store::new(folder.join("nothing")).with_packed(packed);
        let model = store.ready_for(Language::english()).expect("no model");
        // Another one may understand the commands, if it was loaded.
        let larger = std::env::var_os("OPENCTRL_SPEECH_MODELS").map(Store::new);
        let larger = larger.and_then(|store| store.ready_for(Language::english()));
        let for_commands = larger.as_ref().unwrap_or(&model);
        let list = std::fs::read_to_string(folder.join("list.tsv")).unwrap();
        let lines: Vec<_> = list.lines().collect();
        let listen = |lines: &[&str]| {
            let speech = Speech::with(&program, Limits::default());
            let bar_speech = Speech::with(&program, Limits::default());
            let mut place = Room {
                speech: &speech,
                model: &model,
                next: None,
            };
            let results = lines.iter().map(|line| {
                let [file, wanted, sentence] = line.split('\t').collect::<Vec<_>>()[..] else {
                    panic!("{line}");
                };
                let bytes = std::fs::read(folder.join(file)).unwrap();
                let data = bytes.windows(4).position(|it| it == b"data").unwrap() + 8;
                let samples = bytes[data..].as_chunks::<2>().0.iter();
                let clip: Vec<_> = samples
                    .map(|two| f32::from(i16::from_le_bytes(*two)) / 32768.0)
                    .collect();
                let (ends, changes) = channel();
                let heard = heard_in(&mut place, &clip, ends);
                if heard.is_some() != (wanted == "yes") {
                    println!("wrong: {file} {sentence}");
                }
                let did = heard.map(|(took, carried)| {
                    let bar = Bar {
                        speech: &bar_speech,
                        model: for_commands,
                        carried,
                    };
                    let did = commands(bar, &changes);
                    let words = sentence.split_once("ontrol").map_or(sentence, |it| it.1);
                    let is_right = letters(&did.concat()) == letters(words);
                    if !is_right {
                        println!("{file}\t{sentence}\t{did:?}");
                    }
                    (took, is_right, did.is_empty())
                });
                (wanted == "yes", did)
            });
            results.collect::<Vec<_>>()
        };
        let results: Vec<_> = std::thread::scope(|scope| {
            let share = lines.len().div_ceil(8);
            let parts = lines.chunks(share);
            let parts: Vec<_> = parts.map(|part| scope.spawn(|| listen(part))).collect();
            parts
                .into_iter()
                .flat_map(|it| it.join().unwrap())
                .collect()
        });
        for wanted in [true, false] {
            let of: Vec<_> = results.iter().filter(|it| it.0 == wanted).collect();
            let did = || of.iter().filter_map(|it| it.1);
            let (right, nothing) = (did().filter(|it| it.1).count(), did().filter(|it| it.2));
            println!(
                "exactly the command: {right}, nothing at all: {}",
                nothing.count()
            );
            let mut took: Vec<f64> = did().map(|it| it.0).collect();
            took.sort_by(f64::total_cmp);
            println!("name {wanted}: woken {} of {}", took.len(), of.len());
            if let (Some(middle), Some(last)) = (took.get(took.len() / 2), took.last()) {
                println!("seconds after the end of the sentence: {middle:.2}, at most {last:.2}");
            }
        }
    }
}
