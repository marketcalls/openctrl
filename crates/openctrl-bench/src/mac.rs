//! The apps and windows of a Mac, seen from outside, without any permission.

use crate::processes::{Own, processes, program};
use crate::report::Private;
use crate::task::App;
use crate::world::{Area, Screen, System, Window, wait_for};
use objc2_core_foundation::{CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect};
use objc2_core_graphics::{
    CGDisplayBounds, CGMainDisplayID, CGRectMakeWithDictionaryRepresentation,
    CGWindowListCopyWindowInfo, CGWindowListOption, kCGNullWindowID, kCGWindowAlpha,
    kCGWindowBounds, kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerPID,
};
use std::collections::BTreeSet;
use std::io::{Error, Result};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

pub struct Mac {
    own: Own,
    /// Nobody keeps work or windows in this account.
    made_for_it: bool,
}

/// To start, or to close by itself. An app that does not close is ended.
const PATIENCE: Duration = Duration::from_secs(10);

impl Mac {
    /// Only while none of the apps that it needs is open: the benchmark cannot share them with a person.
    pub fn new(made_for_it: bool) -> std::result::Result<Mac, String> {
        match in_the_way(&running(), made_for_it) {
            None => Ok(Mac {
                own: Own::default(),
                made_for_it,
            }),
            Some(problem) => Err(problem),
        }
    }

    /// Makes macOS forget the windows that it keeps for the next start of this app. So never in the account of a person.
    fn may_open_afresh(&self, app: App) -> bool {
        self.made_for_it && !self.own.is_not_alone(identity(app).1)
    }
}

/// In the account of a person, it starts no app and ends none, so all of them may stay open.
fn in_the_way(running: &BTreeSet<App>, made_for_it: bool) -> Option<String> {
    if !made_for_it {
        return None;
    }
    let open = running.iter().filter(|app| **app != App::Files);
    let open: Vec<_> = open.map(|app| app.title()).collect();
    (!open.is_empty()).then(|| {
        format!(
            "Please save your work and close {} first. The benchmark needs these apps for itself.",
            open.join(" and ")
        )
    })
}

/// What the system calls the app, and how the place of its program ends.
fn identity(app: App) -> (&'static str, &'static str) {
    match app {
        App::Browser => ("com.apple.Safari", "/Safari.app/Contents/MacOS/Safari"),
        App::Calculator => (
            "com.apple.calculator",
            "/Calculator.app/Contents/MacOS/Calculator",
        ),
        App::Files => ("com.apple.finder", "/Finder.app/Contents/MacOS/Finder"),
        App::PictureViewer => ("com.apple.Preview", "/Preview.app/Contents/MacOS/Preview"),
        App::TextEditor => (
            "com.apple.TextEdit",
            "/TextEdit.app/Contents/MacOS/TextEdit",
        ),
    }
}

impl System for Mac {
    fn open(&mut self, app: App, what: Option<&str>) -> Result<()> {
        let mut open = Command::new("/usr/bin/open");
        if app != App::Files {
            if !self.may_open_afresh(app) {
                return Err(Error::other("this app belongs to a person"));
            }
            open.arg("-F"); // without the windows of the last time
        }
        open.args(["-b", identity(app).0]).args(what);
        // What it complains about can hold a path.
        open.stdout(Stdio::null()).stderr(Stdio::null());
        let since = SystemTime::now();
        if !open.status()?.success() {
            return Err(Error::other("the system did not open it"));
        }
        // The system starts it, so its number is known only from looking.
        let (_, program) = identity(app);
        let is_ours = || {
            self.own.claim(program, since);
            self.own.has(program)
        };
        if app == App::Files || wait_for(PATIENCE, is_ours) {
            Ok(())
        } else {
            Err(Error::other("it did not start"))
        }
    }

    fn quit(&mut self, app: App) -> Result<()> {
        // Its windows close by themselves once their folder is gone.
        if app == App::Files {
            return Ok(());
        }
        self.own.end(identity(app).1, PATIENCE)
    }

    fn claim(&mut self, since: Instant) {
        // In the account of a person, it may as well have been the person.
        if !self.made_for_it {
            return;
        }
        let since = SystemTime::now() - since.elapsed();
        for app in App::ALL.into_iter().filter(|app| *app != App::Files) {
            self.own.claim(identity(app).1, since);
        }
    }

