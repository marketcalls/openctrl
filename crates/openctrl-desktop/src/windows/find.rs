//! What an action would reach right now.

use super::apps;
use super::around::{self, Said};
use super::aside::{self, Aside};
use super::desk::{AROUND, Desk, Front, MOST_NODES, Remembered, no_app, selection};
use super::drawing::{beside, fits, name_there, no_sheet, still_fits, under};
use super::files::{self, FILE_MANAGER, Which};
use super::habits::{is_english, own_names, scrolled_part};
use super::keys::{Piece, may_be_a_shortcut, pieces};
use super::kind::is;
use super::matching::{self, Focus, Seen, Wanted};
use super::menu::{self, How};
use super::names::{DIALOG, is_part_of_system};
use super::near::near;
use super::page::{inner_pages, inner_pages_at, is_for_selection, pages_around};
use super::pages::add_pages;
use super::points::Area;
use super::post::on_keyboard;
use super::read::{Limits, Reading, Roots, is_secret, read};
use super::same::{Listed, Meant, meant, meant_to_end};
use super::selected::{name, selected};
use super::tree::{Node, above, control, is_in_sheet, is_usable, takes_text};
use super::uia::{ABOVE_US, ANSWER, Element, Failed, number};
use super::window::that_moves;
use super::{known, opens, system};
use openctrl_core::action::{Action, Keys};
use openctrl_core::drawing::Spot;
use openctrl_core::safety::is_terminal;
use openctrl_core::screen::{
    Control, ControlId, Look, Place, Role, Running, Target, Trouble, Unreadable, Window, WindowId,
};
use openctrl_core::{App, Meaning, understand};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
use windows::Win32::UI::Accessibility::{
    UIA_ControlTypePropertyId, UIA_CulturePropertyId, UIA_LegacyIAccessibleStatePropertyId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DC_HASDEFID, DM_GETDEFID, GetDlgItem, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
};

/// For the names of everything that is selected.
const SELECTED: Duration = Duration::from_secs(1);
/// For all menus of an app.
const MENUS: Duration = Duration::from_secs(2);
const STATE_DEFAULT: i32 = 0x100;
const TWO_ENTRIES: &str = "The Start menu has more than one app with this name, and openctrl cannot tell which one is meant.";
const TWO_APPS: &str =
    "More than one app with this name is running, so openctrl left them all alone.";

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
    /// Whatever is in front by now, because what is waited for can open in another window. Nothing is sent to it.
    Now,
    /// A place in the picture, and where a drag from there ends.
    Point(Spot, Option<Spot>, Here),
    /// And where a drag ends.
    Control(Box<Remembered>, Option<Box<Remembered>>, Here),
}

