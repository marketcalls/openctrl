//! What an action would reach right now.

use super::around::{self, Around};
use super::ax::{Element, Value};
use super::kind::{Part, tidy};
use super::matching::{self, Wanted};
use super::read::{Limits, Reading, overlap, read};
use super::tree::{above, control, is_usable, takes_text};
use super::{Front, MOST_NODES, Mac, Remembered, keys, layout, menu, system};
use openctrl_core::action::{Action, Keys};
use openctrl_core::screen::{
    Control, ControlId, Look, Place, Role, Running, Target, Trouble, Window, WindowId,
};
use openctrl_core::{App, Meaning, understand};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// For everything that belongs to one dialog or form.
const AROUND: Duration = Duration::from_secs(1);
/// For all menus of an app.
const MENUS: Duration = Duration::from_secs(2);

/// What is looked for, independent of the look it came from.
#[derive(Clone)]
pub enum Aim {
    App(App),
    Running(String),
    Page,
    /// Nothing in any window.
    Computer,
    Window(WindowId),
    /// The menu and the app and window it was meant for.
    Menu(Vec<String>, Here),
    /// Whatever the window shows.
    Front(Here),
    Point(f32, f32, Here),
    Control(Box<Remembered>, Here),
}

/// The app and the window of the look. Anything else in front is a reason to stop.
#[derive(Clone)]
pub struct Here {
    pid: u32,
    window: Option<WindowId>,
}

/// What was found, and the parts of the system that belong to it.
pub struct Found {
    pub action: Action,
    pub aim: Aim,
    pub target: Target,
    pub app: Element,
    pub window: Option<Element>,
    pub element: Option<Element>,
    /// Of the app that opens.
    pub path: Option<PathBuf>,
}

impl Mac {
    pub(super) fn aim(&mut self, action: &Action, look: &Look) -> Result<Aim, Trouble> {
        let here = Here {
            pid: look.front.pid,
            window: look.window.as_ref().map(|it| it.id),
        };
        let remembered = |id: &ControlId| {
            Ok(Aim::Control(
                Box::new(self.remember(*id, look)?),
                here.clone(),
            ))
        };
        match action {
            Action::OpenApp(name) => self.installed(name).map(Aim::App),
            Action::CloseApp(name) => Ok(Aim::Running(name.clone())),
            Action::OpenUrl(_) => Ok(Aim::Page),
            Action::FocusWindow(id) | Action::Arrange(id, _) => Ok(Aim::Window(*id)),
            Action::Adjust(_) => Ok(Aim::Computer),
            Action::Menu(names) => Ok(Aim::Menu(names.clone(), here)),
            Action::Scroll { control: None, .. } | Action::WaitFor(..) => Ok(Aim::Front(here)),
            Action::ClickAt { x, y } => Ok(Aim::Point(*x, *y, here)),
            Action::Press(id)
            | Action::DoubleClick(id)
            | Action::RightClick(id)
            | Action::SetValue(id, _)
            | Action::Type(id, _)
            | Action::Key(id, _)
            | Action::ReadText(id)
            | Action::Scroll {
                control: Some(id), ..
            } => remembered(id),
            // Both need the real pointer, which belongs to the person. An event for one app alone does not do it.
            Action::Hover(_) => Err(Trouble::Failed(
                "openctrl cannot rest the pointer on something on this Mac yet.".into(),
            )),
            Action::Drag { .. } => Err(Trouble::Failed(
                "openctrl cannot drag on this Mac yet.".into(),
            )),
        }
    }

