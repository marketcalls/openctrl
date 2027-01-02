mod doubts;
mod everyday;

use super::Page;
use crate::action::Action;
use crate::ai::Step;
use crate::screen::{Role, WindowId};
use crate::task::Outcome;
use crate::task::fake::*;
use crate::task::stage::{Stage, stage};
use std::time::Duration;

const SHOP: &str = "https://shop.example.org/table";

fn page_at(address: &str, title: &str, things: Vec<Thing>) -> Pane {
    let mut page = pane(2, "Browser", title, things);
    page.window.address = Some(Ok(address.into()));
    page
}

fn with_a_role(role: Role, name: &str) -> Thing {
    thing(role, name, Effect::Switch)
}

fn first_page() -> Pane {
    let things = vec![
        field("Name", "Kim"),
        button("Continue", Effect::Nothing),
        thing(Role::Tab, "Evening", Effect::Nothing),
        button("Archive", Effect::Nothing),
        thing(Role::Link, "Basket", Effect::Nothing),
    ];
    page_at(SHOP, "Your table", things)
}

/// A page on which something is chosen that nobody ordered.
fn extras(address: &str, title: &str) -> Pane {
    let things = vec![
        with_a_role(Role::CheckBox, "Flowers for 20"),
        button("Continue", Effect::Nothing),
        button("Skip the extras", Effect::Nothing),
    ];
    page_at(address, title, things)
}

/// One press that puts `now` in place of `before`, and "done" in the same reply. In YOLO mode, so the page changes right after it.
fn press_and_done(request: &str, name: &'static str, before: Pane, now: Pane) -> Stage {
    let replies = [says([press(name), done("Done.")]), says([done("Done.")])];
    let mut stage = stage(vec![before], replies);
    stage.person.wants_no_questions = true;
    stage.at(Moment::Settle, move |w| *w.front_mut() = now);
    let report = stage.play(request);
    assert_eq!(report.outcome, Outcome::Done("Done.".into()), "{request}");
    stage
}

fn requests(request: &str, name: &'static str, before: Pane, now: Pane) -> usize {
    press_and_done(request, name, before, now).requests()
}

#[test]
fn the_ai_looks_at_a_page_that_it_has_not_seen_before_it_is_done() {
    for now in [
        extras("https://shop.example.org/extras", "Extras"),
        // Some sites keep the address, and some even the title.
        extras(SHOP, "Extras"),
        extras(SHOP, "Your table"),
    ] {
        let stage = press_and_done("book a table for four", "Continue", first_page(), now);
        assert_eq!(stage.requests(), 2);
        let told = stage.told_ai(1);
        assert!(told.contains("that you have not seen"), "{told}");
        assert!(told.contains("Flowers for 20"), "{told}");
    }
}

/// Many pages ask in the page itself, so neither another page nor another window opens.
#[test]
fn a_question_that_comes_up_behind_continue_is_looked_at() {
    let mut asks = first_page();
    let question = thing(Role::Dialog, "Add flowers?", Effect::Nothing);
    asks.things.push(question);
    assert_eq!(
        requests("book a table for four", "Continue", first_page(), asks),
        2
    );
}

/// Most shops and offices end with a page like this, and it holds nothing that is left to do.
#[test]
fn a_page_that_says_thank_you_needs_no_look() {
    let says = "Thank you, your table is booked";
    let page = |says: &str, more: Option<Thing>| {
        let mut things = vec![
            thing(Role::Heading, says, Effect::Nothing),
            thing(Role::Link, "Back to the start", Effect::Nothing),
        ];
        things.extend(more);
        page_at("https://shop.example.org/thanks", "Booked", things)
    };
    let order = "book a table for four";
    let ends = |says, more| requests(order, "Continue", first_page(), page(says, more));
    assert_eq!(ends(says, None), 1);
    let leads_on = button("Continue to payment", Effect::Nothing);
    assert_eq!(ends(says, Some(leads_on)), 2);
    assert_eq!(ends("Your table is not confirmed yet", None), 2);
}

/// Only then is it known what the page holds, and without a doubt the same words end the task.
#[test]
fn nobody_hears_twice_that_something_was_not_seen() {
    let now = extras("https://shop.example.org/extras", "Extras");
    let replies = [
        says([press("Continue"), done("Done.")]),
        says([press("Skip the extras"), done("Done.")]),
    ];
    let mut stage = stage(vec![first_page()], replies);
    stage.at(Moment::Settle, move |w| *w.front_mut() = now);
    stage.after(1, Moment::Settle, |w| {
        w.thing("Flowers for 20").control.value = Some("off".into())
    });
    stage.play("book a table for four");
    assert_eq!(stage.requests(), 2);
}

#[test]
fn a_page_that_comes_late_is_not_seen_either() {
    let wait = Action::WaitFor("Flowers".into(), Duration::from_secs(5));
    let now = extras("https://shop.example.org/extras", "Extras");
    let replies = [
        says([press("Continue"), step(Step::Do(wait)), done("Done.")]),
        says([done("Done.")]),
    ];
    let mut stage = stage(vec![first_page()], replies);
    stage.after(1, Moment::Act, move |w| *w.front_mut() = now);
    stage.play("book a table for four");
    assert_eq!(stage.requests(), 2);
}

