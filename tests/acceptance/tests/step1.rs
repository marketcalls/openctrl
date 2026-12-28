//! Step 1: a window that opens fast, takes the typing, gives the focus back, and costs almost nothing while hidden.
//!
//! These tests start the real app and press real keys, so they need a screen and are left out of a normal run:
//!
//!     cargo test -p openctrl-acceptance --release -- --ignored --nocapture
//!
//! Do not use the keyboard or mouse meanwhile. Keys are pressed only while the test app is in front. If anything else comes
//! to the front, the test stops, so that nothing is typed into your own windows.
#![cfg(target_os = "macos")]

use openctrl_bench::drive::{
    App, Event, between, front_app_pid, is_on_screen, press_escape, press_return, press_shortcut,
    type_text,
};
use openctrl_bench::{measure_idle, percentile};
use std::env;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// While hidden. The goal is 60 MB and 0.5%.
const MAX_MEMORY_MB: f64 = 100.0;
/// Of one processor core.
const MAX_CPU_PERCENT: f64 = 1.0;
/// From the key press until a person can type, for 95 of 100 openings. The goal is 50 ms.
const MAX_OPENING: Duration = Duration::from_millis(100);

/// Long enough for anything that works at all.
const PATIENCE: Duration = Duration::from_secs(5);
/// Long enough to notice something that should not happen.
const QUIET: Duration = Duration::from_millis(500);

#[test]
#[ignore = "needs a screen"]
fn idle_and_hidden_stays_within_the_limits() {
    let mut desk = Desk::new(&[]);
    for _ in 0..20 {
        desk.open();
        desk.close_with_shortcut();
    }
    let pid = desk.openctrl.pid();
    let idle = measure_idle(pid, Duration::from_secs(30), Duration::from_secs(60)).unwrap();
    println!(
        "hidden: {:.1} MB, {:.2}% of a core",
        idle.max_footprint_mb, idle.cpu_percent
    );
    assert!(desk.window_gets(HIDDEN), "it was not hidden");
    assert!(idle.max_footprint_mb <= MAX_MEMORY_MB, "too much memory");
    assert!(idle.cpu_percent <= MAX_CPU_PERCENT, "too busy");
}

#[test]
#[ignore = "needs a screen"]
fn ready_to_type_within_100_ms() {
    let mut desk = Desk::new(&[]);
    let mut times = Vec::new();
    for _ in 0..50 {
        times.push(desk.open());
        desk.close_with_shortcut();
        sleep(Duration::from_millis(200));
    }
    let slowest_of_95 = percentile(&times, 95.0);
    println!(
        "ready to type: half within {:?}, 95 of 100 within {slowest_of_95:?}, slowest {:?}",
        percentile(&times, 50.0),
        percentile(&times, 100.0)
    );
    assert!(
        slowest_of_95 <= MAX_OPENING,
        "{slowest_of_95:?} is too slow"
    );
}

#[test]
#[ignore = "needs a screen"]
fn typing_reaches_openctrl_and_not_the_app_in_front() {
    let mut desk = Desk::new(&[]);
    desk.open();
    desk.check_front("after opening");
    type_text("hello");
    desk.check_front("while typing");
    press_return();
    let submitted = desk.openctrl_says("submitted");
    assert_eq!(submitted.chars, Some(5));
    desk.check_front("after Return");
    let leaked = desk.test_app.wait_for("changed", QUIET);
    assert_eq!(leaked, None, "keys reached the app in front");
}

#[test]
#[ignore = "needs a screen"]
fn escape_gives_the_focus_back() {
    let mut desk = Desk::new(&[]);
    desk.open();
    desk.check_front("before Escape");
    press_escape();
    desk.openctrl_says("hidden");
    assert!(desk.window_gets(HIDDEN), "the window is still there");
    desk.check_front("after Escape");
    type_text("x");
    let typed = desk.test_app.wait_for("changed", PATIENCE);
    let typed = typed.expect("the app in front did not get the focus back");
    assert_eq!(typed.chars, Some(1), "something else was typed as well");
}

