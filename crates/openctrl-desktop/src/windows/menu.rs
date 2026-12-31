//! The menus of an app: what a shortcut does there, and choosing an item by its names.
//!
//! Classic menus belong to Windows, so all of them can be read without opening one. Newer apps draw their own menus. Of those
//! only the names in the bar are known until one is open.

use super::keys::{is_shortcut, shortcut};
use super::kind::is;
use super::menus::{self, Entry};
use super::names::{is_called, menu_text, without_keys};
use super::read::Reading;
use super::uia::Element;
use openctrl_core::action::Keys;
use openctrl_core::screen::{Role, Trouble};
use std::time::Instant;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::{UIA_AcceleratorKeyPropertyId, UIA_ControlTypePropertyId};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMenu, GetMenuInfo, GetMenuItemCount, GetMenuItemInfoW, HMENU, MENUINFO, MENUITEMINFOW,
    MF_BYPOSITION, MFS_DISABLED, MFT_SEPARATOR, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING,
    MIIM_SUBMENU, MIM_STYLE, MNS_NOTIFYBYPOS, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_COMMAND,
    WM_INITMENUPOPUP, WM_MENUCOMMAND,
};
use windows::core::PWSTR;

/// Deep enough for every real menu.
const DEEPEST: usize = 6;
const MOST_ITEMS: i32 = 200;

/// The number of a key on the keyboard in use, see `keys::code`.
pub type Layout<'a> = &'a dyn Fn(char) -> Option<(u16, bool)>;

pub struct Item {
    /// With the names of the menus before it.
    pub path: Vec<String>,
    pub enabled: bool,
    pub how: How,
}

/// How to choose it.
#[derive(Clone)]
pub enum How {
    /// A classic item: this message to the window is what Windows sends when a person clicks it.
    Message(HWND, u32, WPARAM, LPARAM),
    /// The first menu of an app that draws its own. The rest is found step by step.
    Bar(Element),
}

struct Classic {
    path: Vec<String>,
    keys: String,
    enabled: bool,
    menu: HMENU,
    below: HMENU,
    position: u32,
    id: u32,
}

struct Reader {
    window: HWND,
    until: Instant,
}

impl Reader {
    /// The menu bar. Nothing if this window has no classic one.
    fn bar(&self) -> Result<Vec<Classic>, Trouble> {
        // SAFETY: only reads a state.
        let menu = unsafe { GetMenu(self.window) };
        if menu.is_invalid() {
            return Ok(Vec::new());
        }
        self.items(menu, &[])
    }

    fn items(&self, menu: HMENU, path: &[String]) -> Result<Vec<Classic>, Trouble> {
        // SAFETY: a menu that is gone only gives an error.
        let count = unsafe { GetMenuItemCount(Some(menu)) };
        let mut items = Vec::new();
        for position in 0..count.clamp(0, MOST_ITEMS).cast_unsigned() {
            if Instant::now() >= self.until {
                return Err(Trouble::NoAnswer);
            }
            items.extend(item(menu, position, path));
        }
        Ok(items)
    }

    /// What opens when this item is chosen. Apps bring a menu up to date only when it opens, so they are told that it does.
    fn inside(&self, item: &Classic) -> Result<Vec<Classic>, Trouble> {
        if item.below.is_invalid() {
            return Ok(Vec::new());
        }
        let (menu, position) = (
            WPARAM(item.below.0 as usize),
            LPARAM(item.position as isize),
        );
        // SAFETY: the message only carries the menu, which belongs to that window.
        let answered = unsafe {
            SendMessageTimeoutW(
                self.window,
                WM_INITMENUPOPUP,
                menu,
                position,
                SMTO_ABORTIFHUNG,
                250,
                Some(&mut 0),
            )
        };
        if answered.0 == 0 {
            return Err(Trouble::NoAnswer);
        }
        self.items(item.below, &item.path)
    }

    fn how(&self, item: &Classic) -> How {
        let mut about = MENUINFO {
            cbSize: size_of::<MENUINFO>() as u32,
            fMask: MIM_STYLE,
            ..MENUINFO::default()
        };
        // SAFETY: `about` is a valid place for the answer and says how large it is.
        let known = unsafe { GetMenuInfo(item.menu, &mut about) }.is_ok();
        if known && about.dwStyle.0 & MNS_NOTIFYBYPOS.0 != 0 {
            let position = WPARAM(item.position as usize);
            return How::Message(
                self.window,
                WM_MENUCOMMAND,
                position,
                LPARAM(item.menu.0 as isize),
            );
        }
        How::Message(
            self.window,
            WM_COMMAND,
            WPARAM(item.id as usize & 0xffff),
            LPARAM(0),
        )
    }

    fn found(&self, item: &Classic) -> Item {
        Item {
            path: item.path.clone(),
            enabled: item.enabled,
            how: self.how(item),
        }
    }
}

fn item(menu: HMENU, position: u32, path: &[String]) -> Option<Classic> {
    let mut text = [0_u16; 256];
    let mut about = MENUITEMINFOW {
        cbSize: size_of::<MENUITEMINFOW>() as u32,
        fMask: MIIM_FTYPE | MIIM_ID | MIIM_STATE | MIIM_STRING | MIIM_SUBMENU,
        dwTypeData: PWSTR(text.as_mut_ptr()),
        cch: text.len() as u32,
        ..MENUITEMINFOW::default()
    };
    // SAFETY: `about` says how large it and the place for the text are.
    unsafe { GetMenuItemInfoW(menu, position, MF_BYPOSITION.0 != 0, &mut about) }.ok()?;
    if about.fType.0 & MFT_SEPARATOR.0 != 0 {
        return None;
    }
    let text = String::from_utf16_lossy(text.get(..about.cch as usize)?);
    let (name, keys) = menu_text(&text);
    let mut path = path.to_vec();
    path.push(name);
    Some(Classic {
        path,
        keys: keys.into(),
        enabled: about.fState.0 & MFS_DISABLED.0 == 0,
        menu,
        below: about.hSubMenu,
        position,
        id: about.wID,
    })
}

