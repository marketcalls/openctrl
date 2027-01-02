//! Recognizes one thing that somebody says, whoever does that: the service that they chose, or this computer.
//!
//! If the service gives up, this computer gets the whole sound and goes on from there, so nobody has to say it again. From then on nobody
//! listens to the service any more, so nothing of it is done twice.

use super::{Body, Heard, Lost, Recognizer};
use openctrl_core::short::Short;
use openctrl_core::touch::Touch;
use openctrl_core::{Meaning, Wish, meant};
use openctrl_ui::asks_for_settings;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// For the words of a service, after the last sound. Usually they are there within half a second.
pub const SLOW: Duration = Duration::from_millis(1500);

pub type Tell = Box<dyn FnMut(Heard) + Send>;
/// Makes what the words go through on their way, from the sites that the person says often.
type Through = fn(Vec<String>, Sender<Heard>) -> Tell;

pub struct Recognizing {
    by: By,
    recognizer: Option<Box<dyn Recognizer>>,
    heard: Receiver<Heard>,
    through: Through,
    began: Instant,
    /// All of it, if this computer may have to begin anew with it.
    sound: Vec<f32>,
    finished: Option<Instant>,
    /// The service has said something.
    is_connected: bool,
    /// The last words of the service.
    before: String,
}

#[derive(Clone, Copy, PartialEq)]
enum By {
    /// This computer, as the person wants it, or because this is nothing for a service.
    Here,
    Service,
    /// This computer, because the service failed for this reason.
    Instead(Lost),
    /// The same, but nothing here knows the language of the person.
    Nobody(Lost),
}

impl Recognizing {
    /// By whoever can do it now.
    pub fn begin(
        body: &mut impl Body,
        through: Through,
        began: Instant,
    ) -> Result<Recognizing, Lost> {
        let (tell, heard) = channel();
        let mut it = Recognizing::new(heard, through, began);
        let tell = through(body.usual_sites(), tell);
        let Some(reach) = body.service() else {
            it.recognizer = Some(body.recognize(tell).ok_or(Lost::CannotLoad)?);
            return Ok(it);
        };
        let why = match reach.why_not(began) {
            Some(why) => why,
            None => match body.recognize(tell) {
                Some(recognizer) => {
                    (it.by, it.recognizer) = (By::Service, Some(recognizer));
                    return Ok(it);
                }
                // Whoever looked for its key knows more.
                None => reach.why_not(began).unwrap_or(Lost::NoKey),
            },
        };
        it.goes_on_here(body, why);
        Ok(it)
    }

    /// By this computer, also if it may not know the language.
    pub fn begin_here(
        body: &mut impl Body,
        through: Through,
        began: Instant,
    ) -> Result<Recognizing, Lost> {
        let (tell, heard) = channel();
        let tell = through(body.usual_sites(), tell);
        let recognizer = body.recognize_here(tell).ok_or(Lost::CannotLoad)?;
        Ok(Recognizing {
            recognizer: Some(recognizer),
            ..Recognizing::new(heard, through, began)
        })
    }

    fn new(heard: Receiver<Heard>, through: Through, began: Instant) -> Recognizing {
        Recognizing {
            by: By::Here,
            recognizer: None,
            heard,
            through,
            began,
            sound: Vec::new(),
            finished: None,
            is_connected: false,
            before: String::new(),
        }
    }

    /// No service recognizes this any more, or never did.
    pub fn is_here(&self) -> bool {
        matches!(self.by, By::Here | By::Instead(_))
    }

    /// All that was heard so far. Empty if the person never chose a service.
    pub fn sound(&self) -> &[f32] {
        &self.sound
    }

    pub fn hear(&mut self, sound: &[f32]) {
        if let Some(recognizer) = &self.recognizer {
            recognizer.hear(sound);
        }
        if self.by != By::Here {
            self.sound.extend(sound);
        }
    }

