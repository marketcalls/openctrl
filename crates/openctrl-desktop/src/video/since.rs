//! Finds the picture of a moment, because a decoder begins some pictures earlier.

use super::Trouble;
use std::time::Duration;

/// Times in a file are rounded, so a picture that begins so little later has begun.
const ROUNDED: Duration = Duration::from_micros(20);

/// Whether something begins after this moment.
pub(super) fn is_later(time: Duration, moment: Duration) -> bool {
    time > moment.saturating_add(ROUNDED)
}

/// Leaves out everything before the picture that is seen at this moment. A decoder always begins some pictures earlier.
pub(super) struct Since<I, T> {
    /// Seen at the moment, unless the next one is too. It may belong to the decoder in `all`, so it goes first.
    last: Option<(Duration, T)>,
    all: I,
    from: Duration,
    /// Nobody has to look any more.
    has_begun: bool,
}

impl<T, I: Iterator<Item = Result<(Duration, T), Trouble>>> Since<I, T> {
    pub fn new(all: I, from: Duration) -> Since<I, T> {
        Since {
            all,
            from,
            last: None,
            has_begun: false,
        }
    }
}

impl<T, I: Iterator<Item = Result<(Duration, T), Trouble>>> Iterator for Since<I, T> {
    type Item = Result<(Duration, T), Trouble>;

    fn next(&mut self) -> Option<Self::Item> {
        while !self.has_begun {
            match self.all.next() {
                Some(Ok(next)) if !is_later(next.0, self.from) => self.last = Some(next),
                Some(Ok(next)) => {
                    self.has_begun = true;
                    // This one comes after the one of the moment, if there is one.
                    return Some(Ok(match self.last.replace(next) {
                        Some(now) => now,
                        None => self.last.take()?,
                    }));
                }
                Some(Err(trouble)) => return Some(Err(trouble)),
                None => self.has_begun = true,
            }
        }
        self.last.take().map(Ok).or_else(|| self.all.next())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    fn from(times: &[u64], from: u64) -> Vec<u64> {
        let all = times.iter().map(|it| Ok((MILLI(*it), *it)));
        Since::new(all, MILLI(from))
            .map(|it| it.unwrap().1)
            .collect()
    }

    #[test]
    fn it_begins_with_the_picture_of_the_moment() {
        let all = [0, 33, 67, 100];
        assert_eq!(from(&all, 0), all);
        assert_eq!(from(&all, 40), [33, 67, 100]);
        assert_eq!(from(&all, 67), [67, 100]);
        assert_eq!(from(&all, 100), [100]);
        assert_eq!(from(&all, 9_000), [100], "the last one stays");
        assert_eq!(from(&[50, 60], 10), [50, 60], "nothing is seen before");
        assert_eq!(from(&[], 10), [0; 0]);
        // One that begins a rounded moment later has begun.
        let all = [(0, 0), (66_666_700, 1)].map(|it| Ok((Duration::from_nanos(it.0), it.1)));
        let mut all = Since::new(all.into_iter(), Duration::from_nanos(66_666_666));
        assert_eq!(all.next().unwrap().unwrap().1, 1);
    }

    #[test]
    fn trouble_is_passed_on() {
        let all = [Ok((MILLI(0), 0)), Err(Trouble::Unreadable)];
        let mut all = Since::new(all.into_iter(), MILLI(50));
        assert_eq!(all.next(), Some(Err(Trouble::Unreadable)));
        assert_eq!(all.next(), Some(Ok((MILLI(0), 0))));
        assert_eq!(all.next(), None);
    }
}
