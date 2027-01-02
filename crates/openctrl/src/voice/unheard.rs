//! What was said, and nobody could recognize it: a model is gone, or the speech service cannot be reached.
//!
//! Without the service, "stop", "wait", "go on" and the words for a recording still count, as long as there is something that they can be
//! for. They are recognized on this computer then. Nobody may have to reach for a key to end what they have begun with their voice. All
//! else waits for the service, because the small model that is always there makes too much of it up.

use super::aside::{Besides, LONGEST};
use super::filming::{Left, Meanwhile, Spoken};
use super::hands_free::{Caught, First, Sentence};
use super::{Body, Change, Lost, Moment};
use openctrl_ui::{Aside, Unheard};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

/// So many in a row, and the next one would be lost as well.
const MOST_LOST: u32 = 3;
/// For the words of a service, after the last sound. Usually they are there within half a second.
const SLOW: Duration = Duration::from_millis(1500);
/// So long it is not asked beside sound, where only a few words count anyway.
const TRIES_AGAIN: Duration = Duration::from_secs(60);

/// What got lost lately.
#[derive(Default)]
pub struct Losses {
    /// Sentences in a row.
    in_a_row: u32,
    /// The same beside sound.
    beside: u32,
    /// When the service did not answer, if it has not done so since.
    no_service: Option<Instant>,
    /// This computer could recognize a few words then.
    hears_here: bool,
}

impl Losses {
    /// What the bar says of a sentence that got lost. Nothing if it shows the words that were there.
    pub fn add(&mut self, why: Lost, has_rescued: bool) -> Option<Unheard> {
        self.in_a_row += 1;
        (!has_rescued).then(|| self.what(why))
    }

    fn what(&self, why: Lost) -> Unheard {
        match why {
            Lost::Offline if self.hears_here => Unheard::AllButStop,
            Lost::Offline => Unheard::Service,
            _ => Unheard::Words,
        }
    }

    /// One came through.
    pub fn none(&mut self, caught: &Caught) -> Option<Unheard> {
        self.in_a_row = 0;
        match caught {
            Caught::Told => Some(self.what(Lost::Offline)),
            _ => {
                self.no_service = None;
                None
            }
        }
    }

    /// Whether the next sentence has a chance. While something runs, the person must be able to stop it with a word.
    pub fn may_go_on(&self, why: Lost, works: bool) -> bool {
        may_pass(why) && (self.in_a_row < MOST_LOST || works)
    }

    /// Whether it counts what somebody said beside sound. What got lost was most likely the film, but if that goes on, "stop" would
    /// get lost as well. Why it has to end, if nothing can change that.
    pub fn beside(&mut self, caught: &Caught, lost: &mut Option<Unheard>) -> Result<bool, Lost> {
        let why = match caught {
            Caught::Lost(why) if !may_pass(*why) => return Err(*why),
            Caught::Lost(why) => Some(*why),
            Caught::Nothing | Caught::Words | Caught::Told => None,
        };
        self.beside = if why.is_some() { self.beside + 1 } else { 0 };
        *lost = why
            .filter(|_| self.beside >= MOST_LOST)
            .map(|why| self.what(why));
        Ok(matches!(caught, Caught::Words | Caught::Told))
    }

    fn is_gone(&self) -> bool {
        self.no_service
            .is_some_and(|since| since.elapsed() < TRIES_AGAIN)
    }
}

/// Nothing that only the person can change. A connection that breaks in the middle counts as a crash.
fn may_pass(why: Lost) -> bool {
    matches!(why, Lost::Offline | Lost::NoAnswer | Lost::Crashed)
}

/// What came of that.
enum Here {
    Told,
    Nothing,
    /// There is no model, or it is broken.
    Cannot,
}

impl Sentence {
    /// Before they have said all of it. Whether the same sound gets another try without the service, as soon as it is over.
    pub fn is_tried_here(&mut self, why: Lost, body: &impl Body) -> bool {
        let is_tried = may_pass(why) && body.asks_a_service() && body.works();
        self.lost = is_tried.then_some(why);
        is_tried
    }

