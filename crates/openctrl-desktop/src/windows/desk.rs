//! Everything that openctrl keeps about the screen between two calls. Lives on one thread, because UI Automation, the listeners
//! and the way of counting pixels belong to a thread.

use super::find::Found;
use super::kind::cut;
use super::matching;
use super::picture::{self, Shot};
use super::pixels::Pixels;
use super::points::{Area, Scale};
use super::post::has_kept_up;
use super::quiet::{Quiet, Source};
use super::read::{Limits, Reading, Roots, is_secret, read};
use super::system;
use super::tree::{self, is_ready};
use super::uia::{ABOVE_US, ANSWER, Element, Uia};
use super::watch::{Watch, listen};
use super::window::{Windows, popups};
use openctrl_core::App;
use openctrl_core::action::Action;
use openctrl_core::safety::Approved;
use openctrl_core::screen::{
    Control, ControlId, Look, Place, Running, Settled, Signal, Target, Trouble, Window,
};
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;

/// As many as the AI gets at once.
const MOST_CONTROLS: usize = 150;
/// For one look at a window, whatever is in it.
pub const LOOK: Duration = Duration::from_secs(1);
/// For everything that belongs to one dialog or form.
pub const AROUND: Duration = Duration::from_secs(1);
pub const MOST_NODES: usize = 3000;
const LONGEST_SELECTION: usize = 4000;
/// An AI may still name a control from a few looks ago.
const LOOKS_KEPT: usize = 4;
/// Browsers, and apps that are made of web pages, get their page ready for others only from the first question on.
const WAKING: Duration = Duration::from_millis(1500);
/// While one window closes and the next one comes, there is none in front.
const CHANGE: Duration = Duration::from_millis(300);

pub struct Desk {
    pub uia: Uia,
    number: u64,
    pub windows: Windows,
    pub kept: VecDeque<Kept>,
    found: Option<Found>,
    pub watch: Option<Watch>,
    /// When something was last done, and what had been moving by itself until then.
    acted: Option<(Instant, Vec<Source>)>,
    /// Found once, because that takes a moment.
    pub apps: Vec<App>,
    /// The processes, with the time of their start, whose menus are in English.
    pub english: Vec<(u32, Option<u64>)>,
    /// The processes that have been read before.
    awake: Vec<u32>,
    /// Two clicks at one place must not become a double click.
    pub clicked: Option<(Instant, (i32, i32))>,
    /// Tests see and touch no other app than this one.
    pub only: Option<u32>,
}

/// What belongs to a look but is of no use to anybody else.
pub struct Kept {
    number: u64,
    window: Place,
    /// Of each control, in the order of the look: the element, and whether no other one was called the same.
    controls: Vec<(Element, bool)>,
    /// Of the newest look only, because it is large.
    pub pixels: Option<(Pixels, Area)>,
}

/// The app in front.
pub struct Front {
    pub app: Running,
    pub handle: HWND,
    /// Without the invisible borders, in pixels.
    pub area: Area,
    pub scale: Scale,
    pub browser: bool,
    pub root: Element,
    pub window: Window,
    pub focus: Option<Element>,
    /// Menus and lists that opened beside the window.
    pub popups: Vec<HWND>,
    menus: Vec<Element>,
}

/// A control of a look, and what this computer knows about it besides.
#[derive(Clone)]
pub struct Remembered {
    pub control: Control,
    pub window: Place,
    pub alone: bool,
    pub element: Option<Element>,
}

impl Desk {
    /// COM has to be ready on this thread.
    pub fn new(only: Option<u32>) -> windows::core::Result<Desk> {
        Ok(Desk {
            uia: Uia::new()?,
            number: 0,
            windows: Windows::default(),
            kept: VecDeque::new(),
            found: None,
            watch: None,
            acted: None,
            apps: Vec::new(),
            english: Vec::new(),
            awake: Vec::new(),
            clicked: None,
            only,
        })
    }

