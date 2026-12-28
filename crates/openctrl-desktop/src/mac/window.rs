//! The windows, each with a number that stays the same for as long as it exists.

use super::ax::{ANSWER, Element, Failed, Names, Value, is_late};
use super::kind::{Part, kind};
use super::page;
use super::read::{Limits, Reading, place, read};
use super::system::{Listed, app_of, apps, program, running, windows};
use openctrl_core::screen::{Place, Running, Unreadable, Window, WindowId};
use std::path::PathBuf;
use std::process;
use std::time::{Duration, Instant};

/// For the titles of all other windows together.
const OTHERS: Duration = Duration::from_millis(250);
/// For the page behind a question.
const BEHIND: Duration = Duration::from_millis(500);
/// Enough to come from a window to the page in it.
const WAY_TO_PAGE: usize = 300;

/// Of what a browser shows. Nothing for what is no page.
type Address = Option<Result<String, Unreadable>>;

#[derive(Default)]
pub struct Windows {
    known: Vec<(Element, WindowId)>,
    last: u64,
    browsers: Option<Vec<PathBuf>>,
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
        let modal = take().and_then(Value::flag) == Some(true);
        let place = place(take(), take());
        if title.is_empty() && role == "AXSheet" {
            // It hangs on a window, and that is what the person knows it by.
            let parent = take().and_then(Value::one);
            title = parent.and_then(|it| it.text("AXTitle")).unwrap_or_default();
        }
        let owner = window.pid().filter(|pid| *pid != app.pid);
        Ok(Window {
            id: self.id(window),
            app: owner.map_or_else(|| app.clone(), running),
            title,
            dialog: modal || owner.is_some() || kind(&role, &subrole, "").1 == Part::Dialog,
            minimized: false,
            place,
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
        let (browser, pages) = (self.is_browser(app.pid), page::pages(&read.nodes));
        if browser && window.dialog && pages.is_empty() {
            return address_behind(element, app, Instant::now() + BEHIND);
        }
        page::address(&pages, browser)
    }

    fn is_browser(&mut self, pid: u32) -> bool {
        let browsers = self.browsers.get_or_insert_with(super::system::browsers);
        let app = program(pid).and_then(|it| app_of(&it));
        app.is_some_and(|it| browsers.contains(&it))
    }

    /// All others on the screen, from the front to the back, and then the minimized ones. `only` is for tests, which must not
    /// read a person's windows.
    pub fn others(&mut self, front: Option<&Element>, only: Option<u32>) -> Vec<Window> {
        let end = Instant::now() + OTHERS;
        let mut listed = windows();
        listed.retain(|it| it.layer == 0);
        let mut pids: Vec<_> = listed.iter().map(|it| it.pid).collect();
        // An app whose windows are all minimized has none on the screen.
        pids.extend(apps());
        let mut asked = vec![process::id()];
        let (mut found, mut away) = (Vec::new(), Vec::new());
        for pid in pids {
            let is_mine = only.is_none_or(|only| pid == only);
            if !is_mine || asked.contains(&pid) || Instant::now() + ANSWER / 2 > end {
                continue;
            }
            asked.push(pid);
            let mut shown = Element::app(pid).many("AXWindows");
            shown.retain(is_window);
            let is_away = |it: &Element| it.flag("AXMinimized") == Some(true);
            let (minimized, mut shown): (Vec<_>, Vec<_>) = shown.into_iter().partition(is_away);
            if !listed.iter().any(|it| it.pid == pid) {
                shown.clear(); // hidden, or on another desktop
            }
            if minimized.is_empty() && shown.is_empty() {
                continue;
            }
            let app = running(pid);
            let described = shown.into_iter().filter_map(|window| {
                let described = self.describe(&window, &app).ok()?;
                Some((window, described))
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
        found.chain(away).collect()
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
        match pages_in(element, end) {
            Ok(pages) if window.dialog && pages.is_empty() => address_behind(element, app, end),
            Ok(pages) => page::address(&pages, true),
            Err(_) => Some(Err(Unreadable)),
        }
    }
}

/// The file manager also names the desktop among its windows.
pub fn is_window(element: &Element) -> bool {
    element.text("AXRole").as_deref() == Some("AXWindow")
}

/// The pages in a window of a browser that is not in front.
fn pages_in(window: &Element, end: Instant) -> Result<Vec<Option<String>>, Failed> {
    let limits = Limits {
        until: end,
        most: WAY_TO_PAGE,
        all: false,
    };
    Ok(page::pages(&read(window, None, &limits)?.nodes))
}

/// For a question of the browser or the system that holds no page itself, such as where to save a file. It is about the page
/// behind it, so the rules for that page count. Nothing if there is no window behind it.
fn address_behind(question: &Element, app: &Running, end: Instant) -> Address {
    let app = Element::app(app.pid);
    let parent = question.one("AXParent");
    let parent = parent.filter(|it| it.text("AXRole").as_deref() == Some("AXWindow"));
    let main = || app.one("AXMainWindow").filter(|it| it != question);
    let other = || app.many("AXWindows").into_iter().find(|it| it != question);
    let behind = parent.or_else(main).or_else(other)?;
    let pages = pages_in(&behind, end).unwrap_or_default();
    page::address(&pages, true)
}

/// How far behind the front each of these windows of one app is. The app knows its windows and the system knows which one lies
/// over which, and only the place tells that both mean the same one.
fn depths(places: &[Place], pid: u32, listed: &[Listed]) -> Vec<usize> {
    let all = listed.iter().enumerate();
    let mut left: Vec<_> = all.filter(|(_, it)| it.pid == pid).collect();
    let near = |a: Place, b: Place| {
        let ways = [a.x - b.x, a.y - b.y, a.width - b.width, a.height - b.height];
        ways.iter().all(|way| way.abs() <= 2.0)
    };
    let mut found = vec![None; places.len()];
    for (place, found) in places.iter().zip(&mut found) {
        let same = left.iter().position(|(_, it)| near(it.place, *place));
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
