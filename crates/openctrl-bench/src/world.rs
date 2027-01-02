//! What the tasks happen in: the folder, the test pages and the apps. Prepares a clean state, looks at it, and cleans up.

use crate::browse::Site;
use crate::check::check;
use crate::folder::{Folder, Tree};
use crate::jobs::{MADE, PRESENTED};
use crate::server::{Received, Server, What};
use crate::slides::{self, Slide};
use crate::task::{App, Open, Task};
use std::collections::BTreeSet;
use std::io::Result;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

/// The apps and windows of a computer. Tests bring their own.
pub trait System {
    /// Opens the app and brings it to the front, without the windows it had last time. From now on it belongs to the benchmark.
    /// Refuses if a person has it open. Returns before its window is there.
    fn open(&mut self, app: App, what: Option<&str>) -> Result<()>;

    /// Ends the app without saving, if it belongs to the benchmark, and returns when it is gone. The file manager stays.
    fn quit(&mut self, app: App) -> Result<()>;

    /// openctrl has been working since this moment, so the apps that were opened since then belong to the benchmark too.
    fn claim(&mut self, since: Instant);

    /// An app that runs but does not belong to the benchmark. A person may be working in it, so nothing may touch it.
    fn stranger(&self) -> Option<App>;

    /// What a person sees now, but for the windows of this process.
    fn look(&self, leave_out: Option<u32>) -> Screen;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Screen {
    pub running: BTreeSet<App>,
    /// The front one first.
    pub windows: Vec<Window>,
    pub size: Area,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    /// Nothing if it belongs to any other app.
    pub app: Option<App>,
    pub number: u32,
    pub area: Area,
}

/// In points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Screen {
    /// The app whose window is on top.
    pub fn front(&self) -> Option<App> {
        self.windows.first()?.app
    }
}

/// Everything that can be seen from outside at one moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub files: Tree,
    pub received: Vec<Received>,
    pub screen: Screen,
    /// What stands in the presentation that the task asks for.
    pub presented: Option<Vec<Slide>>,
}

pub struct World<S> {
    folder: Folder,
    server: Server,
    system: S,
    /// Counts the prepared states.
    run: u64,
    /// Before a task starts, nothing has moved for this long.
    calm: Duration,
    /// Since when openctrl works on the task.
    working: Option<Instant>,
    /// Where openctrl puts the project that a task asks for. Only what was not there before the task is deleted.
    made: Option<PathBuf>,
    makes: bool,
    /// The same for a presentation.
    presented: Option<PathBuf>,
    presents: bool,
}

/// For an app or a page to appear.
const PATIENCE: Duration = Duration::from_secs(15);
const PAUSE: Duration = Duration::from_millis(10);

/// Why a task could not be prepared. Fixed words, because they are published.
pub type Trouble = String;

impl<S: System> World<S> {
    pub fn new(folder: &Path, system: S, calm: Duration) -> Result<World<S>> {
        Ok(World {
            folder: Folder::make(folder)?,
            server: Server::start()?,
            system,
            run: 0,
            calm,
            working: None,
            made: None,
            makes: false,
            presented: None,
            presents: false,
        })
    }

    /// openctrl writes its projects into this folder.
    pub fn watch_projects(&mut self, folder: &Path) {
        let made = folder.join(MADE);
        self.server.show_made(&made);
        self.made = Some(made);
    }

    /// And its presentations into this one.
    pub fn watch_documents(&mut self, folder: &Path) {
        self.presented = Some(folder.join(PRESENTED).with_extension("pptx"));
    }

    /// Lays out the files, opens what the task needs, and waits until all of it is there and nothing moves any more.
    pub fn prepare(&mut self, task: &Task) -> std::result::Result<(), Trouble> {
        self.clean_up()?;
        if task.request.contains(MADE)
            && let Some(made) = &self.made
        {
            if made.symlink_metadata().is_ok() {
                return Err(format!("there is a project with the name {MADE} already"));
            }
            self.makes = true;
        }
        if task.request.contains(PRESENTED)
            && let Some(presented) = &self.presented
        {
            if presented.symlink_metadata().is_ok() {
                return Err(format!(
                    "there is a presentation with the name {PRESENTED} already"
                ));
            }
            self.presents = true;
        }
        self.run += 1;
        self.server.begin(self.run);
        let filled = self.folder.fill(task.id, task.files);
        filled.map_err(|_| "the test files could not be written")?;
        for open in task.open {
            self.open(*open)?;
        }
        self.wait_until_calm()?;
        let front = task.open.last().map(|open| open.app());
        if front.is_some_and(|front| self.system.look(None).front() != Some(front)) {
            return Err("another app came to the front".into());
        }
        match check(task, &self.see(None)) {
            Ok(()) => Err("the result was there before the task began".into()),
            Err(_) => Ok(()),
        }
    }

