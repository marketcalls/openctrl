//! The menus of an app: what an AI hears of them.

use super::*;

const MANY: &str = "
AXMenuBarItem System
  AXMenu
    AXMenuItem letter to the doctor
AXMenuBarItem Things
  AXMenu
    AXMenuItem Quit
AXMenuBarItem File
  AXMenu
    AXMenuItem New
    AXMenuItem
    AXMenuItem Open Recent
      AXMenu
        AXMenuItem my blood test
    AXMenuItem Export As\u{2026}
      AXMenu
        AXMenuItem PDF
        AXMenuItem Picture
    AXMenuItem Print
AXMenuBarItem History
  AXMenu
    AXMenuItem A page about an illness
AXMenuBarItem View
  AXMenu
    AXMenuItem Bigger";

fn desk() -> (Desk, Vec<Element>) {
    let (mut desk, _) = Desk::new("AXButton Save");
    let menus = desk.app.menu_bar(MANY);
    desk.look();
    (desk, menus)
}

fn called<'a>(menus: &'a [Element], name: &str) -> &'a Element {
    let is_it = |it: &&Element| it.text("AXTitle").as_deref() == Some(name);
    menus.iter().find(is_it).unwrap()
}

/// What an AI hears that chooses this.
fn hears(desk: &mut Desk, names: &[&str]) -> String {
    let look = desk.look();
    let names = names.iter().map(|it| it.to_string()).collect();
    match desk.mac.find(&Action::Menu(names), &look) {
        Err(Trouble::NotInMenu(text)) => text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn whoever_names_a_menu_item_wrongly_hears_which_ones_there_are() {
    let (mut desk, menus) = desk();
    let print = called(&menus, "Print");
    fake::set(print, "AXEnabled", Value::Flag(false));
    assert_eq!(
        hears(&mut desk, &["File", "Export"]),
        "There is no such item. The menu File has: New, Open Recent >, Export As\u{2026} >. Those with > open a menu."
    );
    assert_eq!(
        hears(&mut desk, &["File", "Export As", "Movie"]),
        "There is no such item. The menu Export As\u{2026} has: PDF, Picture."
    );
    // This one leads to a menu, and nothing in it was chosen.
    assert_eq!(
        hears(&mut desk, &["File", "Export As"]),
        "This is a menu and not an item in one. It has: PDF, Picture."
    );
    assert_eq!(
        hears(&mut desk, &["Datei", "Neu"]),
        "There is no such menu. The menu bar has: Things, File, History, View."
    );
    assert!(desk.sent().is_empty());
}

#[test]
fn nobody_hears_what_the_person_opened_last() {
    let (mut desk, menus) = desk();
    for names in [
        &["System", "Sleep"][..],
        &["System"],
        &["File", "Open Recent", "report"],
        &["File", "Open Recent"],
        &["History", "Clear"],
    ] {
        let heard = hears(&mut desk, names);
        for private in ["doctor", "blood", "illness"] {
            assert!(!heard.contains(private), "{heard}");
        }
    }
    // In another language nobody knows what a menu lists.
    for (name, foreign) in [
        ("File", "Ablage"),
        ("View", "Darstellung"),
        ("History", "Verlauf"),
    ] {
        fake::set(called(&menus, name), "AXTitle", fake::text(foreign));
    }
    desk.mac.english.clear();
    let heard = hears(&mut desk, &["Verlauf", "Zur\u{fc}ck"]);
    assert_eq!(heard, "There is no such item in the menu Verlauf.");
}
