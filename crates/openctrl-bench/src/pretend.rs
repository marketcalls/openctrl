//! A computer that exists only in memory, and hands that change it. With them, checks are proven without a screen.

use crate::browse::Site;
use crate::folder;
use crate::task::{App, Change};
use crate::world::{Area, Screen, System, Window, World};
use std::fs;
use std::io::{Error, Result};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// All clones share one screen.
#[derive(Clone)]
pub struct Pretend {
    state: Arc<Mutex<State>>,
}

struct State {
    screen: Screen,
    /// Of the newest window.
    number: u32,
}

const SIZE: Area = Area {
    left: 0,
    top: 0,
    width: 1500,
    height: 1000,
};

impl Default for Pretend {
    fn default() -> Pretend {
        let screen = Screen {
            running: [App::Files].into(),
            size: SIZE,
            ..Screen::default()
        };
        Pretend {
            state: Arc::new(Mutex::new(State { screen, number: 0 })),
        }
    }
}

impl Pretend {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn start(&self, app: App) {
        let mut state = self.state();
        state.screen.running.insert(app);
        let windows = &mut state.screen.windows;
        // A second start only brings the app to the front.
        if let Some(place) = windows.iter().position(|window| window.app == Some(app)) {
            let window = windows.remove(place);
            windows.insert(0, window);
            return;
        }
        state.number += 1;
        let window = Window {
            app: Some(app),
            number: state.number,
            area: part_of_screen([20, 20, 60, 60]),
        };
        state.screen.windows.insert(0, window);
    }

    fn end(&self, app: App) {
        let screen = &mut self.state().screen;
        screen.windows.retain(|window| window.app != Some(app));
        if app != App::Files {
            screen.running.remove(&app);
        }
    }

    fn place(&self, app: App, percent: [i32; 4]) -> Result<()> {
        let windows = &mut self.state().screen.windows;
        let window = windows.iter_mut().find(|window| window.app == Some(app));
        let window = window.ok_or_else(|| Error::other("this app has no window"))?;
        window.area = part_of_screen(percent);
        Ok(())
    }
}

fn part_of_screen([left, top, width, height]: [i32; 4]) -> Area {
    Area {
        left: SIZE.width * left / 100,
        top: SIZE.height * top / 100,
        width: SIZE.width * width / 100,
        height: SIZE.height * height / 100,
    }
}

impl System for Pretend {
    fn open(&mut self, app: App, what: Option<&str>) -> Result<()> {
        if let (App::Browser, Some(address)) = (app, what) {
            let (site, page) = split(address).ok_or_else(|| Error::other("no address"))?;
            site.visit(page)?;
        }
        self.start(app);
        Ok(())
    }

    fn quit(&mut self, app: App) -> Result<()> {
        self.end(app);
        Ok(())
    }

    fn look(&self, _leave_out: Option<u32>) -> Screen {
        self.state().screen.clone()
    }
}

fn split(address: &str) -> Option<(Site, &str)> {
    let address = address.strip_prefix("http://")?;
    let (host, _) = address.split_once('/')?;
    Some((Site::new(host.parse().ok()?), &address[host.len()..]))
}

/// Does things as openctrl would, but directly: on real files, on the real test pages, and on the screen in memory.
#[derive(Clone)]
pub struct Hands {
    folder: PathBuf,
    site: Site,
    system: Pretend,
}

impl Hands {
    /// For the task that is prepared now.
    pub fn new(world: &mut World<Pretend>) -> Hands {
        Hands {
            folder: world.folder().into(),
            site: world.site(),
            system: world.system().clone(),
        }
    }

    /// For another task, before it is prepared.
    pub fn of(&self, task: &str) -> Hands {
        Hands {
            folder: self.folder.with_file_name(task),
            ..self.clone()
        }
    }

    pub fn change(&self, change: Change) -> Result<()> {
        let path = |name: &str| self.folder.join(name);
        match change {
            Change::Write(name, holds) => folder::write(&self.folder, name, holds)?,
            Change::Move(from, to) => fs::rename(path(from), path(to))?,
            Change::Delete(name) => fs::remove_file(path(name))?,
            Change::Start(app) => self.system.start(app),
            Change::Quit(app) => self.system.end(app),
            Change::Place(app, area) => self.system.place(app, area)?,
            Change::Visit(page) => {
                self.site.visit(page)?;
                self.system.start(App::Browser);
            }
            Change::Tell(page, what, value) => self.site.tell(page, what, value)?,
            Change::Send(form, fields) => self.site.send(form, fields)?,
        }
        Ok(())
    }
}
