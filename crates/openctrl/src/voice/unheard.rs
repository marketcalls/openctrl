//! What was said, and nobody could recognize it: a model is gone, or the speech service does not work and nothing here knows the language
//! of the person.
//!
//! Without the service, "stop", "wait", "go on", a yes with its number and the words for a recording still count, as long as there is
//! something that they can be for. They are recognized on this computer then. Nobody may have to reach for a key to end what they have
//! begun with their voice. If nothing is at work, short orders in a language that this computer knows count as well, see
//! [`is_surely_meant`]. All else waits for the service, because the small model that is always there makes too much of it up.
//!
//! If this computer knows the language, none of this is needed. Then it understands everything itself, see `recognizing`.

use super::aside::{Besides, LONGEST};
use super::filming::{Left, Meanwhile, Spoken};
use super::reach::no_service;
use super::recognizing::{SLOW, is_surely_meant};
use super::sentence::{Caught, First, Sentence};
use super::{Body, Change, Lost, Moment};
use openctrl_core::Wish;
use openctrl_ui::{Aside, Unheard};
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// So many in a row, and the next one would be lost as well.
const MOST_LOST: u32 = 3;

/// What got lost lately.
#[derive(Default)]
pub struct Losses {
    /// Sentences in a row.
    in_a_row: u32,
    /// The same beside sound.
    beside: u32,
    /// A service recognizes what they say, and this computer at least a few words without it.
    hears_here: bool,
}

impl Losses {
    /// What the bar says of a sentence that got lost. Nothing if it shows the words that were there.
    pub fn add(&mut self, why: Lost, has_rescued: bool) -> Option<Unheard> {
        self.in_a_row += 1;
        (!has_rescued).then(|| self.what(why))
    }

    fn what(&self, why: Lost) -> Unheard {
        match no_service(why) {
            Some(why) if self.hears_here => Unheard::AllButStop(why),
            Some(why) => Unheard::Service(why),
            None => Unheard::Words,
        }
    }

    /// One came through.
    pub fn none(&mut self) {
        self.in_a_row = 0;
    }

    /// Whether the next sentence has a chance. While something runs, the person must be able to stop it with a word.
    pub fn may_go_on(&self, why: Lost, works: bool) -> bool {
        self.hears_here || may_pass(why) && (self.in_a_row < MOST_LOST || works)
    }

    /// Whether it counts what somebody said beside sound. What got lost was most likely the film, but if that goes on, "stop" would
    /// get lost as well. Why it has to end, if nothing can change that.
    pub fn beside(&mut self, caught: &Caught, lost: &mut Option<Unheard>) -> Result<bool, Lost> {
        let why = match caught {
            Caught::Lost(why) if !self.hears_here && !may_pass(*why) => return Err(*why),
            Caught::Lost(why) => Some(*why),
            Caught::Nothing | Caught::Words | Caught::Told => None,
        };
        self.beside = if why.is_some() { self.beside + 1 } else { 0 };
        *lost = why
            .filter(|_| self.beside >= MOST_LOST)
            .map(|why| self.what(why));
        Ok(matches!(caught, Caught::Words | Caught::Told))
    }
}

/// What the bar says as long as the service does not work and only a few words count. Nothing if this computer understands all of them.
pub fn hears_only_a_few(body: &impl Body) -> Option<Unheard> {
    let why = no_service(body.service()?.trouble()?)?;
    (!body.knows_here()).then_some(Unheard::AllButStop(why))
}

/// Nothing that only the person can change. A connection that breaks in the middle counts as a crash.
fn may_pass(why: Lost) -> bool {
    matches!(
        why,
        Lost::Offline | Lost::TooMany | Lost::Broken | Lost::NoAnswer | Lost::Crashed
    )
}

/// What came of that.
enum Here {
    Told,
    /// An order that can be nothing else. The sentence has its words now.
    Order,
    Nothing,
    /// There is no model, or it is broken.
    Cannot,
}

