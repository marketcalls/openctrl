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

    pub fn send(self, event: &str) {
        self.write(event, None);
    }

    pub fn send_chars(self, event: &str, chars: usize) {
        self.write(event, Some(chars));
    }

    fn write(self, event: &str, chars: Option<usize>) {
        if !self.enabled {
            return;
        }
        let ticks = ticks();
        let mut out = std::io::stdout().lock();
        // Nobody listening is no reason to stop.
        let _ = writeln!(out, "{}", line(event, ticks, chars));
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

fn line(event: &str, ticks: u64, chars: Option<usize>) -> String {
    let chars = chars.map_or(String::new(), |count| format!(r#","chars":{count}"#));
    format!(r#"{{"event":"{event}","ticks":{ticks}{chars}}}"#)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_is_one_json_line() {
        assert_eq!(line("ready", 42, None), r#"{"event":"ready","ticks":42}"#);
        assert_eq!(
            line("submitted", 42, Some(5)),
            r#"{"event":"submitted","ticks":42,"chars":5}"#
        );
    }
}