/// The names in the menu bar of a classic app.
pub fn bar(window: HWND, until: Instant) -> Vec<String> {
    let bar = Reader { window, until }.bar().unwrap_or_default();
    bar.into_iter().filter_map(|mut it| it.path.pop()).collect()
}

/// The item that these keys choose. Nothing if the app has none that can be seen, and an error if that did not get clear in
/// time.
pub fn with_shortcut(
    window: HWND,
    read: &Reading,
    keys: &Keys,
    layout: Layout,
    until: Instant,
) -> Result<Vec<String>, Trouble> {
    let is_it = |text: &str| shortcut(text).is_some_and(|it| is_shortcut(keys, &it, layout));
    let reader = Reader { window, until };
    let mut open = reader.bar()?;
    while let Some(menu) = open.pop() {
        for item in reader.inside(&menu)? {
            if is_it(&item.keys) {
                return Ok(item.path);
            }
            if !item.below.is_invalid() && item.path.len() < DEEPEST {
                open.push(item);
            }
        }
    }
    let mut all = read.elements.iter().zip(&read.nodes);
    let found = all.find(|(element, _)| is_it(&element.text(UIA_AcceleratorKeyPropertyId)));
    Ok(found.map_or(Vec::new(), |(_, node)| vec![node.name.clone()]))
}

/// The item with these names, from the menu bar down. If there is none, the trouble says which ones there are instead.
/// `english` is whether the app is in English.
pub fn with_names(
    window: HWND,
    read: &Reading,
    names: &[String],
    english: bool,
    until: Instant,
) -> Result<Item, Trouble> {
    let reader = Reader { window, until };
    let (last, menus) = names.split_last().ok_or(Trouble::Gone)?;
    let mut here = reader.bar()?;
    if here.is_empty() {
        return drawn(read, names);
    }
    let title = |it: &Classic| it.path.last().cloned();
    let mut path: Vec<String> = Vec::new();
    for name in menus {
        let menu = only(here, name, title, |all| {
            menus::no_item(&path, english, all.into_iter().map(entry))
        })?;
        here = reader.inside(&menu)?;
        path = menu.path;
    }
    let item = only(here, last, title, |all| {
        menus::no_item(&path, english, all.into_iter().map(entry))
    })?;
    if item.below.is_invalid() {
        return Ok(reader.found(&item));
    }
    let inside = reader.inside(&item)?;
    Err(menus::no_end(
        &item.path,
        english,
        inside.into_iter().map(entry),
    ))
}

fn entry(mut item: Classic) -> Entry {
    Entry {
        name: item.path.pop().unwrap_or_default(),
        enabled: item.enabled,
        is_menu: !item.below.is_invalid(),
    }
}

/// In an app that draws its own menus.
fn drawn(read: &Reading, names: &[String]) -> Result<Item, Trouble> {
    let first = names.first().ok_or(Trouble::Gone)?;
    let is_bar = |it: &Element| it.number(UIA_ControlTypePropertyId) == Some(is::MENU_BAR);
    let bars = (0..read.nodes.len()).filter(|&it| is_bar(&read.elements[it]));
    let inside = bars.flat_map(|bar| bar + 1..read.nodes[bar].end);
    let items: Vec<usize> = inside
        .filter(|&it| {
            matches!(
                read.nodes[it].role,
                Role::MenuItem | Role::Button | Role::PopUpButton
            )
        })
        .collect();
    let entry = |it: usize| Entry {
        name: without_keys(&read.nodes[it].name).into(),
        enabled: !read.nodes[it].disabled,
        is_menu: false,
    };
    let title = |&it: &usize| Some(read.nodes[it].name.clone());
    let item = only(items, first, title, |all| {
        menus::no_item(&[], true, all.into_iter().map(entry))
    })?;
    Ok(Item {
        path: names.to_vec(),
        enabled: !read.nodes[item].disabled,
        how: How::Bar(read.elements[item].clone()),
    })
}

/// The one that is called so. `others` makes the trouble if there is none.
pub fn only<T>(
    items: Vec<T>,
    name: &str,
    title: impl Fn(&T) -> Option<String>,
    others: impl FnOnce(Vec<T>) -> Trouble,
) -> Result<T, Trouble> {
    let is_it = |it: &T| title(it).is_some_and(|title| is_called(&title, name));
    let (mut found, all): (Vec<_>, Vec<_>) = items.into_iter().partition(is_it);
    match (found.pop(), found.is_empty()) {
        (Some(item), true) => Ok(item),
        (Some(_), false) => Err(Trouble::Several),
        (None, _) => Err(others(all)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn two_items_with_the_same_name_are_too_many() {
        let names = |names: &[&str]| names.iter().map(|it| it.to_string()).collect::<Vec<_>>();
        let items = names(&["Open…", "Close", "Close"]);
        let title = |it: &String| Some(it.clone());
        let find = |name| only(items.clone(), name, title, |_| Trouble::Gone);
        assert_eq!(find("open"), Ok("Open…".into()));
        assert_eq!(find("Close"), Err(Trouble::Several));
        assert_eq!(find("Quit"), Err(Trouble::Gone));
    }

    #[test]
    fn a_window_that_is_gone_has_no_menus() {
        let until = Instant::now() + Duration::from_secs(1);
        assert!(bar(HWND::default(), until).is_empty());
    }
}
