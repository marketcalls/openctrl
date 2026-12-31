//! The old version starts the new one and stays until that one runs. If it does not, the old one takes its place again.

use crate::{Installed, Previous, Trouble};
use std::ffi::OsStr;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, io, process, thread};

/// The option with which the old version starts the new one. The folder for its signs follows.
pub const UPDATED: &str = "--updated";
/// Long enough for a slow computer that checks a new program first.
const LIMIT: Duration = Duration::from_secs(40);
const LOOK_AGAIN: Duration = Duration::from_millis(50);
/// Holds the number of the new process.
const BEGUN: &str = "begun";
const RUNS: &str = "runs";

/// How the new version tells the old one how far it is.
#[derive(Debug)]
pub struct Signs(PathBuf);

impl Signs {
    /// The new version calls this first, so that the old one can end it if it hangs.
    pub fn begin(folder: &Path) -> io::Result<Signs> {
        let mut sign = File::create_new(folder.join(BEGUN))?;
        write!(sign, "{}", process::id())?;
        Ok(Signs(folder.into()))
    }

    /// And this when a person could use it.
    pub fn ready(self) -> io::Result<()> {
        File::create_new(self.0.join(RUNS)).map(drop)
    }
}

/// Starts the new version and waits until it runs. Afterwards this process can end: after an error, the old version is back in
/// its place, and has to be started from there. `more` are options that only the app itself understands.
pub fn hand_over(
    installed: &Installed,
    previous: Previous,
    more: &[&OsStr],
) -> Result<(), Trouble> {
    let start = |signs: &Path| next(installed.place(), signs, more).spawn();
    hand_over_with(previous, start, LIMIT)
}

fn next(place: &Path, signs: &Path, more: &[&OsStr]) -> Command {
    let options = [&[UPDATED.as_ref(), signs.as_os_str()], more].concat();
    command(place, &options, true)
}

fn hand_over_with(
    previous: Previous,
    start: impl FnOnce(&Path) -> io::Result<Child>,
    limit: Duration,
) -> Result<(), Trouble> {
    let signs = previous.work().to_path_buf();
    let mut runs = false;
    if let Ok(mut new) = start(&signs) {
        let since = Instant::now();
        while !runs && since.elapsed() < limit && matches!(new.try_wait(), Ok(None)) {
            thread::sleep(LOOK_AGAIN);
            runs = signs.join(RUNS).exists();
        }
        if !runs {
            end(&signs);
        }
        // On a Mac this is only the system's own starter, which would wait for the app.
        if !runs || cfg!(target_os = "macos") {
            let _ = new.kill();
            let _ = new.wait();
        }
    }
    if runs {
        previous.forget();
        return Ok(());
    }
    // If even this fails, there is nothing better left to do than to say so.
    let _ = previous.back();
    Err(Trouble::DidNotStart)
}

/// Ends a new version that began and then hangs. Elsewhere it is a child of this process, and that is enough.
#[cfg(unix)]
fn end(signs: &Path) {
    let begun = std::fs::read_to_string(signs.join(BEGUN)).unwrap_or_default();
    if let Some(process) = begun.trim().parse::<i32>().ok().filter(|id| *id > 1) {
        // SAFETY: only sends a signal. The process wrote its own number a moment ago.
        unsafe { libc::kill(process, libc::SIGKILL) };
    }
}

#[cfg(not(unix))]
fn end(_: &Path) {}

/// Starts openctrl from its place, as a person would.
pub fn start(place: &Path, options: &[&OsStr]) -> io::Result<()> {
    let mut started = command(place, options, false).spawn()?;
    // On a Mac this is only the system's own starter. It is done at once, and knows whether that worked.
    if cfg!(target_os = "macos") && !started.wait()?.success() {
        return Err(io::Error::other("the system did not start it"));
    }
    Ok(())
}

