//! What a screen on which nothing changes looks like now. The system draws it only once, and then it says that nothing has changed.
//! Only computes.

use std::time::Duration;

/// So often the same picture comes again at least. The guard may have refused the first one.
const AGAIN: Duration = Duration::from_millis(400);
/// If the system says nothing at all for this long, then nothing has changed up to shortly before. A change is there within some
/// hundredths of a second.
const SILENT: Duration = Duration::from_millis(600);
const ON_ITS_WAY: Duration = Duration::from_millis(250);

/// Knows the times of the newest picture, and not the picture.
#[derive(Debug, Default)]
pub(super) struct Stills {
    /// When the newest picture was taken, and when it was given for the last time. Nothing if there is none that still counts.
    newest: Option<(Duration, Duration)>,
    /// This system says it when nothing changes.
    tells: bool,
}

impl Stills {
    /// A new picture of this moment.
    pub fn new_one(&mut self, at: Duration) {
        self.newest = Some((at, at));
    }

    /// Up to this moment nothing has changed. Gives back whether the same picture is due again, with this time.
    pub fn same(&mut self, at: Duration) -> bool {
        self.tells = true;
        self.is_due(at, AGAIN, Duration::ZERO).is_some()
    }

    fn is_due(&mut self, now: Duration, after: Duration, before: Duration) -> Option<Duration> {
        let (_, given) = self.newest.as_mut()?;
        if now < *given + after {
            return None;
        }
        *given = now.saturating_sub(before);
        Some(*given)
    }

    /// The system shows nothing, such as of a display that is off.
    pub fn nothing(&mut self) {
        self.newest = None;
    }

    /// Called again and again. Gives back the time for the same picture if it is due although the system said nothing.
    pub fn silence(&mut self, now: Duration) -> Option<Duration> {
        match self.tells {
            true => None,
            false => self.is_due(now, SILENT, ON_ITS_WAY),
        }
    }

    /// When the newest picture was taken.
    pub fn taken(&self) -> Option<Duration> {
        self.newest.map(|it| it.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn a_picture_that_stands_still_comes_twice_a_second() {
        let mut stills = Stills::default();
        assert!(!stills.same(MILLI(0)), "there is none yet");
        stills.new_one(MILLI(10));
        let again = (1..=60).map(|it| MILLI(10 + it * 33));
        let again: Vec<Duration> = again.filter(|it| stills.same(*it)).collect();
        assert!((4..=5).contains(&again.len()), "{again:?}");
        assert!(again[0] >= MILLI(400));
        assert_eq!(stills.taken(), Some(MILLI(10)));
        stills.new_one(MILLI(2_100));
        assert_eq!(stills.taken(), Some(MILLI(2_100)));
        assert!(!stills.same(MILLI(2_200)), "it has only just come");
    }

    /// Whoever says nothing at all may also say nothing when nothing changes. But whoever always did and stops has come to a halt.
    #[test]
    fn silence_means_no_change_only_if_it_is_usual() {
        let mut stills = Stills::default();
        assert_eq!(stills.silence(MILLI(5_000)), None);
        stills.new_one(MILLI(10));
        assert_eq!(stills.silence(MILLI(300)), None);
        let at = stills.silence(MILLI(700)).unwrap();
        assert!(at > MILLI(10) && at < MILLI(700), "{at:?}");
        assert_eq!(stills.silence(MILLI(750)), None, "it has only just come");
        assert!(stills.silence(MILLI(1_400)).is_some());
        stills.same(MILLI(1_500));
        assert_eq!(stills.silence(MILLI(9_000)), None);
    }

    #[test]
    fn what_is_not_shown_any_more_does_not_come_again() {
        let mut stills = Stills::default();
        stills.new_one(MILLI(10));
        stills.nothing();
        assert!(!stills.same(MILLI(900)));
        assert_eq!(stills.silence(MILLI(5_000)), None);
        assert_eq!(stills.taken(), None);
    }

    #[test]
    fn times_that_go_back_change_nothing() {
        let mut stills = Stills::default();
        stills.new_one(MILLI(1_000));
        assert!(!stills.same(MILLI(500)));
        assert_eq!(stills.silence(MILLI(900)), None);
    }
}
