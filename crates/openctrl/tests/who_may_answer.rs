//! Whether a program is one that people may get. In a build for the benchmark, a program can say yes for a person.
#![allow(clippy::unwrap_used, reason = "a test ends when something is missing")]
#![cfg(any(target_os = "macos", target_os = "windows"))]

use std::fs;
use std::process::Command;

const PROGRAM: &str = env!("CARGO_BIN_EXE_openctrl");
/// What the code that answers for a person says when it starts. `crates/openctrl/src/benchmark/run.rs` has the same words.
const MARK: &[u8] = b"a program answers its questions";

fn has_the_mark() -> bool {
    let program = fs::read(PROGRAM).unwrap();
    program.windows(MARK.len()).any(|part| part == MARK)
}

/// The second word makes sure that nothing ever starts here, whatever becomes of the first one.
fn refusal() -> String {
    let words = ["--benchmark", "--no-such-word"];
    let end = Command::new(PROGRAM).args(words).output().unwrap();
    assert!(!end.status.success());
    String::from_utf8_lossy(&end.stderr).into_owned()
}

#[cfg(not(feature = "benchmark"))]
#[test]
fn a_build_for_people_has_nothing_that_answers_for_them() {
    let refusal = refusal();
    assert!(refusal.starts_with("Unknown: --benchmark\n"), "{refusal}");
    assert!(!has_the_mark());
}

/// Or the test above would find nothing because it looks for the wrong words.
#[cfg(feature = "benchmark")]
#[test]
fn a_build_for_the_benchmark_can_be_told_from_one_for_people() {
    let refusal = refusal();
    assert!(
        refusal.starts_with("Unknown: --no-such-word\n"),
        "{refusal}"
    );
    assert!(has_the_mark());
}
