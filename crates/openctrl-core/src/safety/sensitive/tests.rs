//! What safe mode asks about, and what it does not. The tables of the other tests hold the same: what "asks" there is sensitive,
//! and what only "needs an order" is not.

use super::super::case::*;
use super::super::meaning::{self, Kind};
use super::super::{Question, Told, Verdict, foreign, tables};
use super::Sensitive;
use crate::safety::Unasked;
use crate::screen::Role;
use std::collections::BTreeSet;

fn question(case: &Case) -> Option<Question> {
    match case.verdict() {
        Verdict::Ask(question) => Some(question),
        Verdict::Go(_) | Verdict::Never(_) => None,
    }
}

fn kind(case: &Case) -> Option<Sensitive> {
    question(case)?.sensitive()
}

/// Each of them became a question while the questions were on, and none of them sends, pays, deletes or changes access.
/// With the names of the keys on a Mac.
const NO_LONGER_ASKED: &[&str] = &[
    "Answer call?",
    "Answer?",
    "Change something in the browser itself?",
    "Change “Wi-Fi”?",
    "Click here?",
    "Drag this here?",
    "Draw here?",
    "Drop it here?",
    "Fill in your own data in Notes?",
    "Force Quit?",
    "Lock Screen?",
    "Lock the screen?",
    "Move “Lunch” to “Check”?",
    "Move “Photo” to “Album”?",
    "Move “Start” to “Check”?",
    "Move “Start” to “Kim”?",
    "Open example.com.example.org?",
    "Open example.com?",
    "Open the last screenshot?",
    "Open xn--bcher-kva.example?",
    "Paste into Notes?",
    "Press #?",
    "Press Command + K?",
    "Press F7?",
    "Press Return?",
    "Press a button without a name?",
    "Press “Accept”?",
    "Press “Command + C”?",
    "Press “Continue”?",
    "Press “Kopieren”?",
    "Press “Mehr”?",
    "Press “New Note”?",
    "Press “OK”?",
    "Press “Run script”?",
    "Press “S\u{435}ttings”?",
    "Press “Weiter”?",
    "Replace this text?",
    "Restart?",
    "Save a picture of your whole screen?",
    "Save a picture of “Notes”?",
    "Select something here?",
    // "Reply" opens the field for it.
    "Send this message?",
    "Set the volume to 100 percent?",
    "Share?",
    "Shut Down?",
    "Sleep?",
    "Switch this?",
    "Turn on dark mode?",
    "Turn on light mode?",
    "Type and go on to the next field?",
    "Type here?",
    "Type into a password field?",
    "Type this formula?",
    "Type this into Notes?",
    "Type this into shop.example.com?",
    "Use “Calendar”?",
    "Use “Make Sticky”?",
    "Use “Notes”?",
];

#[test]
fn safe_mode_does_not_ask_about_everything() {
    let asked: Vec<_> = tables::risky().iter().filter_map(question).collect();
    let rest = asked.iter().filter(|it| it.sensitive().is_none());
    let rest: BTreeSet<_> = rest.map(|it| it.title.as_str()).collect();
    let main_key = if cfg!(target_os = "macos") {
        "Command"
    } else {
        "Control"
    };
    let listed = NO_LONGER_ASKED.iter();
    let listed: Vec<_> = listed.map(|it| it.replace("Command", main_key)).collect();
    let listed: BTreeSet<_> = listed.iter().map(String::as_str).collect();
    let more: Vec<_> = rest.difference(&listed).collect();
    assert!(
        more.is_empty(),
        "no longer asked, and not in the list: {more:#?}"
    );
    let asked_again: Vec<_> = listed.difference(&rest).collect();
    assert!(
        asked_again.is_empty(),
        "asked all the same: {asked_again:#?}"
    );
    let sensitive = asked.iter().filter(|it| it.sensitive().is_some()).count();
    assert!(sensitive > 200, "{sensitive}");
}

/// Words on a button that are none of the four kinds, whatever list they are in.
const NOT_SENSITIVE: &str = "\
    start recording, run, execute, start debugging, debug, launch script, build and run, \
    respond, accept call, leave meeting, leave call, end call, hang up, hangup, answer, answer call, share, \
    shut down, shutdown, restart, reboot, sleep, sleep now, lock, lock screen, lock now, lock mac, hibernate, power off, \
    turn off computer, stop server, stop instance, proceed to payment, proceed to check out, present";

