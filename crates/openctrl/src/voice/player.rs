//! openctrl's own player, for the ears. The microphone hears it as well, and the system tells only about the sound of other programs. So
//! the window for cutting says when it plays.
//!
//! What this part may rely on: [`Ears::plays`](openctrl_ui::Ears::plays) comes before the first sound, and right after the last.
//!
//! What the others rely on: whatever is heard while it plays does nothing but make it silent, and ends a task with a "stop". What follows
//! the name of openctrl is forgotten as well, because a video can say "openctrl, delete it".

use openctrl_core::Wish;
use openctrl_core::film::makes_silent;
use openctrl_core::short::Short;
use openctrl_ui::Aside;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The last sound needs so long through the loudspeaker and the microphone until somebody notices it.
const ON_ITS_WAY: Duration = Duration::from_millis(300);
/// Whoever explains something in a video hardly pauses, and a "stop" has to fit in between. So a word is over much sooner then.
const PAUSE: Duration = Duration::from_millis(300);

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

/// How long nobody may speak until a word beside the player is over. `usual` is that for everything else, and stays so with a service:
/// with the short one it would get nearly everything that is said in the video.
pub fn pause(usual: Duration, by_service: bool) -> Duration {
    match by_service {
        true => usual,
        false => usual.min(PAUSE),
    }
}

/// What counts of a sentence that was heard beside it, and began then.
pub fn counts(wish: &Wish, since: Instant) -> Option<Aside> {
    let mut texts = std::iter::once(&wish.words).chain(&wish.english);
    texts.any(|text| makes_silent(text)).then(|| Aside::Silent {
        since,
        stops: wish.short() == Some(Short::Stop),
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Next, World};
    use super::*;
    use openctrl_core::hold::{Cancel, Change};
    use openctrl_ui::Moment;

    fn voice(tenths: usize) -> impl Iterator<Item = Next> {
        (0..tenths).map(|_| Next::Sound)
    }

    fn room(tenths: usize) -> impl Iterator<Item = Next> {
        (0..tenths).map(|_| Next::Room)
    }

    fn world(next: impl Iterator<Item = Next>, words: &'static str) -> World {
        let end = [Next::Key(Change::Cancel(Cancel::OtherKey))];
        let mut world = World::new(next.chain(end));
        world.piece = 1600;
        world.final_words = words;
        world
    }

    /// Everything that the bar gets, if `words` are what was said.
    fn hears(next: impl Iterator<Item = Next>, words: &'static str) -> Vec<Moment> {
        world(next, words).run_hands_free().0
    }

    fn beside(words: &'static str) -> World {
        let next = room(5).chain([Next::OwnPlays(true)]).chain(voice(5));
        world(next.chain(room(5)), words)
    }

    fn silent(shown: &[Moment]) -> Vec<(Instant, bool)> {
        let all = shown.iter().filter_map(|it| match it {
            Moment::Aside(Aside::Silent { since, stops }) => Some((*since, *stops)),
            _ => None,
        });
        all.collect()
    }

    #[test]
    fn a_few_words_make_it_silent_after_a_short_pause() {
        for (words, stops) in [
            ("Stop.", true),
            ("here", false),
            ("openctrl", false),
            ("openctrl, delete it", false),
            ("रुको", true),
        ] {
            let world = beside(words);
            let begin = world.goes_on;
            let shown = world.run_hands_free().0;
            let all = silent(&shown);
            assert_eq!(all.len(), 1, "{words}: {shown:?}");
            let (since, stop) = all[0];
            assert_eq!(stop, stops, "{words}");
            // With the first letters, before the voice is loud.
            assert_eq!(since - begin, Duration::from_millis(400), "{words}");
            assert!(no_command(&shown), "{words}: {shown:?}");
        }
    }

    fn no_command(shown: &[Moment]) -> bool {
        let is_one = |it: &Moment| match it {
            Moment::Listening(_) => true,
            Moment::Over(wish) => !wish.is_empty(),
            Moment::Aside(aside) => !matches!(aside, Aside::Silent { .. }),
            _ => false,
        };
        !shown.iter().any(is_one)
    }

    #[test]
    fn whatever_else_the_video_says_does_nothing() {
        for words in ["Delete it.", "send it to Mara", "louder", "yes 47", "next"] {
            let shown = beside(words).run_hands_free().0;
            assert!(silent(&shown).is_empty(), "{words}");
            assert!(no_command(&shown), "{words}: {shown:?}");
        }
        let is_told = |it: &Moment| matches!(it, Moment::Open(open) if open.plays && open.own);
        let shown = beside("").run_hands_free().0;
        assert!(shown.iter().any(is_told), "the bar says why");
    }

    /// It was playing when the sentence began, so nobody knows who said it.
    #[test]
    fn what_began_beside_it_does_not_count_after_its_end() {
        let next = [Next::OwnPlays(true)].into_iter().chain(voice(4));
        let next = next
            .chain([Next::OwnPlays(false)])
            .chain(voice(2))
            .chain(room(13));
        assert!(no_command(&hears(next, "delete it")));
        let next = [Next::OwnPlays(true)].into_iter().chain(room(5));
        let next = next
            .chain([Next::OwnPlays(false)])
            .chain(voice(5))
            .chain(room(13));
        let shown = hears(next, "delete it");
        assert!(!no_command(&shown), "the next one is from the person");
    }

    #[test]
    fn a_service_does_not_get_the_whole_video() {
        let usual = Duration::from_millis(900);
        assert_eq!(pause(usual, true), usual);
        assert_eq!(pause(usual, false), PAUSE);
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
