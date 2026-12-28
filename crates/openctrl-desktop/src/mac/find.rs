//! What an action would reach right now.

use super::around::{self, Said};
use super::ax::{Element, Failed, Value};
use super::kind::Part;
use super::matching::{self, Wanted};
use super::near::near;
use super::read::{Limits, Reading, overlap, read};
use super::selected::selected;
use super::tree::{Node, above, control, is_usable, takes_text};
use super::{Front, Mac, Remembered, keys, layout, menu, system};
use openctrl_core::action::{Action, Keys};
use openctrl_core::screen::{
    Control, ControlId, Look, Place, Role, Running, Target, Trouble, Unreadable, Window, WindowId,
};
use openctrl_core::{App, Meaning, understand};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// For the address of a window that is not in front.
const ADDRESS: Duration = Duration::from_secs(1);
/// For the names of everything that is selected.
const SELECTED: Duration = Duration::from_secs(1);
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
    /// The texts around, with more about them than the rules need.
    pub said: Vec<Said>,
    /// What is in the field at this moment.
    pub content: Option<String>,
    /// For a command in the menu bar: where the focus is, because that is what it applies to.
    pub focus: Option<Focus>,
}

#[derive(Clone)]
pub struct Focus {
    pub element: Element,
    /// Nothing if it is not among what can be seen of the window.
    pub control: Option<Control>,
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
                found.target.selected = in_focus(&front)?;
                Ok(found)
            }
            Aim::Front(here) => {
                let front = self.expect(here)?;
                let mut found = self.whole_window(action, aim, &front)?;
                // Waiting and scrolling do nothing to it.
                found.focus = None;
                Ok(found)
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
        let end = Instant::now() + ADDRESS;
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
            said: Vec::new(),
            content: None,
            focus: None,
        })
    }

    /// For what concerns the window and none of its controls. Still tells the message or form in it, because a menu can send it.
    fn whole_window(&mut self, action: &Action, aim: Aim, front: &Front) -> Result<Found, Trouble> {
        let mut found = empty(action, aim, front);
        found.focus = front.focus.clone().map(|element| Focus {
            element,
            control: None,
        });
        if let Some((element, window)) = &front.window {
            let read = Mac::read(element, front)?;
            let focus = front.focus.clone().and_then(|it| position(&read, it));
            found.surround(&read, focus.unwrap_or(0), window)?;
            if let (Some(index), Some(focus)) = (focus, &mut found.focus) {
                found.target.inner_pages = inner_pages(&read.nodes, index).1;
                focus.control = Some(control(&read.nodes, index, ControlId(0)));
            }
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
        let hit = match front.element.at(x, y) {
            Err(Failed::NoAnswer) => return Err(Trouble::NoAnswer),
            hit => hit.ok().and_then(|it| position(&read, it)),
        };
        let index = hit.unwrap_or(0);
        let mut near = std::iter::once(index).chain(above(&read.nodes, index));
        let usable = near.find(|&it| {
            let role = read.nodes[it].role;
            is_usable(role) || role == Role::Row
        });
        found.target.control = usable.map(|it| control(&read.nodes, it, ControlId(0)));
        self.fill(&mut found, front, &read, usable.unwrap_or(index), window)?;
        if hit.is_none() {
            // Nobody knows what is there, but it may well belong to these.
            found.target.inner_pages = inner_pages_at(&read.nodes, dot);
        }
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
        let same = read
            .elements
            .iter()
            .position(|it| *it == remembered.element);
        let wanted = Wanted {
            control: &remembered.control,
            window: remembered.window,
            note: &remembered.note,
            element: same,
        };
        // It is looked for in what the window would be without the steps since then, and judged by what is there now.
        self.typed.note(&read.elements, &read.nodes);
        let before = self
            .typed
            .undone(&read.elements, &read.nodes, remembered.look);
        let index = matching::find(
            before.as_ref().unwrap_or(&read.nodes),
            window.place,
            &wanted,
        )?;
        let id = remembered.control.id;
        found.target.control = Some(control(&read.nodes, index, id));
        found.element = Some(read.elements[index].clone());
        found.content = read.nodes[index].value.clone();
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
            found.target.pressed_by_key = pressed(&keys, &read, index, element)?;
            found.target.menu_item = shortcut(&keys, &front.element)?;
        }
        if matches!(action, Action::Key(..)) {
            found.target.selected = found.selected_now(front.focus.as_ref())?;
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
        found.surround(read, index, window)?;
        let nodes = &read.nodes;
        // Which page this is can be another one than the first in the window.
        let (outer, inner) = inner_pages(nodes, index);
        found.target.inner_pages = inner;
        if is_for_selection(nodes, index) {
            found.target.selected = in_focus(front)?;
        }
        let page = pages_around(nodes, index).next();
        found.target.window = Some(Window {
            address: match outer {
                Some(outer) => {
                    let address = &nodes[outer].address;
                    Some(address.clone().ok_or(Unreadable))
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
        let app = (front.app.pid, system::started(front.app.pid));
        if !self.english.contains(&app) {
            // An app that starts or is busy may not tell its menus yet. So only a yes is remembered.
            let bar = menu::bar(&front.element).ok()?;
            if !around::is_english(&bar) {
                return None;
            }
            self.english.push(app);
        }
        Some("en".into())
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
        said: Vec::new(),
        content: None,
        focus: None,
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
        said: Vec::new(),
        content: None,
        focus: None,
    }
}

pub fn switched_off() -> Trouble {
    Trouble::Failed("This control is switched off.".into())
}

impl Found {
    /// Everything in the dialog, form or message around the thing at `index`.
    fn surround(&mut self, read: &Reading, index: usize, window: &Window) -> Result<(), Trouble> {
        let near = near(read, index, window.dialog)?;
        self.target.around = near.said.iter().map(|it| it.text.clone()).collect();
        self.target.fields = near.fields;
        self.target.complete = near.complete;
        self.target.certain = near.certain;
        self.said = near.said;
        Ok(())
    }

    /// What is selected in the list that a key for this control goes to. The focus can be on something inside it.
    pub fn selected_now(&self, focus: Option<&Element>) -> Result<Vec<String>, Trouble> {
        let element = self.element.as_ref().ok_or(Trouble::Gone)?;
        let from = focus.filter(|it| is_inside(it, element)).unwrap_or(element);
        selected(from, Instant::now() + SELECTED)
    }
}

fn in_focus(front: &Front) -> Result<Vec<String>, Trouble> {
    let focus = front.focus.as_ref();
    focus.map_or(Ok(Vec::new()), |it| selected(it, Instant::now() + SELECTED))
}

/// Whether this is a command for whatever is selected, as in a menu that opened or in a toolbar.
fn is_for_selection(nodes: &[Node], index: usize) -> bool {
    let role = nodes[index].role;
    let is_command = is_usable(role) && !takes_text(role);
    is_command && above(nodes, index).any(|it| matches!(nodes[it].part, Part::Menu | Part::Toolbar))
}

/// Where this element is in the list. Something that is too small to be there counts as what is around it.
fn position(read: &Reading, element: Element) -> Option<usize> {
    let mut next = Some(element);
    for _ in 0..10 {
        let element = next?;
        let index = read.elements.iter().position(|it| *it == element);
        if index.is_some() {
            return index;
        }
        next = element.one("AXParent");
    }
    None
}

/// The pages that this is on, from the inside out.
fn pages_around(nodes: &[Node], index: usize) -> impl Iterator<Item = usize> {
    let from_here = std::iter::once(index).chain(above(nodes, index));
    from_here.filter(|&it| nodes[it].part == Part::Page)
}

type Address = Result<String, Unreadable>;

/// The outermost page around this, and the addresses of all others, from the outside in.
fn inner_pages(nodes: &[Node], index: usize) -> (Option<usize>, Vec<Address>) {
    let mut pages: Vec<_> = pages_around(nodes, index).collect();
    let outer = pages.pop();
    let address = |it: &usize| nodes[*it].address.clone().ok_or(Unreadable);
    (outer, pages.iter().rev().map(address).collect())
}

/// The addresses of all pages at this point that are inside another one.
fn inner_pages_at(nodes: &[Node], dot: Place) -> Vec<Address> {
    let is_page = |it: usize| nodes[it].part == Part::Page;
    let inner = (0..nodes.len()).filter(|&it| is_page(it) && above(nodes, it).any(is_page));
    let here = inner.filter(|&it| overlap(nodes[it].place, dot).is_some());
    here.map(|it| nodes[it].address.clone().ok_or(Unreadable))
        .collect()
}

/// What Return or Space press while the control at `index` has the focus.
fn pressed(
    keys: &Keys,
    read_: &Reading,
    index: usize,
    window: &Element,
) -> Result<Option<Control>, Trouble> {
    let nodes = &read_.nodes;
    if keys.main || keys.alt || keys.other {
        return Ok(None);
    }
    let pressed = match keys.key.to_lowercase().as_str() {
        "return" => {
            let default = window.sure_one("AXDefaultButton")?;
            let listed = default
                .as_ref()
                .and_then(|default| read_.elements.iter().position(|it| it == default));
            let found = around::pressed_by_return(nodes, index, listed);
            if found.is_none() && listed.is_none() && nodes[index].role != Role::TextArea {
                // It is there but out of view.
                return default.map(|it| alone(&it)).transpose();
            }
            found
        }
        "space" | " " => {
            let role = nodes[index].role;
            (is_usable(role) && !takes_text(role)).then_some(index)
        }
        _ => None,
    };
    Ok(pressed.map(|it| control(nodes, it, ControlId(0))))
}

/// A control that is not in the list, read by itself.
fn alone(element: &Element) -> Result<Control, Trouble> {
    let limits = Limits {
        until: Instant::now() + super::ax::ANSWER,
        most: 20,
        all: true,
    };
    let read = read(element, None, &limits)?;
    let button = control(&read.nodes, 0, ControlId(0));
    if button.name.is_empty() && !read.complete {
        // Without its name nobody knows what it does.
        return Err(Trouble::NoAnswer);
    }
    Ok(button)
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

#[cfg(test)]
mod tests {
    use super::super::tree::tests::tree;
    use super::*;

    fn shop() -> Vec<Node> {
        let mut nodes =
            tree("group\n  page\n    button Back\n    page\n      page\n        field Code");
        nodes[1].address = Some("https://shop.example.com/".into());
        nodes[3].address = Some("https://pay.example.net/".into());
        nodes
    }

    #[test]
    fn a_control_is_on_every_page_around_it() {
        let nodes = shop();
        let pay = Ok("https://pay.example.net/".to_string());
        assert_eq!(inner_pages(&nodes, 0), (None, vec![]));
        assert_eq!(inner_pages(&nodes, 2), (Some(1), vec![]));
        assert_eq!(
            inner_pages(&nodes, 5),
            (Some(1), vec![pay.clone(), Err(Unreadable)])
        );
        // The page itself, if a point in it hit nothing else.
        assert_eq!(inner_pages(&nodes, 3), (Some(1), vec![pay]));
    }

    #[test]
    fn a_point_where_nothing_is_known_is_on_every_inner_page_that_is_there() {
        let mut nodes = shop();
        let place = |x, width| Place {
            x,
            y: 0.0,
            width,
            height: 500.0,
        };
        nodes[1].place = place(0.0, 500.0);
        nodes[3].place = place(250.0, 250.0);
        nodes[4].place = place(400.0, 100.0);
        let at = |x| {
            inner_pages_at(
                &nodes,
                Place {
                    y: 9.0,
                    height: 1.0,
                    ..place(x, 1.0)
                },
            )
            .len()
        };
        assert_eq!([at(100.0), at(300.0), at(450.0)], [0, 1, 2]);
    }

    #[test]
    fn a_command_in_a_menu_or_a_toolbar_is_for_what_is_selected() {
        let nodes = tree(
            "group\n  bar\n    button Delete\n    field Find\n  menu\n    item Delete\n  button Send",
        );
        let found: Vec<_> = (0..nodes.len())
            .filter(|&it| is_for_selection(&nodes, it))
            .collect();
        assert_eq!(found, [2, 5]);
    }
}