/// What the mouse reaches at a point.
struct Reached {
    /// In the list, if anybody knows what is there.
    hit: Option<usize>,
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

fn dot((x, y): Spot) -> Place {
    Place {
        x,
        y,
        width: 1.0,
        height: 1.0,
    }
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
    /// What is at the point that is clicked.
    pub hit: Option<Element>,
    pub menu: Option<How>,
    /// Of the app that opens.
    pub path: Option<PathBuf>,
    /// Of the app that is meant as a whole, from the front to the back.
    pub windows: Vec<HWND>,
    /// The texts around, with more about them than the rules need.
    pub said: Vec<Said>,
    /// For scrolling: how much of what scrolls can be seen at once.
    pub view: Option<Place>,
    /// It is on a web page.
    pub on_page: bool,
    /// It is a cell of a sheet to calculate in, so it takes text.
    pub in_sheet: bool,
    /// What is in the field at this moment.
    pub content: Option<String>,
    /// For a command in a menu: where the focus is, because that is what it applies to.
    pub focus: Option<Focus<Element>>,
    /// When the texts around were read.
    pub at: Instant,
    /// The app took too long, so something may be missing that is still there.
    pub late: bool,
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
            Action::CloseApp(name) | Action::EndApp(name) | Action::Photograph(name, _) => {
                Ok(Aim::Running(name.clone()))
            }
            Action::OpenUrl(_) => Ok(Aim::Page),
            Action::OpenFolder(_) => Ok(Aim::App(apps::for_folders())),
            Action::Adjust(_) => Ok(Aim::Computer),
            Action::FocusWindow(id) | Action::Arrange(id, _) => Ok(Aim::Window(*id)),
            Action::Menu(names) => Ok(Aim::Menu(names.clone(), here)),
            // Here an open menu is a part of the window.
            Action::ShowMenu(_) => Err(Trouble::Gone),
            Action::Scroll { control: None, .. } => Ok(Aim::Front(here)),
            Action::WaitFor(..) => Ok(Aim::Now),
            Action::ClickAt { x, y, .. } => Ok(Aim::Point((*x, *y), None, here)),
            Action::DragAt { from, to } => Ok(Aim::Point(*from, Some(*to), here)),
            Action::Drag { from, to } => {
                Ok(Aim::Control(remembered(from)?, Some(remembered(to)?), here))
            }
            Action::Press(id)
            | Action::Also(id)
            | Action::DoubleClick(id)
            | Action::RightClick(id)
            | Action::Hover(id)
            | Action::SetValue(id, _)
            | Action::Type(id, _)
            | Action::Replace { control: id, .. }
            | Action::Select(id, _)
            | Action::Key(id, _)
            | Action::Draw(id, _)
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
            Aim::Page => Ok(without_window(action, aim, opens::chosen_browser())),
            Aim::Computer => Ok(without_window(action, aim, Running::default())),
            Aim::Running(name) => {
                if let Action::Photograph(_, Some(id)) = action {
                    let window = self.windows.handle(*id).ok_or(Trouble::Gone)?;
                    let app = self.windows.programs.of(window);
                    return Ok(Found {
                        windows: vec![window],
                        ..without_window(action, aim, app)
                    });
                }
                let (app, windows) = self.running(name, matches!(action, Action::EndApp(_)))?;
                Ok(Found {
                    windows,
                    ..without_window(action, aim, app)
                })
            }
            Aim::Window(id) => {
                let window = self.windows.handle(*id).ok_or(Trouble::Gone)?;
                let window = match action {
                    Action::Arrange(..) => that_moves(window),
                    _ => window,
                };
                self.window(action, aim, window)
            }
            Aim::Menu(names, here) => {
                let (names, front) = (names.clone(), self.expect(here)?);
                let read = self.read(&front)?;
                let end = Instant::now() + MENUS;
                let language = self.language(&front, &read);
                let item = menu::with_names(front.handle, &read, &names, language.is_some(), end)?;
                let mut found = self.whole_window(action, aim, &front, &read)?;
                found.target.language = language;
                if !item.enabled {
                    return Err(switched_off());
                }
                found.target.menu_item = item.path;
                found.menu = Some(item.how);
                found.target.selected = self.in_focus(&front)?;
                found.target.selected_text = selected_text(front.focus.as_ref(), &front);
                self.see_what_runs(&mut found, &front, None);
                Ok(found)
            }
            Aim::Front(_) | Aim::Now => {
                let front = match &aim {
                    Aim::Front(here) => self.expect(here)?,
                    _ => self.front()?,
                };
                let read = self.read(&front)?;
                let mut found = self.whole_window(action, aim, &front, &read)?;
                // Waiting and scrolling do nothing to it.
                found.focus = None;
                Ok(found)
            }
            Aim::Point(at, to, here) => {
                let (at, to, front) = (*at, *to, self.expect(here)?);
                self.point(action, aim, &front, at, to)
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
            if let Some(app) = self.listed(name, again)? {
                return Ok(app);
            }
        }
        Err(Trouble::Failed(
            "There is no app with this name on this computer.".into(),
        ))
    }

    /// The app in the Start menu that a person calls so.
    fn listed(&mut self, name: &str, again: bool) -> Result<Option<App>, Trouble> {
        if again || self.apps.is_empty() {
            // One may have been installed since the last time.
            self.apps = apps::installed();
        }
        match understand(&format!("open {name}"), &self.apps) {
            Meaning::Open(app) => Ok(Some(app)),
            Meaning::Several(_) => Err(Trouble::Several),
            _ => Ok(None),
        }
    }

