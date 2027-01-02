//! openctrl's own player, for the ears. The microphone hears it as well, and the system tells only about the sound of other programs. So
//! the window for cutting says when it plays.
//!
//! What this part may rely on:
//!
//! - [`Ears::plays`](openctrl_ui::Ears::plays) comes before the first sound, and right after the last.
//! - Its voice is no sentence, because [`own_sound`](super::own_sound) leaves it out of what the microphone hears. So whoever begins to
//!   speak beside it is most likely the person.
//!
//! What the others rely on:
//!
//! - It gets to know at once that somebody speaks, by [`Aside::Speaks`](openctrl_ui::Aside::Speaks), and becomes silent. So the rest of
//!   the sentence is heard as well as every other one.
//! - After each of these comes one [`Aside::Spoke`](openctrl_ui::Aside::Spoke), if no call begins and the listening goes on. Without
//!   words it was only a noise, and the video goes on.
//! - "Most likely" is not enough for everything: a video can say "openctrl, delete it". So such a sentence never gets to the bar as a
//!   command, but only to the window with the video, which does with it what can be taken back.
//! - While a recording hears the person, they speak for that. Then nothing makes the player silent but "stop" and the name.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The last sound needs so long through the loudspeaker and the microphone until somebody notices it.
const ON_ITS_WAY: Duration = Duration::from_millis(300);

#[derive(Clone, Default)]
pub struct OwnPlayer(Arc<Mutex<Sound>>);

#[derive(Clone, Copy, Default)]
enum Sound {
    #[default]
    None,
    Plays,
    UntilThen(Instant),
}

impl OwnPlayer {
    pub fn plays(&self, now: bool) {
        *self.sound() = match now {
            true => Sound::Plays,
            false => Sound::UntilThen(Instant::now()),
        };
    }

    /// Whether the microphone may hear it right now.
    pub fn is_heard(&self) -> bool {
        match *self.sound() {
            Sound::None => false,
            Sound::Plays => true,
            Sound::UntilThen(end) => end.elapsed() < ON_ITS_WAY,
        }
    }

