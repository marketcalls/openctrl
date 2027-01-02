//! The menu bar of a Mac.

use super::*;
use crate::action::Direction;
use crate::local::Local;
use crate::screen::MenuItem;
use std::cell::RefCell;
use std::rc::Rc;

const FILE: [&str; 4] = ["New", "Export As\u{2026}", "Send Now", "Move to Trash"];

impl Desk {
    pub(super) fn with_menus() -> Desk {
        Desk {
            bar: vec![("File", FILE.into()), ("Edit", vec!["Copy"])],
            selected: vec!["letter.txt".into()],
            ..Desk::new(controls(&[
                (Role::Button, "New"),
                (Role::TextArea, "Letter"),
            ]))
        }
    }

    pub(super) fn open_items(&self) -> Vec<MenuItem> {
        let Some((menu, items)) = self.open.map(|it| &self.bar[it]) else {
            return vec![];
        };
        let names: Vec<_> = items.iter().map(|it| (Role::MenuItem, *it)).collect();
        let item = |(control, id): (Control, u32)| MenuItem {
            path: vec![menu.to_string(), control.name.clone()],
            is_menu: false,
            control: Control {
                id: ControlId(id),
                ..control
            },
        };
        controls(&names).into_iter().zip(100..).map(item).collect()
    }

    pub(super) fn find_menu(&self, names: &[String]) -> Result<Target, Trouble> {
        let menu = names.first().map(|name| {
            let is_it = |it: &&(&str, Vec<&str>)| it.0.eq_ignore_ascii_case(name);
            self.bar
                .iter()
                .find(is_it)
                .ok_or(Trouble::NotInMenu(String::new()))
        });
        menu.transpose()?;
        // While a menu is open, it has the focus.
        let selected = self.open.is_none().then(|| self.selected.clone());
        Ok(Target {
            app: self.app(),
            window: Some(self.window()),
            menu_item: names.to_vec(),
            selected: selected.unwrap_or_default(),
            language: Some("en".into()),
            complete: true,
            ..Target::default()
        })
    }

    pub(super) fn change_menu(&mut self, action: &Action) {
        self.open = match action {
            Action::ShowMenu(names) => {
                let is_it = |name: &String| {
                    let mut bar = self.bar.iter();
                    bar.position(|it| it.0.eq_ignore_ascii_case(name))
                };
                names.first().and_then(is_it)
            }
            _ => None,
        };
    }
}

fn show(names: &[&str]) -> Action {
    Action::ShowMenu(names.iter().map(|it| it.to_string()).collect())
}

fn choose(names: &[&str]) -> Action {
    Action::Menu(names.iter().map(|it| it.to_string()).collect())
}

#[test]
fn a_menu_opens_by_its_name_and_then_its_items_have_names_and_numbers() {
    let mut desk = Desk::with_menus();
    for text in ["click file", "click the file menu", "press menu file"] {
        desk = Desk::with_menus();
        assert_eq!(
            says(text, &mut desk),
            done("Opened the menu file"),
            "{text}"
        );
        assert_eq!(desk.did, [show(&["file"])]);
    }
    let Touched::Which(which) = says("show numbers", &mut desk) else {
        panic!("no numbers")
    };
    assert_eq!(which.places().len(), FILE.len());
    // The button "New" lies behind the menu.
    let Some(second) = read_number("2", &which) else {
        panic!("no number")
    };
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    desk.did.clear();
    let end = carry_out(&second, &mut desk, Some(System::Mac), &go);
    assert_eq!(end, done("Pressed Export As\u{2026}"));
    let export = [show(&[]), choose(&["File", "Export As\u{2026}"])];
    assert_eq!(desk.did, export);

    for text in ["click new", "choose new", "select New"] {
        says("click file", &mut desk);
        desk.did.clear();
        assert_eq!(says(text, &mut desk), done("Pressed New"), "{text}");
        assert_eq!(desk.did, [show(&[]), choose(&["File", "New"])], "{text}");
    }
    // Nobody ticks something in a menu.
    says("click file", &mut desk);
    desk.did.clear();
    assert_eq!(says("tick new", &mut desk), Touched::Nothing);
    assert_eq!(desk.did, [show(&[])]);
}

