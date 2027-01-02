//! Starts an app, presses keys like a person, and reads what the app reports.
//!
//! Keys go to whatever window has the focus. Callers check first that it is the one they started.

use crate::runner::Heard;
use crate::usage::ticks_to_duration;
use mach2::mach_time::mach_absolute_time;
use objc2_core_foundation::{CFDictionary, CFNumber, CFRetained, CFString};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGWindowListCopyWindowInfo, CGWindowListOption, kCGNullWindowID, kCGWindowAlpha,
    kCGWindowOwnerPID,
};
use serde::Deserialize;
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

const KEY_RETURN: u16 = 36;
const KEY_SPACE: u16 = 49;
const KEY_ESCAPE: u16 = 53;
const KEY_OPTION: u16 = 58;

/// One line that an app reports, such as `{"event":"ready","ticks":123}`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Event {
    #[serde(rename = "event")]
    pub name: String,
    /// When it happened, on the clock of [`now`].
    pub ticks: u64,
    /// How many characters. Never which ones.
    pub chars: Option<usize>,
    /// Of the app, when it says that it has started.
    pub version: Option<String>,
    /// Then as well: whether it asks before it sends, deletes or pays.
    pub asks: Option<bool>,
}

/// A running app. It is stopped when this value is dropped.
pub struct App {
    child: Child,
    /// Everything it reports, with the time when it arrived here.
    lines: Receiver<(Instant, String)>,
}

impl App {
    pub fn start(program: &Path, args: &[&str]) -> io::Result<App> {
        App::start_with(program, args, Stdio::null())
    }

    /// An app that also reads what [`App::tell`] says.
    pub fn start_with_answers(program: &Path, args: &[&str]) -> io::Result<App> {
        App::start_with(program, args, Stdio::piped())
    }

