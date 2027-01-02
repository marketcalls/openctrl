//! What an AI has to look at, although it said "done" and the page or the request sounds like an end.

use super::*;

const FOUR: &str = "book a table for four";

fn b(name: &str) -> Thing {
    button(name, Effect::Nothing)
}

fn t(role: Role, name: &str) -> Thing {
    thing(role, name, Effect::Nothing)
}

/// One press that puts `opened` in front of `before`, and "done" in the same reply.
fn with_a_window(request: &str, name: &'static str, before: Pane, opened: Pane) -> usize {
    let replies = [says([press(name), done("Done.")]), says([done("Done.")])];
    let mut stage = stage(vec![before], replies);
    stage.at(Moment::Settle, move |w| w.panes.push(opened));
    stage.play(request);
    stage.requests()
}

fn next(title: &str, things: Vec<Thing>) -> Pane {
    page_at("https://shop.example.org/next", title, things)
}

/// "Done" would reach somebody whose report is not open.
#[test]
fn a_dialog_with_a_question_or_a_fault_is_not_what_was_ordered() {
    let files = || {
        let things = vec![t(Role::Row, "Report"), b("New"), b("Settings")];
        pane(1, "Files", "Documents", things)
    };
    let opens = |request: &str, name, title: &str| {
        let asks = dialog(2, "Files", title, vec![b("OK"), b("Cancel")]);
        with_a_window(request, name, files(), asks)
    };
    for title in [
        "Save the changes?",
        "The file is damaged",
        "Report could not be opened",
        "Delete the report?",
        "The report",
        "Error",
        "",
    ] {
        let expected = if title == "The report" { 1 } else { 2 };
        assert_eq!(
            opens("open the report", "Report", title),
            expected,
            "{title}"
        );
    }
    for (title, expected) in [
        ("Settings", 1),
        ("Files settings", 1),
        ("Your preferences", 1),
        ("Delete the old settings?", 2),
        ("Settings not saved", 2),
    ] {
        assert_eq!(
            opens("show me the settings", "Settings", title),
            expected,
            "{title}"
        );
    }
}

/// "Return", "switch", "show" and "watch" are also things, or have nothing to do with opening.
#[test]
fn a_word_that_can_mean_opening_ends_nothing_by_itself() {
    let order = || {
        let names = [
            "Return item",
            "Change plan",
            "Tickets",
            "Watch",
            "Episode 5",
        ];
        let things = names.into_iter().map(b).collect();
        page_at("https://shop.example.org/orders/12", "Order 12", things)
    };
    let asks = || {
        let things = vec![
            t(Role::Heading, "Why do you return it?"),
            t(Role::RadioButton, "Too small"),
            t(Role::RadioButton, "Broken"),
            b("Confirm"),
        ];
        next("One more step", things)
    };
    for (request, name) in [
        ("return the kettle", "Return item"),
        ("switch my plan to the yearly one", "Change plan"),
        ("get me two tickets for the show tonight", "Tickets"),
        ("order a watch for Kim", "Watch"),
        ("see if they take the kettle back", "Return item"),
    ] {
        assert_eq!(requests(request, name, order(), asks()), 2, "{request}");
    }
    let episode = |things| {
        requests(
            "play the next episode",
            "Episode 5",
            order(),
            next("Episode", things),
        )
    };
    assert_eq!(
        episode(vec![
            t(Role::Heading, "Who is watching?"),
            b("Kim"),
            b("Sam")
        ]),
        2
    );
    assert_eq!(episode(vec![b("Pause"), t(Role::Slider, "Volume")]), 1);
}

