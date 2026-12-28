//! The program that recognizes speech is openctrl once more, started with a word of its own.
#![cfg(any(target_os = "macos", target_os = "windows"))]

use std::io;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(10);

/// Otherwise every spoken word would open a second openctrl.
#[test]
fn the_helper_for_speech_is_no_second_app_and_ends_with_the_first() {
    let mut helper = Command::new(env!("CARGO_BIN_EXE_openctrl"))
        .arg(openctrl_speech::HELPER)
        .arg("no such folder")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    sleep(Duration::from_millis(300));
    assert_eq!(helper.try_wait().unwrap(), None, "it waits for the app");
    drop(helper.stdin.take()); // as when the app is gone
    let status = wait(&mut helper).unwrap();
    let mut said = String::new();
    io::Read::read_to_string(&mut helper.stderr.take().unwrap(), &mut said).unwrap();
    assert!(status.success(), "{status}: {said}");
    assert_eq!(said, "");
}

fn wait(helper: &mut Child) -> io::Result<ExitStatus> {
    let end = Instant::now() + PATIENCE;
    while Instant::now() < end {
        if let Some(status) = helper.try_wait()? {
            return Ok(status);
        }
        sleep(Duration::from_millis(20));
    }
    helper.kill()?;
    helper.wait()
}