    fn stranger(&self) -> Option<App> {
        if !self.made_for_it {
            return None; // whatever is open there is the person's, and no task needs it
        }
        let mut apps = App::ALL.into_iter().filter(|app| *app != App::Files);
        apps.find(|app| self.own.is_not_alone(identity(*app).1))
    }

    fn look(&self, leave_out: Option<u32>) -> Screen {
        // SAFETY: both only read a setting of the display.
        let bounds = CGDisplayBounds(CGMainDisplayID());
        Screen {
            running: running(),
            windows: windows(leave_out),
            size: area(bounds),
        }
    }
}

/// The window on top, which should not change while openctrl is asked.
pub fn front_window(leave_out: Option<u32>) -> Option<u32> {
    Some(windows(leave_out).first()?.number)
}

fn running() -> BTreeSet<App> {
    let programs: Vec<_> = processes().into_iter().filter_map(program).collect();
    let runs = |app: &App| {
        let ending = identity(*app).1;
        programs.iter().any(|program| program.ends_with(ending))
    };
    App::ALL.into_iter().filter(runs).collect()
}

/// Windows of apps, and their open menus. The bar at the top, the dock and notices change by themselves.
const LAYERS: [i32; 2] = [0, 101];

/// The front one first.
fn windows(leave_out: Option<u32>) -> Vec<Window> {
    let shown = CGWindowListOption::OptionOnScreenOnly;
    let Some(windows) = CGWindowListCopyWindowInfo(shown, kCGNullWindowID) else {
        return Vec::new();
    };
    // SAFETY: documented as a list of dictionaries with text as keys.
    let windows = unsafe { windows.cast_unchecked::<CFDictionary<CFString, CFType>>() };
    windows
        .iter()
        .filter_map(|window| read(&window, leave_out))
        .collect()
}

fn read(
    window: &CFRetained<CFDictionary<CFString, CFType>>,
    leave_out: Option<u32>,
) -> Option<Window> {
    let number = |key: &CFString| window.get(key)?.downcast_ref::<CFNumber>()?.as_f64();
    // SAFETY: constants of the system.
    let (owner, alpha, layer, name, bounds) = unsafe {
        (
            kCGWindowOwnerPID,
            kCGWindowAlpha,
            kCGWindowLayer,
            kCGWindowNumber,
            kCGWindowBounds,
        )
    };
    let owner = number(owner)? as libc::pid_t;
    let hidden = number(alpha)? <= 0.0 || !LAYERS.contains(&(number(layer)? as i32));
    if hidden || leave_out == u32::try_from(owner).ok() {
        return None;
    }
    let bounds = window.get(bounds)?;
    let mut place = CGRect::default();
    // SAFETY: the dictionary is the one that this function is made for, and the place is a valid one to write to.
    let read = unsafe {
        CGRectMakeWithDictionaryRepresentation(
            bounds.downcast_ref::<CFDictionary>(),
            &raw mut place,
        )
    };
    let program = program(owner);
    let owns = |app: &App| {
        let program = program.as_deref();
        program.is_some_and(|program| program.ends_with(identity(*app).1))
    };
    read.then(|| Window {
        app: App::ALL.into_iter().find(owns),
        number: number(name).unwrap_or_default() as u32,
        area: area(place),
    })
}

fn area(place: CGRect) -> Area {
    Area {
        left: place.origin.x.round() as i32,
        top: place.origin.y.round() as i32,
        width: place.size.width.round() as i32,
        height: place.size.height.round() as i32,
    }
}

/// Only what thousands of computers have in common, such as "Apple M4, 10 cores, 16 GB".
pub fn hardware() -> String {
    let ask = |what: &str| said("/usr/sbin/sysctl", &["-n", what]).unwrap_or("unknown".into());
    let memory = ask("hw.memsize").parse::<u64>().unwrap_or(0) >> 30;
    let chip = ask("machdep.cpu.brand_string");
    format!("{chip}, {} cores, {memory} GB", ask("hw.ncpu"))
}

pub fn system() -> String {
    let version = said("/usr/bin/sw_vers", &["-productVersion"]);
    format!("macOS {}", version.unwrap_or("unknown".into()))
}

