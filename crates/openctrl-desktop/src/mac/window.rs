//! The windows, each with a number that stays the same for as long as it exists.

use super::ax::{ANSWER, Element, Failed, Names, Value, is_late};
use super::kind::{Part, kind};
use super::page;
use super::read::{Limits, Reading, place, read};
use super::settings;
use super::system::{Listed, app_of, apps, is_one_of, program, running, windows};
use super::tree::{Node, above, takes_text};
use super::wake::shows_pages_late;
use openctrl_core::screen::{Place, Running, Unreadable, Window, WindowId};
use openctrl_core::taking::ShownWindow;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process;
use std::time::{Duration, Instant};

/// For the titles of all other windows together.
const OTHERS: Duration = Duration::from_millis(250);
/// For the page behind a question.
const BEHIND: Duration = Duration::from_millis(500);
/// Enough to come from a window to the page in it.
const WAY_TO_PAGE: usize = 300;

/// The address of a page with nothing on it.
const EMPTY: &str = "about:blank";

/// Of what a browser shows. Nothing for what is no page.
type Address = Option<Result<String, Unreadable>>;

#[derive(Default)]
pub struct Windows {
    known: Vec<(Element, WindowId)>,
    last: u64,
    browsers: Option<Vec<PathBuf>>,
    /// Those of a browser that showed an empty page at the last look.
    empty: Vec<WindowId>,
}

impl Windows {
    fn id(&mut self, window: &Element) -> WindowId {
        if let Some((_, id)) = self.known.iter().find(|(known, _)| known == window) {
            return *id;
        }
        self.last += 1;
        let id = WindowId(self.last);
        self.known.push((window.clone(), id));
        id
    }

    /// For the next call of a coding agent, which can come hours later: nothing but the numbers. The person may have installed a browser
    /// since then.
    pub fn only_numbers(self) -> Windows {
        Windows {
            known: self.known,
            last: self.last,
            ..Windows::default()
        }
    }

    pub fn element(&self, id: WindowId) -> Option<&Element> {
        self.known.iter().find(|it| it.1 == id).map(|it| &it.0)
    }

    /// Everything except the address, which takes longer.
    pub fn describe(&mut self, window: &Element, app: &Running) -> Result<Window, Failed> {
        let names = [
            "AXRole",
            "AXSubrole",
            "AXTitle",
            "AXModal",
            "AXMinimized",
            "AXPosition",
            "AXSize",
            "AXParent",
        ];
        let answers = window.get_all(&Names::new(&names))?;
        if is_late(&answers) {
            // It could be a dialog, and nobody would know.
            return Err(Failed::NoAnswer);
        }
        let mut answers = answers.into_iter();
        let mut take = || answers.next()?.ok();
        let mut text = || take().and_then(Value::text).unwrap_or_default();
        let (role, subrole, mut title) = (text(), text(), text());
        let mut is_so = || take().and_then(Value::flag) == Some(true);
        let (modal, is_away) = (is_so(), is_so());
        let place = place(take(), take());
        // It hangs on a window, and that is what the person knows it by.
        let behind = take().and_then(Value::one);
        let behind = behind.filter(|_| title.is_empty() && role == "AXSheet");
        if let Some(window) = &behind {
            title = window.text("AXTitle").unwrap_or_default();
        }
        if app.id == settings::APP {
            title = settings::way_down(behind.as_ref().unwrap_or(window), &title);
        }
        let owner = window.pid().filter(|pid| *pid != app.pid);
        let asks = modal || owner.is_some() || kind(&role, &subrole, "").1 == Part::Dialog;
        Ok(Window {
            id: self.id(window),
            app: owner.map_or_else(|| app.clone(), running),
            title,
            // A Mac calls every minimized window a dialog, whatever it was before. Nothing in it waits for an answer, and it is not about
            // the page of another window.
            dialog: asks && !is_away,
            minimized: false,
            place,
            away: None,
            address: None,
        })
    }

    /// `read` is what this window shows.
    pub fn address(
        &mut self,
        app: &Running,
        (element, window): &(Element, Window),
        read: &Reading,
    ) -> Address {
        if !self.is_browser(app.pid) {
            return page::address(&page::pages(&read.nodes), false);
        }
        self.address_in_browser(element, window, app, read, Instant::now() + BEHIND)
    }

    fn address_in_browser(
        &mut self,
        element: &Element,
        window: &Window,
        app: &Running,
        read: &Reading,
        end: Instant,
    ) -> Address {
        if window.dialog && page::pages(&read.nodes).is_empty() {
            return self.address_behind(element, app, end);
        }
        Some(self.address_of_page(element, app, read))
    }

