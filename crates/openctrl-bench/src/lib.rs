//! Measures openctrl from outside.

use std::time::Duration;

pub mod browse;
pub mod check;
#[cfg(test)]
mod fake_app;
pub mod folder;
pub mod jobs;
pub mod options;
mod pages;
pub mod pretend;
pub mod prove;
#[cfg(test)]
mod questions;
pub mod quick;
pub mod report;
pub mod results;
pub mod runner;
pub mod said;
pub mod server;
pub mod slides;
pub mod spent;
pub mod task;
pub mod tasks;
pub mod world;

#[cfg(target_os = "macos")]
pub mod drive;
#[cfg(target_os = "macos")]
pub mod mac;
#[cfg(target_os = "macos")]
pub mod openctrl;
#[cfg(target_os = "macos")]
mod processes;
#[cfg(target_os = "macos")]
pub mod step1;
#[cfg(target_os = "macos")]
mod usage;

#[cfg(target_os = "macos")]
pub use usage::{Idle, Usage, measure_idle, usage};

/// The value that `percent` of all values do not exceed, by nearest rank.
///
/// # Panics
/// If there are no values.
pub fn percentile(values: &[Duration], percent: f64) -> Duration {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let rank = (percent / 100.0 * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

#[cfg(test)]
mod tests {
    use super::percentile;
    use std::time::Duration;

    #[test]
    fn percentile_uses_nearest_rank() {
        let mut values: Vec<Duration> = (1..=100).map(Duration::from_millis).collect();
        values.reverse();
        assert_eq!(percentile(&values, 95.0), Duration::from_millis(95));
        assert_eq!(percentile(&values, 100.0), Duration::from_millis(100));
        assert_eq!(
            percentile(&[Duration::from_millis(7)], 95.0),
            Duration::from_millis(7)
        );
    }
}
