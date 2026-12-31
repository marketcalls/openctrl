//! The menus of an app: what a shortcut does there, and choosing an item by its names.

use super::ax::{Answer, Element, Failed, Names, Value, is_late, sure};
use super::keys::{Layout, Shortcut, is_shortcut};
use super::kind::tidy;
use super::menus::{self, Entry};
use super::read::place;
use openctrl_core::action::Keys;
use openctrl_core::screen::{Place, Trouble};
use std::time::Instant;

const ITEM: [&str; 6] = [
    "AXTitle",
    "AXMenuItemCmdChar",
    "AXMenuItemCmdVirtualKey",
    "AXMenuItemCmdModifiers",
    "AXEnabled",
    "AXChildren",
];
const LONGEST: usize = 200;

/// Deep enough for every real menu.
const DEEPEST: usize = 6;

pub struct Item {
    /// With the names of the menus before it.
    pub path: Vec<String>,
    pub element: Element,
    pub enabled: bool,
    shortcut: Shortcut,
    below: Vec<Element>,
}

impl Item {
    fn leads_on(&self) -> bool {
        !self.below.is_empty() && self.path.len() < DEEPEST
    }

    pub fn is_menu(&self) -> bool {
        !self.below.is_empty()
    }

    pub fn place(&self) -> Place {
        let ask = |name| self.element.get(name).ok();
        place(ask("AXPosition"), ask("AXSize"))
    }
}

struct Reader {
    names: Names,
    until: Instant,
}

impl Reader {
    fn new(until: Instant) -> Reader {
        Reader {
            names: Names::new(&ITEM),
            until,
        }
    }

    /// The items of a menu, or the menus of the menu bar.
    fn items(&self, elements: Vec<Element>, path: &[String]) -> Result<Vec<Item>, Trouble> {
        let mut items = Vec::new();
        for element in elements {
            if Instant::now() >= self.until {
                return Err(Trouble::NoAnswer);
            }
            let answers = match element.get_all(&self.names) {
                Ok(answers) if !is_late(&answers) => answers,
                Ok(_) => return Err(Trouble::NoAnswer),
                Err(Failed::Gone | Failed::Unknown) => continue,
                Err(failed) => return Err(failed.into()),
            };
            items.push(item(element, answers, path));
        }
        Ok(items)
    }

    /// What opens when this item is chosen.
    fn inside(&self, item: &Item) -> Result<Vec<Item>, Trouble> {
        let mut elements = Vec::new();
        for menu in &item.below {
            elements.extend(menu.sure_many("AXChildren")?);
        }
        self.items(elements, &item.path)
    }
}

fn item(element: Element, answers: Vec<Answer>, path: &[String]) -> Item {
    let mut answers = answers.into_iter();
    let mut take = || answers.next()?.ok();
    let title = take().and_then(Value::text).unwrap_or_default();
    let mut path = path.to_vec();
    path.push(without_keys(&tidy(&title, LONGEST)).into());
    let shortcut = Shortcut {
        character: take().and_then(Value::text).unwrap_or_default(),
        code: take().and_then(Value::number).map(|it| it as u16),
        held: take().and_then(Value::number).map_or(0, |it| it as u32),
    };
    Item {
        path,
        element,
        shortcut,
        enabled: take().and_then(Value::flag) != Some(false),
        below: take().map_or(Vec::new(), Value::many),
    }
}

/// The names in the menu bar. An error if the app did not tell all of them.
pub fn bar(app: &Element) -> Result<Vec<String>, Failed> {
    let mut names = Vec::new();
    for menu in in_bar(app)? {
        names.extend(sure(menu.get("AXTitle"))?.and_then(Value::text));
    }
    Ok(names)
}

fn in_bar(app: &Element) -> Result<Vec<Element>, Failed> {
    let bar = app.sure_one("AXMenuBar")?;
    bar.map_or(Ok(Vec::new()), |it| it.sure_many("AXChildren"))
}

/// The item that these keys choose. Nothing if the app has none, and an error if that did not get clear in time.
pub fn with_shortcut(
    app: &Element,
    keys: &Keys,
    layout: &Layout,
    until: Instant,
) -> Result<Option<Item>, Trouble> {
    let reader = Reader::new(until);
    let mut open = reader.items(in_bar(app)?, &[])?;
    // Under the first one the system lists what the person opened last. No shortcut is there, and it is nobody's business.
    let system = open.first().map(|it| it.path.clone()).unwrap_or_default();
    while let Some(menu) = open.pop() {
        for item in reader.inside(&menu)? {
            if is_shortcut(keys, &item.shortcut, layout) {
                return Ok(Some(item));
            }
            if !item.below.is_empty()
                && item.path.len() < DEEPEST
                && !item.path.starts_with(&system)
            {
                open.push(item);
            }
        }
    }
    Ok(None)
}

/// The item with these names, from the menu bar down. If there is none, the trouble says which ones there are instead.
pub fn with_names(app: &Element, names: &[String], until: Instant) -> Result<Item, Trouble> {
    let reader = Reader::new(until);
    let mut here = reader.items(in_bar(app)?, &[])?;
    let bar: Vec<_> = here
        .iter()
        .filter_map(|it| it.path.last().cloned())
        .collect();
    // What is under the first one belongs to the system, see `with_shortcut`.
    let system = bar.first();
    let is_english = |path: &[String]| is_english(&bar) && path.first() != system;
    let missing = |path: &[String], all: Vec<Item>| {
        let others = all.into_iter().filter(|it| it.path.first() != system);
        menus::no_item(path, is_english(path), others.map(entry))
    };
    let mut path: Vec<String> = Vec::new();
    let (last, menus) = names.split_last().ok_or(Trouble::Gone)?;
    for name in menus {
        let menu = only(here, name, |all| missing(&path, all))?;
        here = reader.inside(&menu)?;
        path = menu.path;
    }
    let item = only(here, last, |all| missing(&path, all))?;
    if item.below.is_empty() {
        return Ok(item);
    }
    let inside = reader.inside(&item)?;
    Err(menus::no_end(
        &item.path,
        is_english(&item.path),
        inside.into_iter().map(entry),
    ))
}