#[test]
#[ignore = "needs a screen"]
fn opens_over_a_full_screen_app() {
    let mut desk = Desk::new(&["--full-screen"]);
    desk.open();
    desk.check_front("after opening");
    let left = desk.test_app.wait_for("left_full_screen", QUIET);
    assert_eq!(left, None, "the app in front had to leave full screen");
    assert!(desk.window_gets(VISIBLE), "opened somewhere else");
}

const VISIBLE: bool = true;
const HIDDEN: bool = false;

/// The test app in front, and openctrl waiting for its shortcut. Both end with this value.
struct Desk {
    openctrl: App,
    test_app: App,
    _alone: MutexGuard<'static, ()>,
}

impl Desk {
    fn new(test_app_args: &[&str]) -> Desk {
        // Two tests at once would press keys into each other's windows.
        static ALONE: Mutex<()> = Mutex::new(());
        let alone = ALONE.lock().unwrap_or_else(|failed| failed.into_inner());

        // `OPENCTRL_HIDE_BY=close` tries the other way to hide the window.
        let hide_by = env::var("OPENCTRL_HIDE_BY").unwrap_or_else(|_| "keep".into());
        let programs = programs();
        let args = ["--events", "--hide-by", &hide_by];
        let mut openctrl = App::start(&programs.join("openctrl"), &args).unwrap();
        let started = openctrl.wait_for("started", PATIENCE);
        assert!(started.is_some(), "openctrl did not start");

        let mut test_app = App::start(&programs.join("openctrl-test-app"), test_app_args).unwrap();
        let last_event = if test_app_args.contains(&"--full-screen") {
            "full_screen"
        } else {
            "focused"
        };
        let in_place = test_app.wait_for(last_event, PATIENCE * 2);
        assert!(in_place.is_some(), "the test app did not start");
        let end = Instant::now() + PATIENCE;
        while front_app_pid() != Some(test_app.pid()) && Instant::now() < end {
            sleep(Duration::from_millis(50));
        }

        let desk = Desk {
            openctrl,
            test_app,
            _alone: alone,
        };
        desk.check_front("at the start");
        desk
    }

    /// Presses the shortcut and returns how long it took until a person could type.
    fn open(&mut self) -> Duration {
        self.check_front("before opening");
        let pressed = press_shortcut();
        let ready = self.openctrl_says("ready");
        assert!(ready.ticks > pressed, "ready before the key was pressed");
        assert!(self.window_gets(VISIBLE), "ready, but not visible");
        between(pressed, ready.ticks)
    }

    fn close_with_shortcut(&mut self) {
        self.check_front("before closing");
        press_shortcut();
        self.openctrl_says("hidden");
    }

    fn openctrl_says(&mut self, event: &str) -> Event {
        let said = self.openctrl.wait_for(event, PATIENCE);
        said.unwrap_or_else(|| panic!("openctrl did not report `{event}`"))
    }

    /// Looks from outside whether the window of openctrl is on the screen. The system needs a moment to show a change.
    fn window_gets(&self, wanted: bool) -> bool {
        let end = Instant::now() + QUIET;
        while is_on_screen(self.openctrl.pid()) != wanted {
            if Instant::now() > end {
                return false;
            }
            sleep(Duration::from_millis(5));
        }
        true
    }

    /// Stops the test if any other app is active: the next key could land in a person's own window.
    fn check_front(&self, when: &str) {
        let front = front_app_pid();
        assert_eq!(
            front,
            Some(self.test_app.pid()),
            "other app in front {when}"
        );
    }
}

/// Builds both apps, so that no old version is tested, and returns the folder they are in.
fn programs() -> PathBuf {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    let folder = FOLDER.get_or_init(|| {
        let mut build = Command::new(env!("CARGO"));
        build.args([
            "build",
            "--locked",
            "-p",
            "openctrl",
            "-p",
            "openctrl-test-app",
        ]);
        if !cfg!(debug_assertions) {
            build.arg("--release");
        }
        assert!(build.status().unwrap().success(), "the apps do not build");
        // This test runs from `target/<profile>/deps`.
        let test = env::current_exe().unwrap();
        test.ancestors().nth(2).unwrap().to_path_buf()
    });
    folder.clone()
}
