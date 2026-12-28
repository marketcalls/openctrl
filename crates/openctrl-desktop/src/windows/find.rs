//! What an action would reach right now.

use super::apps;
use super::around::{self, Around};
use super::desk::{AROUND, Desk, Front, MOST_NODES, Remembered};
use super::keys::{Piece, may_be_a_shortcut, pieces};
use super::kind::{Part, tidy};
use super::matching::{self, Wanted};
use super::menu::{self, How};
use super::names::DIALOG;
use super::points::Area;
use super::post::on_keyboard;
use super::read::{Limits, Reading, Roots, read};
use super::system;
use super::tree::{above, control, is_usable, takes_text};
use super::uia::{ABOVE_US, ANSWER, Element, number};
use openctrl_core::action::{Action, Keys};
use openctrl_core::screen::{
    Control, ControlId, Look, Role, Running, Target, Trouble, Unreadable, Window, WindowId,
};
use openctrl_core::{App, Meaning, understand};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
use windows::Win32::UI::Accessibility::{
    UIA_CulturePropertyId, UIA_LegacyIAccessibleStatePropertyId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DC_HASDEFID, DM_GETDEFID, GetDlgItem, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
};

/// For all menus of an app.
const MENUS: Duration = Duration::from_secs(2);
const STATE_DEFAULT: i32 = 0x100;

/// What is looked for, independent of the look it came from.
#[derive(Clone)]
pub enum Aim {
    App(App),
    Running(String),
    Page,
    /// The computer itself.
    Computer,
    Window(WindowId),
    /// The menu and the app and window it was meant for.
    Menu(Vec<String>, Here),
    /// Whatever the window shows.
    Front(Here),
    Point(f32, f32, Here),
    /// And where a drag ends.
    Control(Box<Remembered>, Option<Box<Remembered>>, Here),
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
    pub window: Option<HWND>,
    pub root: Option<Element>,
    pub element: Option<Element>,
    pub drop: Option<Element>,
    pub menu: Option<How>,
    /// Of the app that opens.
    pub path: Option<PathBuf>,
}

impl Desk {
    pub fn aim(&mut self, action: &Action, look: &Look) -> Result<Aim, Trouble> {
        let here = Here {
            pid: look.front.pid,
            window: look.window.as_ref().map(|it| it.id),
        };
        let remembered = |id: &ControlId| self.remember(*id, look).map(Box::new);
        match action {
            Action::OpenApp(name) => self.installed(name).map(Aim::App),
            Action::CloseApp(name) => Ok(Aim::Running(name.clone())),
            Action::OpenUrl(_) => Ok(Aim::Page),
            Action::Adjust(_) => Ok(Aim::Computer),
            Action::FocusWindow(id) | Action::Arrange(id, _) => Ok(Aim::Window(*id)),
            Action::Menu(names) => Ok(Aim::Menu(names.clone(), here)),
            Action::Scroll { control: None, .. } | Action::WaitFor(..) => Ok(Aim::Front(here)),
            Action::ClickAt { x, y } => Ok(Aim::Point(*x, *y, here)),
            Action::Drag { from, to } => {
                Ok(Aim::Control(remembered(from)?, Some(remembered(to)?), here))
            }
            Action::Press(id)
            | Action::DoubleClick(id)
            | Action::RightClick(id)
            | Action::Hover(id)
            | Action::SetValue(id, _)
            | Action::Type(id, _)
            | Action::Key(id, _)
            | Action::ReadText(id)
            | Action::Scroll {
                control: Some(id), ..
            } => Ok(Aim::Control(remembered(id)?, None, here)),
        }
    }

    pub fn search(&mut self, action: &Action, aim: Aim) -> Result<Found, Trouble> {
        match &aim {
            Aim::App(app) => {
                let target = Running {
                    name: app.name.clone(),
                    id: apps::id(&app.path).unwrap_or_default(),
                    pid: 0,
                };
                let path = Some(app.path.clone());
                Ok(Found {
                    path,
                    ..without_window(action, aim, target)
                })
            }
            Aim::Page => Ok(without_window(action, aim, system::chosen_browser())),
            Aim::Computer => Ok(without_window(action, aim, Running::default())),
            Aim::Running(name) => {
                let app = self.running(name)?;
                Ok(without_window(action, aim, app))
            }
            Aim::Window(id) => {
                let window = self.windows.handle(*id).ok_or(Trouble::Gone)?;
                self.window(action, aim, window)
            }
            Aim::Menu(names, here) => {
                let (names, front) = (names.clone(), self.expect(here)?);
                let read = self.read(&front)?;
                let end = Instant::now() + MENUS;
                let item = menu::with_names(front.handle, &read, &names, end)?;
                let mut found = self.whole_window(action, aim, &front, &read)?;
                found.target.language = self.language(&front, &read);
                if !item.enabled {
                    return Err(switched_off());
                }
                found.target.menu_item = item.path;
                found.menu = Some(item.how);
                Ok(found)
            }
            Aim::Front(here) => {
                let front = self.expect(here)?;
                let read = self.read(&front)?;
                self.whole_window(action, aim, &front, &read)
            }
            Aim::Point(x, y, here) => {
                let (x, y, front) = (*x, *y, self.expect(here)?);
                self.point(action, aim, &front, x, y)
            }
            Aim::Control(remembered, drop, here) => {
                let (one, other) = (remembered.clone(), drop.clone());
                let front = self.expect(here)?;
                self.control(action, aim, &front, &one, other.as_deref())
            }
        }
    }