/// What is chosen in an open menu is judged like any menu command, with the names of what it is done to.
#[test]
fn an_open_menu_is_no_way_around_the_rules() {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let heard = asked.clone();
    let real = move |action: &Action, target: &Target, told: &Told| {
        let verdict = Rules::default().judge(action, target, told);
        if let Verdict::Ask(question) = &verdict {
            heard.borrow_mut().push(question.title.clone());
        }
        verdict
    };
    for item in ["click move to trash", "click send now"] {
        let mut desk = Desk::with_menus();
        let mac = Some(System::Mac);
        let opened = carry_out(&read("click file").unwrap(), &mut desk, mac, &real);
        assert_eq!(opened, done("Opened the menu file"));
        let end = carry_out(&read(item).unwrap(), &mut desk, mac, &real);
        assert_eq!(end, Touched::Over(Outcome::Refused), "{item}");
        assert_eq!(desk.did, [show(&["file"]), show(&[])], "{item}");
    }
    let asked = asked.borrow();
    assert!(asked[0].contains("letter.txt"), "{asked:?}");
}

#[test]
fn no_key_goes_into_an_open_menu() {
    let mut desk = Desk::with_menus();
    says("click file", &mut desk);
    for text in ["press enter", "press down", "press space"] {
        let Touched::Over(Outcome::Said(why)) = says(text, &mut desk) else {
            panic!("pressed it")
        };
        assert!(why.starts_with("A menu is open"), "{why}");
    }
    assert_eq!(says("press escape", &mut desk), done("Closed the menu"));
    assert_eq!(desk.did, [show(&["file"]), show(&[])]);
}

/// Otherwise the menu would get the click and the letters.
#[test]
fn whatever_is_about_the_window_closes_the_menu_first() {
    for (text, then) in [
        ("click letter", Action::Press(ControlId(2))),
        ("double click new", Action::DoubleClick(ControlId(1))),
        (
            "type hello into the letter field",
            Action::Type(ControlId(2), "hello".into()),
        ),
    ] {
        let mut desk = Desk::with_menus();
        says("click file", &mut desk);
        says(text, &mut desk);
        assert_eq!(desk.did, [show(&["file"]), show(&[]), then], "{text}");
    }
    let mut desk = Desk::with_menus();
    says("click file", &mut desk);
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    let mut hands = Hands {
        desktop: &mut desk,
        person: &mut Nobody,
        judge: &go,
        signal: &Signal::default(),
        presenter: None,
        did: false,
        entered: false,
    };
    let down = Local::Scroll(Direction::Down);
    down.carry_out(&Told::default(), &mut hands);
    assert_eq!(desk.did[1], show(&[]));
}

/// "Click View" is about the menu that everybody sees, and not about "View cart".
#[test]
fn a_menu_with_this_very_name_comes_before_a_part_of_a_name() {
    let view = || vec![("View", vec!["Zoom In"])];
    let shop = |on_it: &[(Role, &str)]| Desk {
        bar: view(),
        ..Desk::browser(controls(on_it))
    };
    let cart = (Role::Link, "View cart");
    let profile = (Role::Button, "View profile");
    for (cut, on_it) in [
        (false, &[cart][..]),
        (true, &[cart]),
        (false, &[cart, profile]),
        (false, &[(Role::Text, "Point of view")]),
    ] {
        let mut desk = Desk { cut, ..shop(on_it) };
        let opened = done("Opened the menu view");
        assert_eq!(says("click view", &mut desk), opened, "{on_it:?}");
        assert_eq!(desk.did, [show(&["view"])], "{on_it:?}");
    }
    for (text, on_it, action) in [
        (
            "click view",
            &[cart, (Role::Button, "View")][..],
            Action::Press(ControlId(2)),
        ),
        (
            "click view button",
            &[(Role::Button, "View")],
            Action::Press(ControlId(1)),
        ),
        (
            "right click view",
            &[cart],
            Action::RightClick(ControlId(1)),
        ),
        ("click view cart", &[cart], Action::Press(ControlId(1))),
        (
            "click profile",
            &[cart, profile],
            Action::Press(ControlId(2)),
        ),
    ] {
        let mut desk = shop(on_it);
        says(text, &mut desk);
        assert_eq!(desk.did, [action], "{text}");
    }
}

#[test]
fn what_is_in_the_window_comes_before_the_menu_bar() {
    let mut desk = Desk::with_menus();
    desk.bar.push(("New", vec!["Folder"]));
    assert_eq!(says("click new", &mut desk), done("Pressed New"));
    assert_eq!(desk.did, [Action::Press(ControlId(1))]);
    assert_eq!(says("click weather", &mut desk), Touched::Nothing);
    // On other systems, the menu bar is a part of the window.
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    let file = read("click file").unwrap();
    let end = carry_out(&file, &mut desk, Some(System::Windows), &go);
    assert_eq!(end, Touched::Nothing);
    assert_eq!(says("right click file", &mut desk), Touched::Nothing);
}
