//! Fields on a web page of our own, in a browser with a profile of its own. They open the browser for a moment, so they run only when
//! asked, like those in `on_screen`. The page writes down what it has heard, so that openctrl does not judge its own work.
#![allow(
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test ends when something is missing"
)]

use super::on_screen::approve;
use super::on_windows::{Folder, browse, look_at_rest};
use super::{Windows, system};
use openctrl_core::action::Action;
use openctrl_core::screen::{Control, Desktop, Look, Role, Signal, Trouble};

/// Pages for bookings allow only some days and hours, and older ones put a field for searching into something else.
const FORM: &str = r#"<!doctype html><html lang="en"><title>Booking</title><body>
<p id="heard">heard: nothing</p>
<div role="radiogroup" aria-label="Payment">
  <span role="radio" tabindex="0" aria-checked="true">Card</span>
  <span role="radio" tabindex="0" aria-checked="false">Bill</span></div>
<div role="combobox" aria-expanded="false"><input aria-label="City"></div>
<select aria-label="Seat"><option>Window</option><option>Aisle</option></select>
<select aria-label="Meal" disabled><option>Soup</option></select>
<input type="date" aria-label="Any day">
<input type="date" aria-label="This year" min="2027-01-10" max="2027-12-31">
<input type="date" aria-label="This month" min="2027-03-05" max="2027-03-20">
<input type="time" aria-label="Office hours" min="09:00" max="17:00">
<input type="time" aria-label="With seconds" step="1">
<input type="datetime-local" aria-label="Both" min="2027-01-10T08:00" max="2027-12-31T20:00">
<input type="month" aria-label="Whole month">
<script>
const tell = () => heard.textContent = 'heard: ' + [...document.querySelectorAll('input, select')]
    .filter(it => it.value).map(it => it.getAttribute('aria-label') + '=' + it.value).join(', ')
    + ', ' + document.querySelector('[aria-checked=true]').textContent;
addEventListener('input', tell);
document.querySelectorAll('[role=radio]').forEach(it => it.onclick = () => {
    document.querySelectorAll('[role=radio]').forEach(other => other.ariaChecked = other === it);
    tell();
});
</script>"#;

fn named<'a>(look: &'a Look, name: &str) -> Option<&'a Control> {
    let is_it = |it: &&Control| it.name == name && it.role != Role::Text;
    look.controls.iter().find(is_it)
}

#[test]
#[ignore = "opens a browser"]
fn the_fields_of_a_form_are_found_and_filled() {
    let folder = Folder::new("form");
    let page = folder.write("form.html", FORM);
    let (opened, _browser) = browse(&folder, &page);
    let mut windows = Windows::only(system::app_of(opened.0));
    let look = look_at_rest(&mut windows, |it| named(it, "Whole month").is_some());
    let roles = [
        ("Bill", Role::RadioButton),
        ("City", Role::TextField),
        ("Seat", Role::PopUpButton),
        ("Meal", Role::PopUpButton),
        ("This year", Role::TextField),
        ("Office hours", Role::TextField),
    ];
    let found = roles.map(|(name, _)| (name, named(&look, name).map(|it| it.role)));
    assert_eq!(found, roles.map(|(name, role)| (name, Some(role))));

    let mut heard = |name: &str, words: Option<&str>| {
        let look = windows.look(false).unwrap();
        let id = named(&look, name).unwrap().id;
        let action = match words {
            Some(words) => Action::Type(id, words.into()),
            None => Action::Press(id),
        };
        let target = windows.find(&action, &look).unwrap();
        let done = windows.act(approve(&action, &target), &Signal::default());
        let look = windows.look(false).unwrap();
        let heard = look.controls.iter().map(|it| it.name.as_str());
        let heard = heard.filter_map(|it| it.strip_prefix("heard: ")).next();
        let value = named(&look, name).unwrap().value.clone();
        (done, value.unwrap_or_default(), heard.unwrap().to_owned())
    };
    let (done, _, all) = heard("Bill", None);
    assert_eq!(done, Ok(None));
    assert!(all.ends_with("Bill"), "{all}");
    for (name, words, shown, arrived) in [
        ("City", "Pune", "Pune", "Pune"),
        ("Any day", "2028-02-29", "2028-02-29", "2028-02-29"),
        ("This year", "2027-03-15", "2027-03-15", "2027-03-15"),
        ("This month", "2027-03-07", "2027-03-07", "2027-03-07"),
        ("Office hours", "10:30", "10:30", "10:30"),
        ("With seconds", "14:30", "14:30:00", "14:30"),
        (
            "Both",
            "2027-05-06 18:45",
            "2027-05-06 18:45",
            "2027-05-06T18:45",
        ),
    ] {
        let (done, value, all) = heard(name, Some(words));
        println!("{name}: {done:?}, {value:?}, the page heard {all:?}");
        assert_eq!((done, value.as_str()), (Ok(None), shown), "{name}");
        assert!(all.contains(&format!("{name}={arrived}")), "{name}: {all}");
    }
    // Nobody knows how to fill this one, so nothing is typed.
    let (done, value, all) = heard("Whole month", Some("2027-03"));
    assert!(matches!(done, Err(Trouble::Failed(_))), "{done:?}");
    assert_eq!(value, "");
    assert!(!all.contains("Whole month"), "{all}");
}
