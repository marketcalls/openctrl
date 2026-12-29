//! What an AI hears if it calls an item of a menu by a wrong name: which names there are. Without that it can only guess again.
//!
//! Only names that the app itself brings. Some menus also list the pages, files and people of the person, and they are nobody
//! else's business. When in doubt, nothing is told.

use super::words::{cut, tidy};
use openctrl_core::screen::Trouble;

/// The AI gets no more than this of a reason, with the sentence around the names.
const ROOM: usize = 430;
const MOST: usize = 40;
const LONGEST: usize = 60;

pub struct Entry {
    pub name: String,
    pub enabled: bool,
    /// It opens a menu of its own.
    pub is_menu: bool,
}

/// Nothing in the menu at this path, from the menu bar down, is called so. `english` is whether the app is in English, because
/// only then a menu says by its name that it lists something private.
pub fn no_item(path: &[String], english: bool, all: impl IntoIterator<Item = Entry>) -> Trouble {
    let Some(menu) = path.last() else {
        let all = all.into_iter().map(|it| Entry {
            is_menu: false, // all of them are
            ..it
        });
        return told("There is no such menu. The menu bar has: ", names(all));
    };
    let menu = tidy(menu, LONGEST);
    match is_told(path, english) {
        true => told(
            &format!("There is no such item. The menu {menu} has: "),
            names(all),
        ),
        false => Trouble::NotInMenu(format!("There is no such item in the menu {menu}.")),
    }
}

/// What the path leads to opens a menu, and somebody still has to choose in there.
pub fn no_end(path: &[String], english: bool, inside: impl IntoIterator<Item = Entry>) -> Trouble {
    const IS_MENU: &str = "This is a menu and not an item in one.";
    match is_told(path, english) {
        true => told(&format!("{IS_MENU} It has: "), names(inside)),
        false => Trouble::NotInMenu(IS_MENU.into()),
    }
}

fn is_told(path: &[String], english: bool) -> bool {
    english && !path.iter().any(|it| lists_private(it))
}

/// By its name. These bring pages that were opened, files, windows with their titles, people and mailboxes.
fn lists_private(menu: &str) -> bool {
    const PRIVATE: &str = "history bookmark bookmarks favorites favourites recent recents recently window windows tab tabs people \
        profile profiles account accounts contact contacts mailbox mailboxes folder folders playlist playlists library share to \
        with develop scripts services reopen undo redo";
    let words = menu.to_lowercase();
    let mut words = words.split(|it: char| !it.is_alphanumeric());
    words.any(|word| PRIVATE.split_whitespace().any(|it| it == word))
}

/// Some apps list the last files right in the menu File. They have a number, a path or an ending, or stand in quotes.
fn names_something(item: &str) -> bool {
    let has_ending = item.rsplit_once('.').is_some_and(|(name, ending)| {
        let is_ending = |it: char| it.is_ascii_alphanumeric();
        !name.is_empty() && (1..=5).contains(&ending.len()) && ending.chars().all(is_ending)
    });
    let signs = ['\\', '@', '"', '\u{201c}', '\u{201e}', '\u{ab}'];
    let is_first = |it: char| it.is_numeric() || ['/', '~'].contains(&it);
    has_ending || item.starts_with(is_first) || item.contains(signs) || item.contains("://")
}

fn names(all: impl IntoIterator<Item = Entry>) -> Vec<String> {
    let all = all.into_iter().filter(|it| it.enabled);
    let all = all.filter(|it| !it.name.trim().is_empty() && !names_something(&it.name));
    let name = |it: Entry| {
        let mark = if it.is_menu { " >" } else { "" };
        cut(&it.name, LONGEST) + mark
    };
    all.map(name).collect()
}

fn told(begin: &str, names: Vec<String>) -> Trouble {
    let mut text = String::from(begin);
    let mut left = ROOM.saturating_sub(begin.chars().count());
    let mut told = 0;
    for name in names.iter().take(MOST) {
        let next = if told > 0 { ", " } else { "" };
        let length = name.chars().count() + next.len();
        if length > left {
            break;
        }
        text += next;
        text += name;
        (left, told) = (left - length, told + 1);
    }
    text += match (told, names.len()) {
        (0, _) => "nothing that can be chosen now",
        (told, all) if told < all => ", and more",
        _ => "",
    };
    text += ".";
    if names[..told].iter().any(|it| it.ends_with(" >")) {
        text += " Those with > open a menu.";
    }
    Trouble::NotInMenu(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(names: &[&str]) -> Vec<Entry> {
        let entry = |name: &&str| Entry {
            name: name.trim_end_matches('>').into(),
            enabled: !name.ends_with('-'),
            is_menu: name.ends_with('>'),
        };
        names.iter().map(entry).collect()
    }

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|it| it.to_string()).collect()
    }

    fn text(trouble: Trouble) -> String {
        match trouble {
            Trouble::NotInMenu(text) => text,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_names_of_a_menu_are_told() {
        let file = entries(&[
            "New",
            "",
            "Open\u{2026}",
            "Open Recent>",
            "Export As>",
            "Print-",
        ]);
        let expected = "There is no such item. The menu File has: New, Open\u{2026}, Open Recent >, Export As >. Those with > open a \
            menu.";
        assert_eq!(text(no_item(&path(&["File"]), true, file)), expected);
        let bar = text(no_item(&[], false, entries(&["Ablage", "Bearbeiten"])));
        assert_eq!(
            bar,
            "There is no such menu. The menu bar has: Ablage, Bearbeiten."
        );
        let export = text(no_end(
            &path(&["File", "Export As"]),
            true,
            entries(&["PDF\u{2026}"]),
        ));
        assert_eq!(
            export,
            "This is a menu and not an item in one. It has: PDF\u{2026}."
        );
        let off = text(no_item(&path(&["Edit"]), true, entries(&["Cut-"])));
        assert!(off.ends_with("nothing that can be chosen now."), "{off}");
    }

    #[test]
    fn what_a_person_opened_is_not_told() {
        for menus in [
            &["History"][..],
            &["File", "Open Recent"],
            &["Bookmarks", "Work"],
            &["Window"],
            &["Message", "Move to"],
            &["Go", "Recent Folders"],
        ] {
            for trouble in [
                no_item(&path(menus), true, entries(&["Results of my blood test"])),
                no_end(&path(menus), true, entries(&["Results of my blood test"])),
            ] {
                let text = text(trouble);
                assert!(!text.contains("blood"), "{text}");
            }
        }
        // Nobody knows what this menu is.
        let foreign = no_item(&path(&["Verlauf"]), false, entries(&["Meine Blutwerte"]));
        assert_eq!(text(foreign), "There is no such item in the menu Verlauf.");
        let file = [
            "Close",
            "1 letter to Sam",
            "C:\\Users\\sam\\letter",
            "letter to Sam.docx",
            "Save \u{201c}Dear Sam\u{201d}",
            "~/letters/Sam",
            "Show/Hide Rulers",
            "Save As...",
        ];
        let text = text(no_item(&path(&["File"]), true, entries(&file)));
        assert_eq!(
            text,
            "There is no such item. The menu File has: Close, Show/Hide Rulers, Save As...."
        );
    }

    #[test]
    fn it_is_never_longer_than_what_the_ai_gets_of_it() {
        let long = "An item with quite a long name>";
        for names in [vec![long; 100], vec!["A"; 100]] {
            let text = text(no_item(&path(&["Format"]), true, entries(&names)));
            assert!(text.chars().count() < 490, "{}", text.chars().count());
            assert!(text.contains(", and more."), "{text}");
        }
    }
}