impl Sentence {
    /// All of it was said. Nothing if the person closed the bar meanwhile.
    pub fn ends<B: Body>(
        &mut self,
        losses: &mut Losses,
        body: &mut B,
        changes: &Receiver<Change>,
        show: &mut dyn FnMut(Moment),
    ) -> Option<Caught> {
        let Some(reach) = body.service() else {
            losses.hears_here = false;
            return self.end(body, changes);
        };
        losses.hears_here = true; // until it shows that it does not
        self.recognizing.finish();
        let is_short = self.recognizing.sound().len() <= LONGEST;
        let limit = if is_short && body.works() {
            SLOW
        } else {
            Duration::MAX
        };
        let caught = self.last_words_within(limit, body, changes)?;
        let is_lost = match &caught {
            Some(caught) => matches!(caught, Caught::Lost(_)),
            // Or the rest of them is on its way, or this computer has just begun with it.
            None => !self.has_words() && !self.recognizing.is_here(),
        };
        if is_lost && is_short {
            match self.tries_here(body, changes, show)? {
                // Whoever says "stop" next must not wait for the service again.
                Here::Told if caught.is_none() => reach.fails(Lost::Offline, self.spoken.began),
                Here::Told => {}
                Here::Order => return Some(Caught::Words),
                Here::Nothing => return self.waits_for_the_rest(caught, body, changes),
                Here::Cannot => {
                    losses.hears_here = false;
                    return self.waits_for_the_rest(caught, body, changes);
                }
            }
            return Some(Caught::Told);
        }
        self.waits_for_the_rest(caught, body, changes)
    }

    fn waits_for_the_rest(
        &mut self,
        caught: Option<Caught>,
        body: &mut impl Body,
        changes: &Receiver<Change>,
    ) -> Option<Caught> {
        match caught {
            Some(caught) => Some(caught),
            None => self.last_words(body, changes),
        }
    }

    /// The same sound once more, without the service. Only what does no harm if the model has misheard it counts.
    fn tries_here<B: Body>(
        &mut self,
        body: &mut B,
        changes: &Receiver<Change>,
        show: &mut dyn FnMut(Moment),
    ) -> Option<Here> {
        let Ok(mut here) = Sentence::begin_here(body, self.spoken) else {
            return Some(Here::Cannot);
        };
        here.hears(self.recognizing.sound());
        if let Caught::Lost(_) = here.end(body, changes)? {
            return Some(Here::Cannot);
        }
        let aside = match here.recorded.take_if(|it| it.runs()) {
            Some(recorded) => {
                let now = Meanwhile {
                    besides: None,
                    at_work: &body.at_work(),
                };
                match recorded.ends(here.for_recording(), here.spoken, now) {
                    Left::Tell(aside) => Some(aside),
                    Left::Nothing | Left::Do(_) => None,
                }
            }
            None => ends_what_goes_on(&here.wish(), body),
        };
        Some(match aside.and_then(for_what_goes_on) {
            Some(aside) => {
                self.forgets_its_words(show);
                show(Moment::Aside(aside));
                Here::Told
            }
            None if self.is_for_the_bar() && is_surely_meant(&here.wish(), body) => {
                self.takes_words_of(here);
                Here::Order
            }
            None => Here::Nothing,
        })
    }

    /// One that was over before anybody recognized it. Words only if they count, and nothing if the person closed the bar
    /// meanwhile.
    ///
    /// A recording can last for an hour, and all that somebody says in a call meanwhile is nothing for a service. So that is recognized
    /// here, and a task has its "stop" in the same way as always.
    pub fn beside<B: Body>(
        sound: &[f32],
        (besides, spoken): (Besides, Spoken),
        losses: &mut Losses,
        body: &mut B,
        changes: &Receiver<Change>,
        show: &mut dyn FnMut(Moment),
    ) -> Option<Caught> {
        let stays_here = besides == Besides::Call && !body.at_work().task;
        let sentence = match stays_here {
            true => Sentence::begin_here(body, spoken),
            false => Sentence::begin(body, First::default(), spoken),
        };
        let mut sentence = match sentence {
            Ok(sentence) => sentence,
            Err(why) => {
                losses.hears_here = false;
                return Some(Caught::Lost(why));
            }
        };
        sentence.hears(sound);
        sentence.ends_beside(besides, losses, body, changes, show)
    }