    fn sound(&self) -> MutexGuard<'_, Sound> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner) // it is whole after every change
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Next, World, so_far};
    use super::*;
    use crate::films::tests::Running;
    use openctrl_core::film::{Record, What};
    use openctrl_core::hold::{Cancel, Change};
    use openctrl_speech::{Heard, Lost};
    use openctrl_ui::{Aside, Moment};

    fn voice(tenths: usize) -> impl Iterator<Item = Next> {
        (0..tenths).map(|_| Next::Sound)
    }

    fn room(tenths: usize) -> impl Iterator<Item = Next> {
        (0..tenths).map(|_| Next::Room)
    }

    fn world(next: impl IntoIterator<Item = Next>, words: &'static str) -> World {
        let end = [Next::Key(Change::Cancel(Cancel::OtherKey))];
        let mut world = World::new(next.into_iter().chain(end));
        world.piece = 1600;
        world.final_words = words;
        world
    }

    /// The player plays, and somebody says this in so many tenths of a second.
    fn beside(words: &'static str, tenths: usize) -> World {
        let next = room(5).chain([Next::OwnPlays(true)]).chain(voice(tenths));
        world(next.chain(room(15)), words)
    }

    fn asides(shown: &[Moment]) -> Vec<&Aside> {
        let all = shown.iter().filter_map(|it| match it {
            Moment::Aside(aside) => Some(aside),
            _ => None,
        });
        all.collect()
    }

    /// What it heard of the sentence, and whether that began with the name.
    fn heard(shown: &[Moment]) -> (String, bool) {
        let [Aside::Speaks(began), Aside::Spoke(spoke)] = asides(shown)[..] else {
            panic!("{shown:?}");
        };
        assert_eq!(spoke.since, *began);
        (spoke.wish.words.clone(), spoke.by_name)
    }

    fn is_command(shown: &[Moment]) -> bool {
        let is_one = |it: &Moment| match it {
            Moment::Listening(_) => true,
            Moment::Over(wish) => !wish.is_empty(),
            _ => false,
        };
        shown.iter().any(is_one)
    }

    #[test]
    fn whoever_speaks_makes_it_silent_at_once_and_is_heard_to_the_end() {
        for (words, left, by_name) in [
            ("cut here", "cut here", false),
            ("Stop.", "Stop.", false),
            ("openctrl, cut here", "cut here", true),
            ("Hey openctrl", "", true),
            ("send it to Mara", "send it to Mara", false),
        ] {
            // Longer than any of the few words that count beside other sound.
            let world = beside(words, 50);
            let begin = world.goes_on;
            let shown = world.run_hands_free().0;
            assert_eq!(heard(&shown), (left.into(), by_name), "{words}");
            assert!(!is_command(&shown), "{words}: {shown:?}");
            let Aside::Speaks(since) = asides(&shown)[0] else {
                unreachable!("it was the first one");
            };
            // With the first letters, before the voice is loud.
            assert_eq!(*since - begin, Duration::from_millis(400), "{words}");
            // Not only after the last word.
            let level = |it: &Moment| matches!(it, Moment::Open(open) if open.level > 0.0);
            let first = shown
                .iter()
                .position(|it| matches!(it, Moment::Aside(_)))
                .unwrap();
            assert!(shown[first..].iter().any(level), "{shown:?}");
        }
    }

    #[test]
    fn a_noise_is_told_as_well_so_that_it_goes_on() {
        let shown = beside("", 3).run_hands_free().0;
        assert_eq!(heard(&shown), (String::new(), false));
        let lost = [so_far("sto"), Next::Hears(Heard::Lost(Lost::Offline))];
        let next = room(5).chain([Next::OwnPlays(true)]).chain(voice(3));
        let world = world(next.chain(lost).chain(voice(2)).chain(room(15)), "");
        let shown = world.run_hands_free().0;
        assert_eq!(heard(&shown), (String::new(), false));
        let is_told = |it: &Moment| matches!(it, Moment::Open(open) if open.lost.is_some());
        assert!(shown.iter().any(is_told), "{shown:?}");
    }

    /// Two minutes of talk are for somebody else.
    #[test]
    fn it_does_not_wait_for_ever() {
        let shown = beside("and then she said", 1_300).run_hands_free().0;
        assert_eq!(heard(&shown), (String::new(), false));
        assert!(!is_command(&shown));
    }

    /// It was silent when the sentence began, so that is the person.
    #[test]
    fn only_what_began_beside_it_is_not_for_the_bar() {
        let next = voice(4).chain([Next::OwnPlays(true)]).chain(voice(4));
        let shown = world(room(5).chain(next).chain(room(15)), "save it");
        assert!(is_command(&shown.run_hands_free().0));
        let next = [Next::OwnPlays(true)].into_iter().chain(voice(4));
        let next = next.chain([Next::OwnPlays(false)]).chain(voice(2));
        let shown = world(next.chain(room(15)), "save it").run_hands_free().0;
        assert!(!is_command(&shown) && heard(&shown).0 == "save it");
        let next = [Next::OwnPlays(true)].into_iter().chain(room(5));
        let next = next.chain([Next::OwnPlays(false)]).chain(voice(5));
        let shown = world(next.chain(room(15)), "save it").run_hands_free().0;
        assert!(is_command(&shown) && asides(&shown).is_empty());
    }

    /// What it leaves out of the microphone is only its own voice.
    #[test]
    fn beside_other_sound_as_well_only_the_few_words_count() {
        for (words, counts) in [("stop", true), ("cut here", false)] {
            let next = [Next::OwnPlays(true), Next::Plays(true)].into_iter();
            let world = world(next.chain(room(5)).chain(voice(5)).chain(room(15)), words);
            let shown = world.run_hands_free().0;
            let counted = asides(&shown) == [&Aside::Stop];
            assert_eq!(counted, counts, "{words}: {shown:?}");
            assert!(!is_command(&shown));
        }
    }

    /// Somebody said the name while the bar was closed. That has made the player silent already, and still it may be what said it.
    #[test]
    fn the_sentence_that_opens_the_bar_is_not_for_the_bar_either() {
        let sentence = || voice(8).chain(room(15));
        let mut world = world(sentence().chain(sentence()), "openctrl, cut here");
        (world.begins_with_name, world.begins_beside_player) = (true, true);
        let shown = world.run_hands_free().0;
        let [Aside::Speaks(_), Aside::Spoke(spoke)] = asides(&shown)[..] else {
            panic!("{shown:?}");
        };
        assert!(spoke.by_name && spoke.wish.words == "cut here");
        assert!(is_command(&shown), "the next one is for it as always");
    }

    /// Then they speak to somebody else, and nobody else hears any more of it.
    #[test]
    fn a_call_ends_what_they_said_to_it() {
        let next = [Next::OwnPlays(true)].into_iter().chain(voice(8));
        let next = next.chain([Next::Call(true)]).chain(voice(8));
        let shown = world(next.chain(room(15)), "cut here").run_hands_free().0;
        assert!(
            matches!(asides(&shown)[..], [Aside::Speaks(_)]),
            "{shown:?}"
        );
    }

    /// The person explains something in their video while another one plays. So that goes on, and the recorder knows what was for whom.
    #[test]
    fn beside_a_recording_only_stop_and_the_name_are_for_it() {
        for (words, told, for_it) in [
            ("and here you see the cabin", &[][..], vec![]),
            ("pause", &["Pause"], vec![]),
            ("stop", &["Stop"], vec![Aside::Stop]),
        ] {
            let film = Arc::new(Running::new(Record::of(What::Screen)));
            let mut world = beside(words, 5);
            world.recording = Some(film.clone());
            let shown = world.run_hands_free().0;
            assert_eq!(film.told(), told, "{words}");
            assert!(
                asides(&shown) == for_it.iter().collect::<Vec<_>>(),
                "{words}"
            );
            assert!(!is_command(&shown));
        }
        let film = Arc::new(Running::new(Record::of(What::Screen)));
        let mut world = beside("openctrl, cut here", 20);
        world.recording = Some(film.clone());
        let shown = world.run_hands_free().0;
        assert_eq!(film.told(), ["openctrl was meant"]);
        let [Aside::Spoke(spoke)] = asides(&shown)[..] else {
            panic!("{shown:?}");
        };
        assert!(spoke.by_name && spoke.wish.words == "cut here");
    }

    #[test]
    fn its_last_sound_is_still_on_its_way_when_it_ends() {
        let player = OwnPlayer::default();
        assert!(!player.is_heard());
        player.plays(true);
        assert!(player.clone().is_heard());
        player.plays(false);
        assert!(player.is_heard());
        std::thread::sleep(ON_ITS_WAY);
        assert!(!player.is_heard());
    }
}
