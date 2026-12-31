//! What an action would reach right now.

use super::around::{self, Said};
use super::ax::{Element, Failed, Value};
use super::drawing::{beside, fits, name_there, no_sheet, still_fits, under};
use super::files::{self, FILE_MANAGER};
use super::matching::{self, Focus, Seen, Wanted};
use super::near::near;
use super::page::{inner_pages, inner_pages_at, is_for_selection, pages_around};
use super::read::{Limits, Reading, read};
use super::selected::{selected, selected_rows};
use super::tree::{above, control, is_in_sheet, is_usable};
use super::window::is_window;
use super::{Front, MOST_NODES, Mac, Remembered, is_secret, keys, layout, menu, selection, system};
use openctrl_core::action::{Action, Keys};
use openctrl_core::drawing::Spot;
use openctrl_core::screen::{
    Control, ControlId, Look, Place, Role, Running, Target, Trouble, Unreadable, Window, WindowId,
};
use openctrl_core::{App, Meaning, understand};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// For the address of a window that is not in front.
const ADDRESS: Duration = Duration::from_secs(1);
/// For everything that belongs to one dialog or form.
const AROUND: Duration = Duration::from_secs(1);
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
    /// A menu that opens, or without a name the one that closes.
    Bar(Vec<String>, Here),
    /// Whatever the window shows.
    Front(Here),
    /// Whatever is in front now. Only for what sends nothing, so that it cannot go to the wrong place.
    Now,
    /// A place in the picture, and where a drag from there ends.
    Point(Spot, Option<Spot>, Here),
    /// The second one is where something is dropped.
    Control(Box<Remembered>, Option<Box<Remembered>>, Here),
}

/// The app and the window of the look. Anything else in front is a reason to stop.
#[derive(Clone)]
pub struct Here {
    pid: u32,
    window: Option<WindowId>,
}

const NOT_MYSELF: &str =
    "openctrl leaves itself alone. To close it, choose \u{201c}Quit openctrl\u{201d} in its menu.";

/// What was found, and the parts of the system that belong to it.
pub struct Found {
    pub action: Action,
    pub aim: Aim,
    pub target: Target,
    pub app: Element,
    pub window: Option<Element>,
    pub element: Option<Element>,
    /// Where something is dropped.
    pub drop: Option<Element>,
    /// Of the app that opens.
    pub path: Option<PathBuf>,
    /// The texts around, with more about them than the rules need.
    pub said: Vec<Said>,
    /// What is in the field at this moment.
    pub content: Option<String>,
    /// The control is a cell of a sheet to calculate in, which takes text like a field.
    pub in_sheet: bool,
    /// For a command in the menu bar: where the focus is, because that is what it applies to.
    pub focus: Option<Focus<Element>>,
    /// When the texts around were read.
    pub at: Instant,
    /// The app took too long, so something may be missing that is still there.
    pub late: bool,
}

/// A question stays on the window that it hangs on, so that one moves with it.
fn that_moves(window: Element) -> Element {
    match window.text("AXRole").as_deref() {
        Some("AXSheet") => match window.one("AXParent").filter(is_window) {
            Some(behind) => behind,
            None => window,
        },
        _ => window,
    }
}

/// Another app, the search of the system, or another desktop. In a text, Control with an arrow also moves the caret.
fn belong_to_the_system(keys: &Keys, role: Role) -> bool {
    let is_arrow = matches!(keys.key.as_str(), "left" | "right" | "up" | "down");
    let is_text = matches!(
        role,
        Role::TextField | Role::TextArea | Role::PasswordField | Role::Cell
    );
    let is_switch = keys.main && matches!(keys.key.as_str(), "tab" | "space");
    is_switch || keys.other && !keys.main && is_arrow && !is_text
}

/// Shift, Command and 3 to 6 wait for the mouse or end in a file that nobody hears of.
fn takes_a_picture(keys: &Keys) -> bool {
    keys.main && keys.shift && matches!(keys.key.as_str(), "3" | "4" | "5" | "6")
}

