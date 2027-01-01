//! Whether new pictures get into the video. If none does for a while, it shows an old one meanwhile, and whoever records has to hear
//! that while they still can do something about it. Only computes.

use std::time::Duration;

/// A hidden window that opens or moves costs less time than this.
const STANDS: Duration = Duration::from_secs(4);
/// A source gives the same picture again and again while nothing changes, and it never waits so long with it.
const SILENT: Duration = Duration::from_secs(2);

/// All times are those of the clock.
#[derive(Default)]
pub(super) struct Fresh {
    /// When a picture came, and when one got in. Also the last moment in which nobody wanted one.
    came: Duration,
    got_in: Duration,
    /// Once is enough, also if it happens again.
    is_told: bool,
}

impl Fresh {
    pub fn came(&mut self, at: Duration) {
        self.came = at;
    }

    pub fn got_in(&mut self, at: Duration) {
        self.got_in = at;
    }

    /// What the person has to hear now, if anything. `is_wanted` as long as it records, and nobody has told them the reason yet.
    pub fn tells(&mut self, now: Duration, is_wanted: bool) -> Option<&'static str> {
        if !is_wanted {
            (self.came, self.got_in) = (now, now);
        }
        let is_late = now.saturating_sub(self.got_in) > STANDS;
        if !is_late || std::mem::replace(&mut self.is_told, true) {
            return None;
        }
        Some(match now.saturating_sub(self.came) > SILENT {
            true => NONE_CAME,
            false => NOT_SURE,
        })
    }
}

pub(super) const NONE_CAME: &str = "No new pictures come at the moment, so the video shows the last one. A window that is minimized has none";
pub(super) const NOT_SURE: &str = "For some seconds no new picture got into the video, because openctrl was not sure where something hidden is on \
                        the screen. It goes on by itself as soon as that is clear";

#[cfg(test)]
mod tests {
    use super::*;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn whoever_records_hears_once_that_nothing_new_gets_in() {
        for (comes, words) in [(true, NOT_SURE), (false, NONE_CAME)] {
            let mut fresh = Fresh::default();
            fresh.got_in(MILLI(1_000));
            let mut told = Vec::new();
            for now in (1_000..20_000).step_by(50) {
                if comes {
                    fresh.came(MILLI(now));
                }
                told.extend(fresh.tells(MILLI(now), true).map(|it| (now, it)));
            }
            assert_eq!(told, [(5_050, words)]);
        }
    }

    #[test]
    fn a_countdown_a_pause_and_a_good_video_are_silent() {
        let mut fresh = Fresh::default();
        for now in (0..30_000).step_by(50) {
            let is_wanted = (10_000..20_000).contains(&now);
            if is_wanted && now % 3_000 == 0 {
                fresh.came(MILLI(now));
                fresh.got_in(MILLI(now));
            }
            assert_eq!(fresh.tells(MILLI(now), is_wanted), None, "{now}");
        }
    }
}
