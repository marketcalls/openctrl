//! Web-based apps build their list of controls only when asked, because it costs them time. So openctrl asks, and takes it back
//! when it is done, also if it crashed in between.

use super::ax::{Element, Value};
use super::kind::Part;
use super::read::{Limits, read};
use super::system::{app_of, program, started};
use super::watch::listen;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long the first list may take.
const FIRST_LIST: Duration = Duration::from_secs(2);

/// The first is made for programs like this one. The second is what the screen reader of the system uses, and older apps know
/// only that.
const SWITCHES: [&str; 2] = ["AXManualAccessibility", "AXEnhancedUserInterface"];

/// One app that was switched, and how it was before.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Switched {
    pid: u32,
    /// Another process can get the same number later.
    started: u64,
    switch: String,
    before: bool,
}

pub struct Wake {
    /// Holds the list for the case of a crash. Only numbers and the names of switches.
    notes: PathBuf,
    switched: Vec<Switched>,
    seen: Vec<(u32, u64)>,
}

impl Wake {
    /// Puts back what an earlier run left behind.
    pub fn new(notes: &Path) -> Wake {
        let left = fs::read_to_string(notes).unwrap_or_default();
        restore(&parse(&left), started, set);
        let _ = fs::remove_file(notes);
        Wake {
            notes: notes.into(),
            switched: Vec::new(),
            seen: Vec::new(),
        }
    }

    /// Asks this app for its controls if it needs that, and waits for them. Only the first time.
    pub fn app(&mut self, pid: u32, window: Option<&Element>) {
        let Some(started) = started(pid) else { return };
        if self.seen.contains(&(pid, started)) {
            return;
        }
        self.seen.push((pid, started));
        let folder = program(pid).and_then(|it| app_of(&it));
        if !folder.is_some_and(|it| is_web_based(&it)) {
            return;
        }
        let app = Element::app(pid);
        for switch in SWITCHES {
            let before = app.flag(switch) == Some(true);
            if before {
                return;
            }
            self.switched.push(Switched {
                pid,
                started,
                switch: switch.into(),
                before,
            });
            // First the note, then the switch, so that a crash in between leaves nothing behind.
            if write(&self.notes, &self.switched).is_err() {
                self.switched.pop();
                return;
            }
            // Some versions say that they do not know it and do it anyway, so only the page can tell.
            set(pid, switch, true);
            if window.is_some_and(|it| wait_for_page(it, FIRST_LIST / 2)) {
                return;
            }
        }
    }
}

impl Drop for Wake {
    fn drop(&mut self) {
        restore(&self.switched, started, set);
        let _ = fs::remove_file(&self.notes);
    }
}

fn set(pid: u32, switch: &str, on: bool) {
    // An app that has ended or does not know the switch needs nothing.
    let _ = Element::app(pid).set(switch, &Value::Flag(on));
}

/// Waits until the page in this window has something in it.
fn wait_for_page(window: &Element, limit: Duration) -> bool {
    let end = Instant::now() + limit;
    while Instant::now() < end {
        let limits = Limits {
            until: end,
            most: 400,
            all: true,
        };
        let nodes = read(window, None, &limits).map_or(Vec::new(), |it| it.nodes);
        let page = nodes.iter().position(|node| node.part == Part::Page);
        if page.is_some_and(|it| nodes[it].end > it + 1) {
            return true;
        }
        listen(Duration::from_millis(50));
    }
    false
}

/// Whether the app brings its own browser engine of the kind that waits to be asked. Its files are the same in all of them.
fn is_web_based(app: &Path) -> bool {
    let frameworks = fs::read_dir(app.join("Contents/Frameworks"));
    let mut frameworks = frameworks.into_iter().flatten().flatten();
    frameworks.any(|it| it.path().join("Resources/icudtl.dat").exists())
}

/// Switches everything back, but only in processes that are still the same.
fn restore(
    switched: &[Switched],
    started: impl Fn(u32) -> Option<u64>,
    mut set: impl FnMut(u32, &str, bool),
) {
    for it in switched.iter().rev() {
        if started(it.pid) == Some(it.started) {
            set(it.pid, &it.switch, it.before);
        }
    }
}

fn write(notes: &Path, switched: &[Switched]) -> io::Result<()> {
    if let Some(folder) = notes.parent() {
        fs::create_dir_all(folder)?;
    }
    let lines = switched.iter().map(|it| {
        let before = u8::from(it.before);
        format!("{} {} {} {before}\n", it.pid, it.started, it.switch)
    });
    // In one step, so that a crash leaves the old list or the new one, but no half of it.
    let new = notes.with_extension("new");
    fs::write(&new, lines.collect::<String>())?;
    fs::rename(new, notes)
}

/// A line that makes no sense is left out. A file can be changed by others, so only the two known switches count.
fn parse(notes: &str) -> Vec<Switched> {
    let line = |line: &str| {
        let mut parts = line.split(' ');
        let it = Switched {
            pid: parts.next()?.parse().ok()?,
            started: parts.next()?.parse().ok()?,
            switch: parts.next()?.into(),
            before: parts.next()? == "1",
        };
        SWITCHES.contains(&it.switch.as_str()).then_some(it)
    };
    notes.lines().filter_map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("openctrl-{name}-{}", std::process::id()))
    }

    fn switched(pid: u32, started: u64, before: bool) -> Switched {
        Switched {
            pid,
            started,
            switch: SWITCHES[0].into(),
            before,
        }
    }

    #[test]
    fn after_a_crash_every_app_gets_its_own_setting_back() {
        let notes = folder("notes").join("switched");
        let before = [switched(5, 100, false), switched(6, 200, true)];
        write(&notes, &before).unwrap();
        let after = parse(&fs::read_to_string(&notes).unwrap());
        assert_eq!(after, before);
        let mut set = Vec::new();
        let running = |pid| (pid < 7).then_some(u64::from(pid) * 100 - 400);
        restore(&after, running, |pid, _, on| set.push((pid, on)));
        fs::remove_dir_all(notes.parent().unwrap()).unwrap();
        assert_eq!(set, [(6, true), (5, false)]);
    }

    #[test]
    fn a_new_process_with_an_old_number_is_left_alone() {
        let mut set = 0;
        restore(
            &[switched(5, 100, false)],
            |_| Some(999),
            |_, _, _| set += 1,
        );
        restore(&[switched(5, 100, false)], |_| None, |_, _, _| set += 1);
        assert_eq!(set, 0);
    }

    #[test]
    fn a_damaged_list_does_no_harm() {
        let notes = "\n5\nfive 1 AXManualAccessibility 1\n5 100 AXPosition 1\n5 100 AXManualAcc";
        assert_eq!(parse(notes), []);
    }

    #[test]
    fn an_app_with_its_own_browser_engine_is_known_by_its_files() {
        let app = folder("engine.app");
        let engine = app.join("Contents/Frameworks/Some Engine.framework/Resources");
        fs::create_dir_all(&engine).unwrap();
        assert!(!is_web_based(&app));
        fs::write(engine.join("icudtl.dat"), "").unwrap();
        let found = is_web_based(&app);
        fs::remove_dir_all(&app).unwrap();
        assert!(found);
        assert!(!is_web_based(Path::new("/nowhere.app")));
    }
}