    /// The one running app that a person calls so, with all of its windows.
    fn running(&mut self, name: &str, ends: bool) -> Result<(Running, Vec<HWND>), Trouble> {
        let mut open = system::shown(&mut self.windows.programs);
        open.retain(|it| self.only.is_none_or(|only| only == it.app.pid));
        let mut are_several = false;
        for again in [false, true] {
            // Several in the Start menu do no harm if the name alone finds the one that runs.
            let listed = self.listed(name, again);
            are_several = listed.is_err();
            let listed = listed.ok().flatten().map(|app| Listed {
                entry: app.path.to_string_lossy().to_lowercase(),
                id: apps::id(&app.path)
                    .filter(|_| apps::is_whole(&app.path))
                    .unwrap_or_default(),
                name: app.name,
            });
            let find = if ends { meant_to_end } else { meant };
            match find(&open, name, listed.as_ref()) {
                Meant::One(app, windows) => {
                    if windows
                        .iter()
                        .any(|it| system::is_above_us(system::app_of(*it)))
                    {
                        return Err(Trouble::OutOfReach(ABOVE_US.into()));
                    }
                    return Ok((app, windows));
                }
                Meant::Several => return Err(Trouble::Failed(TWO_APPS.into())),
                Meant::Nobody => {}
            }
        }
        Err(Trouble::Failed(match are_several {
            true => TWO_ENTRIES.into(),
            false => "This app is not running.".into(),
        }))
    }

    fn window(&mut self, action: &Action, aim: Aim, window: HWND) -> Result<Found, Trouble> {
        if matches!(action, Action::Arrange(..)) && is_part_of_system(&system::class(window)) {
            // The desktop counts as the window in front if there is no other one.
            return Err(no_app());
        }
        let pid = system::app_of(window);
        if system::is_above_us(pid) {
            return Err(Trouble::OutOfReach(ABOVE_US.into()));
        }
        let mut described = self.windows.describe(window, None);
        let end = Instant::now() + AROUND;
        described.address = self
            .windows
            .address_from_outside(&self.uia, window, pid, end);
        described.title = self
            .windows
            .title_from_outside(&self.uia, window, &described, end);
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
        found.view = Some(scrolled_part(&read.nodes, front.window.place));
        let focus = read.nodes.iter().position(|it| it.focused);
        self.surround(&mut found, front, read, focus.unwrap_or(0))?;
        found.focus = front.focus.clone().map(|element| Focus {
            element,
            control: focus.map(|it| control(&read.nodes, it, ControlId(0))),
        });
        if let Some(focus) = focus {
            found.target.inner_pages = inner_pages(&read.nodes, focus).1;
        }
        found.target.window = Some(Window {
            address: self.windows.address(&self.uia, front.handle, read),
            title: known::title(&front.window, read),
            ..front.window.clone()
        });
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
        let mut found = with_window(action, aim, front);
        for (x, y) in std::iter::once(at).chain(to) {
            let pixel = front.scale.pixel(x, y);
            if !front.holds(aside::at(front.handle, pixel)) {
                return Err(match front.area.holds(pixel) {
                    true => covered(),
                    false => Trouble::Failed("This point is outside of the window.".into()),
                });
            }
        }
        let read = self.read(front)?;
        let first = self.reached(&read, front, at)?;
        found.hit = first.hit.map(|it| read.elements[it].clone());
        found.target.control = first.control(&read);
        let index = first.hit.unwrap_or(0);
        self.fill(&mut found, front, &read, first.control.unwrap_or(index))?;
        if first.hit.is_none() {
            // Nobody knows what is there, but it may well belong to these.
            found.target.inner_pages = inner_pages_at(&read.nodes, dot(at));
        }
        found.target.around.extend(first.beside);
        found.target.names_there.extend(first.name);
        if let Some(to) = to {
            let last = self.reached(&read, front, to)?;
            found.drop = last.hit.map(|it| read.elements[it].clone());
            found.target.drop = last.control(&read);
            let outer = found.target.window.as_ref();
            let outer = outer.and_then(|it| it.address.clone());
            let inner = &mut found.target.inner_pages;
            match last.hit {
                Some(hit) => add_pages(&read.nodes, hit, outer.as_ref(), inner),
                None => inner.extend(inner_pages_at(&read.nodes, dot(to))),
            }
            found.target.around.extend(last.beside);
            found.target.names_there.extend(last.name);
        }
        self.see_what_runs(&mut found, front, Some((&read, index)));
        Ok(found)
    }

