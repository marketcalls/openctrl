//! Web-based apps build their list of controls only when asked, because it costs them time. So openctrl asks, and takes it back
//! some minutes after the last command, when it ends, and at the next start if it crashed.

use super::ax::{Element, Value};
use super::kind::Part;
use super::read::{Limits, read};
use super::system::{app_of, program, started};
use super::watch::listen;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// Whoever reads something says the next command well before that.
const REST: Duration = Duration::from_secs(5 * 60);

/// The first is made for programs like this one. The second is what the screen reader of the system uses, and older apps know
/// only that.
const SWITCHES: [&str; 2] = ["AXManualAccessibility", "AXEnhancedUserInterface"];
/// How long the first list may take after each of them. The newest browsers obey the second one only after two seconds.
const FIRST_LIST: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(3)];

/// One app that was switched, and how it was before.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Switched {
    pid: u32,
    /// Another process can get the same number later.
    started: u64,
    switch: String,
    before: bool,
}

/// One command, or whatever else reads the apps. While it lives, they stay awake.
pub struct Wake {
    all: Arc<Awake>,
    /// The apps whose page could not be found although they had been asked.
    lost: Vec<Lost>,
}

struct Lost {
    pid: u32,
    /// Each command asks only once more. Some windows of a browser have no page at all, and that would hold up every look.
    was_asked: bool,
}

/// The apps that are awake, for all commands together. The next one often comes a few seconds later, and to wake a browser again
/// takes it up to four seconds.
struct Awake {
    /// Holds the list for the case of a crash. Only numbers and the names of switches.
    notes: PathBuf,
    /// How long the apps stay awake without a command.
    rest: Duration,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    switched: Vec<Switched>,
    /// The apps that need nothing more, with the moment in which they started.
    seen: Vec<(u32, u64)>,
    commands: usize,
    /// When the last of them ended.
    since: Option<Instant>,
    /// Whether a thread sleeps until it is time to put everything back.
    is_waiting: bool,
}

static ALL: Mutex<Vec<Arc<Awake>>> = Mutex::new(Vec::new());

/// Nothing here is ever half done, so it is still good after a crash of another thread.
fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Wake {
    /// The first one puts back what an earlier run left behind.
    pub fn new(notes: &Path) -> Wake {
        let mut all = lock(&ALL);
        if let Some(awake) = all.iter().find(|it| it.notes == notes) {
            return Wake::of(awake.clone());
        }
        if all.is_empty() && !cfg!(test) {
            // SAFETY: the function takes nothing and never unwinds into the system, because it only sends questions to apps.
            unsafe { libc::atexit(at_the_end) };
        }
        let awake = Arc::new(Awake::new(notes, REST));
        all.push(awake.clone());
        Wake::of(awake)
    }

    fn of(awake: Arc<Awake>) -> Wake {
        lock(&awake.state).commands += 1;
        Wake {
            all: awake,
            lost: Vec::new(),
        }
    }

    /// The page in front of this app cannot be found, so the next look asks for it once more.
    pub fn has_no_page(&mut self, pid: u32) {
        if self.lost.iter().all(|it| it.pid != pid) {
            let was_asked = false;
            self.lost.push(Lost { pid, was_asked });
        }
    }

    fn asks_once_more(&mut self, pid: u32) -> bool {
        let lost = self.lost.iter_mut().find(|it| it.pid == pid);
        lost.is_some_and(|it| !std::mem::replace(&mut it.was_asked, true))
    }

    /// Asks this app for its controls if it needs that, and waits for them. Only the first time, or once its page is lost.
    pub fn app(&mut self, pid: u32, window: Option<&Element>) {
        let Some(started) = started(pid) else { return };
        let once_more = self.asks_once_more(pid);
        if !once_more && lock(&self.all.state).seen.contains(&(pid, started)) {
            return;
        }
        let folder = program(pid).and_then(|it| app_of(&it));
        let is_asleep = folder.is_some_and(|it| is_web_based(&it));
        if is_asleep && !self.wake(pid, started, window, once_more) {
            return;
        }
        let mut state = lock(&self.all.state);
        if !state.seen.contains(&(pid, started)) {
            state.seen.push((pid, started));
        }
    }

    /// Gives back whether that is done for as long as the app runs.
    fn wake(&self, pid: u32, started: u64, window: Option<&Element>, again: bool) -> bool {
        let app = Element::app(pid);
        for (switch, limit) in SWITCHES.into_iter().zip(FIRST_LIST) {
            let switched = Switched {
                pid,
                started,
                switch: switch.into(),
                before: false,
            };
            // Somebody else needs it, and can switch it off again at any time.
            let is_ours = self.all.has(&switched);
            if !is_ours && (app.flag(switch) == Some(true) || !self.all.note(switched)) {
                return false;
            }
            // Some versions say that they do not know it and do it anyway, so only the page can tell.
            if !is_ours || again {
                set(pid, switch, true);
            }
            if window.is_some_and(|it| wait_for_page(it, limit)) {
                break;
            }
        }
        // Without a window nobody has seen the page yet.
        window.is_some()
    }
}

impl Drop for Wake {
    fn drop(&mut self) {
        let mut state = lock(&self.all.state);
        state.commands -= 1;
        state.since = Some(Instant::now());
        if state.commands > 0 || state.switched.is_empty() || state.is_waiting {
            return;
        }
        let awake = self.all.clone();
        let thread = thread::Builder::new().name("awake".into());
        state.is_waiting = thread.spawn(move || awake.wait_and_put_back()).is_ok();
        if !state.is_waiting {
            self.all.put_back(&mut state);
        }
    }
}