    fn address_of_page(
        &mut self,
        window: &Element,
        app: &Running,
        read: &Reading,
    ) -> Result<String, Unreadable> {
        let id = self.id(window);
        let was_empty = self.empty.contains(&id);
        let pages = page::pages(&read.nodes);
        let address = match pages.is_empty() {
            true => address_without_page(window, app, read, was_empty),
            false => page::address(&pages, true).unwrap_or(Err(Unreadable)),
        };
        self.empty.retain(|it| *it != id);
        if address.as_deref() == Ok(EMPTY) {
            self.empty.push(id);
        }
        address
    }

    /// For a question of the browser or the system that holds no page itself, such as where to save a file. It is about the
    /// page behind it, so the rules for that page count. Nothing if there is no window behind it.
    fn address_behind(&mut self, question: &Element, app: &Running, end: Instant) -> Address {
        let owner = Element::app(app.pid);
        let parent = question.one("AXParent");
        let parent = parent.filter(is_window);
        let main = || owner.one("AXMainWindow").filter(|it| it != question);
        let other = || {
            let windows = owner.many("AXWindows");
            windows.into_iter().find(|it| it != question)
        };
        let behind = parent.or_else(main).or_else(other)?;
        let read = read_way_to_page(&behind, end);
        Some(read.map_or(Err(Unreadable), |it| {
            self.address_of_page(&behind, app, &it)
        }))
    }

    fn is_browser(&mut self, pid: u32) -> bool {
        let browsers = self.browsers.get_or_insert_with(super::system::browsers);
        is_one_of(pid, browsers)
    }

    /// The addresses of these windows of browsers, for somebody who knows them only from the list of the system. Nothing but the place
    /// and the title tells that both mean the same window, so of one that just moves nobody knows the address.
    pub fn addresses(
        &mut self,
        windows: &[ShownWindow],
        end: Instant,
    ) -> Vec<(u64, Result<String, Unreadable>)> {
        let mut shown: HashMap<u32, Vec<(Element, Window)>> = HashMap::new();
        let mut found = Vec::new();
        for window in windows {
            let of_app = shown.entry(window.app.pid);
            let of_app = of_app.or_insert_with(|| self.of_app(&window.app));
            let same = same_one(window, of_app.iter().map(|it| &it.1));
            let same = same.and_then(|index| of_app.get(index));
            let address = same.and_then(|(element, described)| {
                self.address_from_outside(element, described, &window.app, end)
            });
            found.push((window.number, address.unwrap_or(Err(Unreadable))));
        }
        found
    }

    /// All that it tells, each with its description.
    fn of_app(&mut self, app: &Running) -> Vec<(Element, Window)> {
        let all = Element::app(app.pid).many("AXWindows").into_iter();
        let all = all.filter(is_window);
        all.filter_map(|it| Some((it.clone(), self.describe(&it, app).ok()?)))
            .collect()
    }

    /// The same window as its app knows it. As above, only the place and the title tell.
    pub fn find(&mut self, window: &ShownWindow) -> Option<Element> {
        let mut all = self.of_app(&window.app);
        let same = same_one(window, all.iter().map(|it| &it.1))?;
        Some(all.swap_remove(same).0)
    }