    fn reached(&self, read: &Reading, front: &Front, at: Spot) -> Result<Reached, Trouble> {
        let pixel = front.scale.pixel(at.0, at.1);
        let hit = {
            let _aside = Aside::new(front.handle, &[pixel]);
            self.uia.at(pixel)
        };
        let hit = match hit {
            Err(Failed::NoAnswer) => return Err(Trouble::NoAnswer),
            hit => hit.ok().and_then(|it| self.position(read, it)),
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
            hit,
            control: usable.or(sheet),
            beside: sheet.map_or(vec![], |it| beside(&read.nodes, it)),
            name: name_there(&read.nodes, index, usable),
        })
    }

    /// Where this element is in the list. The part that was hit can be too small to be there. Then what is around it is.
    fn position(&self, read: &Reading, element: Element) -> Option<usize> {
        let mut next = Some(element);
        for _ in 0..10 {
            let element = next?;
            let index = read.elements.iter().position(|it| *it == element);
            if index.is_some() {
                return index;
            }
            next = self.uia.parent(&element);
        }
        None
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
        self.typed.note(&read.elements, &read.nodes);
        let index = self.again(&read, front, remembered)?;
        found.target.control = Some(control(&read.nodes, index, remembered.control.id));
        found.element = Some(read.elements[index].clone());
        found.view = Some(scrolled_part(&read.nodes, front.window.place));
        found.on_page = pages_around(&read.nodes, index).next().is_some();
        found.in_sheet = is_in_sheet(&read.nodes, index);
        found.content = read.nodes[index].value.clone();
        self.fill(&mut found, front, &read, index)?;
        if let Some(drop) = drop {
            let index = self.again(&read, front, drop)?;
            found.target.drop = Some(control(&read.nodes, index, drop.control.id));
            found.drop = Some(read.elements[index].clone());
            let outer = found.target.window.as_ref();
            let outer = outer.and_then(|it| it.address.clone());
            let inner = &mut found.target.inner_pages;
            add_pages(&read.nodes, index, outer.as_ref(), inner);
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
                let typed = action.typed().map(pieces).unwrap_or_default();
                typed.contains(&Piece::Return).then(|| Keys {
                    key: "return".into(),
                    ..Keys::default()
                })
            }
        };
        if let Some(keys) = keys {
            found.target.pressed_by_key = self.pressed(&keys, front, &read, index)?;
            found.target.menu_item = shortcut(&keys, front, &read, index)?;
        }
        if matches!(action, Action::Key(..)) {
            let element = &read.elements[index];
            let like = front.only(element);
            found.target.selected = self.selected_for(element, front.focus.as_ref(), &like)?;
        }
        if matches!(action, Action::Key(..) | Action::Type(..)) {
            let element = &read.elements[index];
            let focus = front.focus.as_ref();
            let focus = focus.filter(|it| self.uia.is_inside(it, element));
            found.target.selected_text = selected_text(focus.or(Some(element)), front);
        }
        self.see_what_runs(&mut found, front, Some((&read, index)));
        Ok(found)
    }

    /// Whether opening the row, or else what is selected, runs something. Only the file manager opens files, and it hides their
    /// endings. `at` is the control that was found.
    fn see_what_runs(&self, found: &mut Found, front: &Front, at: Option<(&Reading, usize)>) {
        if front.app.id != FILE_MANAGER {
            return;
        }
        let is_key = matches!(found.action, Action::Key(..));
        let is_command = at.is_none_or(|(read, index)| is_for_selection(&read.nodes, index));
        let row = at.and_then(|(read, index)| {
            let mut near = std::iter::once(index).chain(above(&read.nodes, index));
            let row = near.find(|&it| read.nodes[it].role == Role::Row)?;
            Some(&read.elements[row])
        });
        // The list on the left holds only folders.
        let in_tree =
            row.is_some_and(|it| it.number(UIA_ControlTypePropertyId) == Some(is::TREE_ITEM));
        if in_tree && !is_command {
            found.target.runs = Some(false);
            return;
        }
        let which = match row {
            // A menu that is open has the focus itself, so the names may be missing.
            _ if is_command => Which::Selected(found.target.selected.clone()),
            // Without anything selected, a key opens nothing.
            _ if is_key && found.target.selected.is_empty() => return,
            _ if is_key => Which::Selected(found.target.selected.clone()),
            Some(row) => {
                let until = Instant::now() + SELECTED;
                Which::Called(name(&self.uia, row, &front.only(row), until))
            }
            None => return,
        };
        found.target.runs = files::runs_something(front.handle, which);
    }

    /// Where a control of an earlier look is now.
    ///
    /// It is looked for in what the window would be without what openctrl typed since then, and judged by what is there now.
    fn again(
        &self,
        read: &Reading,
        front: &Front,
        remembered: &Remembered,
    ) -> Result<usize, Trouble> {
        let same = |it: &Element| *it == remembered.element;
        let wanted = Wanted {
            control: &remembered.control,
            window: remembered.window,
            note: &remembered.note,
            element: read.elements.iter().position(same),
            // Only something with a window of its own is sure to have its number for itself.
            is_sure: remembered.element.handle().is_some(),
        };
        let before = self
            .typed
            .undone(&read.elements, &read.nodes, remembered.look);
        let nodes: &[Node] = before.as_ref().unwrap_or(&read.nodes);
        matching::find(nodes, front.window.place, &wanted)
            .map_err(|it| {
                let of = |it: &Node| (it.role, it.name.clone(), it.value.clone(), it.place);
                let all: Vec<_> = nodes
                    .iter()
                    .filter(|it| it.role == Role::Row)
                    .map(of)
                    .collect();
                println!(
                    "ASK not found {it:?}: wanted {:?} note {:?} element {:?} among {all:?}",
                    wanted.control, wanted.note, wanted.element
                );
                it
            })
            .map_err(|it| match it {
                Trouble::Gone => matching::missing(remembered.in_part, read.late),
                trouble => trouble,
            })
    }

    fn selected(&self, from: &Element, front: &Front) -> Result<Vec<String>, Trouble> {
        let until = Instant::now() + SELECTED;
        selected(&self.uia, from, &front.only(from), until)
    }

    /// What is selected in the list that a key for this element goes to. The focus can be on something inside it.
    pub fn selected_for(
        &self,
        element: &Element,
        focus: Option<&Element>,
        like: &Roots,
    ) -> Result<Vec<String>, Trouble> {
        let from = focus.filter(|it| self.uia.is_inside(it, element));
        let until = Instant::now() + SELECTED;
        selected(&self.uia, from.unwrap_or(element), like, until)
    }

    /// The empty name says that something may be selected and nobody knows what.
    fn in_focus(&self, front: &Front) -> Result<Vec<String>, Trouble> {
        let focus = front.focus.as_ref();
        focus.map_or(Ok(vec![String::new()]), |it| self.selected(it, front))
    }

    /// Everything about the surroundings of the control at `index`.
    fn fill(
        &mut self,
        found: &mut Found,
        front: &Front,
        read: &Reading,
        index: usize,
    ) -> Result<(), Trouble> {
        self.surround(found, front, read, index)?;
        let nodes = &read.nodes;
        // Which page this is can be another one than the first in the window.
        let (outer, inner) = inner_pages(nodes, index);
        found.target.inner_pages = inner;
        if is_for_selection(nodes, index) {
            found.target.selected = self.in_focus(front)?;
            found.target.selected_text = selected_text(front.focus.as_ref(), front);
        }
        let page = pages_around(nodes, index).next();
        let address = match outer {
            Some(outer) => Some(nodes[outer].address.clone().ok_or(Unreadable)),
            None => self.windows.address(&self.uia, front.handle, read),
        };
        found.target.window = Some(Window {
            address,
            title: known::title(&front.window, read),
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
            let bar = menu::bar(front.handle, Instant::now() + ANSWER);
            let mut names: Vec<&str> = bar.iter().map(String::as_str).collect();
            names.extend(own_names(&read.nodes, front.browser));
            if !is_english(&names, is_computer_english()) {
                return None;
            }
            self.english.push(this);
        }
        Some("en".into())
    }

    /// Everything in the dialog, form or message around the thing at `index`, also what is scrolled out of view.
    fn surround(
        &self,
        found: &mut Found,
        front: &Front,
        seen: &Reading,
        index: usize,
    ) -> Result<(), Trouble> {
        if matches!(found.action, Action::Scroll { .. } | Action::WaitFor(..)) {
            // They send and change nothing, whatever stands there. A page that never looks the same can still be scrolled.
            return Ok(());
        }
        let limits = || Limits::new(AROUND, MOST_NODES, true);
        let near = near(seen, index, front.window.dialog, |part| {
            read(&self.uia, &front.only(part), &limits())
        })?;
        found.target.around = near.said.iter().map(|it| it.text.clone()).collect();
        found.target.fields = near.fields;
        found.target.unticked = near.unticked;
        found.target.ticked = near.ticked;
        found.target.chosen = near.chosen;
        found.target.complete = near.complete;
        found.late = near.late;
        found.target.certain = near.certain;
        found.said = near.said;
        found.at = Instant::now();
        Ok(())
    }

    /// What Return or Space press while the control at `index` has the focus.
    fn pressed(
        &self,
        keys: &Keys,
        front: &Front,
        read: &Reading,
        index: usize,
    ) -> Result<Option<Control>, Trouble> {
        let nodes = &read.nodes;
        if keys.main || keys.alt || keys.other {
            return Ok(None);
        }
        let pressed = match keys.key.to_lowercase().as_str() {
            "return" | "\r" | "\n" => {
                let default = default_button(front.handle)?;
                let listed = match default {
                    Some(button) => read
                        .elements
                        .iter()
                        .position(|it| it.handle() == Some(button)),
                    None => {
                        (0..nodes.len()).find(|&it| is_default(&nodes[it].role, &read.elements[it]))
                    }
                };
                let found = around::pressed_by_return(nodes, index, listed, true);
                if found.is_none() && listed.is_none() && nodes[index].role != Role::TextArea {
                    // It is there but out of view.
                    return default.map(|it| self.alone(front, it)).transpose();
                }
                found
            }
            "space" | " " => around::pressed_by_space(nodes, index),
            _ => None,
        };
        Ok(pressed.map(|it| control(nodes, it, ControlId(0))))
    }

    /// A control that is not in the list, read by itself.
    fn alone(&self, front: &Front, button: HWND) -> Result<Control, Trouble> {
        let element = self.uia.window(button)?;
        let limits = Limits::new(ANSWER, 20, true);
        let read = read(&self.uia, &front.only(&element), &limits)?;
        let button = control(&read.nodes, 0, ControlId(0));
        if button.name.is_empty() && !read.complete {
            // Without its name nobody knows what it does.
            return Err(Trouble::NoAnswer);
        }
        Ok(button)
    }
}