    /// All of it was said.
    pub fn finish(&mut self) {
        self.finished = Some(Instant::now());
        if let Some(recognizer) = &self.recognizer {
            recognizer.finish();
        }
    }

    /// What is recognized within `limit`. If nobody can recognize it, that comes each time.
    pub fn next(&mut self, body: &mut impl Body, limit: Duration) -> Option<Heard> {
        if let By::Nobody(why) = self.by {
            return Some(Heard::Lost(why));
        }
        let heard = match self.heard.recv_timeout(limit) {
            Ok(heard) => heard,
            Err(RecvTimeoutError::Timeout) if self.has_no_connection() => {
                Heard::Lost(Lost::Offline)
            }
            Err(RecvTimeoutError::Disconnected) if self.finished.is_some() => {
                Heard::Lost(Lost::Crashed)
            }
            Err(_) => return None,
        };
        match self.by {
            By::Service => self.service_says(body, heard),
            By::Instead(why) => self.says_instead(heard, why),
            By::Here | By::Nobody(_) => Some(heard),
        }
    }

    /// Nobody waits for that any longer. Once it is there, the service has its own time for an answer.
    fn has_no_connection(&self) -> bool {
        let is_late = |since: Instant| since.elapsed() >= SLOW;
        self.by == By::Service && !self.is_connected && self.finished.is_some_and(is_late)
    }

    fn service_says(&mut self, body: &mut impl Body, heard: Heard) -> Option<Heard> {
        let reach = body.service().unwrap_or_default();
        match heard {
            Heard::Lost(why) => {
                reach.fails(why, self.began);
                self.goes_on_here(body, why);
                return (!self.is_here()).then_some(Heard::Lost(why));
            }
            Heard::Final(_) => reach.works(),
            Heard::SoFar(ref words) => self.before.clone_from(words),
            _ => {}
        }
        self.is_connected = true;
        Some(heard)
    }

    fn says_instead(&mut self, heard: Heard, why: Lost) -> Option<Heard> {
        let has_found_less = |words: &str| words.trim().is_empty() && !self.before.is_empty();
        match heard {
            Heard::Lost(_) => self.by = By::Nobody(why),
            // What the service had found is worth more than nothing.
            Heard::Final(words) if has_found_less(&words) => self.by = By::Nobody(why),
            // It begins anew, and nobody has to see that.
            Heard::SoFar(words) if words.len() < self.before.len() => return None,
            heard => return Some(heard),
        }
        Some(Heard::Lost(why))
    }

    fn goes_on_here(&mut self, body: &mut impl Body, why: Lost) {
        let (tell, heard) = channel();
        let tell = (self.through)(body.usual_sites(), tell);
        self.recognizer = match body.knows_here() {
            true => body.recognize_here(tell),
            false => None,
        };
        self.heard = heard;
        self.by = match &self.recognizer {
            Some(recognizer) => {
                recognizer.hear(&self.sound);
                if self.finished.is_some() {
                    recognizer.finish();
                }
                By::Instead(why)
            }
            None => By::Nobody(why),
        };
    }
}

