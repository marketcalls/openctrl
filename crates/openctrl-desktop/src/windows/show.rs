//! Opens apps and pages, and makes sure that the person sees them.
//!
//! Windows says that something is open as soon as its program runs. Its window comes later, and Windows may keep it behind the
//! others, so that only its button in the task bar blinks. Whoever goes on then works in the wrong window.

use super::act::bring;
use super::names::{is_app_window, is_made_of_a_website, program_id, says_file};
use super::post::take_part;
use super::same::runs_others;
use super::system::{self, Programs, app_of, front_window};
use super::watch::listen;
use super::{apps, opens};
use openctrl_core::Address;
use openctrl_core::screen::{Signal, Trouble};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;

/// An app that starts for the first time is slow.
const START: Duration = Duration::from_secs(20);
/// Some apps start without a window.
const FIRST_WINDOW: Duration = Duration::from_secs(8);
/// Most windows say the name of their file. From then on, any window of the app will do.
const SAYS_ITS_FILE: Duration = Duration::from_secs(10);
/// How long something may take to come to the front by itself. Another window of the same app may be the right one.
const BY_ITSELF: Duration = Duration::from_millis(800);

/// The app that is meant to come to the front.
struct Wanted<'a> {
    /// The one of `names`.
    id: &'a str,
    /// What the Start menu knows it by, in small letters. Nothing for a page, which can open in any window of the browser.
    entry: Option<&'a str>,
    /// Every window of the program is the right one. Not so if the entry opens one folder or the program only runs others.
    any: bool,
    /// Nobody knows which app it will be, so every window that was not there before is the right one.
    anyone: bool,
    /// The file that it opens, without its ending. The app can have other files open, and its first window often only says that it
    /// starts.
    file: Option<&'a str>,
}

impl Wanted<'_> {
    /// Whether this is what the window says that it belongs to.
    fn is_entry(&self, entry: &str) -> bool {
        self.entry.is_some_and(|it| !it.is_empty() && it == entry)
    }

    fn is(&self, programs: &mut Programs, window: HWND) -> bool {
        let (entry, app) = (system::entry(window), programs.of(window));
        if self.is_entry(&entry) {
            return true;
        }
        let is_other = self.entry.is_some() && is_made_of_a_website(&entry, &app.id);
        let pid = app_of(window);
        let mut is_program = || {
            // Windows names the browser that the person chose by its file, also if it is an app from the store.
            let file = system::program(pid).map(|it| program_id(&it));
            let file = file.is_some_and(|it| it == self.id);
            // A console counts as the program inside.
            file || app.id == self.id || programs.running(pid).id == self.id
        };
        !self.id.is_empty() && !is_other && is_program()
    }
}

/// Puts the window in front that the app has already, or else starts the app. `id` is the one of `names`.
pub fn app(programs: &mut Programs, path: &Path, id: &str, signal: &Signal) -> Result<(), Trouble> {
    let before = Before::new();
    let entry = path.to_string_lossy().to_lowercase();
    let wanted = Wanted {
        id,
        entry: Some(&entry),
        any: !runs_others(id) && apps::is_whole(path),
        anyone: false,
        file: None,
    };
    let mut open = before.windows.iter();
    let open = open.find(|it| {
        wanted.is_entry(&system::entry(**it)) || wanted.any && wanted.is(programs, **it)
    });
    if let Some(window) = open {
        return bring(*window, signal);
    }
    signal.check()?;
    take_part();
    let (send, answer) = channel();
    apps::start(path, move |outcome| drop(send.send(outcome)));
    opened(&answer, signal)?;
    before.comes_up(programs, &wanted, signal)
}

/// `browser` is the id of the one that the person chose.
pub fn page(
    programs: &mut Programs,
    address: &Address,
    browser: &str,
    signal: &Signal,
) -> Result<(), Trouble> {
    let wanted = Wanted {
        id: browser,
        entry: None,
        any: true,
        anyone: false,
        file: None,
    };
    handed_over(programs, &wanted, signal, |told| {
        apps::load(address, move |outcome| drop(told.send(outcome)));
    })
}

/// Hands a folder or a page to an app. Without its program, Windows chooses it. `id` is the one of `names`.
pub fn in_app(
    programs: &mut Programs,
    program: Option<String>,
    what: &Path,
    id: &str,
    signal: &Signal,
) -> Result<(), Trouble> {
    let wanted = Wanted {
        id,
        entry: None,
        any: true,
        anyone: false,
        file: None,
    };
    handed_over(programs, &wanted, signal, |told| {
        apps::hand_over(program, what, move |outcome| drop(told.send(outcome)));
    })
}

