//! The program that recognizes speech is openctrl once more, started with a word of its own.
#![cfg(any(target_os = "macos", target_os = "windows"))]

use std::io::{self, Read};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(10);

/// Otherwise every spoken word would open a second openctrl. That one would run until somebody ends it, and write no answer.
#[test]
fn the_helper_for_speech_is_no_second_app() {
    let mut helper = Command::new(env!("CARGO_BIN_EXE_openctrl"))
        .arg(openctrl_speech::HELPER)
        .arg("no such folder")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Its input stays open, so it ends only because it has no model to work with.
    let status = wait(&mut helper).unwrap();
    let (mut answer, mut said) = (Vec::new(), String::new());
    let (output, errors) = (helper.stdout.take(), helper.stderr.take());
    output.unwrap().read_to_end(&mut answer).unwrap();
    errors.unwrap().read_to_string(&mut said).unwrap();
    assert!(status.success(), "{status}: {said}");
    assert_eq!(said, "");
    assert!(!answer.is_empty(), "it says that it cannot load the model");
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