impl Mac {
    pub(super) fn aim(&mut self, action: &Action, look: &Look) -> Result<Aim, Trouble> {
        let here = Here {
            pid: look.front.pid,
            window: look.window.as_ref().map(|it| it.id),
        };
        let remembered = |id: &ControlId| self.remember(*id, look).map(Box::new);
        match action {
            Action::OpenApp(name) => self.installed(name).map(Aim::App),
            Action::CloseApp(name) | Action::EndApp(name) | Action::Photograph(name, _) => {
                Ok(Aim::Running(name.clone()))
            }
            Action::OpenUrl(_) => Ok(Aim::Page),
            Action::OpenFolder(_) => crate::apps::for_folders()
                .map(Aim::App)
                .ok_or(Trouble::Gone),
            Action::FocusWindow(id) | Action::Arrange(id, _) => Ok(Aim::Window(*id)),
            Action::Adjust(_) => Ok(Aim::Computer),
            Action::Menu(names) => Ok(Aim::Menu(names.clone(), here)),
            Action::ShowMenu(names) => Ok(Aim::Bar(names.clone(), here)),
            Action::Scroll { control: None, .. } => Ok(Aim::Front(here)),
            // The step before it may have opened just that.
            Action::WaitFor(..) => Ok(Aim::Now),
            Action::ClickAt { x, y, .. } => Ok(Aim::Point((*x, *y), None, here)),
            Action::DragAt { from, to } => Ok(Aim::Point(*from, Some(*to), here)),
            Action::Press(id)
            | Action::Also(id)
            | Action::DoubleClick(id)
            | Action::RightClick(id)
            | Action::SetValue(id, _)
            | Action::Type(id, _)
            | Action::Replace { control: id, .. }
            | Action::Select(id, _)
            | Action::Key(id, _)
            | Action::Draw(id, _)
            | Action::ReadText(id)
            | Action::Hover(id)
            | Action::Scroll {
                control: Some(id), ..
            } => Ok(Aim::Control(remembered(id)?, None, here)),
            Action::Drag { from, to } => {
                Ok(Aim::Control(remembered(from)?, Some(remembered(to)?), here))
            }
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "to be split, see docs/plans/code-quality.md"
    )]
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
                let mut apps = self.running(&name.clone());
                let window = match action {
                    Action::Photograph(_, Some(id)) => {
                        Some(self.windows.element(*id).cloned().ok_or(Trouble::Gone)?)
                    }
                    _ => None,
                };
                // A question of the system belongs to another one. Then the front window of the app is meant.
                let is_its = |it: &Running| {
                    let window = window.as_ref().and_then(Element::pid);
                    window == Some(it.pid)
                };
                let window = window.clone().filter(|_| apps.iter().any(is_its));
                if window.is_some() {
                    // The same app can run twice.
                    apps.retain(is_its);
                }
                let is_me = |it: &Running| it.pid == std::process::id();
                let was_me = apps.iter().any(is_me);
                apps.retain(|it| !is_me(it) && self.only.is_none_or(|only| only == it.pid));
                let app = match (apps.pop(), apps.is_empty()) {
                    (Some(app), true) => app,
                    (Some(_), false) => return Err(Trouble::Several),
                    (None, _) if was_me => return Err(Trouble::Failed(NOT_MYSELF.into())),
                    (None, _) => return Err(Trouble::Failed("This app is not running.".into())),
                };
                let target = Target {
                    app,
                    ..Target::default()
                };
                let mut found = without_window(action, aim, target, None);
                found.window = window;
                Ok(found)
            }
            Aim::Window(id) => {
                let element = self.windows.element(*id).cloned().ok_or(Trouble::Gone)?;
                let element = match action {
                    Action::Arrange(..) => that_moves(element),
                    _ => element,
                };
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
                found.target.selected_text = front.focus.as_ref().and_then(selected_text);
                see_what_runs(&mut found, &front, None);
                Ok(found)
            }
            Aim::Bar(names, here) => {
                let (names, front) = (names.clone(), self.expect(here)?);
                let menu = match names.is_empty() {
                    true => menu::open(&front.element)?.ok_or(Trouble::Gone)?,
                    false => {
                        let end = Instant::now() + MENUS;
                        let menu = menu::leading_to(&front.element, &names, end)?;
                        if !menu.enabled {
                            return Err(switched_off());
                        }
                        menu.element
                    }
                };
                let mut found = self.whole_window(action, aim, &front)?;
                // An open menu can have it.
                found.focus = None;
                found.element = Some(menu);
                Ok(found)
            }
            Aim::Front(here) => {
                let front = self.expect(here)?;
                let mut found = self.whole_window(action, aim, &front)?;
                // Scrolling does nothing to it.
                found.focus = None;
                Ok(found)
            }
            Aim::Now => {
                let front = self.front()?;
                let mut found = self.whole_window(action, aim, &front)?;
                found.focus = None;
                Ok(found)
            }
            Aim::Point(at, to, here) => {
                let (at, to, front) = (*at, *to, self.expect(here)?);
                self.point(action, aim, &front, at, to)
            }
            Aim::Control(remembered, drop, here) => {
                let (remembered, drop) = (remembered.clone(), drop.clone());
                let front = self.expect(here)?;
                self.control(action, aim, &front, &remembered, drop.as_deref())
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

    /// By the name that it gives itself, or else by the one that its file has. That is how the person knows it.
    fn running(&mut self, name: &str) -> Vec<Running> {
        let found = system::running_apps(name);
        if !found.is_empty() {
            return found;
        }
        let is_it = |app: &&App| app.name.to_lowercase() == name.to_lowercase();
        if !self.apps.iter().any(|it| is_it(&it)) {
            self.apps = crate::apps::installed();
        }
        let apps = self.apps.iter().filter(is_it);
        let running = apps.flat_map(|app| {
            let named = |it| Running {
                name: app.name.clone(),
                ..it
            };
            system::running_from(&app.path).into_iter().map(named)
        });
        running.collect()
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
        window.address = self
            .windows
            .address_from_outside(&element, &window, &app, end);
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
            drop: None,
            path: None,
            said: Vec::new(),
            content: None,
            in_sheet: false,
            focus: None,
            at: Instant::now(),
            late: false,
        })
    }

    /// For what concerns the window and none of its controls. Still tells the message or form in it, because a menu can send it.
    fn whole_window(&mut self, action: &Action, aim: Aim, front: &Front) -> Result<Found, Trouble> {
        let mut found = empty(action, aim, front);
        found.focus = front.focus.clone().map(|element| Focus {
            element,
            control: None,
        });
        if let Some(shown) = &front.window {
            let (element, window) = shown;
            let read = Mac::read(element, front)?;
            let focus = front.focus.clone().and_then(|it| position(&read, it));
            found.surround(&read, focus.unwrap_or(0), window)?;
            if let (Some(index), Some(focus)) = (focus, &mut found.focus) {
                found.target.inner_pages = inner_pages(&read.nodes, index).1;
                focus.control = Some(control(&read.nodes, index, ControlId(0)));
            }
            found.target.window = Some(Window {
                address: self.windows.address(&front.app, shown, &read),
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
        at: Spot,
        to: Option<Spot>,
    ) -> Result<Found, Trouble> {
        let mut found = empty(action, aim, front);
        let shown = front.window.as_ref().ok_or(Trouble::Gone)?;
        let (element, window) = shown;
        let is_outside = |(x, y): Spot| !window.place.has(x, y);
        if is_outside(at) || to.is_some_and(is_outside) {
            return Err(Trouble::Failed(
                "This point is outside of the window.".into(),
            ));
        }
        let read = Mac::read(element, front)?;
        let first = reached(&read, front, at)?;
        found.target.control = first.control(&read);
        let index = first.control.unwrap_or(first.index);
        self.fill(&mut found, front, &read, index, shown)?;
        if !first.is_known {
            // Nobody knows what is there, but it may well belong to these.
            found.target.inner_pages = inner_pages_at(&read.nodes, dot(at));
        }
        found.target.around.extend(first.beside);
        found.target.names_there.extend(first.name);
        if let Some(to) = to {
            let last = reached(&read, front, to)?;
            found.target.drop = last.control(&read);
            found.also_reaches(&read, last.index);
            if !last.is_known {
                let pages = inner_pages_at(&read.nodes, dot(to));
                found.target.inner_pages.extend(pages);
            }
            found.target.around.extend(last.beside);
            found.target.names_there.extend(last.name);
        }
        see_what_runs(&mut found, front, Some((&read, first.index)));
        Ok(found)
    }

    /// Where a control of a look is by now.
    fn again(
        &self,
        read: &Reading,
        window: Place,
        remembered: &Remembered,
    ) -> Result<usize, Trouble> {
        let same = read
            .elements
            .iter()
            .position(|it| *it == remembered.element);
        let wanted = Wanted {
            control: &remembered.control,
            window: remembered.window,
            note: &remembered.note,
            element: same,
            is_sure: true,
        };
        // It is looked for in what the window would be without the steps since then, and judged by what is there now.
        let before = self
            .typed
            .undone(&read.elements, &read.nodes, remembered.look);
        let nodes = before.as_ref().unwrap_or(&read.nodes);
        matching::find(nodes, window, &wanted).map_err(|it| match it {
            Trouble::Gone => matching::missing(remembered.in_part, read.late),
            trouble => trouble,
        })
    }

    fn control(
        &mut self,
        action: &Action,
        aim: Aim,
        front: &Front,
        remembered: &Remembered,
        drop: Option<&Remembered>,
    ) -> Result<Found, Trouble> {
        let mut found = empty(action, aim, front);
        let shown = front.window.as_ref().ok_or(Trouble::Gone)?;
        let (element, window) = shown;
        let read = Mac::read(element, front)?;
        self.typed.note(&read.elements, &read.nodes);
        let index = self.again(&read, window.place, remembered)?;
        let id = remembered.control.id;
        found.target.control = Some(control(&read.nodes, index, id));
        found.element = Some(read.elements[index].clone());
        found.content = read.nodes[index].value.clone();
        found.in_sheet = is_in_sheet(&read.nodes, index);
        self.fill(&mut found, front, &read, index, shown)?;
        if let Some(drop) = drop {
            let index = self.again(&read, window.place, drop)?;
            found.target.drop = Some(control(&read.nodes, index, drop.control.id));
            found.drop = Some(read.elements[index].clone());
            found.also_reaches(&read, index);
        }
        if let Action::Draw(_, drawing) = action {
            let now = found.target.control.as_ref().and_then(|it| it.free);
            let now = now.ok_or_else(no_sheet)?;
            let seen = fits(drawing, remembered.control.free)?;
            let place = found.target.window.as_ref().ok_or(Trouble::Gone)?.place;
            let before = remembered.window;
            let moved = (place.x - before.x, place.y - before.y);
            still_fits(drawing, seen, moved, now)?;
            found.target.around.extend(beside(&read.nodes, index));
        }
        let keys = match action {
            Action::Key(_, keys) => Some(keys.clone()),
            _ => {
                let typed = action.typed().map(keys::pieces).unwrap_or_default();
                typed.contains(&keys::Piece::Return).then(|| Keys {
                    key: "return".into(),
                    ..Keys::default()
                })
            }
        };
        if let Action::Key(_, keys) = action
            && takes_a_picture(keys)
        {
            let why = "The Mac itself takes these keys, and then somebody has to choose the place with the mouse. openctrl has \
                       steps of its own that save a screenshot of the whole screen or of one app.";
            return Err(Trouble::Failed(why.into()));
        }
        if let (Action::Key(_, keys), Some(control)) = (action, &found.target.control)
            && belong_to_the_system(keys, control.role)
        {
            let why = "The Mac itself takes these keys, and I cannot press them. To get to another app, open it by its name.";
            return Err(Trouble::Failed(why.into()));
        }
        if let Some(keys) = keys {
            found.target.pressed_by_key = pressed(&keys, &read, index, element)?;
            found.target.menu_item = shortcut(&keys, &front.element)?;
        }
        if matches!(action, Action::Key(..)) {
            found.target.selected = found.selected_now(front.focus.as_ref())?;
        }
        if matches!(action, Action::Key(..) | Action::Type(..)) {
            let field = &read.elements[index];
            let focus = front.focus.as_ref().filter(|it| is_inside(it, field));
            found.target.selected_text = selected_text(focus.unwrap_or(field));
        }
        see_what_runs(&mut found, front, Some((&read, index)));
        Ok(found)
    }

    /// Everything about the surroundings of the control at `index`.
    fn fill(
        &mut self,
        found: &mut Found,
        front: &Front,
        read: &Reading,
        index: usize,
        shown: &(Element, Window),
    ) -> Result<(), Trouble> {
        let window = &shown.1;
        found.surround(read, index, window)?;
        let nodes = &read.nodes;
        // Which page this is can be another one than the first in the window.
        let (outer, inner) = inner_pages(nodes, index);
        found.target.inner_pages = inner;
        if is_for_selection(nodes, index) {
            found.target.selected = in_focus(front)?;
            found.target.selected_text = front.focus.as_ref().and_then(selected_text);
        }
        let page = pages_around(nodes, index).next();
        found.target.window = Some(Window {
            address: match outer {
                Some(outer) => {
                    let address = &nodes[outer].address;
                    Some(address.clone().ok_or(Unreadable))
                }
                None => self.windows.address(&front.app, shown, read),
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
            if !menu::is_english(&bar) {
                return None;
            }
            self.english.push(app);
        }
        Some("en".into())
    }
}

/// What the mouse reaches at a point.
struct Reached {
    /// In the list. The whole window if nobody knows what is there.
    index: usize,
    is_known: bool,
    /// What of it, or around it, can be used. Or else the sheet there.
    control: Option<usize>,
    /// What stands beside the sheet.
    beside: Vec<String>,
    /// What the app calls it, if it cannot be used.
    name: Option<String>,
}

impl Reached {
    fn control(&self, read: &Reading) -> Option<Control> {
        self.control
            .map(|it| control(&read.nodes, it, ControlId(0)))
    }
}

fn reached(read: &Reading, front: &Front, at: Spot) -> Result<Reached, Trouble> {
    let hit = match front.element.at(at.0, at.1) {
        Err(Failed::NoAnswer) => return Err(Trouble::NoAnswer),
        hit => hit.ok().and_then(|it| position(read, it)),
    };
    let index = hit.unwrap_or(0);
    let mut near = std::iter::once(index).chain(above(&read.nodes, index));
    let usable = near.find(|&it| {
        let role = read.nodes[it].role;
        is_usable(role) || role == Role::Row
    });
    let sheet = match usable {
        Some(_) => None,
        None => under(&read.nodes, at),
    };
    Ok(Reached {
        index,
        is_known: hit.is_some(),
        control: usable.or(sheet),
        beside: sheet.map_or(vec![], |it| beside(&read.nodes, it)),
        name: name_there(&read.nodes, index, usable),
    })
}

fn dot((x, y): Spot) -> Place {
    Place {
        x,
        y,
        width: 1.0,
        height: 1.0,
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
        drop: None,
        path: None,
        said: Vec::new(),
        content: None,
        in_sheet: false,
        focus: None,
        at: Instant::now(),
        late: false,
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
        drop: None,
        path,
        said: Vec::new(),
        content: None,
        in_sheet: false,
        focus: None,
        at: Instant::now(),
        late: false,
    }
}

pub fn switched_off() -> Trouble {
    Trouble::Failed("This control is switched off.".into())
}

impl Found {
    /// The end of a movement can be on another page than its beginning, and the rules have to know both.
    fn also_reaches(&mut self, read: &Reading, index: usize) {
        for page in pages_around(&read.nodes, index) {
            let address = read.nodes[page].address.clone().ok_or(Unreadable);
            let window = self.target.window.as_ref();
            let is_known = window.is_some_and(|it| it.address.as_ref() == Some(&address))
                || self.target.inner_pages.contains(&address);
            if !is_known {
                self.target.inner_pages.push(address);
            }
        }
    }

    pub fn seen(&self) -> Seen<'_> {
        Seen {
            target: &self.target,
            said: &self.said,
            at: self.at,
        }
    }

    /// Everything in the dialog, form or message around the thing at `index`.
    fn surround(&mut self, seen: &Reading, index: usize, window: &Window) -> Result<(), Trouble> {
        if matches!(self.action, Action::Scroll { .. } | Action::WaitFor(..)) {
            // They send and change nothing, whatever stands there. A page that never looks the same can still be scrolled.
            return Ok(());
        }
        let limits = || Limits::new(AROUND, MOST_NODES, true);
        let near = near(seen, index, window.dialog, |part| {
            read(part, None, &limits())
        })?;
        self.target.around = near.said.iter().map(|it| it.text.clone()).collect();
        self.target.fields = near.fields;
        self.target.unticked = near.unticked;
        self.target.ticked = near.ticked;
        self.target.chosen = near.chosen;
        self.target.complete = near.complete;
        self.late = near.late;
        self.target.certain = near.certain;
        self.said = near.said;
        self.at = Instant::now();
        Ok(())
    }

    /// What is selected in the list that a key for this control goes to. The focus can be on something inside it.
    pub fn selected_now(&self, focus: Option<&Element>) -> Result<Vec<String>, Trouble> {
        let element = self.element.as_ref().ok_or(Trouble::Gone)?;
        let from = focus.filter(|it| is_inside(it, element)).unwrap_or(element);
        selected(from, Instant::now() + SELECTED)
    }
}

/// Whether opening the item, or else what is selected, runs something. Only the file manager opens files, and it can hide their
/// endings. `at` is the control that was found.
fn see_what_runs(found: &mut Found, front: &Front, at: Option<(&Reading, usize)>) {
    if front.app.id != FILE_MANAGER {
        return;
    }
    let until = Instant::now() + SELECTED;
    let is_key = matches!(found.action, Action::Key(..));
    match at {
        Some((read, index)) if !is_key && !is_for_selection(&read.nodes, index) => {
            let mut near = std::iter::once(index).chain(above(&read.nodes, index));
            let row = near.find(|&it| read.nodes[it].role == Role::Row);
            let item = &read.elements[row.unwrap_or(index)];
            found.target.runs = files::runs_something(std::slice::from_ref(item), until);
        }
        _ => {
            let focus = front.focus.as_ref();
            // As in `selected_now`. The element of a command is a button or an item in a menu.
            let list = found.element.as_ref().filter(|_| is_key);
            let is_in_list = |it: &&Element| list.is_none_or(|list| is_inside(it, list));
            let from = focus.filter(is_in_list).or(list);
            let rows = from.and_then(|it| selected_rows(it).ok());
            // Without all of them nobody knows.
            let rows = rows.filter(|it| it.1).map(|it| it.0);
            found.target.runs = files::runs_something(&rows.unwrap_or_default(), until);
        }
    }
}

fn selected_text(field: &Element) -> Option<String> {
    let field = Some(field).filter(|it| !is_secret(it));
    field.and_then(selection)
}

fn in_focus(front: &Front) -> Result<Vec<String>, Trouble> {
    let focus = front.focus.as_ref();
    focus.map_or(Ok(Vec::new()), |it| selected(it, Instant::now() + SELECTED))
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
            let found = around::pressed_by_return(nodes, index, listed, false);
            if found.is_none() && listed.is_none() && nodes[index].role != Role::TextArea {
                // It is there but out of view.
                return default.map(|it| alone(&it)).transpose();
            }
            found
        }
        "space" | " " => around::pressed_by_space(nodes, index),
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
        by_row: false,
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
    is_within(inner, outer, 12)
}

/// The same with the number of steps to try.
pub fn is_within(inner: &Element, outer: &Element, steps: usize) -> bool {
    let mut next = Some(inner.clone());
    for _ in 0..steps {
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