    /// All of it was said. Nothing if the person closed the bar meanwhile.
    pub fn ends<B: Body>(
        &mut self,
        losses: &mut Losses,
        body: &mut B,
        changes: &Receiver<Change>,
        show: &mut dyn FnMut(Moment),
    ) -> Option<Caught> {
        losses.hears_here = false;
        let can_be_here = body.asks_a_service() && body.works() && self.sound.len() <= LONGEST;
        if !can_be_here {
            return self.end(changes);
        }
        let was_gone = losses.is_gone();
        let limit = if was_gone { Duration::ZERO } else { SLOW };
        self.recognizer.finish();
        let caught = self.last_words_within(limit, changes)?;
        let is_lost = match &caught {
            Some(Caught::Lost(why)) => may_pass(*why),
            Some(_) => false,
            None => !self.has_words(), // or the rest of them is on its way
        };
        if is_lost {
            let here = self.tries_here(body, changes, show)?;
            losses.hears_here = !matches!(here, Here::Cannot);
            if matches!(here, Here::Told) {
                losses.no_service = Some(Instant::now());
                return Some(Caught::Told);
            }
        }
        let caught = match caught {
            Some(caught) => caught,
            // Whoever says "stop" next must not wait for this one.
            None if was_gone => {
                let late = self.last_words_within(SLOW, changes)?;
                late.unwrap_or(Caught::Lost(Lost::Offline))
            }
            None => self.last_words(changes)?,
        };
        if matches!(caught, Caught::Lost(why) if may_pass(why)) {
            losses.no_service = Some(Instant::now());
        }
        Some(caught)
    }

    /// The same sound once more, without the service. Only what does no harm if the model has misheard it counts.
    fn tries_here<B: Body>(
        &mut self,
        body: &mut B,
        changes: &Receiver<Change>,
        show: &mut dyn FnMut(Moment),
    ) -> Option<Here> {
        let begun = Sentence::begin_with(body, First::default(), self.spoken, B::recognize_here);
        let Ok(mut here) = begun else {
            return Some(Here::Cannot);
        };
        here.recognizer.hear(&self.sound);
        if let Caught::Lost(_) = here.end(changes)? {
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
            None => Besides::Plays.counts(&here.wish(), true),
        };
        Some(match aside.and_then(for_what_goes_on) {
            Some(aside) => {
                self.forgets_its_words(show);
                show(Moment::Aside(aside));
                Here::Told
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
        let recognize = match stays_here || losses.is_gone() {
            true => B::recognize_here,
            false => B::recognize,
        };
        let sentence = Sentence::begin_with(body, First::default(), spoken, recognize);
        let mut sentence = match sentence {
            Ok(sentence) => sentence,
            Err(why) => return Some(Caught::Lost(why)),
        };
        sentence.hears(sound);
        sentence.ends_beside(besides, losses, body, changes, show)
    }

    /// With what it has heard so far. If the service does not answer, once more on this computer.
    pub fn ends_beside<B: Body>(
        &mut self,
        besides: Besides,
        losses: &mut Losses,
        body: &mut B,
        changes: &Receiver<Change>,
        show: &mut dyn FnMut(Moment),
    ) -> Option<Caught> {
        let caught = self.end_beside(besides, body, changes, show)?;
        let is_lost = matches!(caught, Caught::Lost(why) if may_pass(why));
        if !is_lost || !body.asks_a_service() || losses.is_gone() {
            return Some(caught);
        }
        losses.no_service = Some(Instant::now());
        let sound = std::mem::take(&mut self.sound);
        Sentence::beside(&sound, (besides, self.spoken), losses, body, changes, show)
    }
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
        | Aside::EndsAnd(_) => Some(aside),
        Aside::Sound(_)
        | Aside::Speaks(_)
        | Aside::Spoke(_)
        | Aside::Yes(_)
        | Aside::NotDone(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Next, World};
    use super::*;
    use crate::films::tests::Running;
    use openctrl_core::film::{During, Record, What};
    use openctrl_core::hold::Cancel;
    use openctrl_ui::Open;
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
        ] {
            let (asides, line) = told(world(Ok(words), None));
            assert!(asides == [aside.clone(), aside], "{words}: {asides:?}");
            assert_eq!(line, Some(Unheard::AllButStop));
        }
    }

    #[test]
    fn nothing_else_counts_without_the_service() {
        for words in ["open the calculator", "yes", "louder", ""] {
            let (asides, line) = told(world(Ok(words), None));
            assert!(asides.is_empty(), "{words}: {asides:?}");
            assert_eq!(line, Some(Unheard::AllButStop), "{words}");
        }
        let (asides, line) = told(world(Err(()), None));
        assert!(asides.is_empty());
        assert_eq!(line, Some(Unheard::Service), "no model is here");
        let mut idle = world(Ok("stop"), None);
        idle.works = false;
        let (asides, line) = told(idle);
        assert!(asides.is_empty(), "nothing goes on");
        assert_eq!(line, Some(Unheard::Service));
    }

    /// The bar says that it hears "stop" beside that, and it has to be true.
    #[test]
    fn beside_sound_a_word_still_counts_without_the_service() {
        for before in [Next::Plays(true), Next::Call(true)] {
            let (asides, line) = told(world(Ok("stop"), Some(before)));
            assert!(asides == [Aside::Stop, Aside::Stop], "{asides:?}");
            assert_eq!(line, None);
        }
    }

    #[test]
    fn a_recording_with_the_voice_ends_without_the_service() {
        let film = Arc::new(Running::new(Record::of(What::Screen)));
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
