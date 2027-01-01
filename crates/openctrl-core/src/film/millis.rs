//! Times of a recording.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::Duration;

/// A time of the recording, in thousandths of a second from its beginning. Pauses do not count, and what was cut out does.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Millis(pub u64);

impl Millis {
    pub const fn of_seconds(seconds: u64) -> Millis {
        Millis(seconds * 1_000)
    }

    /// The beginning of the thousandth in which this moment lies. Every picture of a recording begins at one, because every place that a
    /// person means does. Otherwise "up to here" would end a hair before the picture that they see, and leave a little of the one
    /// before it.
    pub fn whole(moment: Duration) -> Duration {
        Millis::from(moment).into()
    }
}

impl From<Duration> for Millis {
    fn from(time: Duration) -> Millis {
        Millis(u64::try_from(time.as_millis()).unwrap_or(u64::MAX))
    }
}

impl From<Millis> for Duration {
    fn from(time: Millis) -> Duration {
        Duration::from_millis(time.0)
    }
}

/// Nobody who looks at a video notices what is seen for so short a time, and a program that looks at every frame does. So no picture is
/// seen so shortly: the one after it comes at once. Otherwise a frame could show what somebody has hidden or cut off a hair beside the
/// place that they meant. No screen shows a new picture as often as this.
pub const BLINK: Millis = Millis(4);

/// As the timeline and the sign show it: 0:42, and 1:02:03 after an hour.
impl fmt::Display for Millis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let seconds = self.0 / 1_000;
        let (hours, minutes, seconds) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);
        match hours {
            0 => write!(f, "{minutes}:{seconds:02}"),
            _ => write!(f, "{hours}:{minutes:02}:{seconds:02}"),
        }
    }
}

/// From one time up to another, without the last one. Empty if it ends before it begins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Part {
    pub from: Millis,
    pub to: Millis,
}

impl Part {
    /// Whichever of the two comes first.
    pub fn between(one: Millis, other: Millis) -> Part {
        Part {
            from: one.min(other),
            to: one.max(other),
        }
    }

    pub fn length(&self) -> Millis {
        Millis(self.to.0.saturating_sub(self.from.0))
    }

    pub fn is_empty(&self) -> bool {
        self.to <= self.from
    }

    pub fn has(&self, time: Millis) -> bool {
        (self.from..self.to).contains(&time)
    }

    /// As much of it as lies before the end of something so long.
    pub fn within(&self, length: Millis) -> Part {
        Part {
            from: self.from.min(length),
            to: self.to.min(length),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_shown_as_people_write_it() {
        for (millis, text) in [
            (0, "0:00"),
            (999, "0:00"),
            (42_500, "0:42"),
            (600_000, "10:00"),
            (3_723_000, "1:02:03"),
        ] {
            assert_eq!(Millis(millis).to_string(), text);
        }
    }

    #[test]
    fn a_moment_goes_back_to_a_whole_thousandth() {
        for (moment, whole) in [(0, 0), (999, 0), (1_033_333, 1_033_000), (1_000, 1_000)] {
            let moment = Duration::from_micros(moment);
            assert_eq!(Millis::whole(moment), Duration::from_micros(whole));
        }
    }

    #[test]
    fn a_part_has_its_first_moment_and_not_its_last() {
        let part = Part::between(Millis(18), Millis(12));
        assert_eq!((part.from, part.length()), (Millis(12), Millis(6)));
        assert!(part.has(Millis(12)) && !part.has(Millis(18)));
        assert!(part.within(Millis(12)).is_empty());
        let backwards = Part {
            from: Millis(5),
            to: Millis(3),
        };
        assert!(backwards.is_empty() && backwards.length() == Millis(0));
    }
}
