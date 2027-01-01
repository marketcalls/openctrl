//! The seconds before a picture is taken: the person opens a menu, and the bar counts down.

use crate::scene::{Progress, Scene};
use crate::screen::{Signal, Trouble};
use crate::task::Person;
use std::thread;
use std::time::{Duration, Instant};

/// How often it looks whether the person stops it.
const MOMENT: Duration = Duration::from_millis(20);

/// The person uses the mouse meanwhile, for example to open a menu that is to be in the picture. Only Stop ends it.
pub(super) fn wait(
    time: Duration,
    person: &mut dyn Person,
    signal: &Signal,
) -> Result<(), Trouble> {
    let until = Instant::now() + time;
    let mut shown = 0;
    loop {
        if signal.check() == Err(Trouble::Stopped) {
            return Err(Trouble::Stopped);
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        let seconds = whole_seconds(left);
        if seconds != shown {
            person.show(counts(seconds));
            shown = seconds;
        }
        thread::sleep(left.min(MOMENT));
    }
}

/// As somebody counts down: also the last moment belongs to "1 second", however short it is.
fn whole_seconds(left: Duration) -> u64 {
    left.as_secs() + u64::from(left.subsec_nanos() > 0)
}

fn counts(seconds: u64) -> Scene {
    let title = match seconds {
        1 => "The picture is taken in 1 second".into(),
        _ => format!("The picture is taken in {seconds} seconds"),
    };
    Scene::Working(Progress {
        title,
        ..Progress::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::safety::Question;
    use crate::task::Consent;
    use crate::wish::Wish;

    /// Sees what the bar shows, and may press Stop at once.
    #[derive(Default)]
    struct Watches {
        seen: Vec<String>,
        stops: bool,
        signal: Signal,
    }

    impl Person for Watches {
        fn show(&mut self, scene: Scene) {
            let Scene::Working(progress) = scene else {
                panic!("{scene:?}");
            };
            self.seen.push(progress.now().into());
            if self.stops {
                self.signal.stop();
            }
        }

        fn allows(&mut self, question: &Question, _: bool, _: &Signal) -> Consent {
            panic!("nobody is asked: {}", question.title);
        }

        fn answers(&mut self, _: &str, _: &str, _: &[String], _: &Signal) -> Option<Wish> {
            None
        }

        fn wait_for_resume(&mut self, _: &Signal) {}

        fn added(&mut self) -> Vec<Wish> {
            vec![]
        }
    }

    #[test]
    fn the_bar_counts_down() {
        let mut person = Watches::default();
        let signal = person.signal.clone();
        let begin = Instant::now();
        let time = Duration::from_millis(2100);
        assert_eq!(wait(time, &mut person, &signal), Ok(()));
        assert!(begin.elapsed() >= time);
        // A slow computer can miss one of them, but it never counts up and never says the same twice.
        let all = [3, 2, 1].map(|left| match counts(left) {
            Scene::Working(progress) => progress.title,
            _ => unreachable!(),
        });
        assert!(!person.seen.is_empty());
        let mut all = all.iter();
        for seen in &person.seen {
            assert!(all.any(|it| it == seen), "{:?}", person.seen);
        }
    }

    /// Seen on a busy computer: it woke up half a millisecond before the end, and the bar said "in 0 seconds".
    #[test]
    fn the_last_moment_still_counts_as_a_second() {
        for (left, expected) in [
            (Duration::from_nanos(1), 1),
            (Duration::from_micros(500), 1),
            (Duration::from_secs(1), 1),
            (Duration::from_nanos(1_000_000_001), 2),
            (Duration::from_secs(3), 3),
        ] {
            assert_eq!(whole_seconds(left), expected, "{left:?}");
        }
    }

    #[test]
    fn stop_ends_the_countdown() {
        let mut person = Watches {
            stops: true,
            ..Watches::default()
        };
        let signal = person.signal.clone();
        let time = Duration::from_mins(10);
        assert_eq!(wait(time, &mut person, &signal), Err(Trouble::Stopped));
        assert_eq!(person.seen.len(), 1, "{:?}", person.seen);
    }

    #[test]
    fn whoever_waits_for_nothing_sees_no_countdown() {
        let mut person = Watches::default();
        let signal = person.signal.clone();
        assert_eq!(wait(Duration::ZERO, &mut person, &signal), Ok(()));
        assert!(person.seen.is_empty());
    }
}