    fn start_with(program: &Path, args: &[&str], input: Stdio) -> io::Result<App> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(input)
            .stdout(Stdio::piped())
            .spawn()?;
        let output = child.stdout.take().expect("the output is piped");
        let (send, lines) = channel();
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                // Libraries write other things in between.
                if line.starts_with('{') && send.send((Instant::now(), line)).is_err() {
                    break;
                }
            }
        });
        Ok(App { child, lines })
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Waits for the next event with this name and skips all others before it.
    pub fn wait_for(&mut self, event: &str, limit: Duration) -> Option<Event> {
        self.wait_for_one(&[event], limit)
    }

    /// Waits for whichever of them comes first.
    pub fn wait_for_one(&mut self, events: &[&str], limit: Duration) -> Option<Event> {
        let end = Instant::now() + limit;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let (_, line) = self.lines.recv_timeout(left).ok()?;
            if let Ok(next) = serde_json::from_str::<Event>(&line)
                && events.contains(&next.name.as_str())
            {
                return Some(next);
            }
        }
    }

    /// Waits for the next report, whatever it is.
    pub fn hear(&mut self, limit: Duration) -> Heard {
        match self.lines.recv_timeout(limit) {
            Ok((at, line)) => Heard::Line(at, line),
            Err(RecvTimeoutError::Timeout) => Heard::Nothing,
            Err(RecvTimeoutError::Disconnected) => Heard::Ended,
        }
    }

    /// Sends one line. An app that has ended or does not listen misses it.
    pub fn tell(&mut self, line: &str) {
        if let Some(input) = &mut self.child.stdin {
            let _ = writeln!(input, "{line}");
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        // Both fail only if it has already ended.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The time now, on a clock that all processes share.
pub fn now() -> u64 {
    // SAFETY: only reads a clock.
    unsafe { mach_absolute_time() }
}

/// The time from `start` to `end`, or zero if `end` came first.
pub fn between(start: u64, end: u64) -> Duration {
    ticks_to_duration(end.saturating_sub(start))
}

/// Presses Option + Space. Returns the time just before Space went down.
pub fn press_shortcut() -> u64 {
    post(KEY_OPTION, true, CGEventFlags::MaskAlternate, None);
    let start = now();
    press(KEY_SPACE, CGEventFlags::MaskAlternate);
    post(KEY_OPTION, false, CGEventFlags::empty(), None);
    start
}

pub fn press_escape() {
    press(KEY_ESCAPE, CGEventFlags::empty());
}

pub fn press_return() {
    press(KEY_RETURN, CGEventFlags::empty());
}

pub fn type_text(text: &str) {
    for character in text.chars() {
        post(0, true, CGEventFlags::empty(), Some(character));
        post(0, false, CGEventFlags::empty(), Some(character));
    }
}

/// The app that the system shows as active.
pub fn front_app_pid() -> Option<u32> {
    // The usual call only updates while an event loop runs, which a test does not have.
    let ask = |args: &[&str]| {
        let output = Command::new("/usr/bin/lsappinfo")
            .args(args)
            .output()
            .ok()?;
        String::from_utf8(output.stdout).ok()
    };
    let front = ask(&["front"])?;
    let answer = ask(&["info", "-only", "pid", front.trim()])?;
    answer.trim().rsplit('=').next()?.parse().ok()
}

/// Whether this process has a window that a person can see now, in the space that is showing.
pub fn is_on_screen(pid: u32) -> bool {
    let Some(windows) =
        CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, kCGNullWindowID)
    else {
        return false;
    };
    // SAFETY: documented as a list of dictionaries with text as keys. The two values read here are numbers.
    let windows = unsafe { windows.cast_unchecked::<CFDictionary<CFString, CFNumber>>() };
    // SAFETY: constants of the system.
    let (owner, alpha) = unsafe { (kCGWindowOwnerPID, kCGWindowAlpha) };
    let number = |window: &CFRetained<CFDictionary<CFString, CFNumber>>, key: &CFString| {
        window.get(key).and_then(|value| value.as_f64())
    };
    windows.iter().any(|window| {
        number(&window, owner) == Some(f64::from(pid))
            && number(&window, alpha).is_some_and(|alpha| alpha > 0.0)
    })
}

fn press(key: u16, flags: CGEventFlags) {
    post(key, true, flags, None);
    post(key, false, flags, None);
}

fn post(key: u16, down: bool, flags: CGEventFlags, character: Option<char>) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let event = CGEvent::new_keyboard_event(source.as_deref(), key, down);
    if let Some(character) = character {
        let mut buffer = [0u16; 2];
        let units = character.encode_utf16(&mut buffer);
        // SAFETY: the pointer and the length describe the same buffer.
        unsafe {
            CGEvent::keyboard_set_unicode_string(
                event.as_deref(),
                units.len() as _,
                units.as_ptr(),
            );
        }
    }
    CGEvent::set_flags(event.as_deref(), flags);
    CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::time::{Duration, Instant};

    const SHELL: &str = "/bin/sh";

    fn shell(script: &str) -> App {
        App::start(Path::new(SHELL), &["-c", script]).unwrap()
    }

    #[test]
    fn an_event_line_is_read() {
        let mut app = shell(r#"echo '{"event":"submitted","ticks":42,"chars":5}'; sleep 5"#);
        let event = app.wait_for("submitted", Duration::from_secs(2)).unwrap();
        assert_eq!(event.name, "submitted");
        assert_eq!(event.ticks, 42);
        assert_eq!(event.chars, Some(5));
    }

    #[test]
    fn other_output_and_other_events_are_skipped() {
        let mut app =
            shell(r#"echo hello; echo '{"event":"a","ticks":1}'; echo '{"event":"b","ticks":2}'"#);
        let event = app.wait_for("b", Duration::from_secs(2)).unwrap();
        assert_eq!((event.ticks, event.chars), (2, None));
    }

    #[test]
    fn waiting_ends_at_the_limit() {
        let mut app = shell("sleep 5");
        let start = Instant::now();
        assert!(app.wait_for("ready", Duration::from_millis(100)).is_none());
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn a_question_gets_its_answer() {
        let script = r#"echo '{"event":"question","number":3}'; read -r line; echo "$line""#;
        let mut app = App::start_with_answers(Path::new(SHELL), &["-c", script]).unwrap();
        let limit = Duration::from_secs(5);
        assert!(matches!(app.hear(limit), Heard::Line(_, line) if line.contains("question")));
        app.tell(r#"{"answer":3,"yes":true}"#);
        assert!(matches!(app.hear(limit), Heard::Line(_, line) if line.contains(r#""answer":3"#)));
        // A program that another test starts at the same moment can hold this line until it ends, which takes up to five seconds.
        assert_eq!(app.hear(limit * 6), Heard::Ended);
        app.tell("nobody is there any more");
    }

    #[test]
    fn a_broken_report_is_heard_and_other_output_is_not() {
        let mut app = shell(r#"echo hello; echo '{"event":'; sleep 5"#);
        let heard = app.hear(Duration::from_secs(5));
        assert!(matches!(heard, Heard::Line(_, line) if line == r#"{"event":"#));
        assert_eq!(app.hear(Duration::from_millis(20)), Heard::Nothing);
    }

    #[test]
    fn a_dropped_app_is_stopped() {
        let app = App::start(Path::new("/bin/sleep"), &["30"]).unwrap();
        let pid = app.pid();
        assert!(crate::usage(pid).is_ok());
        drop(app);
        assert!(crate::usage(pid).is_err());
    }

    #[test]
    fn the_front_app_is_a_running_process() {
        // Without a desktop, as on some build machines, there is no front app.
        if let Some(pid) = front_app_pid() {
            assert!(crate::usage(pid).is_ok(), "no process {pid}");
        }
    }

    #[test]
    fn a_process_without_windows_shows_none() {
        let app = shell("sleep 5");
        assert!(!is_on_screen(app.pid()));
    }

    #[test]
    fn the_clock_runs_in_real_time() {
        let start = now();
        std::thread::sleep(Duration::from_millis(50));
        let passed = between(start, now());
        assert!(
            (50..200).contains(&passed.as_millis()),
            "{passed:?} instead of 50 ms"
        );
        assert_eq!(between(100, 50), Duration::ZERO);
    }
}
