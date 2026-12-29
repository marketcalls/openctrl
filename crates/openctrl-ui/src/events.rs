//! What tests can see from outside.

use std::io::Write;

/// Reports one JSON line per event, or nothing at all.
#[derive(Clone, Copy)]
pub struct Events {
    enabled: bool,
}

impl Events {
    pub fn new(enabled: bool) -> Events {
        Events { enabled }
    }

    /// With the version and whether it asks before risky steps, so that every report can say what was measured.
    pub fn started(self, asks: bool) {
        self.send_more("started", &about(asks));
    }

    pub fn send(self, event: &str) {
        self.send_more(event, "");
    }

    pub fn send_chars(self, event: &str, chars: usize) {
        self.send_more(event, &format!(r#""chars":{chars}"#));
    }

    /// `more` is the rest of a JSON object, such as `"number":3`. Never what was typed, shown or said.
    pub fn send_more(self, event: &str, more: &str) {
        if !self.enabled {
            return;
        }
        let ticks = ticks();
        let mut out = std::io::stdout().lock();
        // Nobody listening is no reason to stop.
        let _ = writeln!(out, "{}", line(event, ticks, more));
        let _ = out.flush();
    }
}

/// The clock that every program on this computer shares.
#[cfg(target_os = "macos")]
fn ticks() -> u64 {
    // SAFETY: only reads a clock.
    unsafe { mach2::mach_time::mach_absolute_time() }
}

/// The clock that every program on this computer shares.
#[cfg(target_os = "windows")]
fn ticks() -> u64 {
    let mut ticks = 0;
    // SAFETY: writes into `ticks` only. It has not failed on any supported Windows.
    let _ = unsafe { windows::Win32::System::Performance::QueryPerformanceCounter(&mut ticks) };
    ticks as u64
}

fn about(asks: bool) -> String {
    let version = env!("CARGO_PKG_VERSION");
    format!(r#""version":"{version}","asks":{asks}"#)
}

fn line(event: &str, ticks: u64, more: &str) -> String {
    let comma = if more.is_empty() { "" } else { "," };
    format!(r#"{{"event":"{event}","ticks":{ticks}{comma}{more}}}"#)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_is_one_json_line() {
        assert_eq!(line("ready", 42, ""), r#"{"event":"ready","ticks":42}"#);
        assert_eq!(
            line("submitted", 42, r#""chars":5"#),
            r#"{"event":"submitted","ticks":42,"chars":5}"#
        );
        let started = line("started", 42, &about(false));
        assert!(started.ends_with(r#"","asks":false}"#), "{started}");
        assert!(started.starts_with(r#"{"event":"started","ticks":42,"version":""#));
    }
}