    pub(super) fn search(&mut self, action: &Action, aim: Aim) -> Result<Found, Trouble> {
        match &aim {
            Aim::App(app) => {
                let (_, id) = system::describe(&app.path);
                let id = id.unwrap_or_else(|| app.path.to_string_lossy().into_owned());
                let app_target = Target {
                    app: Running {
                        name: app.name.clone(),
                        id,
                        pid: 0,
                    },
                    ..Target::default()
                };
                let path = Some(app.path.clone());
                Ok(without_window(action, aim, app_target, path))
            }
            Aim::Page => {
                let browser = system::chosen_browser();
                let (name, id) = browser.as_deref().map(system::describe).unwrap_or_default();
                let target = Target {
                    app: Running {
                        name: name.unwrap_or_default(),
                        id: id.unwrap_or_default(),
                        pid: 0,
                    },
                    ..Target::default()
                };
                Ok(without_window(action, aim, target, None))
            }
            Aim::Computer => Ok(without_window(action, aim, Target::default(), None)),
            Aim::Running(name) => {
                let mut apps = system::running_apps(name);
                apps.retain(|it| {
                    it.pid != std::process::id() && self.only.is_none_or(|only| only == it.pid)
                });
                let app = match (apps.pop(), apps.is_empty()) {
                    (Some(app), true) => app,
                    (Some(_), false) => return Err(Trouble::Several),
                    (None, _) => return Err(Trouble::Failed("This app is not running.".into())),
                };
                let target = Target {
                    app,
                    ..Target::default()
                };
                Ok(without_window(action, aim, target, None))
            }
            Aim::Window(id) => {
                let element = self.windows.element(*id).cloned().ok_or(Trouble::Gone)?;
                self.window(action, aim, element)
            }
            Aim::Menu(names, here) => {
                let (names, front) = (names.clone(), self.expect(here)?);
                let end = Instant::now() + MENUS;
                let item = menu::with_names(&front.element, &names, end)?;
                let mut found = self.whole_window(action, aim, &front)?;
                found.target.language = self.language(&front);
                if !item.enabled {
                    return Err(switched_off());
                }
                found.target.menu_item = item.path;
                found.element = Some(item.element);
                Ok(found)
            }
            Aim::Front(here) => {
                let front = self.expect(here)?;
                self.whole_window(action, aim, &front)
            }
            Aim::Point(x, y, here) => {
                let (x, y, front) = (*x, *y, self.expect(here)?);
                self.point(action, aim, &front, x, y)
            }
            Aim::Control(remembered, here) => {
                let (remembered, front) = (remembered.clone(), self.expect(here)?);
                self.control(action, aim, &front, &remembered)
            }
        }
    }

    /// The app in front, if it is still the one that was looked at, with the same window.
    fn expect(&mut self, here: &Here) -> Result<Front, Trouble> {
        let front = self.front()?;
        let window = front.window.as_ref().map(|it| &it.1);
        if front.app.pid != here.pid {
            return Err(Trouble::LostFocus(front.app.name));
        }
        if window.map(|it| it.id) != here.window {
            let title = window.map_or(front.app.name.clone(), |it| it.title.clone());
            return Err(Trouble::LostFocus(title));
        }
        Ok(front)
    }

    fn installed(&mut self, name: &str) -> Result<App, Trouble> {
        for again in [false, true] {
            if again || self.apps.is_empty() {
                // One may have been installed since the last time.
                self.apps = crate::apps::installed();
            }
            match understand(&format!("open {name}"), &self.apps) {
                Meaning::Open(app) => return Ok(app),
                Meaning::Several(_) => return Err(Trouble::Several),
                _ => {}
            }
        }
        Err(Trouble::Failed(
            "There is no app with this name on this Mac.".into(),
        ))
    }

    fn window(&mut self, action: &Action, aim: Aim, element: Element) -> Result<Found, Trouble> {
        let pid = element.pid().ok_or(Trouble::Gone)?;
        let app = system::running(pid);
        let mut window = self.windows.describe(&element, &app)?;
        let end = Instant::now() + AROUND;
        window.address = self.windows.address_from_outside(&element, &app, end);
        Ok(Found {
            action: action.clone(),
            aim,
            target: Target {
                app,
                window: Some(window),
                ..Target::default()
            },
            app: Element::app(pid),
            window: Some(element),
            element: None,
            path: None,
        })
    }

    /// For what concerns the window and none of its controls. Still tells the message or form in it, because a menu can send it.
    fn whole_window(&mut self, action: &Action, aim: Aim, front: &Front) -> Result<Found, Trouble> {
        let mut found = empty(action, aim, front);
        if let Some((element, window)) = &front.window {
            let read = Mac::read(element, front)?;
            let focus = read.nodes.iter().position(|it| it.focused);
            found.target.around = words_around(&read, focus.unwrap_or(0), window)?;
            found.target.window = Some(Window {
                address: self.windows.address(&front.app, &read),
                ..window.clone()
            });
        }
        Ok(found)
    }

