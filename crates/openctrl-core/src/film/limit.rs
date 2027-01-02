//! When a recording ends by itself, and when it warns before.

use super::{End, Millis, Phase, State, Warning};
use crate::taking::LONGEST_WAIT;
use std::time::Duration;

/// No recording is longer. Somebody who forgot it does not find a full disk the next day.
pub const LONGEST: Duration = Duration::from_secs(60 * 60);
/// No pause is longer either. Somebody went away and does not come back to it.
pub const LONGEST_PAUSE: Duration = LONGEST;
/// After so long in a pause openctrl takes it that nobody is there. So the computer may lock itself as usual, and microphone and
/// camera are off until it goes on. It is as long as the longest countdown, because whoever waits for that touches nothing either.
pub const LEFT_ALONE: Duration = LONGEST_WAIT;
/// So long before the end the sign says that it is near.
pub const WARN_BEFORE: Duration = Duration::from_secs(10 * 60);
/// So many bytes stay free for everything else on the computer. Below that, systems begin to fail in strange ways.
pub const RESERVE: u64 = 1 << 30;

/// With less than this nobody knows yet how much room a recording takes.
const ENOUGH_TO_MEASURE: Duration = Duration::from_secs(10);
/// A minute takes at least so many bytes: a still screen with two sounds.
const LEAST_A_MINUTE: u64 = 5_000_000;
/// This is assumed in the beginning. A moving screen in full size.
const USUAL_A_MINUTE: u64 = 100_000_000;

/// Whether the recording has to end now. `room` is what the disk has left, or nothing if nobody knows.
pub fn has_to_end(length: Duration, room: Option<u64>) -> Option<End> {
    match room {
        Some(room) if room <= RESERVE => Some(End::NoRoom),
        _ if length >= LONGEST => Some(End::TimeUp),
        _ => None,
    }
}

/// For how many minutes the disk has room. It learns from what the recording took so far.
pub fn minutes_left(room: u64, written: u64, length: Duration) -> u32 {
    let a_minute = match length >= ENOUGH_TO_MEASURE {
        true => (written as f64 * 60.0 / length.as_secs_f64()) as u64,
        false => USUAL_A_MINUTE,
    };
    let minutes = room.saturating_sub(RESERVE) / a_minute.max(LEAST_A_MINUTE);
    u32::try_from(minutes).unwrap_or(u32::MAX)
}

/// Which warnings the person has got. The sign shows one as long as it is true, and it is said aloud only once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Warned {
    time: bool,
    room: bool,
    /// In this pause.
    pause: bool,
}

impl Warned {
    /// A warning that the person does not know yet. Ask with every new state.
    pub fn next(&mut self, state: &State) -> Option<Warning> {
        self.pause &= state.phase == Phase::Paused;
        let warning = state.warning()?;
        let was_told = match warning {
            Warning::Time(_) => &mut self.time,
            Warning::Pause(_) => &mut self.pause,
            // Until then the room is a guess, and a wrong one would only worry people.
            Warning::Room(_) if state.length < Millis::from(ENOUGH_TO_MEASURE) => return None,
            Warning::Room(_) => &mut self.room,
        };
        (!std::mem::replace(was_told, true)).then_some(warning)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::{Kind, Phase, With};

    const MINUTE: Duration = Duration::from_secs(60);

    #[test]
    fn it_ends_after_an_hour_or_when_the_disk_is_almost_full() {
        assert_eq!(has_to_end(MINUTE, Some(RESERVE * 9)), None);
        assert_eq!(has_to_end(MINUTE, None), None);
        assert_eq!(has_to_end(LONGEST, Some(RESERVE * 9)), Some(End::TimeUp));
        assert_eq!(has_to_end(LONGEST, None), Some(End::TimeUp));
        assert_eq!(has_to_end(MINUTE, Some(RESERVE)), Some(End::NoRoom));
        assert_eq!(has_to_end(MINUTE, Some(0)), Some(End::NoRoom));
    }

    #[test]
    fn the_room_is_told_in_minutes() {
        // 2 GB besides what stays free, and 200 MB a minute so far
        let room = RESERVE + 2_000_000_000;
        assert_eq!(minutes_left(room, 400_000_000, MINUTE * 2), 10);
        assert_eq!(minutes_left(room, 0, Duration::ZERO), 20);
        // A screen on which nothing happened yet does not promise days.
        assert_eq!(minutes_left(room, 10, MINUTE), 400);
        assert_eq!(minutes_left(RESERVE - 1, 1, MINUTE), 0);
    }

    #[test]
    fn each_warning_is_told_once() {
        let mut state = State {
            phase: Phase::Records,
            ..State::new(Kind::Window, With::default(), 3)
        };
        let mut warned = Warned::default();
        for (seconds, room, told) in [
            (1, Some(4), None),
            (9, Some(4), None),
            (10, Some(500), None),
            (11, Some(9), Some(Warning::Room(9))),
            (12, Some(10), None),
            (13, Some(8), None),
            (49 * 60, Some(500), None),
            (50 * 60, Some(500), Some(Warning::Time(10))),
            (51 * 60, Some(500), None),
            (52 * 60, Some(2), None),
        ] {
            (state.length, state.minutes_left) = (Millis::of_seconds(seconds), room);
            assert_eq!(warned.next(&state), told, "{seconds}");
        }
        state.phase = Phase::Ends;
        assert_eq!(Warned::default().next(&state), None);
    }

    /// And that says nothing about the end of the next pause or of the hour.
    #[test]
    fn the_end_of_a_pause_is_told_once_in_each() {
        let mut state = State::new(Kind::Window, With::default(), 3);
        let mut warned = Warned::default();
        for (phase, paused, told) in [
            (Phase::Paused, 49, None),
            (Phase::Paused, 50, Some(Warning::Pause(10))),
            (Phase::Paused, 51, None),
            (Phase::Records, 0, None),
            (Phase::Paused, 1, None),
            (Phase::Paused, 52, Some(Warning::Pause(8))),
        ] {
            (state.phase, state.paused) = (phase, Millis::of_seconds(paused * 60));
            assert_eq!(warned.next(&state), told, "{paused}");
        }
    }
}
