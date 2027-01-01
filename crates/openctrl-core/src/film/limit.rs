//! When a recording ends by itself, and when it warns before.

use super::End;
use std::time::Duration;

/// No recording is longer. Somebody who forgot it does not find a full disk the next day.
pub const LONGEST: Duration = Duration::from_secs(60 * 60);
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