    /// With what it has heard so far. If nobody could recognize it, once more on this computer.
    pub fn ends_beside<B: Body>(
        &mut self,
        besides: Besides,
        losses: &mut Losses,
        body: &mut B,
        changes: &Receiver<Change>,
        show: &mut dyn FnMut(Moment),
    ) -> Option<Caught> {
        let caught = self.end_beside(besides, body, changes, show)?;
        losses.hears_here = body.service().is_some();
        if !matches!(caught, Caught::Lost(_)) || !losses.hears_here {
            return Some(caught);
        }
        let again = match Sentence::begin_here(body, self.spoken) {
            Ok(mut here) if !self.recognizing.is_here() => {
                here.hears(self.recognizing.sound());
                here.end_beside(besides, body, changes, show)?
            }
            _ => Caught::Lost(Lost::CannotLoad),
        };
        Some(match again {
            Caught::Lost(_) => {
                losses.hears_here = false;
                caught // that is what the person can change
            }
            again => again,
        })
    }
}

/// Ends it, holds it, lets it go on or answers it. Nothing if nothing is at work.
pub fn ends_what_goes_on(wish: &Wish, body: &impl Body) -> Option<Aside> {
    let aside = Besides::Plays.counts(wish, true).filter(|_| body.works());
    aside.and_then(for_what_goes_on)
}

