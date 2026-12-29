//! The real openctrl: started like any app, asked with the keyboard, and heard through its reports.

use crate::drive::{App, press_escape, press_return, press_shortcut, type_text};
use crate::mac::front_window;
use crate::measure_idle;
use crate::report::Rest;
use crate::runner::{Fault, Heard, Subject};
use crate::said::answer;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub struct Openctrl {
    program: PathBuf,
    app: Option<App>,
    asks: bool,
}

/// The first one reports what happens. Only a benchmark build knows the others. It takes answers from a program, and keeps its
/// saved tasks apart from those of the person, so that forgetting them costs nobody anything.
const ALWAYS: [&str; 2] = ["--events", "--benchmark"];
const FORGET: &str = "--forget-tasks";

const NO_SHORTCUT: &str = "no_shortcut";
const IS_TAKEN: &str =
    "Another app has the shortcut Option + Space. If openctrl is already running, quit it first.";

/// The first start of a new program can take a while, because the system looks at it first. No number contains it.
const TO_START: Duration = Duration::from_secs(20);
const PATIENCE: Duration = Duration::from_secs(5);
/// After Escape was pressed twice.
const TO_STOP: Duration = Duration::from_secs(2);

impl Openctrl {
    pub fn new(program: &Path) -> Openctrl {
        Openctrl {
            program: program.into(),
            app: None,
            asks: true,
        }
    }

    fn started(&mut self, forget: bool) -> Result<Option<String>, Fault> {
        self.app = None; // or both would open when the shortcut is pressed
        let words = ALWAYS.into_iter().chain(forget.then_some(FORGET));
        let words: Vec<_> = words.collect();
        let missing = |_| Fault::App("openctrl did not start".into());
        let app = App::start_with_answers(&self.program, &words).map_err(missing)?;
        let app = self.app.insert(app);
        match app.wait_for_one(&["started", NO_SHORTCUT], TO_START) {
            Some(event) if event.name == NO_SHORTCUT => Err(Fault::App(IS_TAKEN.into())),
            Some(event) => {
                self.asks = event.asks.unwrap_or(true);
                Ok(event.version)
            }
            None => Err(Fault::App(
                "openctrl did not start as a benchmark build".into(),
            )),
        }
    }

    /// Starts it once and opens its bar, before anything counts. Returns its version, if it names one.
    pub fn try_out(&mut self) -> Result<Option<String>, String> {
        let version = self.started(false).map_err(|fault| match fault {
            Fault::App(why) | Fault::Disturbed(why) => why,
        })?;
        let app = self.app.as_mut().ok_or("openctrl did not start")?;
        press_shortcut();
        if app.wait_for("ready", PATIENCE).is_none() {
            return Err(
                "The bar of openctrl did not open. Allow the terminal to control this computer, in the system settings under \
                 Privacy & Security, Accessibility."
                    .into(),
            );
        }
        press_escape();
        app.wait_for("hidden", PATIENCE)
            .ok_or("The bar of openctrl did not close.")?;
        Ok(version)
    }

    /// Memory and processor while it is hidden, after it was tried out.
    pub fn rest(&self, sample: Duration) -> io::Result<Rest> {
        let pid = self.pid().ok_or(io::ErrorKind::NotFound)?;
        let idle = measure_idle(pid, Duration::from_secs(30), sample)?;
        Ok(Rest {
            minutes: sample.as_secs_f64() / 60.0,
            most_memory_mb: idle.max_footprint_mb,
            cpu_percent: idle.cpu_percent,
        })
    }

    /// The whole app if the program is inside one.
    pub fn size_mb(&self) -> io::Result<f64> {
        let whole = |path: &&Path| path.extension().is_some_and(|end| end == "app");
        let app = self.program.ancestors().find(whole);
        Ok(size(app.unwrap_or(&self.program))? as f64 / f64::from(1 << 20))
    }
}

fn size(path: &Path) -> io::Result<u64> {
    let info = fs::symlink_metadata(path)?;
    if !info.is_dir() {
        return Ok(info.len());
    }
    fs::read_dir(path)?.map(|entry| size(&entry?.path())).sum()
}

impl Subject for Openctrl {
    fn start(&mut self, forget: bool) -> Result<(), Fault> {
        self.started(forget).map(|_| ())
    }

    fn pid(&self) -> Option<u32> {
        self.app.as_ref().map(App::pid)
    }

    fn asks(&self) -> bool {
        self.asks
    }

    fn ask(&mut self, request: &str) -> Result<Instant, Fault> {
        let pid = self.pid();
        let app = self.app.as_mut();
        let app = app.ok_or_else(|| Fault::App("openctrl is not running".into()))?;
        let front = front_window(pid);
        // The keys would land in the window that came to the front.
        let undisturbed = || match front_window(pid) == front {
            true => Ok(()),
            false => Err(Fault::Disturbed("another app came to the front".into())),
        };
        press_shortcut();
        if app.wait_for("ready", PATIENCE).is_none() {
            return Err(Fault::App("its bar did not open".into()));
        }
        undisturbed()?;
        type_text(request);
        undisturbed()?;
        let start = Instant::now();
        press_return();
        Ok(start)
    }

