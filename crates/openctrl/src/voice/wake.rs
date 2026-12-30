//! Waits for somebody to say the name of openctrl while the bar is closed. What is said without it goes nowhere and is forgotten.

use super::{Heard, Lost, Microphone, Recognizer, STEP};
use openctrl_core::name::{Called, calls};
use openctrl_core::sentence::{Part, Sentences};
use openctrl_desktop::microphone::{Event, Trouble};
use openctrl_speech::SAMPLES_A_SECOND;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError, channel};
use std::time::{Duration, Instant};

/// Shorter than for a command, because whoever turns away from somebody else to call openctrl hardly stops before it.
const PAUSE: Duration = Duration::from_millis(300);
/// Samples of a sentence that are recognized. The name comes at the beginning.
const LONGEST: usize = SAMPLES_A_SECOND * 5 / 2;
/// Samples from one question whether anybody may be heard to the next. Each takes a few thousandths of a second.
const LOOK_AGAIN: usize = 2 * SAMPLES_A_SECOND;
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
    /// The computer is locked or dark, or another program records. The microphone is off then.
    fn is_private(&mut self) -> bool;
    /// Whether this computer plays sound right now.
    fn plays(&mut self) -> bool;
}

/// What has ended the waiting.
pub enum Waited {
    /// Somebody said the name. The microphone is still on, but not if it may have been a video that said it: then nothing of the
    /// sentence is kept, because the bar would do it as soon as the video is over.
    Called(Option<Carried>),
    /// Something else has to be done.
    Over,
    Private,
    NoMicrophone,
    /// Nothing recognizes the words.
    Broken,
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
    called: &mut dyn FnMut(),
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
            Waited::Called(carried) => {
                called();
                return (orders.recv_timeout(waits.answer), carried);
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
    if place.is_private() {
        return Waited::Private;
    }
    let Ok(mut microphone) = place.microphone() else {
        return Waited::NoMicrophone;
    };
    let mut sentences = Sentences::default();
    let mut now: Option<Sentence> = None;
    let (mut since_look, mut lost_in_a_row) = (0, 0);
    // When this sentence began. It is too short for another look before its end.
    let mut has_played = false;
    loop {
        if is_over() {
            return Waited::Over;
        }
        let samples = match microphone.next(STEP) {
            Some(Event::Sound { samples, .. }) => samples,
            Some(Event::OnlySilence) | None => Vec::new(),
            Some(Event::Ended(_)) => return Waited::NoMicrophone,
        };
        since_look += samples.len();
        let parts = sentences.hear(&samples, PAUSE);
        let begins = parts.iter().any(|part| matches!(part, Part::Begins(_)));
        if begins || since_look >= LOOK_AGAIN {
            since_look = 0;
            if place.is_private() {
                return Waited::Private;
            }
        }
        // Once more after the last part, because the words come a little later than the sound.
        for part in parts.into_iter().map(Some).chain([None]) {
            let is_over = matches!(part, Some(Part::Ends));
            match part {
                Some(Part::Begins(sound)) => {
                    has_played = place.plays();
                    let Some(sentence) = Sentence::begin(place, sound) else {
                        return Waited::Broken;
                    };
                    now = Some(sentence);
                }
                Some(Part::GoesOn(sound)) => {
                    if let Some(sentence) = &mut now {
                        sentence.hear(sound);
                    }
                }
                Some(Part::Ends) | None => {}
            }
            let Some(sentence) = &mut now else {
                continue;
            };
            let found = if is_over || sentence.sound.len() >= LONGEST {
                sentence.end()
            } else {
                sentence.catch_up()
            };
            match found {
                Found::Nothing => continue,
                Found::Name if has_played || place.plays() => return Waited::Called(None),
                Found::Name => {
                    let sound = Some(std::mem::take(&mut sentence.sound));
                    return Waited::Called(Some(Carried { sound, microphone }));
                }
                Found::NoName => lost_in_a_row = 0,
                Found::Lost(Lost::CannotLoad) => return Waited::Broken,
                Found::Lost(_) => lost_in_a_row += 1,
            }
            if lost_in_a_row >= MOST_LOST {
                return Waited::Broken;
            }
            now = None; // the rest of it is for nobody
        }
    }
}

/// What the words so far say.
enum Found {
    /// Not yet.
    Nothing,
    Name,
    NoName,
    Lost(Lost),
}

struct Sentence {
    recognizer: Box<dyn Recognizer>,
    heard: Receiver<Heard>,
    sound: Vec<f32>,
}

impl Sentence {
    fn begin(place: &mut impl Place, sound: Vec<f32>) -> Option<Sentence> {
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
        })
    }

    fn hear(&mut self, sound: Vec<f32>) {
        self.recognizer.hear(&sound);
        self.sound.extend(sound);
    }

    fn catch_up(&mut self) -> Found {
        while let Ok(heard) = self.heard.try_recv() {
            match heard {
                Heard::SoFar(words) if calls(&words) == Some(Called::Surely) => return Found::Name,
                Heard::Final(words) => return decided(&words),
                Heard::Lost(why) => return Found::Lost(why),
                _ => {}
            }
        }
        Found::Nothing
    }

    /// There is no more sound for it.
    fn end(&mut self) -> Found {
        self.recognizer.finish();
        let end = Instant::now() + ANSWER;
        loop {
            match self
                .heard
                .recv_timeout(end.saturating_duration_since(Instant::now()))
            {
                Ok(Heard::SoFar(words)) if calls(&words) == Some(Called::Surely) => {
                    return Found::Name;
                }
                Ok(Heard::Final(words)) => return decided(&words),
                Ok(Heard::Lost(why)) => return Found::Lost(why),
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => return Found::Lost(Lost::NoAnswer),
                Err(RecvTimeoutError::Disconnected) => return Found::Lost(Lost::Crashed),
            }
        }
    }
}

