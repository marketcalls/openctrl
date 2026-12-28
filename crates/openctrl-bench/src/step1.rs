//! The numbers for step 1: what the window costs while hidden, and how fast it opens.

use crate::drive::{App, between, front_app_pid, press_shortcut};
use crate::{Idle, measure_idle, percentile, usage};
use std::fmt;
use std::io::{Error, Result};
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(5);

pub const HEADER: &str = "\
| Way | Memory, hidden | Processor, hidden | Memory, open | Opening after the rest | Half within | 95 of 100 within | Slowest |
|---|---|---|---|---|---|---|---|";

/// One row of the report. Memory is the highest value seen, never an average.
pub struct Run {
    way: String,
    idle: Idle,
    open_mb: f64,
    after_rest: Duration,
    openings: Vec<Duration>,
}

impl fmt::Display for Run {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let within = |percent| percentile(&self.openings, percent).as_millis();
        write!(
            f,
            "| {} | {:.1} MB | {:.3}% | {:.1} MB | {} ms | {} ms | {} ms | {} ms |",
            self.way,
            self.idle.max_footprint_mb,
            self.idle.cpu_percent,
            self.open_mb,
            self.after_rest.as_millis(),
            within(50.0),
            within(95.0),
            within(100.0),
        )
    }
}

/// Opens and closes the window 20 times, lets it rest hidden for 30 seconds, measures it for as long as `sample`, and then times
/// one opening after that rest and 50 more.
pub fn measure(openctrl: &Path, test_app: &Path, way: &str, sample: Duration) -> Result<Run> {
    let mut openctrl = App::start(openctrl, &["--events", "--hide-by", way])?;
    said(&mut openctrl, "started")?;
    let mut test_app = App::start(test_app, &[])?;
    said(&mut test_app, "focused")?;
    sleep(Duration::from_secs(1));

    let pid = openctrl.pid();
    let mut open_mb: f64 = 0.0;
    let mut open_and_close = || -> Result<Duration> {
        let pressed = press(&test_app)?;
        let ready = said(&mut openctrl, "ready")?;
        let bytes = usage(openctrl.pid())?.footprint_bytes;
        open_mb = open_mb.max(bytes as f64 / f64::from(1 << 20));
        press(&test_app)?;
        said(&mut openctrl, "hidden")?;
        sleep(Duration::from_millis(200));
        Ok(between(pressed, ready))
    };
    for _ in 0..20 {
        open_and_close()?;
    }
    let idle = measure_idle(pid, Duration::from_secs(30), sample)?;
    let after_rest = open_and_close()?;
    let openings = (0..50).map(|_| open_and_close()).collect::<Result<_>>()?;
    Ok(Run {
        way: way.into(),
        idle,
        open_mb,
        after_rest,
        openings,
    })
}

/// Presses the shortcut, but only while the test app is in front, and returns when that was.
fn press(test_app: &App) -> Result<u64> {
    if front_app_pid() != Some(test_app.pid()) {
        return Err(Error::other(
            "another app came to the front, please try again",
        ));
    }
    Ok(press_shortcut())
}

/// Waits for this event and returns when it happened.
fn said(app: &mut App, event: &str) -> Result<u64> {
    let event_seen = app.wait_for(event, PATIENCE);
    event_seen
        .map(|event| event.ticks)
        .ok_or_else(|| Error::other(format!("no `{event}` within {PATIENCE:?}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_is_one_row_with_the_worst_numbers_visible() {
        let run = Run {
            way: "keep".into(),
            idle: Idle {
                max_footprint_mb: 23.24,
                cpu_percent: 0.0042,
            },
            open_mb: 73.05,
            after_rest: Duration::from_micros(31_400),
            openings: (1..=50).map(Duration::from_millis).collect(),
        };
        assert_eq!(
            run.to_string(),
            "| keep | 23.2 MB | 0.004% | 73.0 MB | 31 ms | 25 ms | 48 ms | 50 ms |"
        );
        let columns = |line: &str| line.matches('|').count();
        assert!(
            HEADER
                .lines()
                .all(|line| columns(line) == columns(&run.to_string()))
        );
    }
}