impl Awake {
    fn new(notes: &Path, rest: Duration) -> Awake {
        let left = fs::read_to_string(notes).unwrap_or_default();
        restore(&parse(&left), started, set);
        let _ = fs::remove_file(notes);
        Awake {
            notes: notes.into(),
            rest,
            state: Mutex::default(),
        }
    }

    fn has(&self, switched: &Switched) -> bool {
        lock(&self.state).switched.contains(switched)
    }

    /// First the note, then the switch, so that a crash in between leaves nothing behind.
    fn note(&self, switched: Switched) -> bool {
        let mut state = lock(&self.state);
        state.switched.push(switched);
        let is_noted = write(&self.notes, &state.switched).is_ok();
        if !is_noted {
            state.switched.pop();
        }
        is_noted
    }

    /// Sleeps until no command has come for long enough. A thread that sleeps costs nothing, and there is at most one.
    fn wait_and_put_back(&self) {
        loop {
            let mut state = lock(&self.state);
            let since = state.since.filter(|_| state.commands == 0);
            let left = since.map(|it| self.rest.saturating_sub(it.elapsed()));
            match left {
                Some(left) if !left.is_zero() => {
                    drop(state);
                    thread::sleep(left);
                    continue;
                }
                Some(_) => self.put_back(&mut state),
                // The command that runs starts another one when it ends.
                None => {}
            }
            state.is_waiting = false;
            return;
        }
    }

    fn put_back(&self, state: &mut State) {
        restore(&state.switched, started, set);
        let _ = fs::remove_file(&self.notes);
        state.switched.clear();
        state.seen.clear();
    }
}

extern "C" fn at_the_end() {
    if let Ok(all) = ALL.try_lock() {
        put_all_back(&all);
    }
}

/// When openctrl ends. Whatever is in use at that moment stays in the notes, and the next start puts it back.
fn put_all_back(all: &[Arc<Awake>]) {
    for awake in all {
        if let Ok(mut state) = awake.state.try_lock()
            && !state.switched.is_empty()
        {
            awake.put_back(&mut state);
        }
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
            by_row: false,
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

/// Whether the pages of this browser can be missing for a moment after somebody asks for its controls. Such a browser also draws
/// its settings and its start page as pages, so a window without any page tells nothing.
pub fn shows_pages_late(app: &Path) -> bool {
    is_web_based(app) || app.join("Contents/MacOS/XUL").exists()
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

    /// Two commands with an app that was woken. The app has ended since then, so nothing goes to any app here.
    fn two_commands(name: &str, rest: Duration) -> (Arc<Awake>, [Wake; 2]) {
        let notes = folder(name).join("switched");
        let awake = Arc::new(Awake::new(&notes, rest));
        let commands = [(); 2].map(|()| Wake::of(awake.clone()));
        assert!(awake.note(switched(i32::MAX.cast_unsigned(), 1, false)));
        assert!(notes.exists());
        (awake, commands)
    }

    /// Whether everything is put back some time. A busy computer can take long for it.
    fn is_put_back(awake: &Awake) -> bool {
        let end = Instant::now() + Duration::from_secs(20);
        while awake.notes.exists() && Instant::now() < end {
            thread::sleep(Duration::from_millis(5));
        }
        let state = lock(&awake.state);
        !awake.notes.exists() && state.switched.is_empty() && state.seen.is_empty()
    }

    #[test]
    fn some_time_after_the_last_command_everything_is_put_back() {
        let rest = Duration::from_millis(50);
        let (awake, [first, last]) = two_commands("rest", rest);
        lock(&awake.state).seen.push((7, 7));
        drop(first);
        thread::sleep(rest * 4);
        assert!(awake.notes.exists(), "the second one still runs");
        let ended = Instant::now();
        drop(last);
        assert!(is_put_back(&awake));
        assert!(ended.elapsed() >= rest, "the next one may come soon");
        // It goes on from the beginning after that.
        let next = Wake::of(awake.clone());
        assert!(awake.note(switched(i32::MAX.cast_unsigned(), 1, false)));
        drop(next);
        assert!(is_put_back(&awake));
        fs::remove_dir_all(awake.notes.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_command_in_between_begins_the_time_again() {
        let rest = Duration::from_secs(1);
        let (awake, commands) = two_commands("again", rest);
        drop(commands);
        thread::sleep(rest / 4);
        let next = Wake::of(awake.clone());
        assert!(
            awake.notes.exists(),
            "this computer is too slow for the test"
        );
        let ended = Instant::now();
        drop(next);
        assert!(is_put_back(&awake));
        // Only the time that really went by counts, because a busy computer sleeps longer than it was told to.
        assert!(ended.elapsed() >= rest);
        fs::remove_dir_all(awake.notes.parent().unwrap()).unwrap();
    }

    #[test]
    fn when_openctrl_ends_everything_is_put_back_at_once() {
        let (awake, _commands) = two_commands("end", REST);
        put_all_back(std::slice::from_ref(&awake));
        assert!(!awake.notes.exists());
        fs::remove_dir_all(awake.notes.parent().unwrap()).unwrap();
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