    /// All others on the screen, from the front to the back, and then the minimized ones. `app` is the one in front, with this window if
    /// it has any. `only` is for tests, which must not read a person's windows.
    pub fn others(&mut self, app: u32, front: Option<&Element>, only: Option<u32>) -> Others {
        let end = Instant::now() + OTHERS;
        let mut listed = windows();
        listed.retain(|it| it.layer == 0);
        // There is only a moment for all of them, and the app that the person works in matters most.
        let mut pids = vec![app];
        pids.extend(listed.iter().map(|it| it.pid));
        // An app whose windows are all minimized has none on the screen.
        pids.extend(apps());
        let mut asked = vec![process::id()];
        let (mut found, mut away, mut silent) = (Vec::new(), Vec::new(), Vec::new());
        for pid in pids {
            let is_mine = only.is_none_or(|only| pid == only);
            if !is_mine || asked.contains(&pid) {
                continue;
            }
            asked.push(pid);
            let is_listed = listed.iter().any(|it| it.pid == pid);
            if Instant::now() + ANSWER / 2 > end {
                silent.extend(is_listed.then_some(pid));
                continue;
            }
            let all = Element::app(pid).many("AXWindows").into_iter();
            let all: Vec<_> = all.map(|it| (role(&it), it)).collect();
            // Whatever says no role could be a window as well.
            let is_unclear = all.is_empty() || all.iter().any(|it| it.0.is_none());
            if is_listed && is_unclear {
                silent.push(pid);
            }
            let shown = all
                .into_iter()
                .filter(|it| is_role_of_window(it.0.as_deref()));
            let shown = shown.map(|it| it.1);
            let is_away = |it: &Element| it.flag("AXMinimized") == Some(true);
            let (minimized, mut shown): (Vec<_>, Vec<_>) = shown.partition(is_away);
            if !is_listed {
                shown.clear(); // hidden, or on another desktop
            }
            if minimized.is_empty() && shown.is_empty() {
                continue;
            }
            let app = running(pid);
            let described = shown.into_iter().filter_map(|window| {
                let described = self.describe(&window, &app);
                silent.extend(described.is_err().then_some(pid));
                Some((window, described.ok()?))
            });
            let described: Vec<_> = described.collect();
            let places: Vec<_> = described.iter().map(|it| it.1.place).collect();
            let depths = depths(&places, pid, &listed);
            for ((window, mut described), depth) in described.into_iter().zip(depths) {
                if Some(&window) != front {
                    described.address = self.address_from_outside(&window, &described, &app, end);
                    found.push((depth, described));
                }
            }
            away.extend(minimized.into_iter().map(|it| (it, app.clone())));
        }
        found.sort_by_key(|it| it.0);
        let found = found.into_iter().map(|it| it.1);
        // After all others, so that they take no time from those.
        let away = away.into_iter().filter_map(|(window, app)| {
            let mut described = self.describe(&window, &app).ok()?;
            described.address = self.address_from_outside(&window, &described, &app, end);
            described.minimized = true;
            Some(described)
        });
        let windows = found.chain(away).collect();
        silent.dedup();
        silent.retain(|it| self.is_browser(*it));
        Others {
            windows,
            silent_browsers: silent,
        }
    }

    /// Whether the page in this window is still on its way.
    pub fn is_loading(&mut self, window: &Element, pid: u32) -> bool {
        if !self.is_browser(pid) {
            return false;
        }
        let limits = Limits {
            until: Instant::now() + ANSWER,
            most: WAY_TO_PAGE,
            all: false,
            by_row: false,
        };
        let Ok(read) = read(window, None, &limits) else {
            return false;
        };
        let page = read.nodes.iter().position(|it| it.part == Part::Page);
        page.map(|it| &read.elements[it]).is_some_and(|page| {
            let done = page.get("AXLoadingProgress").ok().and_then(Value::number);
            page.flag("AXElementBusy") == Some(true) || done.is_some_and(|it| it < 1.0)
        })
    }

    pub fn address_from_outside(
        &mut self,
        element: &Element,
        window: &Window,
        app: &Running,
        end: Instant,
    ) -> Address {
        if !self.is_browser(app.pid) {
            return None;
        }
        match read_way_to_page(element, end) {
            Ok(read) => self.address_in_browser(element, window, app, &read, end),
            Err(_) => Some(Err(Unreadable)),
        }
    }
}

/// The windows behind the one in front, as far as their apps told of them in time.
#[derive(Default)]
pub struct Others {
    pub windows: Vec<Window>,
    /// The browsers on the screen that did not tell of all their windows.
    pub silent_browsers: Vec<u32>,
}

/// The file manager also names the desktop among its windows.
pub fn is_window(element: &Element) -> bool {
    is_role_of_window(role(element).as_deref())
}

fn role(element: &Element) -> Option<String> {
    element.text("AXRole")
}

fn is_role_of_window(role: Option<&str>) -> bool {
    role == Some("AXWindow")
}

/// Of a window of a browser that is not in front.
fn read_way_to_page(window: &Element, end: Instant) -> Result<Reading, Failed> {
    let limits = Limits {
        until: end,
        most: WAY_TO_PAGE,
        all: false,
        by_row: false,
    };
    read(window, None, &limits)
}

/// Of a window that the browser draws itself, such as its start page or its settings. If the page could only be missing, because
/// it is on its way or its process hangs, nobody can tell the address. `was_empty` says what the window showed before.
fn address_without_page(
    window: &Element,
    app: &Running,
    read: &Reading,
    was_empty: bool,
) -> Result<String, Unreadable> {
    let folder = program(app.pid).and_then(|it| app_of(&it));
    let is_late = folder.is_none_or(|it| shows_pages_late(&it));
    // In full screen the browser can hide the field with the address.
    if is_late || !read.complete || read.cut || window.flag("AXFullScreen") == Some(true) {
        return Err(Unreadable);
    }
    let nodes = &read.nodes;
    let in_a_bar = |it: usize| above(nodes, it).any(|it| nodes[it].part == Part::Toolbar);
    let fields = (0..nodes.len()).filter(|&it| takes_text(nodes[it].role) && in_a_bar(it));
    let fields: Vec<_> = fields.map(|it| &nodes[it]).collect();
    // The text there is the address of a page, unless somebody is typing one over an empty page.
    let is_page = |it: &&Node| {
        let has_text = it.value.as_deref().is_some_and(|text| !text.is_empty());
        has_text && !(it.focused && was_empty)
    };
    if fields.iter().any(is_page) {
        return Err(Unreadable);
    }
    if fields.iter().any(|it| it.part != Part::Search) {
        return Ok(EMPTY.into());
    }
    // With its title, because the rules know the names of settings that openctrl stays away from.
    let title = window.text("AXTitle").unwrap_or_default();
    Ok(format!("about:window/{title}"))
}