/// The menu with these names, from the menu bar down. Never the first one, see `with_shortcut`.
pub fn leading_to(app: &Element, names: &[String], until: Instant) -> Result<Item, Trouble> {
    let reader = Reader::new(until);
    let mut here = reader.items(in_bar(app)?.into_iter().skip(1).collect(), &[])?;
    let (last, menus) = names.split_last().ok_or(Trouble::Gone)?;
    for name in menus {
        here = reader.inside(&only(here, name, |_| Trouble::Gone)?)?;
    }
    let menu = only(here, last, |_| Trouble::Gone)?;
    match menu.below.is_empty() {
        true => Err(Trouble::Gone),
        false => Ok(menu),
    }
}

/// The one in the menu bar that is open.
pub fn open(app: &Element) -> Result<Option<Element>, Trouble> {
    let mut menus = in_bar(app)?.into_iter().skip(1);
    Ok(menus.find(is_open))
}

fn is_open(menu: &Element) -> bool {
    menu.flag("AXSelected") == Some(true)
}

/// What the open menu of the menu bar shows, together with the menus that are open beside it. Empty if none is open.
pub fn shown(app: &Element, until: Instant) -> Result<Vec<Item>, Trouble> {
    let Some(menu) = open(app)? else {
        return Ok(Vec::new());
    };
    let reader = Reader::new(until);
    let mut all: Vec<Item> = Vec::new();
    let mut here = reader.items(vec![menu], &[])?;
    while let Some(menu) = here.iter().find(|it| is_open(&it.element) && it.leads_on()) {
        let inside = reader.inside(menu)?;
        // The menu bar itself is not a part of it.
        if menu.path.len() > 1 {
            all.append(&mut here);
        }
        here = inside;
    }
    all.append(&mut here);
    Ok(all)
}

fn entry(mut item: Item) -> Entry {
    Entry {
        name: item.path.pop().unwrap_or_default(),
        enabled: item.enabled,
        is_menu: !item.below.is_empty(),
    }
}

/// The one that is called so. `others` makes the trouble if there is none.
fn only(
    items: Vec<Item>,
    name: &str,
    others: impl Fn(Vec<Item>) -> Trouble,
) -> Result<Item, Trouble> {
    let is_it = |it: &Item| it.path.last().is_some_and(|title| is_called(title, name));
    let (mut found, all): (Vec<_>, Vec<_>) = items.into_iter().partition(is_it);
    match (found.pop(), found.is_empty()) {
        (Some(item), true) => Ok(item),
        (Some(_), false) => Err(Trouble::Several),
        (None, _) => Err(others(all)),
    }
}

/// The dots at the end only say that a question follows, and nobody can hear or type them reliably.
fn is_called(title: &str, name: &str) -> bool {
    let plain = |text: &str| {
        let text = without_keys(&tidy(text, LONGEST)).to_lowercase();
        text.trim_end_matches(['.', '\u{2026}', ' ']).to_string()
    };
    !name.trim().is_empty() && plain(title) == plain(name)
}

/// Where a menu cannot show the shortcut itself, some apps write it behind the name, such as "New Terminal [⌃⇧₹]".
fn without_keys(title: &str) -> &str {
    let parts = title.strip_suffix(']').and_then(|it| it.rsplit_once(" ["));
    let are_keys = |keys: &str| keys.starts_with(['\u{2303}', '\u{2325}', '\u{21e7}', '\u{2318}']);
    match parts {
        Some((name, keys)) if are_keys(keys) && !name.trim().is_empty() => name.trim_end(),
        _ => title,
    }
}

/// Whether these names in the menu bar are English ones. One alone proves nothing: other languages say "File" or "Help" too.
pub fn is_english(menus: &[String]) -> bool {
    let has = |name: &str| menus.iter().any(|it| it == name);
    let sure = ["View", "Window", "Format", "Go"];
    let common = ["File", "Edit", "Help"];
    sure.iter().any(|it| has(it)) && common.iter().any(|it| has(it))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_is_found_with_and_without_its_dots_but_not_by_half_a_name() {
        assert!(is_called("Save As…", "Save As..."));
        assert!(is_called("Save As…", "save as"));
        assert!(!is_called("Save As…", "Save"));
        assert!(!is_called("", ""));
    }

    #[test]
    fn the_menu_bar_shows_whether_an_app_is_in_english() {
        let english = |names: &str| {
            let names: Vec<_> = names.split(' ').map(String::from).collect();
            is_english(&names)
        };
        assert!(english("Notes File Edit Format View Window Help"));
        assert!(!english(
            "Notizen Ablage Bearbeiten Darstellung Fenster Hilfe"
        ));
        assert!(!english("Notes File Edit Lihat Jendela Bantuan"));
        assert!(!english("Notities Archief Wijzig Weergave Venster Help"));
        assert!(!english(""));
    }
}