impl Found {
    pub fn seen(&self) -> Seen<'_> {
        Seen {
            target: &self.target,
            said: &self.said,
            at: self.at,
        }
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
            terminal: is_terminal(&self.app.id),
        }
    }

    /// Whether this window is the one in front or a menu that opened beside it.
    pub fn holds(&self, window: Option<HWND>) -> bool {
        window.is_some_and(|it| it == self.handle || self.popups.contains(&it))
    }
}

/// What is selected in this field, if it is for nothing secret.
fn selected_text(field: Option<&Element>, front: &Front) -> Option<String> {
    let field = field.filter(|it| !is_secret(it, front.scale));
    field.and_then(selection)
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
        hit: None,
        menu: None,
        path: None,
        windows: Vec::new(),
        said: Vec::new(),
        view: None,
        on_page: false,
        in_sheet: false,
        content: None,
        focus: None,
        at: Instant::now(),
        late: false,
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
fn default_button(window: HWND) -> Result<Option<HWND>, Trouble> {
    if system::class(window) != DIALOG {
        return Ok(None);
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
        if asked.0 == 0 {
            // Otherwise the person would be asked about nothing, and Return would send.
            return Err(Trouble::NoAnswer);
        }
        let has_one = (answer >> 16 & 0xffff) as u32 == DC_HASDEFID;
        Ok(has_one
            .then(|| GetDlgItem(Some(window), (answer & 0xffff) as i32).ok())
            .flatten())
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