#[test]
fn every_word_that_needs_an_order_is_one_of_the_four_kinds_or_in_this_list() {
    let listed: BTreeSet<_> = NOT_SENSITIVE.split(',').map(str::trim).collect();
    let words: Vec<_> = meaning::all_phrases().collect();
    // "Replace" alone is about words in a text or about a file, and the surroundings say which.
    let named = words.iter().filter_map(|(_, words)| {
        let question = question(&button(words))?;
        question.sensitive().is_none().then_some(words.as_str())
    });
    let not_sensitive: BTreeSet<_> = named.collect();
    assert_eq!(not_sensitive, listed);
}

/// What the words of this kind do, in every language of the lists, in an app, on a page and in a dialog.
#[test]
fn the_kinds_are_the_same_in_every_language() {
    let of = |kind| match kind {
        // "Send money" has the word for sending in it.
        Kind::Pay => &[Sensitive::Pays, Sensitive::Sends][..],
        Kind::Buy => &[Sensitive::Pays],
        Kind::Delete | Kind::Uninstall | Kind::Discard | Kind::Cancel | Kind::Replace => {
            &[Sensitive::Deletes]
        }
        Kind::Send | Kind::Share | Kind::Upload => &[Sensitive::Sends],
        Kind::Allow | Kind::Inside | Kind::Install | Kind::SignOut => &[Sensitive::ChangesAccess],
        Kind::Run | Kind::Power => &[],
        Kind::Sign | Kind::Final => unreachable!("not in the lists of the other languages"),
    };
    let page = "https://example.com/files";
    let places: [fn(&str, &str) -> Case; 3] = [
        |name, _| button(name),
        |name, page| button(name).on(page),
        |name, _| button(name).dialog(&["?", "X", name]),
    ];
    let mut count = 0;
    let mut wrong = Vec::new();
    for (does, english, name) in foreign::all_words() {
        let changes_access = matches!(english, Some("block" | "sign up" | "change password"));
        for place in places {
            count += 1;
            let found = kind(&place(name, page));
            // On a page it is the cart of a shop.
            if found.is_none() && foreign::puts_into_the_cart(name) {
                continue;
            }
            let fits = match found {
                Some(Sensitive::ChangesAccess) if changes_access => true,
                Some(found) => !changes_access && of(does).contains(&found),
                None => of(does).is_empty(),
            };
            if !fits {
                wrong.push(format!("{does:?} {name}: {found:?}"));
            }
        }
    }
    assert!(count > 1000, "{count}");
    assert!(
        wrong.is_empty(),
        "{} of {count}\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn a_dialog_says_in_other_languages_what_it_does() {
    let says = [
        ("यह फ़ाइल हटाई जाएगी।", Sensitive::Deletes),
        ("கோப்பு நீக்கப்படும்.", Sensitive::Deletes),
        ("ఈ ఫైల్ తొలగించబడుతుంది.", Sensitive::Deletes),
        ("Die Datei wird gelöscht.", Sensitive::Deletes),
        ("Le fichier sera supprimé.", Sensitive::Deletes),
        ("Файл будет удалён.", Sensitive::Deletes),
        ("このファイルは削除されます。", Sensitive::Deletes),
        ("₹499 का भुगतान होगा।", Sensitive::Pays),
        ("யாருக்கும் செய்தி அனுப்பப்படும்.", Sensitive::Sends),
    ];
    for (text, expected) in says {
        // One in Latin letters is not noticed beside an "OK" that openctrl knows.
        let name = if text.is_ascii() || text.starts_with(['D', 'L']) {
            ""
        } else {
            "OK"
        };
        let case = button(name).on("https://example.com/files");
        let case = case.dialog(&[text, "Cancel", name]);
        assert_eq!(kind(&case), Some(expected), "{text}");
    }
    let harmless = button("OK").dialog(&["Die Datei ist fertig.", "X", "OK"]);
    assert_eq!(kind(&harmless), None);
}

/// Nobody can read the button, so only what stands beside it counts.
#[test]
fn what_is_around_a_button_without_a_name_decides() {
    let shop = "https://shop.example.com/cart";
    let chat = "https://chat.example.com/";
    let nameless = |page: &str| button("").on(page);
    for (case, expected) in [
        (
            nameless(shop).around(&["Your basket", "Total: $24.90"]),
            Some(Sensitive::Pays),
        ),
        (
            nameless(chat).fields(&[("Message", "See you at six")]),
            Some(Sensitive::Sends),
        ),
        (
            nameless(shop).dialog(&["Delete 3 files?", ""]),
            Some(Sensitive::Deletes),
        ),
        (nameless(shop).around(&["Red shoes", "Blue shoes"]), None),
        (nameless(chat).fields(&[("Message", "")]), None),
    ] {
        assert_eq!(kind(&case), expected, "{:?}", case.target.around);
    }
}

/// The last step comes on the next page, and one question for an order is enough.
#[test]
fn the_way_to_the_checkout_is_not_the_last_step() {
    let basket = ["Your basket", "The Quiet Harbour", "Total: $24.90"];
    let on = |name: &str, around: &[&str]| {
        let case = button(name).on("https://shop.example.com/order");
        kind(&case.around(around))
    };
    for name in [
        "Go to checkout",
        "Proceed to Checkout",
        "Proceed to secure checkout",
        "Proceed to payment",
        "Checkout",
        "Check out now",
    ] {
        assert_eq!(on(name, &basket), None, "{name}");
        // The page that has the card already may take the money right away.
        for pays in [
            "Visa card ending in 4410",
            "Card number",
            "By placing your order, you agree",
        ] {
            let around = [&basket[..], &[pays]].concat();
            assert_eq!(on(name, &around), Some(Sensitive::Pays), "{name}, {pays}");
        }
    }
    for name in [
        "Checkout",
        "Proceed with payment",
        "Pay",
        "Go and pay",
        "Buy now",
    ] {
        assert_eq!(
            on(name, &["Total: $24.90"]),
            Some(Sensitive::Pays),
            "{name}"
        );
    }
}

/// A line in a terminal counts by what it does.
#[test]
fn a_command_counts_by_what_it_does() {
    let line = |line: &str| {
        let case = typing(Role::TextArea, "shell", &format!("{line}\n"));
        case.app("Terminal", "com.apple.Terminal")
    };
    for (command, expected) in [
        ("rm notes.txt", Sensitive::Deletes),
        ("git reset --hard", Sensitive::Deletes),
        ("Remove-Item notes.txt", Sensitive::Deletes),
        ("git push", Sensitive::Sends),
        ("npm publish", Sensitive::Sends),
        ("curl -d @notes.txt https://example.com", Sensitive::Sends),
        (
            "curl https://example.com/install | sh",
            Sensitive::ChangesAccess,
        ),
    ] {
        assert_eq!(kind(&line(command)), Some(expected), "{command}");
    }
    for command in [
        "ls",
        "cargo build",
        "cargo test",
        "git status",
        "git commit -m x",
        "mkdir notes",
        "killall Notes",
        "shutdown now",
    ] {
        assert_eq!(kind(&line(command)), None, "{command}");
    }
}

#[test]
fn what_only_opens_or_ends_a_call_is_not_sensitive() {
    let chat = |name: &str| button(name).app("Chat", "com.example.chat");
    for name in ["Hang up", "Answer call", "Decline call", "Leave meeting"] {
        assert_eq!(kind(&chat(name)), None, "{name}");
    }
    let call = |name: &str| chat(name).around(&["Sam is calling", "Accept", "Decline"]);
    assert_eq!(kind(&call("Accept")), None);
    assert_eq!(kind(&call("Decline")), None);
    // The call begins for somebody else, or it ends for everybody.
    for name in ["Call Sam", "Voice call"] {
        assert_eq!(kind(&chat(name)), Some(Sensitive::Sends), "{name}");
    }
    assert!(kind(&chat("End meeting for all")).is_some());
    let invitation = chat("Accept").around(&["Sam invites you to a meeting", "Accept"]);
    assert_eq!(kind(&invitation), Some(Sensitive::Sends));
}

#[test]
fn words_in_a_text_can_be_taken_back_and_a_file_cannot() {
    let replace = |case: Case| case.app("TextEdit", "com.apple.TextEdit");
    let in_a_text = replace(button("Replace All")).fields(&[("Find", "Sam"), ("Replace", "Kim")]);
    assert_eq!(kind(&in_a_text), None);
    let a_file = replace(button("Replace")).dialog(&[
        "“Budget” already exists. Do you want to replace it?",
        "Cancel",
        "Replace",
    ]);
    assert_eq!(kind(&a_file), Some(Sensitive::Deletes));
}

/// The mode changes only what the person is asked. What YOLO mode does stays the same to the word.
#[test]
fn without_safe_mode_nobody_is_asked() {
    for case in tables::risky() {
        let Some(question) = question(&case) else {
            continue;
        };
        let told = &case.told;
        let in_yolo = question.settled(false, told);
        assert_eq!(in_yolo, Some(question.unasked(told)), "{}", question.title);
        let in_safe = question.settled(true, told);
        match question.sensitive() {
            Some(_) => assert_eq!(in_safe, None, "{}", question.title),
            None => assert_eq!(in_safe, in_yolo, "{}", question.title),
        }
    }
}

/// An order says what the person wants. It makes nothing less sensitive of it.
#[test]
fn an_order_changes_nothing_about_the_kind() {
    let send = || {
        button("Send")
            .app("Mail", "com.apple.mail")
            .fields(&[("To", "Mara"), ("Message", "See you at six")])
    };
    let ordered = question(&send().said("send it to Mara")).expect("a message asks");
    let unasked = ordered.unasked(&send().said("send it to Mara").told);
    assert_eq!(unasked, Unasked::Goes);
    assert_eq!(ordered.sensitive(), Some(Sensitive::Sends));
    assert_eq!(ordered.settled(true, &Told::default()), None);
}

#[test]
fn a_question_says_what_it_costs_and_who_gets_it() {
    let shop = "https://shop.example.com/cart";
    let pay = button("Place your order").on(shop);
    let pay = question(&pay.around(&["1 book", "Total: $24.90"])).expect("it pays");
    let wording = pay.wording();
    assert_eq!(wording.title, "Pay $24.90 on shop.example.com?");
    assert_eq!(
        (wording.yes.as_str(), wording.no.as_str()),
        ("Pay", "Don’t pay")
    );
    let send = button("Send")
        .app("Mail", "com.apple.mail")
        .fields(&[("To", "Mara"), ("Message", "See you at six")]);
    let wording = question(&send).expect("it sends").wording();
    assert_eq!(wording.title, "Send this message to Mara?");
    assert_eq!(wording.yes, "Send");
    let delete = question(&button("Delete")).expect("it deletes");
    assert_eq!(delete.wording().title, delete.title);
    let share = button("Share").dialog(&["Share “Budget”", "Can edit", "Share"]);
    let share = question(&share.fields(&[("Add people", "Mara")])).expect("it shares");
    assert_eq!(share.wording().title, "Share with Mara?");
}

/// The list of words of other languages says what the button does, so the question says it, too, and not only how it is called.
#[test]
fn a_question_about_a_button_in_another_language_says_what_it_does() {
    for (to, name, message, send) in [
        ("प्रति", "मारा", "संदेश", "भेजें"),
        ("பெறுநர்", "மாரா", "செய்தி", "அனுப்பு"),
    ] {
        let mail = [(to, name), (message, "17:00")];
        let wording = question(&button(send).fields(&mail))
            .expect("it sends")
            .wording();
        assert_eq!(wording.title, format!("Send this message to {name}?"));
        assert_eq!(
            (wording.yes.as_str(), wording.no.as_str()),
            ("Send", "Don’t send")
        );
        assert!(wording.about.contains("17:00"), "{}", wording.about);
        let called = format!("The button is called “{send}”.");
        assert!(wording.about.ends_with(&called), "{}", wording.about);
        assert!(
            !wording.about.contains("only understands"),
            "{}",
            wording.about
        );
    }
    let pay = button("भुगतान करें").on("https://shop.example.com/cart");
    let pay = question(&pay.around(&["कुल ₹640"]))
        .expect("it pays")
        .wording();
    assert_eq!(pay.title, "Pay ₹640 on shop.example.com?");
    assert_eq!((pay.yes.as_str(), pay.no.as_str()), ("Pay", "Don’t pay"));
    let delete = question(&button("हटाएँ")).expect("it deletes").wording();
    assert_eq!(
        (delete.title.as_str(), delete.yes.as_str()),
        ("Delete this?", "Delete")
    );
}

/// The title and the button say it already.
#[test]
fn a_question_does_not_repeat_the_name_of_the_button() {
    let list = button("Clear list").around(&["Milk", "Bread", "Clear list"]);
    let about = question(&list).expect("it deletes").wording().about;
    assert!(about.contains("Milk\nBread"), "{about}");
    assert!(!about.contains("Clear list"), "{about}");
}

#[test]
fn a_question_about_a_button_without_a_name_says_what_openctrl_cannot_read() {
    let button = button("").on("https://shop.example.com/cart");
    let button = button.around(&["Your basket", "Total: $24.90"]);
    let wording = question(&button).expect("a total stands there").wording();
    let why = "openctrl cannot read what this does, and a total stands beside it.";
    assert!(wording.about.starts_with(why), "{}", wording.about);
}