    fn point(
        &mut self,
        action: &Action,
        aim: Aim,
        front: &Front,
        x: f32,
        y: f32,
    ) -> Result<Found, Trouble> {
        let mut found = empty(action, aim, front);
        let (element, window) = front.window.as_ref().ok_or(Trouble::Gone)?;
        let dot = Place {
            x,
            y,
            width: 1.0,
            height: 1.0,
        };
        if overlap(window.place, dot).is_none() {
            return Err(Trouble::Failed(
                "This point is outside of the window.".into(),
            ));
        }
        let read = Mac::read(element, front)?;
        let hit = front.element.at(x, y).ok();
        let mut next = hit;
        let mut index = None;
        // The part that was hit can be too small to be in the list. Then what is around it is.
        for _ in 0..10 {
            let Some(element) = next else { break };
            index = read.elements.iter().position(|it| *it == element);
            if index.is_some() {
                break;
            }
            next = element.one("AXParent");
        }
        let index = index.unwrap_or(0);
        let mut near = std::iter::once(index).chain(above(&read.nodes, index));
        let usable = near.find(|&it| {
            let role = read.nodes[it].role;
            is_usable(role) || role == Role::Row
        });
        found.target.control = usable.map(|it| control(&read.nodes, it, ControlId(0)));
        self.fill(&mut found, front, &read, usable.unwrap_or(index), window)?;
        Ok(found)
    }

    fn control(
        &mut self,
        action: &Action,
        aim: Aim,
        front: &Front,
        remembered: &Remembered,
    ) -> Result<Found, Trouble> {
        let mut found = empty(action, aim, front);
        let (element, window) = front.window.as_ref().ok_or(Trouble::Gone)?;
        let read = Mac::read(element, front)?;
        let same = remembered.element.as_ref();
        let wanted = Wanted {
            control: &remembered.control,
            window: remembered.window,
            alone: remembered.alone,
            element: same.and_then(|same| read.elements.iter().position(|it| it == same)),
        };
        let index = matching::find(&read.nodes, window.place, &wanted)?;
        let id = remembered.control.id;
        found.target.control = Some(control(&read.nodes, index, id));
        found.element = Some(read.elements[index].clone());
        self.fill(&mut found, front, &read, index, window)?;
        let keys = match action {
            Action::Key(_, keys) => Some(keys.clone()),
            Action::Type(_, text) if keys::pieces(text).contains(&keys::Piece::Return) => {
                Some(Keys {
                    key: "return".into(),
                    ..Keys::default()
                })
            }
            _ => None,
        };
        if let Some(keys) = keys {
            found.target.pressed_by_key = pressed(&keys, &read, index, element);
            found.target.menu_item = shortcut(&keys, &front.element)?;
        }
        Ok(found)
    }

    /// Everything about the surroundings of the control at `index`.
    fn fill(
        &mut self,
        found: &mut Found,
        front: &Front,
        read: &Reading,
        index: usize,
        window: &Window,
    ) -> Result<(), Trouble> {
        found.target.around = words_around(read, index, window)?;
        let nodes = &read.nodes;
        let mut pages = above(nodes, index).filter(|&it| nodes[it].part == Part::Page);
        let page = pages.next();
        // The address of the page that the control is on, which can be another one than the first in the window.
        let outer = pages.last().or(page);
        found.target.window = Some(Window {
            address: match outer {
                Some(outer) => {
                    let address = &nodes[outer].address;
                    Some(address.clone().ok_or(openctrl_core::screen::Unreadable))
                }
                None => self.windows.address(&front.app, read),
            },
            ..window.clone()
        });
        found.target.language = match page {
            Some(page) => {
                let said = read.elements[page].text("AXLanguage").unwrap_or_default();
                let texts = nodes[page..nodes[page].end].iter();
                around::language(&said, texts.map(|it| it.name.as_str()))
            }
            None => self.language(front),
        };
        Ok(())
    }

    /// The menu bar shows in which language an app really is. Its files only show in which ones it could be.
    fn language(&mut self, front: &Front) -> Option<String> {
        let pid = front.app.pid;
        let known = self.english.iter().find(|it| it.0 == pid);
        let english = known.map(|it| it.1).unwrap_or_else(|| {
            let english = around::is_english(&menu::bar(&front.element));
            self.english.push((pid, english));
            english
        });
        english.then(|| "en".into())
    }
}