/// "Pause" holds the task and the recording. Nothing plays, so it must not reach the music: the same key would let that begin.
fn for_what_goes_on(aside: Aside) -> Option<Aside> {
    match aside {
        Aside::Pause => Some(Aside::Wait),
        Aside::Stop
        | Aside::NeverMind(_)
        | Aside::Wait
        | Aside::GoOn
        | Aside::Recording(_)
        | Aside::EndsAnd(_)
        // With the number on the card, which no model makes up.
        | Aside::Yes(_) => Some(aside),
        Aside::Sound(_)
        | Aside::Speaks(_)
        | Aside::Spoke(_)
        | Aside::NotDone(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Next, World};
    use super::*;
    use crate::films::tests::Running;
    use openctrl_core::film::During;
    use openctrl_core::hold::Cancel;
    use openctrl_ui::{NoService, Open};
    use std::sync::Arc;

    fn closes() -> Next {
        Next::Key(Change::Cancel(Cancel::OtherKey))
    }

    /// Somebody says this while the internet is gone and something works. The model on this computer hears `here`.
    fn world(here: Result<&'static str, ()>, before: Option<Next>) -> World {
        let sentence = || {
            let voice = (0..5).map(|_| Next::Sound);
            voice.chain((0..13).map(|_| Next::Room))
        };
        let next = before.into_iter().chain([Next::Loses(Some(Lost::Offline))]);
        let mut world = World::new(next.chain(sentence()).chain(sentence()).chain([closes()]));
        (world.piece, world.works, world.here) = (1600, true, Some(here));
        world
    }

    /// What the bar hears of it, and what it says in the end.
    fn told(world: World) -> (Vec<Aside>, Option<Unheard>) {
        let shown = world.run_hands_free().0;
        let asides = shown.iter().filter_map(|it| match it {
            Moment::Aside(aside) => Some(aside.clone()),
            _ => None,
        });
        let last = shown.iter().rev().find_map(|it| match it {
            Moment::Open(Open { lost, .. }) => Some(*lost),
            _ => None,
        });
        (asides.collect(), last.flatten())
    }

    #[test]
    fn without_the_service_a_word_still_stops_what_goes_on() {
        for (words, aside) in [
            ("stop", Aside::Stop),
            ("रुको", Aside::Stop),
            ("நிறுத்து", Aside::Stop),
            ("wait", Aside::Wait),
            // Nothing plays, and the key for the music would let it begin.
            ("pause", Aside::Wait),
            ("go on", Aside::GoOn),
            ("stop recording", Aside::Recording(During::Stop)),
            ("go on recording", Aside::Recording(During::GoOn)),
            // Only the number on the card makes it an answer.
            ("yes 47", Aside::Yes(Wish::spoken("yes 47", None))),
        ] {
            let (asides, line) = told(world(Ok(words), None));
            assert!(asides == [aside.clone(), aside], "{words}: {asides:?}");
            assert_eq!(line, Some(Unheard::AllButStop(NoService::Unreachable)));
        }
    }

    /// Everything that can be wrong with the service.
    const TROUBLES: [Lost; 7] = [
        Lost::Offline,
        Lost::TooMany,
        Lost::Broken,
        Lost::KeyRefused,
        Lost::NoCredit,
        Lost::Crashed,
        Lost::NoAnswer,
    ];

    /// Or somebody without hands could not end what they have begun.
    #[test]
    fn whatever_is_wrong_with_the_service_a_word_still_stops_what_goes_on() {
        for why in TROUBLES {
            for (begins, asides) in [
                (None, [Aside::Stop, Aside::Stop]),
                (Some(Next::Plays(true)), [Aside::Stop, Aside::Stop]),
                (Some(Next::Call(true)), [Aside::Stop, Aside::Stop]),
            ] {
                let world = world(Ok("stop"), begins);
                *world.loses.borrow_mut() = Some(why);
                world
                    .next
                    .borrow_mut()
                    .retain(|it| !matches!(it, Next::Loses(_)));
                let shown = world.run_hands_free().0;
                let heard = shown.iter().filter_map(|it| match it {
                    Moment::Aside(aside) => Some(aside.clone()),
                    _ => None,
                });
                assert!(heard.eq(asides), "{why:?}: {shown:?}");
                assert_eq!(shown.last(), Some(&closed_by_them()), "{why:?}");
            }
        }
    }

    fn closed_by_them() -> Moment {
        Moment::Closed {
            why: String::new(),
            pauses: false,
        }
    }

    #[test]
    fn nothing_else_counts_without_the_service() {
        for words in ["open the calculator", "yes", "louder", ""] {
            let (asides, line) = told(world(Ok(words), None));
            assert!(asides.is_empty(), "{words}: {asides:?}");
            assert_eq!(
                line,
                Some(Unheard::AllButStop(NoService::Unreachable)),
                "{words}"
            );
        }
        let (asides, line) = told(world(Err(()), None));
        assert!(asides.is_empty());
        assert_eq!(
            line,
            Some(Unheard::Service(NoService::Unreachable)),
            "no model is here"
        );
        let mut idle = world(Ok("stop"), None);
        idle.works = false;
        let (asides, line) = told(idle);
        assert!(
            asides.is_empty(),
            "nothing goes on, so the bar gets the word"
        );
        assert_eq!(line, Some(Unheard::AllButStop(NoService::Unreachable)));
    }

    /// The bar says that it hears "stop" beside that, and it has to be true.
    #[test]
    fn beside_sound_a_word_still_counts_without_the_service() {
        for before in [Next::Plays(true), Next::Call(true)] {
            let (asides, line) = told(world(Ok("stop"), Some(before)));
            assert!(asides == [Aside::Stop, Aside::Stop], "{asides:?}");
            let says = Unheard::AllButStop(NoService::Unreachable);
            assert_eq!(line, Some(says), "it is still gone when the film is over");
        }
    }

    #[test]
    fn a_recording_with_the_voice_ends_without_the_service() {
        let film = Arc::new(Running::with_my_voice());
        let mut world = world(Ok("stop recording"), None);
        (world.works, world.other_works) = (false, true);
        world.recording = Some(film.clone());
        told(world);
        assert_eq!(film.told().first().map(String::as_str), Some("Stop"));
    }

    /// Words that the service had found before it was gone are not done as well.
    #[test]
    fn what_was_heard_here_is_done_once() {
        let begun = Next::Hears(openctrl_speech::Heard::SoFar("stop the".into()));
        let breaks = Next::Hears(openctrl_speech::Heard::Lost(Lost::Crashed));
        let voice = (0..5).map(|_| Next::Sound).chain([begun, breaks]);
        let mut world = World::new(voice.chain((0..30).map(|_| Next::Room)).chain([closes()]));
        (world.piece, world.works, world.here) = (1600, true, Some(Ok("stop")));
        let shown = world.run_hands_free().0;
        let asides = shown.iter().filter(|it| matches!(it, Moment::Aside(_)));
        assert_eq!(asides.count(), 1, "{shown:?}");
        let orders = |it: &&Moment| {
            matches!(it, Moment::Over(wish) if !wish.is_empty())
                || matches!(it, Moment::Kept { .. })
        };
        assert_eq!(shown.iter().filter(orders).count(), 0, "{shown:?}");
    }
}