    /// The window in front that does not belong to openctrl.
    pub fn front_window(&self) -> Result<HWND, Trouble> {
        let end = Instant::now() + CHANGE;
        let front = loop {
            match system::front_window() {
                Some(window) => break window,
                None if Instant::now() > end => {
                    return Err(Trouble::Failed("No app is in front.".into()));
                }
                None => listen(Duration::from_millis(15)),
            }
        };
        let pid = system::app_of(front);
        match self.only {
            Some(only) if only == pid => Ok(front),
            Some(_) => Err(Trouble::LostFocus("another app".into())),
            None if !system::is_own(pid) => Ok(front),
            None => {
                let mut others = system::app_windows().into_iter();
                let is_next =
                    |it: &HWND| !system::is_own(system::app_of(*it)) && !system::is_minimized(*it);
                let next = others.find(is_next);
                next.ok_or_else(|| Trouble::Failed("No app is in front.".into()))
            }
        }
    }

    pub fn front(&mut self) -> Result<Front, Trouble> {
        let handle = self.front_window()?;
        let pid = system::app_of(handle);
        if system::is_above_us(pid) {
            return Err(Trouble::NotPermitted(ABOVE_US.into()));
        }
        let root = self.uia.window(handle)?;
        let window = self.windows.describe(handle, Some(&root));
        let popups = popups(handle);
        let menus = popups.iter().filter_map(|it| self.uia.window(*it).ok());
        Ok(Front {
            app: window.app.clone(),
            handle,
            area: system::seen(handle).unwrap_or_default(),
            scale: system::scale(handle),
            browser: self.windows.is_browser(pid),
            focus: self.uia.focus().ok(),
            menus: menus.collect(),
            popups,
            root,
            window,
        })
    }

    pub fn read(&self, front: &Front) -> Result<Reading, Trouble> {
        let limits = Limits {
            until: Instant::now() + LOOK,
            most: MOST_NODES,
            all: false,
        };
        let roots = Roots {
            first: &front.root,
            menus: &front.menus,
            focus: front.focus.as_ref(),
            scale: front.scale,
            browser: front.browser,
        };
        Ok(read(&self.uia, &roots, &limits)?)
    }

    /// Reads, and gives an app that was never asked before the time to get ready.
    fn read_awake(&mut self, front: &Front) -> Result<Reading, Trouble> {
        let mut read = self.read(front)?;
        if self.awake.contains(&front.app.pid) {
            return Ok(read);
        }
        let end = Instant::now() + WAKING;
        while !is_ready(&read.nodes, front.browser) && Instant::now() < end {
            match &self.watch {
                Some(watch) => drop(watch.listen(Duration::from_millis(100))),
                None => listen(Duration::from_millis(100)),
            }
            read = self.read(front)?;
        }
        self.awake.push(front.app.pid);
        Ok(read)
    }

    /// Listens to this window from now on.
    fn watch(&mut self, pid: u32, window: HWND) {
        if self.watch.as_ref().is_none_or(|it| !it.is_for(pid, window)) {
            // The old one ends first, because both use the same place of this thread.
            self.watch = None;
            self.watch = Some(Watch::new(&self.uia, pid, window));
        }
    }

    pub fn look(&mut self, picture: bool) -> Result<Look, Trouble> {
        let front = self.front()?;
        self.watch(front.app.pid, front.handle);
        // At the same time as the controls are read, so that both show the same moment.
        let shot = picture.then(|| picture::take(front.handle, &front.popups, front.scale, None));
        let read = self.read_awake(&front)?;
        let (chosen, cut) = tree::choose(&read.nodes, MOST_CONTROLS);
        let alone = matching::alone(&read.nodes, &chosen);
        let elements = chosen.iter().zip(alone);
        let elements = elements.map(|((index, _), alone)| (read.elements[*index].clone(), alone));
        let elements = elements.collect();
        self.number += 1;
        let shot = shot.and_then(picture::Coming::wait);
        let look = Look {
            number: self.number,
            front: front.app.clone(),
            window: Some(Window {
                address: self.windows.address(front.app.pid, &read),
                ..front.window.clone()
            }),
            others: self.windows.others(&self.uia, front.handle, self.only),
            controls: chosen.into_iter().map(|(_, control)| control).collect(),
            cut: cut || !read.complete,
            selection: selection(&front),
            picture: shot.as_ref().map(|it| it.picture.clone()),
        };
        self.keep(&look, elements, shot);
        Ok(look)
    }

    fn keep(&mut self, look: &Look, controls: Vec<(Element, bool)>, shot: Option<Shot>) {
        for old in &mut self.kept {
            old.pixels = None;
        }
        self.kept.push_back(Kept {
            number: look.number,
            window: look.window.as_ref().map_or(Place::default(), |it| it.place),
            controls,
            pixels: shot.map(|it| (it.pixels, it.area)),
        });
        if self.kept.len() > LOOKS_KEPT {
            self.kept.pop_front();
        }
    }