fn empty(action: &Action, aim: Aim, front: &Front) -> Found {
    Found {
        action: action.clone(),
        aim,
        target: Target {
            app: front.app.clone(),
            window: front.window.as_ref().map(|it| it.1.clone()),
            ..Target::default()
        },
        app: front.element.clone(),
        window: front.window.as_ref().map(|it| it.0.clone()),
        element: None,
        path: None,
    }
}

fn without_window(action: &Action, aim: Aim, target: Target, path: Option<PathBuf>) -> Found {
    Found {
        action: action.clone(),
        aim,
        app: Element::app(target.app.pid),
        target,
        window: None,
        element: None,
        path,
    }
}

pub fn switched_off() -> Trouble {
    Trouble::Failed("This control is switched off.".into())
}

/// Everything in the dialog, form or message around this control, also what is scrolled out of view.
fn words_around(read_: &Reading, index: usize, window: &Window) -> Result<Vec<String>, Trouble> {
    let nodes = &read_.nodes;
    let found = around::around(nodes, index).or_else(|| {
        window.dialog.then_some(Around {
            root: 0,
            certain: true,
        })
    });
    let Some(Around { root, certain }) = found else {
        return Ok(Vec::new());
    };
    let limits = Limits {
        until: Instant::now() + AROUND,
        most: MOST_NODES,
        all: true,
    };
    let whole = read(&read_.elements[root], None, &limits)?;
    if certain && !whole.complete {
        // Half of a question is not enough to judge the answer.
        return Err(Trouble::NoAnswer);
    }
    let mut words = around::words(&whole.nodes, 0);
    let hint = tidy(&nodes[index].hint, 500);
    if !hint.is_empty() && !words.contains(&hint) {
        words.push(hint);
    }
    Ok(words)
}

/// What Return or Space press while the control at `index` has the focus.
fn pressed(keys: &Keys, read_: &Reading, index: usize, window: &Element) -> Option<Control> {
    let nodes = &read_.nodes;
    if keys.main || keys.alt || keys.other {
        return None;
    }
    let pressed = match keys.key.to_lowercase().as_str() {
        "return" => {
            let default = window.one("AXDefaultButton");
            let listed = default
                .as_ref()
                .and_then(|default| read_.elements.iter().position(|it| it == default));
            let found = around::pressed_by_return(nodes, index, listed);
            if found.is_none() && listed.is_none() && nodes[index].role != Role::TextArea {
                // It is there but out of view.
                return default.and_then(|it| alone(&it));
            }
            found
        }
        "space" | " " => {
            let role = nodes[index].role;
            (is_usable(role) && !takes_text(role)).then_some(index)
        }
        _ => None,
    };
    pressed.map(|it| control(nodes, it, ControlId(0)))
}

/// A control that is not in the list, read by itself.
fn alone(element: &Element) -> Option<Control> {
    let limits = Limits {
        until: Instant::now() + super::ax::ANSWER,
        most: 20,
        all: true,
    };
    let read = read(element, None, &limits).ok()?;
    Some(control(&read.nodes, 0, ControlId(0)))
}

fn shortcut(keys: &Keys, app: &Element) -> Result<Vec<String>, Trouble> {
    if !keys::may_be_a_shortcut(keys) {
        return Ok(Vec::new());
    }
    let layout = layout::current().ok_or_else(unknown_keyboard)?;
    let item = menu::with_shortcut(app, keys, &layout, Instant::now() + MENUS)?;
    Ok(item.map_or(Vec::new(), |it| it.path))
}

pub fn unknown_keyboard() -> Trouble {
    Trouble::Failed("The keyboard of this Mac could not be read.".into())
}

/// Whether the focus is on this element or on something inside it.
pub fn is_inside(inner: &Element, outer: &Element) -> bool {
    let mut next = Some(inner.clone());
    for _ in 0..12 {
        let Some(element) = next else { return false };
        if element == *outer {
            return true;
        }
        next = match element.get("AXParent") {
            Ok(Value::One(parent)) => Some(parent),
            _ => None,
        };
    }
    false
}