fn decided(words: &str) -> Found {
    match calls(words) {
        Some(_) => Found::Name,
        None => Found::NoName,
    }
}

/// A microphone that begins with what it heard before, so that nothing of the sentence with the name is lost.
pub struct Carried {
    sound: Option<Vec<f32>>,
    microphone: Box<dyn Microphone>,
}

impl Microphone for Carried {
    fn next(&mut self, limit: Duration) -> Option<Event> {
        if let Some(samples) = self.sound.take() {
            return Some(Event::Sound {
                samples,
                level: 0.0,
            });
        }
        self.microphone.next(limit)
    }

    fn hears(&self) -> bool {
        self.microphone.hears()
    }

    fn finish(self: Box<Self>) -> Vec<f32> {
        let mut sound = self.sound.unwrap_or_default();
        sound.extend(self.microphone.finish());
        sound
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Next, World, so_far};
    use super::*;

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
            super::super::Body::is_locked(self) || super::super::Body::in_a_call(self)
        }

        fn plays(&mut self) -> bool {
            super::super::Body::plays(self)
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

    fn wait_in(mut world: World) -> (Waited, World) {
        world.has_keys();
        let left = world.next.clone();
        let mut is_over = || left.borrow().is_empty();
        let waited = wait_for_name(&mut world, &mut is_over);
        (waited, world)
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
        let next = room(10).chain(voice(8)).chain([so_far("Hey open control")]);
        let (waited, world) = wait(next.chain(voice(3)), "");
        let Waited::Called(Some(mut microphone)) = waited else {
            panic!("nobody was called");
        };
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
            matches!(waited, Waited::Called(_))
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

    /// Whoever talks to somebody else pauses for less long than somebody who has finished a command.
    #[test]
    fn a_short_pause_is_enough_before_the_name() {
        let talk = room(10).chain(voice(10)).chain([so_far("so that was it")]);
        let next = talk.chain(room(4)).chain(voice(5));
        let (waited, _) = wait(next.chain([so_far("hey open control")]).chain(room(9)), "");
        assert!(matches!(waited, Waited::Called(_)));
    }

    #[test]
    fn only_the_beginning_of_a_sentence_is_recognized() {
        let name = voice(5).chain([so_far("hey open control")]);
        let long = room(10).chain(voice(100)).chain(room(5));
        let (waited, world) = wait(long.chain(name).chain(room(9)), "and so on and on");
        assert!(
            matches!(waited, Waited::Called(_)),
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
        let name = || voice(5).chain([so_far("hey open control")]).chain(room(9));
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
        let name = voice(5).chain([so_far("hey open control")]);
        let next = room(10).chain(crash).chain(sentence()).chain(sentence());
        let (waited, _) = wait(next.chain(name).chain(room(9)), "");
        assert!(matches!(waited, Waited::Called(_)));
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
        let name = voice(5).chain([so_far("hey open control")]);
        let (waited, _) = wait(next.chain(name).chain(room(9)), "see you at five");
        assert!(matches!(waited, Waited::Called(_)));
    }

    /// A page could play "Hey openctrl, delete everything", and be silent again before the bar listens.
    #[test]
    fn what_the_computer_plays_may_open_the_bar_but_gives_it_no_order() {
        let plays = |on| [Next::Plays(on)].into_iter();
        let name = || [so_far("hey open control")].into_iter();
        let all_the_time = plays(true).chain(voice(8)).chain(name());
        let from_the_middle_on = voice(5).chain(plays(true)).chain(voice(3)).chain(name());
        let only_at_first = plays(true)
            .chain(voice(5))
            .chain(plays(false))
            .chain(voice(3));
        let clips: [Vec<_>; 3] = [
            all_the_time.collect(),
            from_the_middle_on.collect(),
            only_at_first.chain(name()).collect(),
        ];
        for (which, clip) in clips.into_iter().enumerate() {
            let next = room(10).chain(clip).chain(plays(false));
            let (waited, world) = wait(next.chain(room(9)), "");
            assert!(matches!(waited, Waited::Called(None)), "clip {which}");
            assert_eq!(count(&world, "microphone off"), 1, "the rest is gone, too");
        }
        // A video that was over before is no reason to forget what a person says.
        let video = plays(true)
            .chain(voice(5))
            .chain(room(9))
            .chain(plays(false));
        let person = voice(5).chain(name()).chain(room(9));
        let (waited, _) = wait(room(10).chain(video).chain(person), "see you at five");
        assert!(matches!(waited, Waited::Called(Some(_))));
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
        let mut call = || calls += 1;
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
        assert_eq!(world.did().last().unwrap(), "microphone off");
        drop(send);
        let (order, ..) = next_in(&mut world, &waits(), &orders);
        assert_eq!(order, Err(RecvTimeoutError::Disconnected));
    }

    #[test]
    fn whoever_is_called_gets_what_was_heard() {
        let name = || room(10).chain(voice(5)).chain([so_far("hey open control")]);
        let (send, orders) = channel();
        let world = || {
            let mut world = World::new(name().chain(room(9)));
            world.piece = 1600;
            world.has_keys();
            world
        };
        let mut call = || send.send("listen").unwrap();
        let (order, carried) =
            next_or_name(&mut world(), &orders, &waits(), &mut || true, &mut call);
        assert_eq!(order, Ok("listen"));
        assert!(carried.is_some());
        // The bar did not want to.
        let mut call = || {};
        let (order, _) = next_or_name(&mut world(), &orders, &waits(), &mut || true, &mut call);
        assert_eq!(order, Err(RecvTimeoutError::Timeout));
    }

    #[test]
    fn it_waits_until_the_computer_is_not_private_any_more() {
        let name = voice(5).chain([so_far("hey open control")]).chain(room(9));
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
        let mut call = || calls += 1;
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

        fn plays(&mut self) -> bool {
            false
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
            let (next, _) = next_or_name(&mut world, &orders, &waits, &mut look, &mut || {});
            assert_eq!(next, Err(RecvTimeoutError::Timeout));
            assert_eq!(looks > 10, !has_to_look, "{looks}");
            assert_eq!(count(&world, "microphone on"), 1);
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
        let (next, _) = next_or_name(&mut world, &orders, &waits, &mut || true, &mut || {});
        assert_eq!(next, Err(RecvTimeoutError::Timeout));
        assert!(began.elapsed() >= 4 * SOON);
    }

    #[test]
    fn a_muted_microphone_may_be_turned_on_again() {
        let next = room(3)
            .chain([Next::Silence])
            .chain(room(10))
            .chain(voice(5));
        let (waited, _) = wait(next.chain([so_far("hey open control")]), "");
        assert!(matches!(waited, Waited::Called(_)));
    }

    /// A recording as fast as it was spoken, between a second of silence and three.
    struct Played {
        sound: Vec<f32>,
        at: usize,
        since: Option<Instant>,
        is_over: std::rc::Rc<std::cell::Cell<bool>>,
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
            let level = 0.0;
            Some(Event::Sound { samples, level })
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

        fn plays(&mut self) -> bool {
            false
        }
    }

    /// Whether the name was heard in it, and how long after its end, or before.
    fn heard_in(place: &mut Room, clip: &[f32]) -> Option<f64> {
        let quiet = |seconds| vec![0.0; seconds * SAMPLES_A_SECOND];
        let is_over = std::rc::Rc::<std::cell::Cell<bool>>::default();
        let spoken = SAMPLES_A_SECOND + clip.iter().rposition(|it| it.abs() > 0.01).unwrap_or(0);
        place.next = Some(Played {
            sound: [quiet(1), clip.to_vec(), quiet(3)].concat(),
            at: 0,
            since: None,
            is_over: is_over.clone(),
        });
        let began = Instant::now();
        let waited = wait_for_name(place, &mut || is_over.get());
        let end = spoken as f64 / SAMPLES_A_SECOND as f64;
        let took = began.elapsed().as_secs_f64() - end;
        matches!(waited, Waited::Called(_)).then_some(took)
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
        let list = std::fs::read_to_string(folder.join("list.tsv")).unwrap();
        let lines: Vec<_> = list.lines().collect();
        let listen = |lines: &[&str]| {
            let speech = Speech::with(&program, Limits::default());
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
                let took = heard_in(&mut place, &clip);
                if took.is_some() != (wanted == "yes") {
                    println!("wrong: {file} {sentence}");
                }
                (wanted == "yes", took)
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
            let mut took: Vec<f64> = of.iter().filter_map(|it| it.1).collect();
            took.sort_by(f64::total_cmp);
            println!("name {wanted}: woken {} of {}", took.len(), of.len());
            if let (Some(middle), Some(last)) = (took.get(took.len() / 2), took.last()) {
                println!("seconds after the end of the sentence: {middle:.2}, at most {last:.2}");
            }
        }
    }
}