/// With `stays`, the process that this starts ends together with openctrl.
fn command(place: &Path, options: &[&OsStr], stays: bool) -> Command {
    let mut command;
    if cfg!(target_os = "macos") {
        // Through the system, because otherwise the new one would be a part of this process in the eyes of the permissions.
        command = Command::new("/usr/bin/open");
        command.arg("-n");
        if stays {
            command.arg("-W");
        }
        command.arg(place).arg("--args");
    } else {
        command = Command::new(
            place
                .join("openctrl")
                .with_extension(env::consts::EXE_EXTENSION),
        );
    }
    command
        .args(options)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

#[cfg(all(test, unix))]
#[allow(clippy::unwrap_used, reason = "a test ends when something is missing")]
mod tests {
    use super::*;
    use crate::place::tests::{computer, new_version, running};
    use std::fs;

    /// A new version that does what the script says. `$0` is the folder for its signs.
    fn after(script: &str, limit: Duration) -> (Result<(), Trouble>, String, Duration) {
        let (_folder, installed) = computer();
        let previous = installed.replace_with(&new_version(b"new")).unwrap();
        let since = Instant::now();
        let start = |signs: &Path| {
            Command::new("/bin/sh")
                .arg("-c")
                .arg(script)
                .arg(signs)
                .spawn()
        };
        let result = hand_over_with(previous, start, limit);
        (result, running(&installed), since.elapsed())
    }

    const LONG: Duration = Duration::from_secs(20);

    #[test]
    fn the_new_version_stays_once_it_runs() {
        let script = r#"echo $$ > "$0/begun"; sleep 0.1; touch "$0/runs"; sleep 5"#;
        let (result, running, took) = after(script, LONG);
        assert_eq!((result, running.as_str()), (Ok(()), "new"));
        assert!(took >= Duration::from_millis(100) && took < Duration::from_secs(4));
    }

    #[test]
    fn a_crash_brings_the_old_version_back_at_once() {
        for script in ["exit 1", r#"echo $$ > "$0/begun"; exit 0"#] {
            let (result, running, took) = after(script, LONG);
            assert_eq!(
                (result, running.as_str()),
                (Err(Trouble::DidNotStart), "old")
            );
            assert!(took < Duration::from_secs(4));
        }
    }

    #[test]
    fn a_new_version_that_hangs_is_ended() {
        let note = tempfile::tempdir().unwrap();
        let alive = note.path().join("alive");
        // Runs on its own, like an app that the system started for somebody else.
        let script = format!(
            r#"sh -c 'echo $$ > "$0/begun"; sleep 1; touch "{}"; sleep 5' "$0" & wait"#,
            alive.display()
        );
        let (result, running, _) = after(&script, Duration::from_millis(400));
        assert_eq!(
            (result, running.as_str()),
            (Err(Trouble::DidNotStart), "old")
        );
        thread::sleep(Duration::from_millis(1200));
        assert!(!alive.exists());
    }

    #[test]
    fn one_that_cannot_even_be_started_changes_nothing() {
        let (_folder, installed) = computer();
        let previous = installed.replace_with(&new_version(b"new")).unwrap();
        let start = |_: &Path| Command::new("/nowhere/openctrl").spawn();
        let result = hand_over_with(previous, start, LONG);
        assert_eq!(result, Err(Trouble::DidNotStart));
        assert_eq!(running(&installed), "old");
    }

    /// Or openctrl would end, and nothing would be there any more.
    #[test]
    fn a_start_that_fails_is_noticed() {
        assert!(super::start(Path::new("/nowhere/openctrl.app"), &[]).is_err());
    }

    #[test]
    fn the_new_version_gets_the_folder_for_its_signs_and_what_the_app_says() {
        let next = next(
            Path::new("/apps/openctrl"),
            Path::new("/signs"),
            &["--more".as_ref()],
        );
        let options: Vec<_> = next.get_args().collect();
        assert!(options.ends_with(&[UPDATED.as_ref(), "/signs".as_ref(), "--more".as_ref()]));
    }

    #[test]
    fn the_signs_are_what_the_old_version_waits_for() {
        let folder = tempfile::tempdir().unwrap();
        let signs = Signs::begin(folder.path()).unwrap();
        let begun = fs::read_to_string(folder.path().join("begun")).unwrap();
        assert_eq!(begun.trim(), process::id().to_string());
        assert!(!folder.path().join("runs").exists());
        signs.ready().unwrap();
        assert!(folder.path().join("runs").exists());
        // Never writes over anything, whatever folder somebody names.
        assert!(Signs::begin(folder.path()).is_err());
    }
}