/// Whether these words count although this computer does not know the language that the person speaks most. What it makes of another one is
/// hardly ever an order that openctrl carries out without an AI, and a text to type could be anything.
pub fn is_surely_meant(wish: &Wish, body: &impl Body) -> bool {
    if asks_for_settings(wish) {
        return true;
    }
    // None of these does harm if nobody has said it.
    let is_short = |short| {
        matches!(
            short,
            Short::Stop | Short::Wait | Short::GoOn | Short::Leave
        )
    };
    if wish.short().is_some_and(is_short) {
        return true;
    }
    if body.works() {
        return false; // the rest could be for the task, and change it
    }
    !matches!(
        meant(wish, &body.apps()),
        Meaning::Unknown | Meaning::Refused(_) | Meaning::Touch(Touch::Type(..) | Touch::Edit(_))
    )
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Next, World, asked, so_far};
    use super::super::{Aim, Change, Moment};
    use super::*;
    use crate::films::tests::Running;
    use openctrl_core::hold::{Cancel, End};
    use openctrl_ui::{Aside, NoService, Open, Unheard};
    use std::sync::Arc;

    const TROUBLES: [(Lost, NoService); 5] = [
        (Lost::Offline, NoService::Unreachable),
        (Lost::TooMany, NoService::TooMany),
        (Lost::Broken, NoService::Broken),
        (Lost::KeyRefused, NoService::KeyRefused),
        (Lost::NoCredit, NoService::NoCredit),
    ];

    /// A tenth of a second each.
    fn voice(count: usize) -> impl Iterator<Item = Next> {
        (0..count).map(|_| Next::Sound)
    }

    fn room(count: usize) -> impl Iterator<Item = Next> {
        (0..count).map(|_| Next::Room)
    }

    fn sentence() -> impl Iterator<Item = Next> {
        voice(5).chain(room(13))
    }

    fn closes() -> Next {
        Next::Key(Change::Cancel(Cancel::OtherKey))
    }

    /// The service fails for this reason, and the model on this computer hears `here` in the same sound.
    fn world(why: Lost, here: &'static str, next: impl Iterator<Item = Next>) -> World {
        let mut world = World::new(next.chain([closes()]));
        (world.piece, world.here, world.knows_here) = (1600, Some(Ok(here)), true);
        world.final_words = "the words of the service";
        *world.loses.borrow_mut() = Some(why);
        world
    }

    fn orders(shown: &[Moment]) -> Vec<&Moment> {
        let is_one = |it: &&Moment| {
            matches!(it, Moment::Over(wish) if !wish.is_empty())
                || matches!(it, Moment::Kept { .. })
        };
        shown.iter().filter(is_one).collect()
    }

    fn told(shown: &[Moment]) -> Vec<NoService> {
        let why = |it: &Moment| match it {
            Moment::Instead(why) => Some(*why),
            _ => None,
        };
        shown.iter().filter_map(why).collect()
    }

    fn asks(did: &[String]) -> usize {
        did.iter().filter(|it| *it == "asks the service").count()
    }

    fn goes_on(shown: &[Moment]) -> bool {
        matches!(shown.last(), Some(Moment::Closed { why, .. }) if why.is_empty())
    }

    /// Whatever is wrong, and whether something works or not.
    #[test]
    fn what_was_said_while_the_service_refused_is_done_once_by_this_computer() {
        for (why, says) in TROUBLES {
            for works in [false, true] {
                let mut world = world(why, "make it shorter", sentence().chain(sentence()));
                world.works = works;
                let (shown, did) = world.run_hands_free();
                let order = asked("make it shorter");
                assert_eq!(orders(&shown), [&order, &order], "{why:?}: one each");
                assert_eq!(told(&shown), [says], "and it is said once");
                assert_eq!(asks(&did), 1, "{did:?}");
                assert!(goes_on(&shown), "{shown:?}");
            }
        }
    }

    /// A connection that breaks in the middle is no reason to read anything, and nobody says it again.
    #[test]
    fn a_connection_that_breaks_loses_no_word() {
        for why in [Lost::Crashed, Lost::NoAnswer] {
            let (shown, did) = world(why, "open the calculator", sentence()).run_hands_free();
            assert_eq!(orders(&shown), [&asked("open the calculator")]);
            assert_eq!((told(&shown), asks(&did)), (vec![], 1));
        }
    }

    #[test]
    fn words_that_the_service_had_found_are_not_done_as_well() {
        let refusal = Next::Hears(Heard::Lost(Lost::NoCredit));
        let next = voice(5).chain([so_far("open the"), refusal]);
        let next = next
            .chain(voice(3))
            .chain([so_far("open"), so_far("open the calc")])
            .chain(room(13));
        let (shown, did) = world(Lost::NoCredit, "open the calculator", next).run_hands_free();
        assert_eq!(orders(&shown), [&asked("open the calculator")]);
        let words: Vec<_> = shown
            .iter()
            .filter_map(|it| match it {
                Moment::Listening(now) => Some(now.words.as_str()),
                _ => None,
            })
            .collect();
        assert!(
            !words.contains(&"open"),
            "nobody sees it begin anew: {words:?}"
        );
        assert!(words.contains(&"open the calc"), "{words:?}");
        let heard = |did: &str| did.strip_prefix("hear ").and_then(|it| it.parse().ok());
        let after: Vec<usize> = did
            .iter()
            .skip_while(|it| *it != "only here")
            .filter_map(|it| heard(it))
            .collect();
        assert!(
            after[0] >= 5 * 1600,
            "it gets all that was said before: {after:?}"
        );
    }

    /// If this computer makes nothing of it, the words that were there are worth more.
    #[test]
    fn what_the_service_had_found_is_kept_if_nothing_is_heard_here() {
        let refusal = Next::Hears(Heard::Lost(Lost::KeyRefused));
        // Longer than usual, because it sounds as if they go on.
        let next = voice(5)
            .chain([so_far("open the"), refusal])
            .chain(room(40));
        let shown = world(Lost::KeyRefused, "", next).run_hands_free().0;
        let kept = orders(&shown);
        assert!(
            matches!(kept[..], [Moment::Kept { words, why }] if words == "open the" && why.contains("your key")),
            "{kept:?}"
        );
        assert!(goes_on(&shown));
    }

    #[test]
    fn the_service_is_asked_again_now_and_then_and_never_in_silence() {
        let next = sentence().chain(sentence()).chain(room(620));
        let mut world = world(Lost::Offline, "open the calculator", next);
        let loses = world.loses.clone();
        let back = Next::Does(Box::new(move || *loses.borrow_mut() = None));
        let counts = world.did_so_far();
        let asked_before = Next::Does(Box::new(move || {
            let count = counts
                .borrow()
                .iter()
                .filter(|it| *it == "asks the service")
                .count();
            assert_eq!(count, 1, "nobody spoke");
        }));
        let more = [asked_before, back]
            .into_iter()
            .chain(sentence())
            .chain(sentence())
            .chain([closes()]);
        world.next.borrow_mut().pop_back();
        world.next.borrow_mut().extend(more);
        world.works = true;
        let (shown, did) = world.run_hands_free();
        let (here, service) = (
            asked("open the calculator"),
            asked("the words of the service"),
        );
        assert_eq!(orders(&shown), [&here, &here, &service, &service]);
        assert_eq!(asks(&did), 3, "once it works, it is asked each time");
    }

    #[test]
    fn another_key_is_used_with_the_next_sentence() {
        let world = world(
            Lost::KeyRefused,
            "open the calculator",
            sentence().chain(sentence()),
        );
        let (reach, loses) = (world.reach.clone(), world.loses.clone());
        let new_key = Next::Does(Box::new(move || {
            *loses.borrow_mut() = None;
            reach.has_changed();
        }));
        world.next.borrow_mut().pop_back();
        let more = [new_key].into_iter().chain(sentence()).chain([closes()]);
        world.next.borrow_mut().extend(more);
        let (shown, did) = world.run_hands_free();
        let last = asked("the words of the service");
        assert_eq!(orders(&shown).last(), Some(&&last));
        assert_eq!(asks(&did), 2);
    }

    /// Nobody hears "no" from a connection that swallows everything.
    #[test]
    fn nobody_waits_long_for_a_connection_that_never_comes() {
        let mut world = world(
            Lost::Offline,
            "open the calculator",
            sentence().chain(sentence()),
        );
        world.is_silent = true;
        let since = Instant::now();
        let (shown, did) = world.run_hands_free();
        let order = asked("open the calculator");
        assert_eq!(orders(&shown), [&order, &order]);
        assert_eq!(
            (told(&shown), asks(&did)),
            (vec![NoService::Unreachable], 1)
        );
        assert!(
            since.elapsed() < SLOW * 2 + Duration::from_secs(4),
            "{:?}",
            since.elapsed()
        );
    }

    #[test]
    fn a_recording_and_a_film_change_nothing_about_that() {
        let film = Arc::new(Running::with_my_voice());
        let mut beside = world(Lost::KeyRefused, "stop recording", sentence());
        beside.recording = Some(film.clone());
        beside.other_works = true;
        let shown = beside.run_hands_free().0;
        assert_eq!(film.told().first().map(String::as_str), Some("Stop"));
        assert_eq!(told(&shown), [NoService::KeyRefused]);
        for begins in [Next::Plays(true), Next::Call(true)] {
            let next = [begins].into_iter().chain(sentence()).chain(sentence());
            let mut world = world(Lost::NoCredit, "stop", next);
            world.works = true;
            let (shown, did) = world.run_hands_free();
            let stops = |it: &&Moment| **it == Moment::Aside(Aside::Stop);
            assert_eq!(shown.iter().filter(stops).count(), 2, "{shown:?}");
            assert_eq!((told(&shown), asks(&did)), (vec![NoService::NoCredit], 1));
            let says_nothing = |it: &Moment| matches!(it, Moment::Open(Open { lost: Some(_), .. }));
            assert!(!shown.iter().any(says_nothing), "everything is heard");
        }
    }

    /// It is no secret at the start either.
    #[test]
    fn without_a_key_this_computer_listens_from_the_start_and_says_so_once() {
        for (why, says) in [
            (Lost::NoKey, NoService::NoKey),
            (Lost::KeyLocked, NoService::KeyLocked),
        ] {
            let next = room(2).chain(sentence()).chain(sentence());
            let world = world(Lost::Offline, "open the calculator", next);
            world.reach.fails(why, Instant::now());
            let (shown, did) = world.run_hands_free();
            assert_eq!(orders(&shown).len(), 2);
            assert_eq!((told(&shown), asks(&did)), (vec![says], 0));
            let place = |wanted: &dyn Fn(&Moment) -> bool| shown.iter().position(wanted);
            let (told, done) = (
                place(&|it| matches!(it, Moment::Instead(_))),
                place(&|it| matches!(it, Moment::Over(_))),
            );
            assert!(told < done, "before the first words: {shown:?}");
        }
    }

    fn held(why: Lost, here: &'static str) -> World {
        let up = Next::Key(Change::End(End::Released));
        let world = world(why, here, voice(5).chain([up]));
        world.next.borrow_mut().pop_back();
        world
    }

    #[test]
    fn a_key_that_is_held_works_without_the_service_as_well() {
        for (why, says) in TROUBLES {
            let (shown, did) = held(why, "open the calculator").run(Aim::Bar);
            let end = [asked("open the calculator"), Moment::Instead(says)];
            assert!(shown.ends_with(&end), "{why:?}: {shown:?}");
            assert_eq!(asks(&did), 1);
            let (shown, did) = held(why, "see you at six").run(Aim::Field);
            assert_eq!(
                did.last().unwrap(),
                "write \"see you at six\" into the message"
            );
            assert_eq!(did.iter().filter(|it| it.starts_with("write")).count(), 1);
            assert_eq!(shown.last(), Some(&Moment::Instead(says)));
        }
    }

    /// A long letter goes on where the service has left it, and the next one does not wait for the same refusal.
    #[test]
    fn a_long_text_does_not_end_when_the_credit_does() {
        let refusal = Next::Hears(Heard::Lost(Lost::NoCredit));
        let up = || Next::Key(Change::End(End::Released));
        let next = voice(200)
            .chain([so_far("Dear"), refusal])
            .chain(voice(200));
        let letter = world(Lost::NoCredit, "Dear Mara, see you", next.chain([up()]));
        letter.next.borrow_mut().pop_back();
        let reach = letter.reach.clone();
        let (shown, did) = letter.run(Aim::Field);
        assert_eq!(
            did.last().unwrap(),
            "write \"Dear Mara, see you\" into the message"
        );
        assert_eq!(told(&shown), [NoService::NoCredit]);
        let mut second = held(Lost::NoCredit, "Yours");
        second.reach = reach;
        let (shown, did) = second.run(Aim::Field);
        assert_eq!(
            (told(&shown), asks(&did)),
            (vec![], 0),
            "said once, and asked once"
        );
        assert_eq!(did.last().unwrap(), "write \"Yours\" into the message");
    }

    /// This computer does not know the language of the person, but it hears an order in English.
    #[test]
    fn short_orders_count_although_the_language_is_not_known_here() {
        for (words, counts) in [
            ("open the calculator", true),
            ("open your settings", true),
            ("scroll down", true),
            ("the nerve at the end", false),
            ("type the per tree", false),
            ("yeah", false),
            ("", false),
        ] {
            let mut free = world(Lost::KeyRefused, words, sentence().chain(sentence()));
            free.knows_here = false;
            let (shown, _) = free.run_hands_free();
            let expected = if counts { 2 } else { 0 };
            assert_eq!(orders(&shown).len(), expected, "{words}: {shown:?}");
            assert!(goes_on(&shown), "{words}: {shown:?}");
            let line = shown.iter().rev().find_map(|it| match it {
                Moment::Open(open) => Some(open.lost),
                _ => None,
            });
            let says = Unheard::AllButStop(NoService::KeyRefused);
            assert_eq!(line, Some(Some(says)), "{words}");
            assert_eq!(told(&shown), [], "the line says it");
            let mut key = held(Lost::KeyRefused, words);
            key.knows_here = false;
            let end = key.run(Aim::Bar).0.pop().unwrap();
            match end {
                Moment::Over(wish) => assert!(counts && wish.words == words, "{words}"),
                Moment::Problem { text, .. } => assert!(!counts && text.contains("your key")),
                end => panic!("{words}: {end:?}"),
            }
        }
    }

    /// Whoever holds the keys can end and answer the same things as somebody who does not.
    #[test]
    fn with_the_keys_the_few_words_count_beside_a_task() {
        for (words, counts) in [
            ("stop", true),
            ("stop recording", true),
            ("yes 47", true),
            ("yes", false),
            ("open the calculator", false),
        ] {
            let mut world = held(Lost::KeyRefused, words);
            (world.works, world.knows_here) = (true, false);
            let end = world.run(Aim::Bar).0.pop();
            let is_done = matches!(&end, Some(Moment::Over(wish)) if wish.words == words);
            assert_eq!(is_done, counts, "{words}: {end:?}");
        }
    }

    /// A model that does not know the language makes up words, and those would stand in a letter.
    #[test]
    fn nothing_is_typed_that_was_only_guessed() {
        let mut world = held(Lost::NoCredit, "open the calculator");
        world.knows_here = false;
        let (shown, did) = world.run(Aim::Field);
        assert!(!did.iter().any(|it| it.starts_with("write")), "{did:?}");
        assert!(
            matches!(shown.last(), Some(Moment::Problem { text, .. }) if text.contains("credit")),
            "{shown:?}"
        );
    }

    /// The settings are the way out, and nobody has to end their task for that.
    #[test]
    fn the_settings_can_be_opened_beside_a_task() {
        let mut world = world(Lost::KeyRefused, "open your settings", sentence());
        (world.works, world.knows_here) = (true, false);
        let shown = world.run_hands_free().0;
        assert_eq!(orders(&shown), [&asked("open your settings")]);
    }
}
