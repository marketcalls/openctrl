//! The apps and windows of a Mac, seen from outside, without any permission.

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
use std::time::Duration;

pub struct Mac(());

/// To close by itself. An app that does not is ended.
const PATIENCE: Duration = Duration::from_secs(10);

impl Mac {
    /// Only while none of the apps is open: the benchmark closes them without saving, so they must all be its own.
    pub fn new() -> std::result::Result<Mac, String> {
        match in_the_way(&running()) {
            None => Ok(Mac(())),
            Some(problem) => Err(problem),
        }
    }
}

fn in_the_way(running: &BTreeSet<App>) -> Option<String> {
    let open = running.iter().filter(|app| **app != App::Files);
    let open: Vec<_> = open.map(|app| app.title()).collect();
    (!open.is_empty()).then(|| {
        format!(
            "Please save your work and close {} first. The benchmark closes these apps without saving.",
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
            open.arg("-F"); // without the windows of the last time
        }
        open.args(["-b", identity(app).0]).args(what);
        // What it complains about can hold a path.
        let status = open.stdout(Stdio::null()).stderr(Stdio::null()).status()?;
        if status.success() {
            Ok(())
        } else {
            Err(Error::other("the system did not open it"))
        }
    }

    fn quit(&mut self, app: App) -> Result<()> {
        // Its windows close by themselves once their folder is gone.
        if app == App::Files {
            return Ok(());
        }
        end(identity(app).1, PATIENCE)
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

/// Ends all processes of this user whose program is at such a place, and waits until they are gone.
fn end(ending: &str, patience: Duration) -> Result<()> {
    let found = || {
        let mut processes = processes();
        processes.retain(|pid| program(*pid).is_some_and(|program| program.ends_with(ending)));
        processes
    };
    for (signal, patience) in [(libc::SIGTERM, patience), (libc::SIGKILL, PATIENCE)] {
        for pid in found() {
            // SAFETY: only sends a signal. It fails if the process has just ended.
            unsafe { libc::kill(pid, signal) };
        }
        if wait_for(patience, || found().is_empty()) {
            return Ok(());
        }
    }
    Err(Error::other("it does not end"))
}

/// Of this user only: someone else can be signed in at the same time.
fn processes() -> Vec<libc::pid_t> {
    /// `PROC_UID_ONLY` in `sys/proc_info.h`.
    const OF_USER: u32 = 4;
    let mut found = vec![0 as libc::pid_t; 8192];
    let size = size_of_val(found.as_slice()) as libc::c_int;
    // SAFETY: the pointer and the size describe the same buffer.
    let filled =
        unsafe { libc::proc_listpids(OF_USER, libc::geteuid(), found.as_mut_ptr().cast(), size) };
    let count = usize::try_from(filled).unwrap_or(0) / size_of::<libc::pid_t>();
    found.truncate(count);
    found.retain(|pid| *pid > 0);
    found
}

fn program(pid: libc::pid_t) -> Option<String> {
    let mut path = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the pointer and the size describe the same buffer.
    let length = unsafe { libc::proc_pidpath(pid, path.as_mut_ptr().cast(), path.len() as u32) };
    path.truncate(usize::try_from(length).ok().filter(|length| *length > 0)?);
    String::from_utf8(path).ok()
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
    use crate::folder::tests::somewhere;
    use std::fs;
    use std::path::Path;
    use std::process::Child;

    /// A copy of a harmless program at a place of its own. Only that one is ended: the apps of the owner stay.
    struct Copy {
        folder: std::path::PathBuf,
        child: Child,
    }

    impl Copy {
        fn run(program: &str, words: &[&str]) -> Copy {
            let folder = somewhere();
            fs::create_dir(&folder).unwrap();
            let copy = folder.join("copy");
            fs::copy(program, &copy).unwrap();
            let child = Command::new(&copy).args(words).spawn().unwrap();
            Copy { folder, child }
        }

        fn ending(&self) -> String {
            let name = Path::new(self.folder.file_name().unwrap()).join("copy");
            format!("/{}", name.display())
        }

        fn is_gone(&mut self) -> bool {
            wait_for(PATIENCE, || self.child.try_wait().unwrap().is_some())
        }
    }

    impl Drop for Copy {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    #[test]
    fn an_app_is_found_by_its_program_and_ended_alone() {
        let mut one = Copy::run("/bin/sleep", &["30"]);
        let mut other = Copy::run("/bin/sleep", &["30"]);
        // Its parent has to take notice of the end, or it stays in the list.
        let ending = one.ending();
        let ended = std::thread::spawn(move || end(&ending, PATIENCE));
        assert!(one.is_gone());
        assert!(ended.join().unwrap().is_ok());
        assert!(other.child.try_wait().unwrap().is_none());
    }

    #[test]
    fn an_app_that_does_not_want_to_close_is_ended() {
        let mut stubborn = Copy::run(
            "/bin/bash",
            &["-c", "trap '' TERM; while :; do sleep 0.1; done"],
        );
        let ending = stubborn.ending();
        let ended = std::thread::spawn(move || end(&ending, Duration::from_millis(300)));
        assert!(stubborn.is_gone());
        assert!(ended.join().unwrap().is_ok());
    }

    #[test]
    fn the_benchmark_does_not_start_over_open_work() {
        assert_eq!(in_the_way(&[App::Files].into()), None);
        let problem = in_the_way(&[App::Files, App::TextEditor, App::Browser].into()).unwrap();
        assert!(
            problem.contains("close the browser and the text editor first"),
            "{problem}"
        );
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