/// Gives a file to an app and waits until the app shows it. Without its program, Windows gives it to the app with this id.
pub fn file_in_app(
    programs: &mut Programs,
    program: Option<String>,
    file: &Path,
    id: &str,
    signal: &Signal,
) -> Result<(), Trouble> {
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    let wanted = Wanted {
        id,
        entry: None,
        any: true,
        anyone: false,
        file: Some(&name),
    };
    handed_over(programs, &wanted, signal, |told| {
        let then = move |outcome| drop(told.send(outcome));
        match program {
            Some(_) => apps::hand_over(program, file, then),
            None => opens::hand_over(id, file, then),
        }
    })
}

/// Shows it in the app that the person uses for pictures.
pub fn picture(programs: &mut Programs, file: &Path, signal: &Signal) -> Result<(), Trouble> {
    let wanted = Wanted {
        id: "",
        entry: None,
        any: true,
        anyone: true,
        file: None,
    };
    handed_over(programs, &wanted, signal, |told| {
        apps::show_picture(file, move |outcome| drop(told.send(outcome)));
    })
}

/// Lets an app show something, and waits until the person sees it. `hand_over` does not wait, and tells what came of it.
fn handed_over(
    programs: &mut Programs,
    wanted: &Wanted,
    signal: &Signal,
    hand_over: impl FnOnce(Sender<apps::Outcome>),
) -> Result<(), Trouble> {
    let before = Before::new();
    signal.check()?;
    take_part();
    let (tell, answer) = channel();
    hand_over(tell);
    opened(&answer, signal)?;
    before.comes_up(programs, wanted, signal)
}

/// What was open before something else opens.
struct Before {
    windows: Vec<HWND>,
    /// Where the person was. Nothing if that was openctrl, which can go away in the meantime.
    front: Option<HWND>,
}

impl Before {
    fn new() -> Before {
        Before {
            windows: system::app_windows_anywhere(),
            front: front_window().filter(|it| !system::is_own(app_of(*it))),
        }
    }

    fn has_changed(&self, front: HWND) -> bool {
        match self.front {
            Some(before) => front != before,
            None => !self.windows.contains(&front),
        }
    }

    /// The window that shows this file. Another app can have the same words in its title, such as a page about it.
    fn with_file(&self, file: &str, programs: &mut Programs, wanted: &Wanted) -> Option<HWND> {
        let mut windows = system::app_windows_anywhere().into_iter();
        windows.find(|it| {
            let can_be = !self.windows.contains(it) || wanted.is(programs, *it);
            can_be && says_file(&system::title(*it), file) && !system::is_own(app_of(*it))
        })
    }

    /// Waits until the window is in front, and brings it there if it stays behind.
    fn comes_up(
        self,
        programs: &mut Programs,
        wanted: &Wanted,
        signal: &Signal,
    ) -> Result<(), Trouble> {
        let start = Instant::now();
        // An app that opens a file for the first time shows its own window long before the file.
        let most = if wanted.file.is_some() {
            START
        } else {
            FIRST_WINDOW
        };
        while start.elapsed() < most {
            signal.check()?;
            if start.elapsed() < SAYS_ITS_FILE
                && let Some(file) = wanted.file
            {
                if let Some(window) = self.with_file(file, programs, wanted) {
                    return bring(window, signal);
                }
                listen(Duration::from_millis(50));
                continue;
            }
            let is_theirs = |it: &HWND| !system::is_own(app_of(*it));
            let front = front_window().filter(|it| is_app_window(&system::traits(*it)));
            let is_late = start.elapsed() > BY_ITSELF;
            // Some programs only hand over to another one, which then comes to the front.
            if let Some(front) = front.filter(is_theirs)
                && (self.has_changed(front)
                    || (wanted.any || is_late) && wanted.is(programs, front))
            {
                return Ok(());
            }
            let mut windows = system::app_windows_anywhere().into_iter();
            let window = windows.find(|it| {
                let is_new = !self.windows.contains(it);
                let may_be = wanted.any && is_late || is_new;
                may_be && wanted.is(programs, *it) || wanted.anyone && is_late && is_new
            });
            if let Some(window) = window {
                return bring(window, signal);
            }
            listen(Duration::from_millis(50));
        }
        Ok(())
    }
}

fn opened(answer: &Receiver<apps::Outcome>, signal: &Signal) -> Result<(), Trouble> {
    let end = Instant::now() + START;
    loop {
        match answer.try_recv() {
            Ok(outcome) => return outcome.map_err(Trouble::Failed),
            Err(_) if Instant::now() > end => return Err(Trouble::Unclear),
            Err(_) => listen(Duration::from_millis(30)),
        }
        // It cannot be called back, but whoever pressed Stop must not have to wait for it.
        if signal.check() == Err(Trouble::Stopped) {
            return Err(Trouble::Stopped);
        }
    }
}

/// Why something is not in front, for a person who is told that it did not open.
pub fn reason(trouble: Trouble) -> String {
    match trouble {
        Trouble::Failed(why) => why,
        Trouble::Unclear => "Windows did not say in time whether it opened.".into(),
        _ => "Windows keeps it behind another window. Its button in the task bar brings it up."
            .into(),
    }
}