/// The same window, as the system and as the app describe it.
fn is_near(a: Place, b: Place) -> bool {
    let ways = [a.x - b.x, a.y - b.y, a.width - b.width, a.height - b.height];
    ways.iter().all(|way| way.abs() <= 2.0)
}

/// Which of these windows of its app this one is. Two that were made as large as the screen lie at the same place, and then only the
/// title tells them apart: the one of a page must never count as the one of another.
fn same_one<'a>(window: &ShownWindow, all: impl Iterator<Item = &'a Window>) -> Option<usize> {
    let near = all
        .enumerate()
        .filter(|it| is_near(it.1.place, window.place));
    let near: Vec<_> = near.collect();
    let only_one = |all: &[usize]| match all {
        [one] => Some(*one),
        _ => None,
    };
    // Browsers tell others their own name behind that of the page, and the system does not.
    let is_called_so = |title: &str| {
        let rest = title.strip_prefix(&*window.title);
        let is_end = |rest: &str| [" - ", " – ", " — "].iter().any(|it| rest.starts_with(it));
        !window.title.is_empty() && rest.is_some_and(|it| it.is_empty() || is_end(it))
    };
    let called_so = near.iter().filter(|it| is_called_so(&it.1.title));
    let called_so: Vec<_> = called_so.map(|it| it.0).collect();
    let near: Vec<_> = near.iter().map(|it| it.0).collect();
    only_one(&near).or_else(|| only_one(&called_so))
}

/// How far behind the front each of these windows of one app is. The app knows its windows and the system knows which one lies
/// over which, and only the place tells that both mean the same one.
fn depths(places: &[Place], pid: u32, listed: &[Listed]) -> Vec<usize> {
    let all = listed.iter().enumerate();
    let mut left: Vec<_> = all.filter(|(_, it)| it.pid == pid).collect();
    let mut found = vec![None; places.len()];
    for (place, found) in places.iter().zip(&mut found) {
        let same = left.iter().position(|(_, it)| is_near(it.place, *place));
        *found = same.map(|it| left.remove(it).0);
    }
    // The app and the system do not always agree about the edge of a window.
    let mut left = left.into_iter().map(|it| it.0);
    let depths = found.into_iter().map(|it| it.or_else(|| left.next()));
    depths.map(|it| it.unwrap_or(listed.len())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_windows_at_the_same_place_are_told_apart_by_their_title() {
        let place = |x| Place {
            x,
            y: 25.0,
            width: 1_440.0,
            height: 875.0,
        };
        let window = |title: &str, x| Window {
            title: title.into(),
            place: place(x),
            ..Window::default()
        };
        let shown = |title: &str, x| ShownWindow {
            number: 7,
            app: Running::default(),
            title: title.into(),
            place: place(x),
            is_beside: false,
        };
        let all = [
            window("Weather – Browser", 0.0),
            window("My bank – Browser – Anna", 1.0),
            window("Elsewhere", 300.0),
        ];
        let same = |title, x| same_one(&shown(title, x), all.iter());
        assert_eq!(same("My bank", 0.0), Some(1));
        assert_eq!(same("Weather", 0.0), Some(0));
        assert_eq!(same("Weath", 0.0), None, "that is only the beginning of it");
        // The page has just changed its title, so nobody knows which of both it is.
        assert_eq!(same("My bank: log in", 0.0), None);
        assert_eq!(same("", 0.0), None);
        assert_eq!(same("My bank: log in", 300.0), Some(2), "there is only one");
        assert_eq!(same("Weather", 900.0), None);
        let twins = [window("Weather", 0.0), window("Weather", 0.0)];
        assert_eq!(same_one(&shown("Weather", 0.0), twins.iter()), None);
    }

    #[test]
    fn a_window_keeps_its_number() {
        let mut windows = Windows::default();
        let (a, b) = (Element::app(1), Element::app(2));
        let first = windows.id(&a);
        assert_ne!(first, windows.id(&b));
        assert_eq!(first, windows.id(&Element::app(1)));
        assert_eq!(windows.element(first), Some(&a));
        assert_eq!(windows.element(WindowId(99)), None);
    }
}
