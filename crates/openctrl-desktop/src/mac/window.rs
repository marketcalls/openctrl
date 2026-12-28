//! The windows, each with a number that stays the same for as long as it exists.

use super::ax::{ANSWER, Element, Failed, Names, Value, is_late};
use super::kind::{Part, kind};
use super::page;
use super::read::{Limits, Reading, place, read};
use super::system::{app_of, program, running, windows};
use openctrl_core::screen::{Running, Unreadable, Window, WindowId};
use std::path::PathBuf;
use std::process;
use std::time::{Duration, Instant};

/// For the titles of all other windows together.
const OTHERS: Duration = Duration::from_millis(250);
/// Enough to come from a window to the page in it.
const WAY_TO_PAGE: usize = 300;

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
            place,
            address: None,
        })
    }

    pub fn address(&mut self, app: &Running, read: &Reading) -> Option<Result<String, Unreadable>> {
        let browser = self.is_browser(app.pid);
        page::address(&page::pages(&read.nodes), browser)
    }

    fn is_browser(&mut self, pid: u32) -> bool {
        let browsers = self.browsers.get_or_insert_with(super::system::browsers);
        let app = program(pid).and_then(|it| app_of(&it));
        app.is_some_and(|it| browsers.contains(&it))
    }

    /// All others on the screen, from the front to the back. `only` is for tests, which must not read a person's windows.
    pub fn others(&mut self, front: Option<&Element>, only: Option<u32>) -> Vec<Window> {
        let end = Instant::now() + OTHERS;
        let mut asked = vec![process::id()];
        let mut found = Vec::new();
        let listed = windows().into_iter().filter(|it| it.layer == 0);
        for listed in listed.filter(|it| only.is_none_or(|only| it.pid == only)) {
            if asked.contains(&listed.pid) || Instant::now() + ANSWER / 2 > end {
                continue;
            }
            asked.push(listed.pid);
            let app = running(listed.pid);
            let element = Element::app(listed.pid);
            for window in element.many("AXWindows") {
                if Some(&window) == front || window.flag("AXMinimized") == Some(true) {
                    continue;
                }
                let Ok(mut described) = self.describe(&window, &app) else {
                    continue;
                };
                described.address = self.address_from_outside(&window, &app, end);
                found.push(described);
            }
        }
        found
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
        window: &Element,
        app: &Running,
        end: Instant,
    ) -> Option<Result<String, Unreadable>> {
        if !self.is_browser(app.pid) {
            return None;
        }
        let limits = Limits {
            until: end,
            most: WAY_TO_PAGE,
            all: false,
        };
        let found = read(window, None, &limits);
        Some(found.map_or(Err(Unreadable), |read| {
            page::address(&page::pages(&read.nodes), true).unwrap_or(Err(Unreadable))
        }))
    }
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
