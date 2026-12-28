//! The Mac, as the task loop sees it.
//!
//! What decides something (which controls to show, whether it is still the same one, when an app is done) only computes and is
//! tested without a screen: `tree`, `matching`, `around`, `page`, `keys`, `quiet`, `pixels`. The rest talks to the system.

mod act;
mod around;
mod arrange;
mod ax;
mod dials;
mod find;
mod input;
mod keys;
mod kind;
mod layout;
mod matching;
mod menu;
#[cfg(test)]
mod on_screen;
mod page;
mod picture;
mod pixels;
mod quiet;
mod read;
mod system;
mod tree;
mod wake;
mod watch;
mod window;

use crate::permissions::{Permission, granted};
use ax::{ANSWER, Element, Failed};
use find::Found;
use openctrl_core::App;
use openctrl_core::action::Action;
use openctrl_core::safety::Approved;
use openctrl_core::screen::{
    Control, ControlId, Desktop, Look, Place, Running, Settled, Signal, Target, Trouble, Window,
};
use picture::Shot;
use pixels::Pixels;
use quiet::{Quiet, Source};
use read::{Limits, Reading};
use std::collections::VecDeque;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};
use wake::Wake;
use watch::{Watch, listen};
use window::Windows;

pub use input::marker;

/// As many as the AI gets at once.
const MOST_CONTROLS: usize = 150;
/// For one look at a window, whatever is in it.
const LOOK: Duration = Duration::from_secs(1);
const MOST_NODES: usize = 3000;
const LONGEST_SELECTION: usize = 4000;
/// An AI may still name a control from a few looks ago.
const LOOKS_KEPT: usize = 4;

/// Reads the apps on this Mac and works in them. Belongs to the thread that made it.
pub struct Mac {
    number: u64,
    windows: Windows,
    kept: VecDeque<Kept>,
    found: Option<Found>,
    wake: Wake,
    watch: Option<Watch>,
    /// When something was last done, and what had been moving by itself until then.
    acted: Option<(Instant, Vec<Source>)>,
    /// Found once, because that takes a moment.
    apps: Vec<App>,
    english: Vec<(u32, bool)>,
    /// Tests see and touch no other app than this one.
    only: Option<u32>,
}

/// What belongs to a look but is of no use to anybody else.
struct Kept {
    number: u64,
    window: Place,
    /// Of each control, in the order of the look: the element, and whether no other one was called the same.
    controls: Vec<(Element, bool)>,
    /// Of the newest look only, because it is large.
    pixels: Option<(Pixels, Place)>,
}

/// The app in front.
struct Front {
    app: Running,
    element: Element,
    window: Option<(Element, Window)>,
    focus: Option<Element>,
    /// That belong to the app and not to a window, such as after a right click.
    menus: Vec<Element>,
}

impl Mac {
    /// `notes` is a file in openctrl's own folder. It lists the apps that openctrl has switched to show their controls, so that
    /// this can be taken back after a crash.
    pub fn new(notes: &Path) -> Mac {
        ax::limit_answers(ANSWER);
        Mac {
            number: 0,
            windows: Windows::default(),
            kept: VecDeque::new(),
            found: None,
            wake: Wake::new(notes),
            watch: None,
            acted: None,
            apps: Vec::new(),
            english: Vec::new(),
            only: None,
        }
    }

    fn front_pid(&self) -> Result<u32, Trouble> {
        let nobody = || Trouble::LostFocus("another app".into());
        match self.only {
            Some(only) => system::is_front(only).then_some(only).ok_or_else(nobody),
            None => {
                system::front_pid().ok_or_else(|| Trouble::Failed("No app is in front.".into()))
            }
        }
    }

    fn front(&mut self) -> Result<Front, Trouble> {
        if !granted(Permission::ControlApps) {
            return Err(Failed::NotPermitted.into());
        }
        let pid = self.front_pid()?;
        let app = system::running(pid);
        let element = Element::app(pid);
        let window = match element.get("AXFocusedWindow") {
            Err(failed @ (Failed::NoAnswer | Failed::NotPermitted)) => return Err(failed.into()),
            answer => answer.ok().and_then(ax::Value::one),
        };
        let window = window.or_else(|| element.one("AXMainWindow"));
        let window = match window {
            Some(window) => {
                let described = self.windows.describe(&window, &app)?;
                Some((window, described))
            }
            None => None,
        };
        Ok(Front {
            focus: element.one("AXFocusedUIElement"),
            menus: menus(&element),
            app,
            element,
            window,
        })
    }

    fn read(window: &Element, front: &Front) -> Result<Reading, Trouble> {
        let limits = Limits {
            until: Instant::now() + LOOK,
            most: MOST_NODES,
            all: false,
        };
        Ok(read::read_all(
            window,
            &front.menus,
            front.focus.as_ref(),
            &limits,
        )?)
    }

    /// Listens to this app from now on.
    fn watch(&mut self, pid: u32) {
        if self.watch.as_ref().is_none_or(|it| it.pid != pid) {
            self.watch = Watch::new(pid);
        }
    }

    fn keep(&mut self, look: &Look, controls: Vec<(Element, bool)>, shot: Option<Shot>) {
        for old in &mut self.kept {
            old.pixels = None;
        }
        self.kept.push_back(Kept {
            number: look.number,
            window: look.window.as_ref().map_or(Place::default(), |it| it.place),
            controls,
            pixels: shot.map(|it| (it.pixels, it.picture.place)),
        });
        if self.kept.len() > LOOKS_KEPT {
            self.kept.pop_front();
        }
    }