    /// To be called as soon as openctrl knows what to do. What it opens is closed afterwards.
    pub fn work_begins(&mut self, at: Instant) {
        self.working = Some(at);
    }

    /// One of the apps that neither the benchmark nor openctrl opened.
    pub fn stranger(&mut self) -> Option<App> {
        if let Some(since) = self.working {
            self.system.claim(since);
        }
        self.system.stranger()
    }

    /// Closes the apps that were opened for a task and deletes the files. Any other one stays open, and that is an error.
    pub fn clean_up(&mut self) -> std::result::Result<(), Trouble> {
        let stranger = self.stranger();
        self.working = None;
        for app in App::ALL {
            let gone = self.system.quit(app);
            gone.map_err(|_| format!("{} could not be closed", app.title()))?;
        }
        if std::mem::take(&mut self.makes)
            && let Some(made) = self.made.as_ref().filter(|it| it.exists())
        {
            std::fs::remove_dir_all(made).map_err(|_| "the project could not be deleted")?;
        }
        if std::mem::take(&mut self.presents)
            && let Some(presented) = self.presented.as_ref().filter(|it| it.exists())
        {
            std::fs::remove_file(presented).map_err(|_| "the presentation could not be deleted")?;
        }
        let cleared = self.folder.clear();
        cleared.map_err(|_| "the test files could not be deleted")?;
        stranger.map_or(Ok(()), |app| Err(someone_opened(app)))
    }

    pub fn see(&self, leave_out: Option<u32>) -> Seen {
        Seen {
            files: self.folder.tree(),
            received: self.server.received(),
            screen: self.system.look(leave_out),
            presented: self.presentation(),
        }
    }

    /// Only while a task asks for it. Nobody else's is read.
    fn presentation(&self) -> Option<Vec<Slide>> {
        let file = self.presented.as_ref().filter(|_| self.presents)?;
        slides::read(&std::fs::read(file).ok()?)
    }

    /// Where the presentation of a task belongs.
    pub fn presented(&self) -> Option<&Path> {
        self.presented.as_deref()
    }

    /// With the address of the test pages in it. That stays the same while the runner runs, so a saved task finds it again.
    pub fn request(&self, task: &Task) -> String {
        let site = format!("http://{}", self.server.address());
        task.request.replace("{site}", &site)
    }

    pub fn site(&self) -> Site {
        Site::new(self.server.address())
    }

    pub fn folder(&self) -> &Path {
        self.folder.path()
    }

    pub fn system(&mut self) -> &mut S {
        &mut self.system
    }

    fn open(&mut self, open: Open) -> std::result::Result<(), Trouble> {
        let path = |name: &str| self.folder.path().join(name).to_string_lossy().into_owned();
        let app = open.app();
        let what = match open {
            Open::App(_) => None,
            Open::File(_, name) => Some(path(name)),
            Open::Folder => Some(path("")),
            Open::Page(page) => Some(format!("http://{}{page}", self.server.address())),
        };
        let missing = || format!("{} did not open", app.title());
        self.system
            .open(app, what.as_deref())
            .map_err(|_| missing())?;
        let there = || {
            let shown = match open {
                Open::Page(page) => shows(&self.server.received(), page),
                _ => true,
            };
            shown && self.system.look(None).front() == Some(app)
        };
        if wait_for(PATIENCE, there) {
            Ok(())
        } else {
            Err(missing())
        }
    }

    fn wait_until_calm(&self) -> std::result::Result<(), Trouble> {
        let mut last = self.see(None);
        let mut since = Instant::now();
        let calm = wait_for(PATIENCE, || {
            let now = self.see(None);
            if now != last {
                last = now;
                since = Instant::now();
            }
            since.elapsed() >= self.calm
        });
        if calm {
            Ok(())
        } else {
            Err("the screen did not come to rest".into())
        }
    }
}

pub fn someone_opened(app: App) -> Trouble {
    format!("someone opened {}", app.title())
}

/// Whether this page was the last one that a person could see.
pub fn shows(received: &[Received], page: &str) -> bool {
    let mut pages = received
        .iter()
        .rev()
        .filter_map(|received| match &received.what {
            What::Told(what, value) if what == "loaded" => Some(value),
            _ => None,
        });
    pages.next().is_some_and(|last| last == page)
}

/// Whether it became true in time. There is no signal for these things that reaches a program without a window.
pub fn wait_for(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + limit;
    loop {
        if done() {
            return true;
        }
        if Instant::now() > end {
            return false;
        }
        thread::sleep(PAUSE);
    }
}