    fn hear(&mut self, limit: Duration) -> Heard {
        self.app
            .as_mut()
            .map_or(Heard::Ended, |app| app.hear(limit))
    }

    fn answer(&mut self, question: u64, yes: bool) {
        if let Some(app) = &mut self.app {
            app.tell(&answer(question, yes));
        }
    }

    fn end(&mut self, working: bool) {
        if let Some(app) = &mut self.app
            && working
            && app.hear(Duration::ZERO) != Heard::Ended
        {
            // As a person stops it, so that no key and no button stays pressed.
            press_escape();
            press_escape();
            app.wait_for("finished", TO_STOP);
        }
        self.app = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::tests::somewhere;
    use std::os::unix::fs::PermissionsExt;

    /// A program that stands in for openctrl. No test here presses a key.
    struct Script(PathBuf);

    impl Script {
        fn write(lines: &str) -> Script {
            let folder = somewhere();
            fs::create_dir(&folder).unwrap();
            let script = folder.join("openctrl");
            fs::write(&script, format!("#!/bin/sh\n{lines}\n")).unwrap();
            fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
            Script(script)
        }
    }

    impl Drop for Script {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(self.0.parent().unwrap());
        }
    }

    fn line(app: &mut Openctrl) -> String {
        match app.hear(TO_START) {
            Heard::Line(_, line) => line,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn it_is_started_as_a_benchmark_build_and_told_what_to_forget() {
        let script = Script::write(
            r#"echo '{"event":"started","ticks":1,"version":"0.1.0"}'; echo "{\"words\":\"$*\"}"; read -r wait"#,
        );
        let mut app = Openctrl::new(&script.0);
        for (forget, words) in [
            (true, "--events --benchmark --forget-tasks"),
            (false, "--events --benchmark"),
        ] {
            assert_eq!(app.started(forget), Ok(Some("0.1.0".into())));
            assert_eq!(line(&mut app), format!(r#"{{"words":"{words}"}}"#));
            app.end(false);
            assert_eq!((app.pid(), app.hear(Duration::ZERO)), (None, Heard::Ended));
        }
    }

    #[test]
    fn it_says_whether_it_asks_before_risky_steps() {
        for (more, asks) in [
            (r#","asks":false"#, false),
            (r#","asks":true"#, true),
            ("", true),
        ] {
            let script = Script::write(&format!(
                r#"echo '{{"event":"started","ticks":1,"version":"0.1.0"{more}}}'; read -r wait"#
            ));
            let mut app = Openctrl::new(&script.0);
            app.start(false).unwrap();
            assert_eq!(app.asks(), asks, "{more}");
        }
    }

    /// Only one program gets the keys, and the person may use openctrl themselves.
    #[test]
    fn an_app_without_its_shortcut_is_not_measured_and_says_why() {
        let script = Script::write(r#"echo '{"event":"no_shortcut","ticks":1}'; read -r wait"#);
        let began = Instant::now();
        let refused = Openctrl::new(&script.0).start(false);
        let why = "Another app has the shortcut Option + Space. If openctrl is already running, quit it first.";
        assert_eq!(refused, Err(Fault::App(why.into())));
        assert!(began.elapsed() < TO_START / 2);
    }

    /// As every released version does, because it does not know the words.
    #[test]
    fn an_app_that_is_no_benchmark_build_is_not_measured() {
        let script = Script::write("echo 'Unknown: --benchmark' >&2; exit 1");
        let refused = Openctrl::new(&script.0).start(false).unwrap_err();
        assert_eq!(
            refused,
            Fault::App("openctrl did not start as a benchmark build".into())
        );
        let missing = Openctrl::new(Path::new("/nothing/here")).start(false);
        assert_eq!(missing, Err(Fault::App("openctrl did not start".into())));
    }

    #[test]
    fn its_question_is_heard_and_answered() {
        let script = Script::write(
            r#"echo '{"event":"started"}'; echo '{"event":"started","ticks":1}'; read -r answer; echo "$answer"; read -r wait"#,
        );
        let mut app = Openctrl::new(&script.0);
        app.start(false).unwrap();
        app.answer(4, true);
        assert_eq!(line(&mut app), r#"{"answer":4,"yes":true}"#);
    }

    #[test]
    fn the_size_is_that_of_the_whole_app() {
        let folder = somewhere();
        let programs = folder.join("Test.app/Contents/MacOS");
        fs::create_dir_all(&programs).unwrap();
        fs::write(programs.join("openctrl"), vec![0; 1 << 20]).unwrap();
        fs::write(folder.join("Test.app/Contents/more"), vec![0; 2 << 20]).unwrap();
        let app = Openctrl::new(&programs.join("openctrl"));
        assert_eq!(app.size_mb().unwrap(), 3.0);
        fs::remove_dir_all(folder).unwrap();
    }
}
