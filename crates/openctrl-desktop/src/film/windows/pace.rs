//! When a picture of the screen is given on, and which time it has.
//!
//! Windows gives a picture whenever something on the screen has changed, which can be 240 times a second, and none if nothing changes.
//! A video has thirty in a second. The last change before a pause is never left out, or the video would show something old for as long
//! as the pause lasts.

use std::time::Duration;

/// What to do with the pictures at this moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Give the newest one on.
    Picture,
    /// Nothing has changed for a while, so the same one comes once more.
    Again,
    /// For so long there is nothing to do, if nothing changes.
    Wait(Duration),
}

/// At least twice a second the video gets to know that the screen still looks the same.
const AGAIN: Duration = Duration::from_millis(400);
/// A picture that is nearly due is taken, or the next one would come half a turn late.
const EARLY: Duration = Duration::from_millis(5);
/// So long a picture is on its way at most, on a computer that has something else to do as well. Up to then nobody can say that the
/// screen still looks the same.
const ON_ITS_WAY: Duration = Duration::from_millis(100);
/// Two pictures never have the same time.
const STEP: Duration = Duration::from_millis(1);

pub struct Pace {
    every: Duration,
    /// When the next picture may come.
    due: Duration,
    /// When the same one comes once more. Nothing before there was one.
    again: Option<Duration>,
    /// The time of the picture that was given last.
    last: Option<Duration>,
}

impl Pace {
    pub fn new(rate: u32) -> Pace {
        Pace {
            every: Duration::from_secs(1) / rate.max(1),
            due: Duration::ZERO,
            again: None,
            last: None,
        }
    }

    /// The same recording goes on with another number of pictures a second.
    pub fn after(before: &Pace, rate: u32) -> Pace {
        Pace {
            last: before.last,
            ..Pace::new(rate)
        }
    }

    /// `is_new` if something has changed since the last picture that was given on.
    pub fn next(&mut self, now: Duration, is_new: bool) -> Next {
        if is_new && now + EARLY >= self.due {
            let beat = self.due + self.every;
            // After a pause the beat begins anew.
            self.due = if beat > now { beat } else { now + self.every };
            self.again = Some(now + AGAIN);
            return Next::Picture;
        }
        let again = self.again.unwrap_or(now + AGAIN);
        if !is_new && again <= now {
            self.again = Some(now + AGAIN);
            return Next::Again;
        }
        let next = if is_new { self.due - EARLY } else { again };
        Next::Wait(next.saturating_sub(now).max(STEP))
    }

    /// For a picture that the screen looked like at `stamp`, given on `now`.
    pub fn time(&mut self, stamp: Duration, now: Duration) -> Duration {
        // It is the newest one, so the screen still looked like this when the last one was given on.
        let next = self.last.map_or(Duration::ZERO, |it| it + STEP);
        let time = stamp.min(now).max(next);
        self.last = Some(time);
        time
    }

    /// For the same picture once more: the latest moment at which the screen is known to have looked like this.
    pub fn time_again(&mut self, now: Duration) -> Duration {
        self.time(now.saturating_sub(ON_ITS_WAY), now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    /// The moments at which pictures were given on, if changes come at these.
    fn given(pace: &mut Pace, changes: &[u64], until: u64) -> Vec<(u64, Next)> {
        let (mut given, mut is_new) = (Vec::new(), false);
        for now in 0..until {
            is_new |= changes.contains(&now);
            match pace.next(MILLI(now), is_new) {
                Next::Wait(time) => assert!(time > Duration::ZERO && time <= AGAIN),
                next => {
                    is_new &= next != Next::Picture;
                    given.push((now, next));
                }
            }
        }
        given
    }

    #[test]
    fn a_fast_display_gives_thirty_pictures_a_second() {
        for each in [4, 7, 16, 17] {
            let changes: Vec<u64> = (0..2_000).step_by(each).collect();
            let given = given(&mut Pace::new(30), &changes, 2_000);
            println!("every {each} ms: {} pictures", given.len());
            assert!((55..=61).contains(&given.len()), "{each}");
            let apart = given.windows(2).map(|it| it[1].0 - it[0].0);
            assert!(apart.max() <= Some(42), "{each}: {given:?}");
        }
    }

    #[test]
    fn the_last_change_is_never_left_out() {
        let given = given(&mut Pace::new(30), &[100, 110, 120], 400);
        let pictures: Vec<_> = given.iter().filter(|it| it.1 == Next::Picture).collect();
        assert_eq!(pictures.len(), 2, "{given:?}");
        assert!(pictures[1].0 >= 120 && pictures[1].0 <= 134);
    }

    #[test]
    fn a_screen_that_stands_still_is_told_twice_a_second() {
        let given = given(&mut Pace::new(30), &[5], 3_000);
        assert_eq!(given.iter().filter(|it| it.1 == Next::Picture).count(), 1);
        let again = given.iter().filter(|it| it.1 == Next::Again).count();
        assert!((6..=9).contains(&again), "{again}");
    }

    #[test]
    fn times_only_go_forward_and_never_ahead() {
        let mut pace = Pace::new(30);
        assert_eq!(pace.time(MILLI(50), MILLI(60)), MILLI(50));
        // Somebody claims that it is from the future.
        assert_eq!(pace.time(MILLI(95), MILLI(90)), MILLI(90));
        assert_eq!(pace.time_again(MILLI(490)), MILLI(390));
        // This one was on its way for very long, and it still looks like this.
        assert_eq!(pace.time(MILLI(380), MILLI(500)), MILLI(391));
        assert_eq!(pace.time_again(MILLI(480)), MILLI(392));
    }
}