    /// The app in front, if it is still the one that was looked at, with the same window.
    fn expect(&mut self, here: &Here) -> Result<Front, Trouble> {
        let front = self.front()?;
        if front.app.pid != here.pid {
            return Err(Trouble::LostFocus(front.app.name));
        }
        if Some(front.window.id) != here.window {
            return Err(Trouble::LostFocus(front.window.title));
        }
        Ok(front)
    }

    fn installed(&mut self, name: &str) -> Result<App, Trouble> {
        for again in [false, true] {
            if again || self.apps.is_empty() {
                // One may have been installed since the last time.
                self.apps = apps::installed();
            }
            match understand(&format!("open {name}"), &self.apps) {
                Meaning::Open(app) => return Ok(app),
                Meaning::Several(_) => return Err(Trouble::Several),
                _ => {}
            }
        }
        Err(Trouble::Failed(
            "There is no app with this name on this computer.".into(),
        ))
    }

    /// The one running app that a person calls so.
    fn running(&mut self, name: &str) -> Result<Running, Trouble> {
        let mut found = system::called(&mut self.windows.programs, name);
        found.retain(|(app, _)| self.only.is_none_or(|only| only == app.pid));
        let app = match (found.pop(), found.is_empty()) {
            (Some((app, _)), true) => app,
            (Some(_), false) => return Err(Trouble::Several),
            (None, _) => return Err(Trouble::Failed("This app is not running.".into())),
        };
        if system::is_above_us(app.pid) {
            return Err(Trouble::NotPermitted(ABOVE_US.into()));
        }
        Ok(app)
    }

    fn window(&mut self, action: &Action, aim: Aim, window: HWND) -> Result<Found, Trouble> {
        let pid = system::app_of(window);
        if system::is_above_us(pid) {
            return Err(Trouble::NotPermitted(ABOVE_US.into()));
        }
        let mut described = self.windows.describe(window, None);
        let end = Instant::now() + AROUND;
        described.address = self
            .windows
            .address_from_outside(&self.uia, window, pid, end);
        let mut found = without_window(action, aim, described.app.clone());
        found.target.window = Some(described);
        found.window = Some(window);
        Ok(found)
    }

    /// For what concerns the window and none of its controls. Still tells the message or form in it, because a menu can send
    /// it.
    fn whole_window(
        &mut self,
        action: &Action,
        aim: Aim,
        front: &Front,
        read: &Reading,
    ) -> Result<Found, Trouble> {
        let mut found = with_window(action, aim, front);
        let focus = read.nodes.iter().position(|it| it.focused);
        found.target.around = self.words_around(front, read, focus.unwrap_or(0))?;
        found.target.window = Some(Window {
            address: self.windows.address(front.app.pid, read),
            ..front.window.clone()
        });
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
        let mut found = with_window(action, aim, front);
        let pixel = front.scale.pixel(x, y);
        if !front.holds(system::at(pixel)) {
            return Err(match front.area.holds(pixel) {
                true => covered(),
                false => Trouble::Failed("This point is outside of the window.".into()),
            });
        }
        let read = self.read(front)?;
        let mut next = self.uia.at(pixel).ok();
        let mut index = None;
        // The part that was hit can be too small to be in the list. Then what is around it is.
        for _ in 0..10 {
            let Some(element) = next else { break };
            index = read.elements.iter().position(|it| *it == element);
            if index.is_some() {
                break;
            }
            next = self.uia.parent(&element);
        }
        let index = index.unwrap_or(0);
        let mut near = std::iter::once(index).chain(above(&read.nodes, index));
        let usable = near.find(|&it| {
            let role = read.nodes[it].role;
            is_usable(role) || role == Role::Row
        });
        found.target.control = usable.map(|it| control(&read.nodes, it, ControlId(0)));
        self.fill(&mut found, front, &read, usable.unwrap_or(index))?;
        Ok(found)
    }

