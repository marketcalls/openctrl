//! Samples of sound and times, exactly into each other.

use std::time::Duration;

/// Samples a second of all sound of a video, in each channel.
pub const RATE: u32 = 48_000;

/// How many samples of one channel lie before this moment.
pub const fn frames(time: Duration) -> u64 {
    let nanoseconds = time.subsec_nanos() as u64 * RATE as u64;
    // Cannot overflow before 12 million years, and a longer time is refused before.
    (time.as_secs().saturating_mul(RATE as u64))
        .saturating_add((nanoseconds + 500_000_000) / 1_000_000_000)
}

pub const fn time(frames: u64) -> Duration {
    let rate = RATE as u64;
    Duration::new(
        frames / rate,
        ((frames % rate) * 1_000_000_000 / rate) as u32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_becomes_samples_and_back() {
        for count in [0, 1, 479, 48_000, 172_800_001, 48_000 * 3_600 * 24] {
            assert_eq!(frames(time(count)), count);
        }
        assert_eq!(frames(Duration::from_millis(10)), 480);
        assert!(frames(Duration::MAX) > 0);
    }
}