    pub fn remember(&self, id: ControlId, look: &Look) -> Result<Remembered, Trouble> {
        let position = look.controls.iter().position(|it| it.id == id);
        let position = position.ok_or(Trouble::Gone)?;
        let kept = self.kept.iter().find(|it| it.number == look.number);
        let known = kept.and_then(|it| it.controls.get(position));
        let window = || look.window.as_ref().map_or(Place::default(), |it| it.place);
        Ok(Remembered {
            control: look.controls[position].clone(),
            window: kept.map_or_else(window, |it| it.window),
            alone: known.is_some_and(|it| it.1),
            element: known.map(|it| it.0.clone()),
        })
    }

    pub fn find(&mut self, action: &Action, look: &Look) -> Result<Target, Trouble> {
        let aim = self.aim(action, look)?;
        let found = self.search(action, aim)?;
        let target = found.target.clone();
        self.found = Some(found);
        Ok(target)
    }

    pub fn act(&mut self, approved: &Approved, signal: &Signal) -> Result<Option<String>, Trouble> {
        signal.check()?;
        let judged = self.found.take().ok_or(Trouble::Gone)?;
        // An approval for something that was found earlier, or for another action, says nothing about this.
        if judged.action != *approved.action() || judged.target != *approved.target() {
            return Err(Trouble::Gone);
        }
        // The person may have taken a while to say yes.
        let now = self.search(approved.action(), judged.aim)?;
        if !matching::still_counts(approved.target(), &now.target) {
            return Err(Trouble::Gone);
        }
        if let Some(window) = now.window {
            self.watch(now.target.app.pid, window);
        }
        let before = self.watch.as_ref().map(|it| it.listen(Duration::ZERO));
        let sources = before.unwrap_or_default().into_iter().map(|it| it.1);
        self.acted = Some((Instant::now(), sources.collect()));
        self.carry_out(&now, signal)
    }

    pub fn settle(&mut self, limit: Duration) -> Settled {
        let start = Instant::now();
        let end = start + limit;
        let (since, before) = self.acted.take().unwrap_or((start, Vec::new()));
        let mut quiet = Quiet::since(since, &before);
        while Instant::now() < end {
            if let Ok(window) = self.front_window() {
                let pid = system::app_of(window);
                if self.watch.as_ref().is_none_or(|it| !it.is_for(pid, window)) {
                    // Another window came to the front. It has to come to rest too.
                    self.watch(pid, window);
                    quiet = Quiet::since(Instant::now(), &[]);
                }
            }
            let now = Instant::now();
            let wait = quiet.left(now).min(end.saturating_duration_since(now));
            match &self.watch {
                Some(watch) => {
                    for (at, source) in watch.listen(wait) {
                        quiet.changed(source, at);
                    }
                }
                None => listen(wait),
            }
            if quiet.left(Instant::now()).is_zero() {
                if self.has_finished() {
                    return Settled::Quiet;
                }
                quiet = Quiet::since(Instant::now(), &before);
            }
        }
        Settled::StillMoving
    }

    /// Nobody has asked anything for this long.
    pub fn rest(&mut self, idle: Duration) {
        const LONG: Duration = Duration::from_secs(60);
        listen(Duration::ZERO);
        if idle > LONG {
            self.watch = None;
        }
    }

    /// Whether the app in front has taken in everything it was sent and is not loading a page.
    fn has_finished(&mut self) -> bool {
        let Ok(window) = self.front_window() else {
            return true;
        };
        let pid = system::app_of(window);
        // One that runs as administrator answers nobody, and waiting for it changes nothing.
        system::is_above_us(pid)
            || has_kept_up(window, ANSWER) && !self.windows.is_loading(&self.uia, window, pid)
    }
}

/// What is selected, unless it is in a password field.
fn selection(front: &Front) -> Option<String> {
    let focus = front.focus.as_ref()?;
    if is_secret(focus, front.scale) {
        return None;
    }
    let text = focus.selected_text(LONGEST_SELECTION + 1)?;
    (!text.is_empty()).then(|| cut(&text, LONGEST_SELECTION))
}
