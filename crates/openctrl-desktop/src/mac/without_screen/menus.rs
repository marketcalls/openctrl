//! The menus of an app: what an AI hears of them, and opening one for a person.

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

fn show(names: &[&str]) -> Action {
    Action::ShowMenu(names.iter().map(|it| it.to_string()).collect())
}

/// The path of everything that the open menu shows.
fn shown(look: &Look) -> Vec<String> {
    look.menu.iter().map(|it| it.path.join(" > ")).collect()
}

#[test]
fn a_menu_opens_and_shows_what_is_in_it_and_nothing_that_is_still_closed() {
    let (mut desk, menus) = desk();
    let look = desk.look();
    assert_eq!(shown(&look), [""; 0]);
    let controls = look.controls.len();
    desk.run(&look, show(&["file"])).unwrap();
    let look = desk.look();
    let file = [
        "File > New",
        "File > Open Recent",
        "File > Export As\u{2026}",
        "File > Print",
    ];
    assert_eq!(shown(&look), file);
    assert_eq!(look.menu.iter().filter(|it| it.is_menu).count(), 2);
    // The window stays as it is, and no number stands for two things.
    assert_eq!(look.controls.len(), controls);
    let mut ids: Vec<_> = look.menu.iter().map(|it| it.control.id).collect();
    ids.extend(look.controls.iter().map(|it| it.id));
    ids.sort_by_key(|it| it.0);
    ids.dedup();
    assert_eq!(ids.len(), controls + 4);

    desk.run(&look, show(&["File", "Export As\u{2026}"]))
        .unwrap();
    let look = desk.look();
    assert_eq!(shown(&look)[..4], file);
    assert_eq!(
        shown(&look)[4..],
        [
            "File > Export As\u{2026} > PDF",
            "File > Export As\u{2026} > Picture"
        ]
    );

    desk.run(&look, show(&[])).unwrap();
    assert_eq!(shown(&desk.look()), [""; 0]);
    let file = called(&menus, "File").many("AXChildren").remove(0);
    assert_eq!(desk.app.done().last(), Some(&("AXCancel".into(), file)));
}

#[test]
fn only_menus_open_and_never_the_one_of_the_system() {
    let (mut desk, menus) = desk();
    let look = desk.look();
    for names in [
        &["System"][..],
        &["Datei"],
        &["File", "New"],
        &["File", "Edit"],
    ] {
        assert_eq!(
            desk.mac.find(&show(names), &look),
            Err(Trouble::Gone),
            "{names:?}"
        );
    }
    assert!(desk.sent().is_empty());
    // The person opened that one.
    fake::set(&menus[0], "AXSelected", Value::Flag(true));
    assert_eq!(shown(&desk.look()), [""; 0]);
}

/// Somebody presses Stop, or another app comes to the front.
#[test]
fn no_menu_opens_after_a_stop_or_in_another_app() {
    let (mut desk, _) = desk();
    let look = desk.look();
    let target = desk.mac.find(&show(&["File"]), &look).unwrap();
    let approved = approve(&show(&["File"]), &target);
    let signal = Signal::default();
    signal.stop();
    assert_eq!(desk.mac.act(approved, &signal), Err(Trouble::Stopped));

    let app = desk.app.app.clone();
    let target = desk.mac.find(&show(&["File"]), &look).unwrap();
    let approved = approve(&show(&["File"]), &target);
    fake::set(&app, "AXFrontmost", Value::Flag(false));
    let end = desk.mac.act(approved, &Signal::default());
    assert!(matches!(end, Err(Trouble::LostFocus(_))), "{end:?}");
    assert!(desk.sent().is_empty());
}

/// A Mac blinks the item first. Whoever looks before the menu has closed sees the old choice, and would choose once more.
#[test]
fn a_choice_in_an_open_menu_is_waited_for() {
    const BLINKS: Duration = Duration::from_millis(250);
    let (mut desk, drawn) = Desk::new(
        "AXPopUpButton Color=Red\n  AXMenu\n    AXMenuItem Red\n    AXMenuItem Blue\nAXButton Send",
    );
    let look = desk.look();
    let blue = Action::Press(id(&look, "Blue"));
    fake::set_after(BLINKS, &drawn[0], "AXValue", Value::Text("Blue".into()));
    fake::set_after(BLINKS, &drawn[0], "AXChildren", Value::Many(vec![]));
    assert_eq!(desk.run(&look, blue), Ok(None));
    let look = desk.look();
    let color = look.controls.iter().find(|it| it.name == "Color").unwrap();
    assert_eq!(color.value.as_deref(), Some("Blue"));
}

/// Not every app takes its menu away, and an item can open the next menu.
#[test]
fn a_menu_that_stays_open_is_not_waited_for_long() {
    let (mut desk, _) = Desk::new(
        "AXPopUpButton Color=Red\n  AXMenu\n    AXMenuItem Red\n    AXMenuItem More\n      AXMenu\n        AXMenuItem Pink",
    );
    let look = desk.look();
    let start = Instant::now();
    let more = Action::Press(id(&look, "More"));
    assert_eq!(desk.run(&look, more), Ok(None));
    assert!(
        start.elapsed() < Duration::from_millis(300),
        "it opens the next one"
    );
    let start = Instant::now();
    let red = Action::Press(id(&look, "Red"));
    assert_eq!(desk.run(&look, red), Ok(None));
    assert!(start.elapsed() < Duration::from_millis(1500));
}

/// Where a menu cannot show the shortcut itself, some apps write it behind the name.
#[test]
fn an_item_is_found_without_the_shortcut_behind_its_name() {
    let (mut desk, _) = Desk::new("AXTextArea Code");
    desk.app.menu_bar(
        "AXMenuBarItem System\nAXMenuBarItem Terminal\n  AXMenu\n    AXMenuItem New Terminal [\u{2303}\u{21e7}\u{20b9}]\n    \
         AXMenuItem Shortcuts [\u{2318}K \u{2318}S]\n    AXMenuItem Close [\u{2318}]]\n    AXMenuItem Notes [old]",
    );
    let look = desk.look();
    let mut find = |name: &str| {
        let names = vec!["Terminal".to_string(), name.to_string()];
        let target = desk.mac.find(&Action::Menu(names), &look);
        target.map(|it| it.menu_item[1].clone())
    };
    assert_eq!(find("New Terminal"), Ok("New Terminal".into()));
    assert_eq!(
        find("New Terminal [\u{2303}\u{21e7}\u{20b9}]"),
        Ok("New Terminal".into())
    );
    assert_eq!(find("shortcuts"), Ok("Shortcuts".into()));
    assert_eq!(find("Close"), Ok("Close".into()));
    // That is a part of the name.
    assert!(matches!(find("Notes"), Err(Trouble::NotInMenu(_))));
    assert_eq!(find("Notes [old]"), Ok("Notes [old]".into()));
}
