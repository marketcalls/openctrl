//! Prints with the program for it that every Mac has. It opens no window and asks nothing. The picture goes to it directly, so there
//! is no file with it in between.

use crate::keep::unless_stopped;
use openctrl_core::screen::{Signal, Trouble};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const PROGRAM: &str = "/usr/bin/lp";
/// The program only hands the picture over, so it is soon done, also if the printer is slow.
const LIMIT: Duration = Duration::from_secs(20);
const BETWEEN: Duration = Duration::from_millis(20);

/// On the printer that the person uses otherwise. `size` is that of the picture.
pub fn print(png: &[u8], size: (u32, u32), title: &str, signal: &Signal) -> Result<(), Trouble> {
    hand_over(Path::new(PROGRAM), png, size, title, signal, LIMIT)
}

fn hand_over(
    program: &Path,
    png: &[u8],
    (width, height): (u32, u32),
    title: &str,
    signal: &Signal,
    limit: Duration,
) -> Result<(), Trouble> {
    /// As the program calls a sheet that lies on its side.
    const ON_ITS_SIDE: &str = "orientation-requested=4";
    let mut command = Command::new(program);
    command.args(["-s", "-t", title, "-o", "fit-to-page"]);
    if width > height {
        command.args(["-o", ON_ITS_SIDE]);
    }
    // The picture comes through this, and what it says is always in English.
    command.arg("-").env("LC_ALL", "C");
    command.stdin(Stdio::piped()).stdout(Stdio::null());
    unless_stopped(signal)?;
    let mut child = command
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| failed())?;
    let given = child.stdin.take().map(|mut to| {
        let png = png.to_vec();
        // It can end before it has read everything, and that is seen below.
        thread::spawn(move || to.write_all(&png))
    });
    let ended = wait(&mut child, signal, limit);
    if !matches!(ended, Ok(Some(_))) {
        let _ = child.kill();
        let _ = child.wait();
    }
    let has_all = given.is_some_and(|it| matches!(it.join(), Ok(Ok(()))));
    // Without an end, nobody knows whether the printer has it already.
    let status = ended?.ok_or(Trouble::Unclear)?;
    let mut said = String::new();
    if let Some(mut from) = child.stderr.take() {
        let _ = from.read_to_string(&mut said);
    }
    match status.success() && has_all {
        true => Ok(()),
        false => Err(in_words(&said)),
    }
}

/// Nothing if the time is up.
fn wait(
    child: &mut Child,
    signal: &Signal,
    limit: Duration,
) -> Result<Option<ExitStatus>, Trouble> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|_| Trouble::Unclear)? {
            return Ok(Some(status));
        }
        unless_stopped(signal)?;
        if start.elapsed() > limit {
            return Ok(None);
        }
        thread::sleep(BETWEEN);
    }
}

fn failed() -> Trouble {
    Trouble::Failed(
        "The picture was not printed.\nSay “print it” to try again, or “save it”.".into(),
    )
}

/// What the program says is for people who know it. And it can hold the name of the printer.
fn in_words(said: &str) -> Trouble {
    let said = said.to_lowercase();
    let has = |words: &str| said.contains(words);
    Trouble::Failed(if has("no default destination") || has("does not exist") {
        "This Mac has no printer yet.\nAdd one in the system settings under “Printers & Scanners”, and say “print it” again.".into()
    } else if has("not accepting") {
        "The printer takes nothing right now.\nLook whether it is on, and say “print it” again."
            .into()
    } else {
        return failed();
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    /// A program that only pretends. Nothing is ever printed in a test.
    struct Fake(PathBuf);

    impl Fake {
        fn new(name: &str, does: &str) -> Fake {
            let name = format!("openctrl-test-{}-print-{name}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            let program = folder.join("lp");
            let text = format!("#!/bin/sh\ncd \"$(dirname \"$0\")\" || exit 9\n{does}\n");
            fs::write(&program, text).unwrap();
            fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
            Fake(folder)
        }

        fn print(&self, png: &[u8], size: (u32, u32), signal: &Signal) -> Result<(), Trouble> {
            self.print_within(png, size, signal, Duration::from_secs(60))
        }

        fn print_within(
            &self,
            png: &[u8],
            size: (u32, u32),
            signal: &Signal,
            limit: Duration,
        ) -> Result<(), Trouble> {
            let _alone = crate::link::no_program_starts();
            hand_over(
                &self.0.join("lp"),
                png,
                size,
                "-o My picture",
                signal,
                limit,
            )
        }

        fn read(&self, name: &str) -> Vec<u8> {
            fs::read(self.0.join(name)).unwrap()
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const KEEPS: &str = "printf '%s\\n' \"$@\" > told\ncat > given";

    #[test]
    fn the_whole_picture_gets_there() {
        let fake = Fake::new("whole", KEEPS);
        let png: Vec<u8> = (0..1_000_000_u32).map(|it| (it % 251) as u8).collect();
        fake.print(&png, (800, 600), &Signal::default()).unwrap();
        assert_eq!(fake.read("given"), png);
        let told = String::from_utf8(fake.read("told")).unwrap();
        let wide = "-s\n-t\n-o My picture\n-o\nfit-to-page\n-o\norientation-requested=4\n-\n";
        assert_eq!(told, wide);
        fake.print(b"x", (600, 800), &Signal::default()).unwrap();
        let told = String::from_utf8(fake.read("told")).unwrap();
        assert!(!told.contains("orientation"), "{told}");
    }

    #[test]
    fn every_trouble_is_told_in_words() {
        for (said, words) in [
            (
                "lp: Error - no default destination available.",
                "no printer yet",
            ),
            (
                "lp: Destination \"secret\" is not accepting jobs.",
                "takes nothing",
            ),
            ("lp: something else about secret", "not printed"),
        ] {
            let fake = Fake::new(
                "trouble",
                &format!("cat > /dev/null\necho '{said}' >&2\nexit 1"),
            );
            let done = fake.print(b"x", (1, 1), &Signal::default());
            let Err(Trouble::Failed(text)) = done else {
                panic!("{done:?}");
            };
            assert!(text.contains(words), "{text}");
            assert!(
                !text.contains("secret") && text.contains("“print it”"),
                "{text}"
            );
        }
        let nothing = hand_over(
            Path::new("/nothing/here"),
            b"x",
            (1, 1),
            "",
            &Signal::default(),
            LIMIT,
        );
        assert_eq!(nothing, Err(failed()));
    }

    #[test]
    fn a_stop_comes_before_anything_is_handed_over() {
        let fake = Fake::new("stop", KEEPS);
        let signal = Signal::default();
        signal.stop();
        assert_eq!(fake.print(b"x", (1, 1), &signal), Err(Trouble::Stopped));
        assert!(!fake.0.join("told").exists());
    }

    /// The printer may have it, so nobody may simply do it again.
    #[test]
    fn a_program_that_never_ends_is_ended_and_counts_as_unclear() {
        let fake = Fake::new("hangs", "exec sleep 600");
        let short = Duration::from_millis(50);
        let png = vec![7; 1_000_000];
        let done = fake.print_within(&png, (1, 1), &Signal::default(), short);
        assert_eq!(done, Err(Trouble::Unclear));
    }
}