/// Shops say "thank you" on every page.
#[test]
fn a_page_that_says_thank_you_and_still_wants_something_is_looked_at() {
    let ends = |says: &str, more: Vec<Thing>| {
        let mut things = vec![t(Role::Heading, says), b("Back to the start")];
        things.extend(more);
        requests(FOUR, "Continue", first_page(), next("Your table", things))
    };
    let thanks = "Thank you for choosing us";
    for name in [
        "Place order",
        "Complete booking",
        "Finish",
        "Send request",
        "Purchase",
        "Weiter",
    ] {
        let insurance = with_a_role(Role::CheckBox, "Insurance, 20");
        assert_eq!(ends(thanks, vec![insurance, b(name)]), 2, "{name}");
        assert_eq!(ends(thanks, vec![b(name)]), 2, "{name} alone");
    }
    for says in [
        "Your table will be confirmed after you choose how to pay",
        "Thank you for choosing us! How do you want to pay?",
    ] {
        assert_eq!(ends(says, vec![b("Card"), b("Wallet")]), 2, "{says}");
    }
    let in_a_row = t(Role::RadioButton, "With flowers, 20").in_row("With flowers 20");
    assert_eq!(ends(thanks, vec![in_a_row]), 2);
    // Ways out, and what stood on the page before as well.
    let ways_out = ["Print", "My orders", "Close", "Basket", "Archive"];
    let ways_out = ways_out.map(|name| t(Role::Link, name));
    assert_eq!(ends("Thank you, your table is booked", ways_out.into()), 1);
}

/// A page that loads has nothing yet that could be pressed.
#[test]
fn a_page_without_anything_to_press_is_another_page_as_well() {
    let only = |text: &str| next("Extras", vec![t(Role::Text, text)]);
    for text in [
        "Loading the extras",
        "We sent you a mail. Press the link in it.",
    ] {
        assert_eq!(
            requests(FOUR, "Continue", first_page(), only(text)),
            2,
            "{text}"
        );
    }
    assert_eq!(
        requests(FOUR, "Continue", first_page(), only("Your table is booked")),
        1
    );
    assert_eq!(
        requests("press continue", "Continue", first_page(), only("Extras")),
        1
    );
}

#[test]
fn whoever_goes_on_while_the_screen_still_moves_has_not_seen_what_came() {
    let moves = |request: &str| {
        let replies = [
            says([press("Continue"), done("Done.")]),
            says([done("Done.")]),
        ];
        let mut stage = stage(vec![first_page()], replies);
        stage.world.borrow_mut().never_quiet = true;
        stage.at(Moment::Settle, |w| {
            w.front_mut().things.push(t(Role::Text, "One moment"))
        });
        stage.play(request);
        stage.requests()
    };
    assert_eq!(moves(FOUR), 2);
    assert_eq!(moves("press continue"), 1);
}

/// "Change your plan?", whatever the button was called that brought it up.
#[test]
fn a_question_in_the_page_counts_behind_every_button() {
    let with = |name: &str, question: Option<&str>| {
        let things = [b(name), b("Help")].into_iter();
        let asks = question.map(|it| t(Role::Dialog, it));
        page_at(SHOP, "Account", things.chain(asks).collect())
    };
    for (request, name, question, expected) in [
        (
            "change my plan to the yearly one",
            "Yearly plan",
            "Change your plan?",
            2,
        ),
        ("mute the group", "Mute", "For how long?", 2),
        ("open the last photo", "Photo", "Photo viewer", 1),
        ("archive the chat", "Archive", "Archive this chat?", 2),
        ("open the basket", "Basket", "Your basket", 1),
        ("open the basket", "Basket", "Empty your basket?", 2),
    ] {
        let asked = requests(request, name, with(name, None), with(name, Some(question)));
        assert_eq!(asked, expected, "{request}: {question}");
    }
}

/// An offer that is chosen already often stands in a row of its own.
#[test]
fn what_can_be_chosen_in_rows_counts_behind_continue() {
    for address in [SHOP, "https://shop.example.org/extras"] {
        let things = vec![
            t(Role::RadioButton, "With flowers, 20").in_row("With flowers 20"),
            t(Role::RadioButton, "Without").in_row("Without"),
            b("Continue"),
            t(Role::Tab, "Evening"),
            b("Archive"),
            t(Role::Link, "Basket"),
        ];
        let now = page_at(address, "Your table", things);
        assert_eq!(
            requests(FOUR, "Continue", first_page(), now),
            2,
            "{address}"
        );
    }
}