/// The short name of the account that this runs in.
pub fn account() -> Option<String> {
    said("/usr/bin/id", &["-un"])
}

/// The names of the person and of the computer.
pub fn private() -> Private {
    let names = [
        account(),
        said("/usr/bin/id", &["-F"]),
        said("/bin/hostname", &[]),
        said("/usr/sbin/scutil", &["--get", "ComputerName"]),
        said("/usr/sbin/scutil", &["--get", "LocalHostName"]),
    ];
    Private::new(names.into_iter().flatten())
}

fn said(program: &str, words: &[&str]) -> Option<String> {
    let output = Command::new(program).args(words).output().ok()?;
    let answer = String::from_utf8(output.stdout).ok()?;
    let answer = answer.trim();
    (output.status.success() && !answer.is_empty()).then(|| answer.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn the_benchmark_does_not_start_over_open_work() {
        assert_eq!(in_the_way(&[App::Files].into(), true), None);
        let open = [App::Files, App::TextEditor, App::Browser].into();
        let problem = in_the_way(&open, true).unwrap();
        assert!(
            problem.contains("close the browser and the text editor first"),
            "{problem}"
        );
    }

    #[test]
    fn no_app_starts_without_its_last_windows_in_the_account_of_a_person() {
        let mac = Mac {
            own: Own::default(),
            made_for_it: false,
        };
        assert!(!App::ALL.into_iter().any(|app| mac.may_open_afresh(app)));
        // So whatever is open there is in nobody's way.
        assert_eq!(in_the_way(&App::ALL.into(), false), None);
        assert_eq!(mac.stranger(), None);
    }

    #[test]
    #[ignore = "opens the calculator on the screen, without its last window, and closes it again"]
    fn the_calculator_is_closed_only_if_the_benchmark_opened_it() {
        let runs = || running().contains(&App::Calculator);
        assert!(!runs(), "please close the calculator first");
        let mut mac = Mac {
            own: Own::default(),
            made_for_it: true,
        };
        mac.open(App::Calculator, None).unwrap();
        assert!(runs() && mac.stranger() != Some(App::Calculator));
        mac.quit(App::Calculator).unwrap();
        assert!(!runs(), "it is still open");

        // Now as if a person had opened it.
        let since = Instant::now();
        let mut open = Command::new("/usr/bin/open");
        let status = open.args(["-b", identity(App::Calculator).0]).status();
        assert!(status.unwrap().success() && wait_for(PATIENCE, runs));
        assert!(mac.open(App::Calculator, None).is_err());
        mac.quit(App::Calculator).unwrap();
        assert!(runs(), "it was closed");

        // openctrl may have done it, but only in an account without a person.
        mac.made_for_it = false;
        mac.claim(since);
        assert!(!mac.own.has(identity(App::Calculator).1));
        mac.made_for_it = true;
        mac.claim(since);
        mac.quit(App::Calculator).unwrap();
        assert!(!runs(), "it is still open");
    }

    #[test]
    fn every_app_that_a_task_needs_comes_with_the_system() {
        for app in App::ALL {
            let (_, ending) = identity(app);
            let folders = [
                "/System/Applications",
                "/Applications",
                "/System/Library/CoreServices",
            ];
            assert!(
                folders
                    .iter()
                    .any(|folder| Path::new(&format!("{folder}{ending}")).exists()),
                "{app:?}"
            );
        }
    }

    #[test]
    fn the_windows_of_a_process_can_be_left_out() {
        for window in windows(None) {
            assert!(window.area.width >= 0 && window.number > 0, "{window:?}");
        }
        // This test has no window, so nothing is missing.
        let all = |leave_out| windows(leave_out).len();
        assert!(all(Some(std::process::id())).abs_diff(all(None)) <= 1);
    }

    #[test]
    fn the_computer_is_described_without_a_name() {
        let hardware = hardware();
        assert!(
            hardware.contains(" cores, ") && hardware.ends_with(" GB"),
            "{hardware}"
        );
        assert!(system().starts_with("macOS "));
        let account = account().unwrap();
        assert!(!hardware.to_lowercase().contains(&account.to_lowercase()));
        if account.len() > 2 {
            assert_eq!(private().check(&account), "not named here");
        }
    }
}
