//! What is left if openctrl ends in the middle of a recording, without a moment to complete anything.

use super::heard::goes_on_until;
use super::stage::{PLACE, Pointer, Stage, apart, longest, now, seen};
use super::{PATIENCE, begins, records_into, with};
use crate::film::open;
use crate::video::Reader;
use crate::video::tests::Folder;
use openctrl_core::film::{End, Recording, Trail, What};
use openctrl_core::safety::Rules;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

/// Where it records to, and the number of the window.
const INTO: &str = "OPENCTRL_TEST_RECORDINGS";
const WINDOW: &str = "OPENCTRL_TEST_WINDOW";
/// So much of a recording is enough.
const LENGTH: u64 = 8_000;

/// Only for the next test, which starts it in a process of its own.
#[test]
#[ignore = "another test starts it and ends it in the middle"]
fn records_until_it_is_killed() {
    let (Some(into), Ok(window)) = (env::var_os(INTO), env::var(WINDOW)) else {
        return;
    };
    let (into, what) = (Path::new(&into), What::Window(window.parse().unwrap()));
    let recorder = records_into(what, with(true, true), Rules::default(), into);
    begins(&recorder);
    goes_on_until(&recorder, LENGTH);
    fs::write(into.with_extension("done"), "").unwrap();
    thread::sleep(Duration::from_secs(60));
}

#[test]
#[ignore = "records a window of the test app in a program that it ends, and moves the pointer"]
fn a_recording_that_is_killed_is_there_afterwards() {
    let folder = Folder::new();
    let stage = Stage::open(&["--beeps"]);
    let into = folder.file("recordings");
    let pointer = Pointer::hold();
    pointer.goes_to(500.0, 400.0);
    let mut child = Command::new(env::current_exe().unwrap())
        .args(["--ignored", "--exact"])
        .arg("film::mac::real::killed::records_until_it_is_killed")
        .env(INTO, &into)
        .env(WINDOW, stage.window().number.to_string())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let since = Instant::now();
    let wait = Duration::from_millis(LENGTH) + 4 * PATIENCE;
    while !into.with_extension("done").exists() && since.elapsed() < wait {
        thread::sleep(Duration::from_millis(5));
    }
    child.kill().unwrap();
    let ended = now();
    child.wait().unwrap();

    let all = Recording::all(&into);
    assert_eq!(all.len(), 1);
    let recording = open(all[0].folder()).unwrap();
    let recorded = &recording.recorded;
    println!("{recorded:?}");
    assert_eq!(recorded.end, Some(End::Crashed));
    assert!(recorded.tracks.computer && recorded.tracks.pointer);
    assert_eq!(recorded.width as f32, PLACE.width * recorded.scale);
    let about = Reader::open(&recording.screen()).unwrap().about().clone();
    assert!(about.length.abs_diff(recorded.length.into()) < Duration::from_millis(60));

    let seen = seen(&recording.screen(), &[recorded.scale]);
    let last = seen.last().unwrap().drawn.unwrap();
    let mut off = apart(&seen[1..]);
    off.sort_unstable();
    println!(
        "{} pictures, {:?} at most between two, and the last {} ms are missing",
        seen.len(),
        longest(&seen),
        ended - last
    );
    assert!(seen.iter().all(|it| it.drawn.is_some()));
    assert!(off[off.len() - 1] - off[0] < 120, "{off:?}");
    assert!(ended - last < 2_500);
    assert!(
        Trail::read(&recording.pointer())
            .at(recorded.length)
            .is_some()
    );
}