    /// Whether the app has taken in everything it was sent and is not loading a page.
    fn has_finished(&mut self, pid: u32) -> bool {
        match Element::app(pid).get("AXFocusedWindow") {
            Ok(ax::Value::One(window)) => !self.windows.is_loading(&window, pid),
            answer => answer != Err(Failed::NoAnswer),
        }
    }
}

impl Desktop for Mac {
    fn look(&mut self, picture: bool) -> Result<Look, Trouble> {
        let front = self.front()?;
        let shown = front.window.as_ref();
        self.wake.app(front.app.pid, shown.map(|it| &it.0));
        self.watch(front.app.pid);
        // At the same time as the controls are read, so that both show the same moment.
        let shot = shown.filter(|_| picture).map(|(_, window)| {
            let (pids, place) = ([front.app.pid, window.app.pid], window.place);
            thread::spawn(move || picture::capture(&pids, place))
        });
        self.number += 1;
        let mut look = Look {
            number: self.number,
            front: front.app.clone(),
            ..Look::default()
        };
        let mut elements = Vec::new();
        if let Some((element, mut window)) = front.window.clone() {
            let read = Mac::read(&element, &front)?;
            let (chosen, cut) = tree::choose(&read.nodes, MOST_CONTROLS);
            let alone = matching::alone(&read.nodes, &chosen);
            elements = chosen
                .iter()
                .zip(alone)
                .map(|((index, _), alone)| (read.elements[*index].clone(), alone))
                .collect();
            window.address = self.windows.address(&front.app, &read);
            look.window = Some(window);
            look.controls = chosen.into_iter().map(|(_, control)| control).collect();
            look.cut = cut || !read.complete;
        }
        let shot = shot.and_then(|it| it.join().ok().flatten());
        look.picture = shot.as_ref().map(|it| it.picture.clone());
        look.selection = front.focus.as_ref().and_then(selection);
        let front_window = front.window.as_ref().map(|it| &it.0);
        look.others = self.windows.others(front_window, self.only);
        self.keep(&look, elements, shot);
        Ok(look)
    }

    fn find(&mut self, action: &Action, look: &Look) -> Result<Target, Trouble> {
        let aim = self.aim(action, look)?;
        let found = self.search(action, aim)?;
        let target = found.target.clone();
        self.found = Some(found);
        Ok(target)
    }

    fn act(&mut self, approved: Approved, signal: &Signal) -> Result<Option<String>, Trouble> {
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
        self.watch(now.target.app.pid);
        let before = self.watch.as_ref().map(|it| it.listen(Duration::ZERO));
        let sources = before.unwrap_or_default().into_iter().map(|it| it.1);
        self.acted = Some((Instant::now(), sources.collect()));
        self.carry_out(&now, signal)
    }

    fn settle(&mut self, limit: Duration) -> Settled {
        let start = Instant::now();
        let end = start + limit;
        let (since, before) = self.acted.take().unwrap_or((start, Vec::new()));
        let mut quiet = Quiet::since(since, &before);
        while Instant::now() < end {
            if let Ok(pid) = self.front_pid()
                && self.watch.as_ref().is_none_or(|it| it.pid != pid)
            {
                // Another app came to the front. It has to come to rest too.
                self.watch(pid);
                quiet = Quiet::since(Instant::now(), &[]);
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
                let pid = self.watch.as_ref().map(|it| it.pid);
                if pid.is_none_or(|it| self.has_finished(it)) {
                    return Settled::Quiet;
                }
                quiet = Quiet::since(Instant::now(), &before);
            }
        }
        Settled::StillMoving
    }
}

/// The menus that are open beside the windows. The menu bar is not one of them.
fn menus(app: &Element) -> Vec<Element> {
    let mut children = app.many("AXChildren");
    children.retain(|it| it.text("AXRole").as_deref() == Some("AXMenu"));
    children
}

/// What is selected, unless it is in a password field.
fn selection(focus: &Element) -> Option<String> {
    let role = focus.text("AXRole")?;
    let subrole = focus.text("AXSubrole").unwrap_or_default();
    let name = focus
        .text("AXDescription")
        .or_else(|| focus.text("AXTitle"));
    let (role, _) = kind::kind(&role, &subrole, "");
    if kind::is_password(role, &subrole, &name.unwrap_or_default()) {
        return None;
    }
    let text = focus.text("AXSelectedText")?;
    (!text.is_empty()).then(|| kind::cut(&text, LONGEST_SELECTION))
}

/// A control of a look, and what this Mac knows about it besides.
#[derive(Clone)]
struct Remembered {
    control: Control,
    window: Place,
    alone: bool,
    element: Option<Element>,
}

impl Mac {
    fn remember(&self, id: ControlId, look: &Look) -> Result<Remembered, Trouble> {
        let position = look.controls.iter().position(|it| it.id == id);
        let position = position.ok_or(Trouble::Gone)?;
        let kept = self.kept.iter().find(|it| it.number == look.number);
        let known = kept.and_then(|it| it.controls.get(position));
        Ok(Remembered {
            control: look.controls[position].clone(),
            window: kept.map_or_else(
                || look.window.as_ref().map_or(Place::default(), |it| it.place),
                |it| it.window,
            ),
            alone: known.is_some_and(|it| it.1),
            element: known.map(|it| it.0.clone()),
        })
    }
}