/// "Open the settings" is done once they are open, and another look would only cost time.
#[test]
fn whoever_only_wants_something_opened_does_not_wait_for_another_look() {
    let basket = || {
        let things = vec![button("Empty the basket", Effect::Nothing)];
        page_at("https://shop.example.org/basket", "Basket", things)
    };
    for request in ["open the basket", "go to the shop and show me the basket"] {
        assert_eq!(
            requests(request, "Basket", first_page(), basket()),
            1,
            "{request}"
        );
    }
    assert_eq!(
        requests(
            "buy what is in the basket",
            "Basket",
            first_page(),
            basket()
        ),
        2
    );

    let play = |request: &str, opened: Pane| {
        let things = vec![
            thing(
                Role::Row,
                "Kim: lunch",
                Effect::Open(Box::new(opened.clone())),
            ),
            button("Settings", Effect::Open(Box::new(opened))),
        ];
        let name = match request.contains("settings") {
            true => "Settings",
            false => "Kim: lunch",
        };
        let replies = [says([press(name), done("Open.")]), says([done("Open.")])];
        let mut stage = stage(vec![pane(1, "Mail", "Inbox", things)], replies);
        stage.play(request);
        stage.requests()
    };
    let mail = || pane(2, "Mail", "Lunch", vec![button("Reply", Effect::Nothing)]);
    assert_eq!(play("open the last mail", mail()), 1);
    assert_eq!(
        play("open the settings", pane(2, "Mail", "General", vec![])),
        1
    );
    assert_eq!(
        play("open the settings", dialog(2, "Mail", "Settings", vec![])),
        1
    );
    // Here the window is only the way to it.
    assert_eq!(play("tell Kim that I am late for the last mail", mail()), 2);
    assert_eq!(
        play("open the settings", dialog(2, "Mail", "Not saved", vec![])),
        2
    );
}

/// A page that wants a password is never what somebody meant with it.
#[test]
fn a_page_that_asks_for_a_password_is_looked_at() {
    let things = vec![thing(Role::PasswordField, "Password", Effect::Nothing)];
    let sign_in = page_at("https://shop.example.org/sign-in", "Sign in", things);
    assert_eq!(
        requests("open the basket", "Basket", first_page(), sign_in),
        2
    );
}

/// Otherwise the last request that was saved would be back, and for nothing.
#[test]
fn what_only_closes_or_changes_the_same_window_needs_no_look() {
    let changed = |change: fn(&mut Pane)| {
        let mut page = first_page();
        change(&mut page);
        page
    };
    let edited = |page: &mut Pane| {
        page.window.title = "Your table, edited".into();
        page.things.push(button("Undo", Effect::Nothing));
    };
    let more = |page: &mut Pane| page.things.push(button("Edit", Effect::Nothing));
    for (name, now) in [
        // The same page shows something else.
        (
            "Evening",
            extras("https://shop.example.org/table/evening", "Evening"),
        ),
        ("Basket", changed(more)),
        ("Basket", changed(edited)),
        (
            "Basket",
            changed(|page| page.window.title = "Your table, 2 of 3".into()),
        ),
        (
            "Basket",
            changed(|page| page.window.address = Some(Ok(format!("{SHOP}?sort=price")))),
        ),
        (
            "Continue",
            changed(|page| page.things[1].control.name = "Pause".into()),
        ),
        // The next one of a list comes up by itself.
        (
            "Archive",
            extras("https://shop.example.org/other", "Another one"),
        ),
        // Back to the page that this one stands in
        ("Basket", extras("https://shop.example.org", "The shop")),
    ] {
        let title = now.window.title.clone();
        assert_eq!(
            requests("take the table", name, first_page(), now),
            1,
            "{name}: {title}"
        );
    }
}

#[test]
fn a_window_that_was_closed_shows_nothing_new() {
    let below = pane(1, "Notes", "List", vec![button("New", Effect::Nothing)]);
    for name in ["Close", "Use it"] {
        let above = pane(2, "Notes", "Colors", vec![button(name, Effect::Close)]);
        let mut stage = stage(
            vec![below.clone(), above],
            [says([press(name), done("Done.")]), says([done("Done.")])],
        );
        stage.play("take the blue one");
        assert_eq!(stage.requests(), 1, "{name}");
    }
}

/// The AI has read it in the turn before, so it knows what is there.
#[test]
fn a_page_that_was_seen_in_this_task_counts_as_seen() {
    let list = || first_page();
    let one = || extras("https://shop.example.org/extras", "Extras");
    let replies = [
        says([press("Basket")]),
        says([press("Skip the extras"), done("Done.")]),
        says([done("Done.")]),
    ];
    let mut stage = stage(vec![list()], replies);
    stage.at(Moment::Settle, move |w| *w.front_mut() = one());
    stage.after(1, Moment::Settle, move |w| *w.front_mut() = list());
    stage.play("take no flowers");
    assert_eq!(stage.requests(), 2);
}

/// On both systems a window has a number and a title, and a browser the address of its page. Windows gives it without the beginning.
#[test]
fn the_place_of_a_page_is_read_as_each_system_gives_it() {
    let page = |address: &str| Page {
        window: WindowId(1),
        title: "Shop".into(),
        address: Some(address.into()),
    };
    for (address, place) in [
        (
            "https://shop.example.org/a/?sort=1#top",
            "https://shop.example.org/a",
        ),
        ("shop.example.org/a#/basket", "shop.example.org/a#/basket"),
        ("shop.example.org/a#!basket", "shop.example.org/a#!basket"),
        ("shop.example.org/", "shop.example.org"),
    ] {
        assert_eq!(page(address).place(), Some(place));
    }
}