    fn control(
        &mut self,
        action: &Action,
        aim: Aim,
        front: &Front,
        remembered: &Remembered,
        drop: Option<&Remembered>,
    ) -> Result<Found, Trouble> {
        let mut found = with_window(action, aim, front);
        let read = self.read(front)?;
        let index = again(&read, front, remembered)?;
        found.target.control = Some(control(&read.nodes, index, remembered.control.id));
        found.element = Some(read.elements[index].clone());
        if let Some(drop) = drop {
            let index = again(&read, front, drop)?;
            found.target.drop = Some(control(&read.nodes, index, drop.control.id));
            found.drop = Some(read.elements[index].clone());
        }
        self.fill(&mut found, front, &read, index)?;
        let keys = match action {
            Action::Key(_, keys) => Some(keys.clone()),
            Action::Type(_, text) if pieces(text).contains(&Piece::Return) => Some(Keys {
                key: "return".into(),
                ..Keys::default()
            }),
            _ => None,
        };
        if let Some(keys) = keys {
            found.target.pressed_by_key = self.pressed(&keys, front, &read, index);
            found.target.menu_item = shortcut(&keys, front, &read, index)?;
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
    ) -> Result<(), Trouble> {
        found.target.around = self.words_around(front, read, index)?;
        let nodes = &read.nodes;
        let mut pages = std::iter::once(index)
            .chain(above(nodes, index))
            .filter(|&it| nodes[it].part == Part::Page);
        let page = pages.next();
        // The address of the page that the control is on, which can be another one than the first in the window.
        let outer = pages.last().or(page);
        let address = match outer {
            Some(outer) => Some(nodes[outer].address.clone().ok_or(Unreadable)),
            None => self.windows.address(front.app.pid, read),
        };
        found.target.window = Some(Window {
            address,
            ..front.window.clone()
        });
        found.target.language = match page {
            Some(page) => {
                let texts = nodes[page..nodes[page].end].iter();
                let said = language_of(&read.elements[page]);
                around::language(&said, texts.map(|it| it.name.as_str()))
            }
            None => self.language(front, read),
        };
        Ok(())
    }

    /// The names of its menus and buttons show in which language an app really is.
    fn language(&mut self, front: &Front, read: &Reading) -> Option<String> {
        let pid = front.app.pid;
        let this = (pid, system::started(pid));
        if !self.english.contains(&this) {
            let nodes = &read.nodes;
            let is_page = |it: usize| nodes[it].part == Part::Page;
            // What stands on a page or in a list is in the language of whoever wrote it.
            let own = (0..nodes.len()).filter(|&it| {
                let role = nodes[it].role;
                is_usable(role)
                    && !takes_text(role)
                    && role != Role::Link
                    && !above(nodes, it).any(is_page)
            });
            let bar = menu::bar(front.handle, Instant::now() + ANSWER);
            let mut names: Vec<&str> = bar.iter().map(String::as_str).collect();
            names.extend(own.map(|it| nodes[it].name.as_str()));
            if !around::is_english(&names, is_computer_english()) {
                return None;
            }
            self.english.push(this);
        }
        Some("en".into())
    }

    /// Everything in the dialog, form or message around this control, also what is scrolled out of view.
    fn words_around(
        &self,
        front: &Front,
        near: &Reading,
        index: usize,
    ) -> Result<Vec<String>, Trouble> {
        let nodes = &near.nodes;
        let found = around::around(nodes, index).or_else(|| {
            front.window.dialog.then_some(Around {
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
        let whole = read(&self.uia, &front.only(&near.elements[root]), &limits)?;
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
    fn pressed(&self, keys: &Keys, front: &Front, read: &Reading, index: usize) -> Option<Control> {
        let nodes = &read.nodes;
        if keys.main || keys.alt || keys.other {
            return None;
        }
        let pressed = match keys.key.to_lowercase().as_str() {
            "return" | "\r" | "\n" => {
                let default = default_button(front.handle);
                let listed = match default {
                    Some(button) => read
                        .elements
                        .iter()
                        .position(|it| it.handle() == Some(button)),
                    None => {
                        (0..nodes.len()).find(|&it| is_default(&nodes[it].role, &read.elements[it]))
                    }
                };
                let found = around::pressed_by_return(nodes, index, listed);
                if found.is_none() && listed.is_none() && nodes[index].role != Role::TextArea {
                    // It is there but out of view.
                    return default.and_then(|it| self.alone(front, it));
                }
                found
            }
            "space" | " " => around::pressed_by_space(nodes, index),
            _ => None,
        };
        pressed.map(|it| control(nodes, it, ControlId(0)))
    }

    /// A control that is not in the list, read by itself.
    fn alone(&self, front: &Front, button: HWND) -> Option<Control> {
        let element = self.uia.window(button).ok()?;
        let limits = Limits {
            until: Instant::now() + ANSWER,
            most: 20,
            all: true,
        };
        let read = read(&self.uia, &front.only(&element), &limits).ok()?;
        Some(control(&read.nodes, 0, ControlId(0)))
    }
}

impl Front {
    /// To read only a part of it.
    fn only<'a>(&self, part: &'a Element) -> Roots<'a> {
        Roots {
            first: part,
            menus: &[],
            focus: None,
            scale: self.scale,
            browser: self.browser,
        }
    }

    /// Whether this window is the one in front or a menu that opened beside it.
    pub fn holds(&self, window: Option<HWND>) -> bool {
        window.is_some_and(|it| it == self.handle || self.popups.contains(&it))
    }
}

fn again(read: &Reading, front: &Front, remembered: &Remembered) -> Result<usize, Trouble> {
    let same = remembered.element.as_ref();
    let wanted = Wanted {
        control: &remembered.control,
        window: remembered.window,
        alone: remembered.alone,
        element: same.and_then(|same| read.elements.iter().position(|it| it == same)),
    };
    matching::find(&read.nodes, front.window.place, &wanted)
}

fn with_window(action: &Action, aim: Aim, front: &Front) -> Found {
    let mut found = without_window(action, aim, front.app.clone());
    found.target.window = Some(front.window.clone());
    found.window = Some(front.handle);
    found.root = Some(front.root.clone());
    found
}

fn without_window(action: &Action, aim: Aim, app: Running) -> Found {
    Found {
        action: action.clone(),
        aim,
        target: Target {
            app,
            ..Target::default()
        },
        window: None,
        root: None,
        element: None,
        drop: None,
        menu: None,
        path: None,
    }
}

pub fn switched_off() -> Trouble {
    Trouble::Failed("This control is switched off.".into())
}

pub fn covered() -> Trouble {
    Trouble::Failed("Something else covers it.".into())
}

fn shortcut(
    keys: &Keys,
    front: &Front,
    read: &Reading,
    index: usize,
) -> Result<Vec<String>, Trouble> {
    if !may_be_a_shortcut(keys, takes_text(read.nodes[index].role)) {
        return Ok(Vec::new());
    }
    let (thread, _) = system::thread_and_process(front.handle);
    let end = Instant::now() + MENUS;
    menu::with_shortcut(front.handle, read, keys, &on_keyboard(thread), end)
}

/// The button of a classic dialog that Return presses.
fn default_button(window: HWND) -> Option<HWND> {
    if system::class(window) != DIALOG {
        return None;
    }
    let mut answer = 0;
    let limit = ANSWER.as_millis() as u32;
    // SAFETY: the message carries nothing, and `answer` is a valid place.
    unsafe {
        let asked = SendMessageTimeoutW(
            window,
            DM_GETDEFID,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            limit,
            Some(&mut answer),
        );
        let has_one = asked.0 != 0 && (answer >> 16 & 0xffff) as u32 == DC_HASDEFID;
        has_one.then(|| GetDlgItem(Some(window), (answer & 0xffff) as i32).ok())?
    }
}

fn is_default(role: &Role, element: &Element) -> bool {
    let state = element.number(UIA_LegacyIAccessibleStatePropertyId);
    *role == Role::Button && state.is_some_and(|it| it & STATE_DEFAULT != 0)
}

/// What a page says about its language, such as `en-GB`. Empty if nothing.
fn language_of(page: &Element) -> String {
    let said = page.now(UIA_CulturePropertyId).ok();
    let Some(said) = said.as_ref().and_then(number).filter(|it| *it > 0) else {
        return String::new();
    };
    let mut name = [0; 85];
    // SAFETY: the place is valid for its length.
    let length = unsafe { LCIDToLocaleName(said.cast_unsigned(), Some(&mut name), 0) };
    let length = usize::try_from(length).unwrap_or(0).saturating_sub(1);
    String::from_utf16_lossy(&name[..length])
}

fn is_computer_english() -> bool {
    const ENGLISH: u16 = 9;
    // SAFETY: takes nothing and only reads a state.
    unsafe { GetUserDefaultUILanguage() & 0x3ff == ENGLISH }
}

/// The part of a control that can be seen. What opened beside the window has a place of its own.
pub fn visible(element: &Element, window: Area) -> Result<Area, Trouble> {
    let area = element.area();
    let part = area.overlap(window).or((!area.is_empty()).then_some(area));
    part.ok_or_else(|| Trouble::Failed("It is out of view.".into()))
}
