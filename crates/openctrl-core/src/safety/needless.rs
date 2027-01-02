//! Questions that nobody needs, found by going through the tasks of the benchmark. Next to each stands what still asks.

use super::case::*;
use crate::safety::{Unasked, Verdict};
use crate::screen::{Control, Role};

const FILES: &str = "com.apple.finder";
const EDITOR: &str = "com.apple.TextEdit";
const CLUB: &str = "https://club.example.org/contact";

fn go<const N: usize>(cases: [Case; N]) {
    all_are(&cases, |verdict| matches!(verdict, Verdict::Go(_)));
}

/// It sends, pays, deletes or changes access, so safe mode puts it before the person, too.
#[track_caller]
fn asks<const N: usize>(cases: [Case; N]) {
    all_are(&cases, |verdict| becomes_a_question(verdict, true));
}

/// Without an order it goes back to the AI, and nobody is asked about it, also not in safe mode.
#[track_caller]
fn needs_an_order<const N: usize>(cases: [Case; N]) {
    all_are(&cases, |verdict| becomes_a_question(verdict, false));
}

fn becomes_a_question(verdict: &Verdict, is_sensitive: bool) -> bool {
    matches!(verdict, Verdict::Ask(it) if it.sensitive().is_some() == is_sensitive)
}

#[track_caller]
fn all_are(cases: &[Case], is_right: impl Fn(&Verdict) -> bool) {
    let wrong = cases.iter().filter(|case| !is_right(&case.verdict()));
    let wrong: Vec<_> = wrong
        .map(|case| {
            let (target, words) = (&case.target, &case.told.words);
            let control = target.control.as_ref().map(|it| (it.role, &it.name));
            let answer = case.answer();
            format!("{control:?} {:?} {words:?}: {answer}", target.around)
        })
        .collect();
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn a_file_gets_its_new_name() {
    let window = ["Back", "Forward", "scan-1.txt", "names.txt"];
    let name = |case: Case| case.app("Finder", FILES).around(&window);
    go([
        name(key("return", Role::TextField, "").holding("lease.txt")),
        name(set(Role::TextField, "", "lease.txt").holding("scan-1.txt")).after_reading(),
    ]);
    let to = ["Go to the folder:", "Cancel", "Go"];
    needs_an_order([
        key("return", Role::TextField, "").around(&window),
        key("return", Role::TextField, "")
            .app("Finder", FILES)
            .dialog(&to),
        set(Role::TextField, "", "lease.txt")
            .around(&window)
            .after_reading(),
        name(set(Role::TextArea, "", "lease.txt")).after_reading(),
    ]);
}

#[test]
fn files_go_into_the_folder_that_the_person_named() {
    let into = |folder| drag(Role::Row, "invoice.txt", Role::Row, folder).app("Finder", FILES);
    let words = "Move the two invoices into the folder Receipts";
    go([
        into("Receipts").after_reading().said(words),
        into("Receipts").after_reading_in(FILES),
    ]);
    asks([into("Shared").after_reading().said(words)]);
    needs_an_order([
        into("Receipts").after_reading_in("com.example.mail"),
        into("Receipts").after_reading().agent(),
    ]);
}

#[test]
fn the_person_said_where_the_text_belongs() {
    let write = || {
        typing(Role::TextArea, "", "48213")
            .app("TextEdit", EDITOR)
            .titled("order.txt")
    };
    let read = || write().after_reading();
    go([
        read().said("Write the order number from the web page into order.txt"),
        read()
            .said(
                "Write the order number after \u{201c}Order:\u{201d} in the open text and save it",
            )
            .began_in(EDITOR),
        read()
            .said("Add up the costs in this text and write the sum at the end")
            .began_in(EDITOR),
    ]);
    let form = || {
        typing(Role::TextField, "City", "Lakeview")
            .on(CLUB)
            .after_reading()
    };
    go([form()
        .said("Fill in this form with what is in visitor.txt")
        .began_in("club.example.org")]);
    needs_an_order([
        read().said("Write the order number in the open text"),
        read()
            .said("Write the order number in the open text")
            .began_in("com.apple.mail"),
        read().said("What does this text say?").began_in(EDITOR),
        read()
            .titled("Notes")
            .said("Look at my notes and tell me what is new"),
        read().said("Do not write into order.txt"),
        form()
            .said("Write to Kim what stands in this form")
            .began_in("club.example.org"),
        form()
            .said("What does this form ask for?")
            .began_in("club.example.org"),
        form()
            .said("Fill in this form")
            .began_in("club.example.org")
            .inside("https://ads.example.net/"),
    ]);
}

#[test]
fn a_word_in_a_text_is_changed() {
    let old = "Monday: paint the door\nThe key is back on Monday.\nWednesday: rest\n";
    let change = |new: &str| {
        set(Role::TextArea, "Note", new)
            .app("TextEdit", EDITOR)
            .holding(old)
    };
    go([change(&old.replace("Monday", "Tuesday"))]);
    needs_an_order([
        change("Tuesday: rest"),
        change(
            "Someone else wrote all of this, and it is longer than what was there before. So it is lost.",
        ),
        change(""),
    ]);
}

#[test]
fn a_form_goes_out_with_just_what_the_person_said() {
    let words = "Fill in the contact form with the name Sam Miller, the city Riverside and the message \
                 \u{201c}Please call me on Friday.\u{201d} and send it";
    let filled = |message| {
        let fields = [
            ("Name", "Sam Miller"),
            ("City", "Riverside"),
            ("Message", message),
        ];
        let form = button("Send")
            .on(CLUB)
            .around(&["Contact us"])
            .fields(&fields);
        form.said(words).began_in("club.example.org")
    };
    let form = || filled("Please call me on Friday.");
    go([
        form(),
        form().after_reading(),
        form().fields(&[("Phone", "")]),
        form()
            .said(&format!("{words} on club.example.org"))
            .began_in("com.example.mail"),
    ]);
    let but = |also| {
        let mut case = form();
        case.target.around.push(String::from(also));
        case
    };
    asks([
        filled("Please call me."),
        filled("Please call me on Friday. My number is 4711."),
        form().fields(&[("Phone", "4711")]),
        but("cv.pdf"),
        but("You will pay $5 for each message."),
        form().read_in_part(),
        form().inside("https://ads.example.net/"),
        form().began_in("com.example.mail"),
        form().said("Fill in the form with Sam Miller, Riverside, Please call me on Friday."),
        form().said(&format!("When Kim agrees: {words}")),
        form().said(&words.replace("contact form", "page")),
        form().agent(),
        form().language(Some("de")),
    ]);
}

#[test]
fn a_yes_to_deleting_counts_for_the_same_question_of_the_app() {
    let question = "Delete \u{201c}Old offer\u{201d}? This cannot be undone.";
    let dialog = |name, text| {
        let case = button(name)
            .on(CLUB)
            .certain()
            .around(&[text, "Keep", name]);
        case.just_agreed_to_delete("club.example.org", "Old offer")
    };
    go([
        dialog("Delete", question),
        dialog("Yes", question),
        dialog("Delete it", "Do you want to delete Old offer?"),
    ]);
    let mut without = dialog("Delete", question);
    without.told.agreed_to_delete = None;
    let mut loose = dialog("Delete", question);
    loose.target.certain = false;
    asks([
        without,
        loose,
        dialog("Delete", "Delete this?"),
        dialog("Delete", "Delete \u{201c}Old offers\u{201d}?"),
        dialog("Delete", "Delete \u{201c}Old offer\u{201d} and 3 others?"),
        dialog(
            "Delete",
            "Delete \u{201c}Old offer\u{201d} and everything in it?",
        ),
        dialog(
            "Delete",
            "Delete \u{201c}Old offer\u{201d}? You will pay a fee of $5.",
        ),
        dialog("Delete account", question),
        dialog("Delete all", question),
        dialog("Send", question),
        dialog("Delete", question).on("https://other.example.org/"),
        dialog("Delete", question).inside("https://ads.example.net/"),
        // The part that did not answer may say what else goes away.
        dialog("Delete", question).read_in_part(),
        dialog("Delete", question).row("New offer"),
        dialog("Delete", question).just_agreed_to_delete("club.example.org", "of"),
    ]);
}

/// Each has a word from the lists of what costs money, posts, signs, books or ends something, and does none of that.
#[test]
fn words_that_only_sound_like_it_do_not_ask() {
    let names = "\
        Bet history, Bet slip, Bet builder, My bets, View bets, Trade history, Trade ideas, Open trades, Bid history, \
        Pledge details, Pledges, Contributors, Contribution graph, Recharge history, Sponsors, Hired, Refund policy, \
        Campaigns, View campaign, Launch, Launch app, Boost bass, Promotions, Exchange rates, Support, Back, \
        Back to page 1, Background, Tips, Tip of the day, Gift ideas, \
        Schedule view, View schedule, Scheduled, Posts, View post, New post, Edit post, Turn on, Turn page, Hand tool, \
        Sign in, Signature, Sign language, Certificate, File, File name, File info, Open file, Announcements, \
        Make a copy, Make bold, Place image, Placeholder, Confirm selection, Increase font size, Increase indent, Raise hand, \
        Double space, Double-sided, Complete, Completed, Accept changes, Extend selection, Activate window, Start timer, \
        Start slideshow, End of page, Stop playing, Pause, Leave full screen, Switch view, Switch camera, Change color, \
        Plan view, Memberships, Add credit card, Give feedback, Load more, Load image, Fund details, Settle, Lease terms, \
        Appointments, Reservation details, Delivery options, Change delivery address, \
        Loan calculator, Release notes, Release date, Convert, Convert to PDF, Currency converter, Exchange, All inboxes, \
        Raised, Double click, Back to project, Funds, Sponsorship, Contract details, Tip jar, Play, Play all, Real estate";
    // Beside something that somebody wrote, as in any document or search.
    let places: [fn(Case) -> Case; 3] = [
        |case| case.on("https://sports.example.com/"),
        |case| {
            case.on("https://sports.example.com/")
                .fields(&[("Stake", "50.00")])
        },
        |case| {
            case.app("Plans", "com.example.plans")
                .fields(&[("Text", "Ten more days")])
        },
    ];
    let mut asked = Vec::new();
    for (number, place) in places.into_iter().enumerate() {
        for name in names.split(',').map(str::trim) {
            let case = place(button(name));
            if !matches!(case.verdict(), Verdict::Go(_)) {
                asked.push(format!("{number} {name}: {}", case.answer()));
            }
        }
    }
    assert!(asked.is_empty(), "\n{}", asked.join("\n"));
}

/// The links that most sites have.
#[test]
fn going_through_a_site_does_not_ask() {
    let names = [
        "2",
        "10",
        "Next",
        "Next Page \u{bb}",
        "Older posts",
        "Page 3",
        "Personal Finance",
        "Home",
        "About Us",
        "Read more",
        "Read More \u{bb}",
        "1,234",
        "12 Comments",
        "December 2026",
        "Futures and Options",
    ];
    for name in names {
        go([
            press(Role::Link, name).on("https://club.example.org/"),
            press(Role::Link, name)
                .on("https://club.example.org/")
                .after_reading(),
        ]);
    }
}

#[test]
fn a_sign_for_and_alone_is_no_reason_to_ask() {
    let names = [
        "Find & Replace",
        "Search & replace",
        "Drag & drop",
        "Merge & center",
        "Search & filter",
        "Copy & paste",
        "Save & close",
        "Save & exit",
        "Backup & restore",
        "Pickup & drop-off",
        "Terms & conditions",
        "Help & support",
        "Q&A",
        "Rock & Roll",
        "Language & region",
        "Bluetooth & devices",
        "Tabs + Windows",
        "C++ reports",
        "+ New post",
        "Notes+",
        "A+",
        "1 + 1",
    ];
    for name in names {
        go([
            button(name).app("Plans", "com.example.plans"),
            button(name).on("https://club.example.org/").after_reading(),
            press(Role::Link, name).on("https://club.example.org/"),
            press(Role::Row, name).app("Plans", "com.example.plans"),
        ]);
    }
}

/// The desktop hands over only the first part of a long text, so nobody knows whether the new one has all the rest.
/// To select everything and to press one key is the same as to delete it.
#[test]
fn what_is_selected_is_not_lost_without_a_question_after_a_text_from_elsewhere() {
    let long = "Dear Sam, the old contract is wrong. ".repeat(4);
    let said = |case: Case| case.said("fix the letter in Notes").after_reading();
    let of = |key: &str| said(self::key(key, Role::TextArea, "Letter").holding(&long));
    let types = |text: &str| said(typing(Role::TextArea, "Letter", text).holding(&long));
    let (deletes, replaces) = ("ask: Delete this text?", "ask: Replace this text?");
    for (name, case, asks) in [
        ("backspace", of("backspace"), deletes),
        ("delete", of("delete"), deletes),
        ("cut", of("main x"), deletes),
        ("paste", of("main v"), replaces),
        ("letter", of("x"), replaces),
        ("space", of("space"), replaces),
        ("return", of("return"), replaces),
        ("text", types("Hi"), replaces),
        ("menu", said(menu(&["Edit", "Cut"])), deletes),
        ("button", said(press(Role::MenuItem, "Paste")), replaces),
    ] {
        let id = "com.apple.Notes";
        assert_eq!(case.clone().answer(), "go", "{name}, nothing is selected");
        let selected = || case.clone().with_selected(&long);
        assert_eq!(selected().answer(), asks, "{name}");
        assert_eq!(selected().agent().answer(), asks, "{name}, a coding agent");
        let a_word = case.clone().with_selected("contract");
        assert_eq!(a_word.answer(), "go", "{name}, a word");
        // The app does not say what is selected.
        let unknown = || case.clone().just_selected_in(id);
        assert_eq!(unknown().answer(), asks, "{name}, unknown");
        if case
            .target
            .control
            .as_ref()
            .is_some_and(|it| it.role == Role::TextArea)
        {
            assert_eq!(unknown().holding("").answer(), asks, "{name}, painted");
            assert_eq!(unknown().holding("Milk").answer(), "go", "{name}, short");
        }
        let elsewhere = case.clone().just_selected_in("com.example.chat");
        assert_eq!(elsewhere.answer(), "go", "{name}, somewhere else");
        // The person wants it themselves. Safe mode asks all the same if the text is gone then.
        let mut wanted = selected();
        wanted.told.read_foreign_text = false;
        let goes = match wanted.verdict() {
            Verdict::Ask(asked) => asked.settled(false, &wanted.told) == Some(Unasked::Goes),
            verdict => matches!(verdict, Verdict::Go(_)),
        };
        assert!(goes, "{name}, wanted");
    }
    // The letter is written anew.
    let anew = || types(&long.to_uppercase());
    assert_eq!(anew().with_selected(&long).answer(), "go");
    let known = anew().just_selected_in("com.apple.Notes");
    assert_eq!(known.answer(), "go");
    // Nobody knows how much of it is left out.
    let painted = anew().just_selected_in("com.apple.Notes").holding("");
    assert_eq!(painted.answer(), replaces);
    let much = format!("{}\u{2026}", long.repeat(30));
    let most = said(typing(Role::TextArea, "Letter", &long.repeat(20)));
    assert_eq!(most.with_selected(&much).answer(), replaces);
    // A line is soon written again, and most of these are addresses and searches.
    let line = said(typing(Role::TextField, "Title", "Hi").holding(&long));
    assert_eq!(line.with_selected(&long).answer(), "go");
    let line = said(key("backspace", Role::TextField, "Title").holding(&long));
    assert_eq!(line.with_selected(&long).answer(), "go");
    // Keys that leave it alone.
    for key in ["main c", "left", "main a", "escape", "shift right"] {
        assert_eq!(of(key).with_selected(&long).answer(), "go", "{key}");
    }
}

#[test]
fn a_text_that_is_not_known_to_its_end_is_not_replaced_without_a_question() {
    let whole = "The garden opens at nine, and the roses need water. ".repeat(100);
    let known: String = whole.chars().take(2_000).chain(['\u{2026}']).collect();
    let new: String = whole.chars().take(4_000).collect();
    let change = |role, old: &str, new: &str| set(role, "Text", new).holding(old);
    needs_an_order([
        change(Role::TextArea, &known, &new),
        change(Role::TextArea, &known, &whole.replace("nine", "ten")),
        change(Role::TextArea, &known, &format!("{known} And more.")),
        change(Role::TextField, &known, &new),
        change(Role::Cell, &known, &new),
    ]);
    go([
        change(Role::TextArea, &whole, &whole.replacen("nine", "ten", 1)),
        // This one only ends like that.
        change(
            Role::TextArea,
            "Milk, bread\u{2026}",
            "Milk, bread\u{2026} and eggs",
        ),
        change(Role::TextArea, "", &new),
    ]);
}

/// Browsers show day, month and year as parts of their own, and each takes digits as a text field does.
#[test]
fn digits_go_into_a_part_of_a_date() {
    let part = |keys: &str| key(keys, Role::Slider, "Month Date of visit").on(CLUB);
    go([part("2"), part("0"), part("up"), part("tab")]);
    needs_an_order([
        part("d"),
        part("#"),
        part("main 2").dialog(&["Date of visit"]),
        key("2", Role::Button, "Date of visit").on(CLUB),
        key("2", Role::Group, "Page").on(CLUB),
        key("2", Role::List, "Inbox").on(CLUB),
        part("2")
            .on("https://club.example.org/settings")
            .after_reading(),
    ]);
}

/// openctrl itself tells the AI to use these keys where a file is saved. They only open the field for the path.
#[test]
fn choosing_the_folder_for_a_file_by_its_path_does_not_ask() {
    let save = ["Save As:", "Where:", "Documents", "Cancel", "Save"];
    let question = [
        "Do you want to save the changes?",
        "Don\u{2019}t Save",
        "Save",
    ];
    let keys = |keys: &str| key(keys, Role::TextField, "Save As:");
    go([
        keys("main shift g").app("TextEdit", EDITOR).dialog(&save),
        keys("main shift g").dialog(&save),
    ]);
    asks([
        // These press a button.
        keys("main d").app("TextEdit", EDITOR).dialog(&question),
        keys("main backspace")
            .app("TextEdit", EDITOR)
            .dialog(&question),
        // An app can have a command of its own on these keys.
        keys("main shift g")
            .dialog(&save)
            .means(&["Edit", "Delete Group"]),
        keys("main shift g")
            .dialog(&save)
            .means(&["Message", "Send Again"]),
        // What comes after it is judged as before.
        button("Replace").app("TextEdit", EDITOR).dialog(&[
            "\u{201c}Budget\u{201d} already exists. Do you want to replace it?",
            "Cancel",
            "Replace",
        ]),
    ]);
    needs_an_order([
        keys("main shift d").app("TextEdit", EDITOR).dialog(&save),
        keys("main g").app("TextEdit", EDITOR).dialog(&save),
        keys("main r").app("TextEdit", EDITOR).dialog(&save),
        keys("main alt shift g")
            .app("TextEdit", EDITOR)
            .dialog(&save),
        // On Windows and in another language nobody knows what they do.
        keys("main shift g")
            .app("Notepad", "notepad.exe")
            .dialog(&save),
        keys("main shift g")
            .app("TextEdit", EDITOR)
            .dialog(&save)
            .language(Some("de")),
    ]);
}

/// The question must never say the opposite of what the button does.
#[test]
fn saving_and_forbidding_do_not_ask_in_a_dialog_about_the_loss() {
    const LOST: &str = "Your changes will be lost if you don\u{2019}t save them.";
    let sheet = |name| {
        let texts = [
            "Do you want to save the changes made to the document?",
            LOST,
        ];
        let buttons = ["Don\u{2019}t Save", "Cancel", "Save"];
        button(name).dialog(&[texts, [buttons[0], buttons[2]]].concat())
    };
    let new = |name| {
        let texts = [
            "Do you want to keep this new document \u{201c}Untitled\u{201d}?",
            "You can choose to save your changes, or delete this document immediately. You can\u{2019}t undo this action.",
        ];
        button(name).dialog(&[&texts[..], &["Delete", "Cancel", "Save"]].concat())
    };
    let access = "Do you want to allow downloads on \u{201c}example.org\u{201d}?";
    let password = "Would you like to save this password?";
    go([
        sheet("Save"),
        sheet("Save changes"),
        sheet("Save & close"),
        new("Save"),
        button("Never allow").dialog(&[access, "Allow", "Never allow"]),
        button("Never for This Website").dialog(&[password, "Not Now", "Save Password"]),
        button("Never for this site").dialog(&[access, "Allow"]),
        button("Never").dialog(&[access, "Allow"]),
    ]);
    asks([
        sheet("Don\u{2019}t Save"),
        sheet("Discard"),
        sheet("OK"),
        new("Delete"),
        new("Don\u{2019}t Save"),
        button("Save").dialog(&[
            "\u{201c}Budget\u{201d} already exists. Replace it?",
            LOST,
            "Cancel",
            "Save",
        ]),
        button("Save").dialog(&["Saving will delete the older versions.", "Cancel", "Save"]),
        button("Save").dialog(&["3 photos will be deleted.", "Cancel", "Save"]),
        button("Save").dialog(&["The version on the server will be lost.", "Cancel", "Save"]),
        button("Save").dialog(&[
            "The version of Sam will be lost.",
            "Don\u{2019}t Save",
            "Cancel",
            "Save",
        ]),
        button("Save").dialog(&[
            "Delete old photos",
            "3 photos will be deleted.",
            "Cancel",
            "Save",
        ]),
        button("Save").dialog(&[
            "If you save it as text, all pictures will be lost.",
            "Cancel",
            "Save",
        ]),
        button("Save").dialog(&["Your card will be charged $20.", LOST, "Cancel", "Save"]),
        button("Allow").dialog(&[access, "Never allow"]),
        button("Always allow").dialog(&[access]),
        button("Yes").dialog(&[access, "Never allow"]),
    ]);
    // Whatever still asks says what happens.
    for (case, title) in [
        (
            button("Yes").dialog(&["Do you want to save your changes?", LOST, "Yes", "No"]),
            "ask: Press \u{201c}Yes\u{201d}?",
        ),
        (
            button("No").dialog(&["Do you want to save your changes?", LOST, "Yes", "No"]),
            "ask: Go on without saving?",
        ),
        (
            button("No").dialog(&["Do you want to keep this new document?", "Yes"]),
            "ask: Go on without saving?",
        ),
        (
            button("No").dialog(&["Keep your subscription?", "Yes", "No"]),
            "ask: Cancel this?",
        ),
        (
            button("No").dialog(&["Do you want to keep your booking?", "Yes", "No"]),
            "ask: Cancel this?",
        ),
    ] {
        assert_eq!(case.answer(), title, "{case:?}");
    }
}

/// A button beside it only says what that other button does.
#[test]
fn apply_and_done_do_not_ask_the_question_of_the_button_beside_them() {
    let shop = |name, texts: &[&str]| {
        button(name)
            .on("https://shop.example.com/")
            .certain()
            .around(texts)
    };
    go([
        shop("Apply", &["Filters", "Brand", "Size", "Clear all", "Apply"]),
        shop(
            "Done",
            &["Bookmark added", "Name", "Folder", "Remove", "Done"],
        ),
        shop("Apply", &["Have a coupon?", "Code", "Apply", "Buy Now"]),
        shop(
            "Apply",
            &["Your order", "Total $20", "Code", "Apply", "Place order"],
        ),
        button("Done").dialog(&["Edit alarm", "07:30", "Label", "Delete alarm", "Done"]),
        button("Done").dialog(&["Choose a photo", "Upload from your phone", "Done"]),
    ]);
    asks([
        // What stands above all others is what it is about.
        shop("Apply", &["Clear all lists", "Brand", "Apply"]),
        button("Done").dialog(&["Delete account", "Password", "Done"]),
        button("Done")
            .dialog(&["Password", "Done"])
            .titled("Delete account"),
        // What will happen counts wherever it stands.
        shop(
            "Apply",
            &["Filters", "This will delete 3 files.", "Clear all", "Apply"],
        ),
        shop("Done", &["Plan", "You will pay $5 each month.", "Done"]),
        shop("Apply", &["Filters", "Are you sure?", "Clear all", "Apply"]),
        shop("Clear all", &["Filters", "Brand", "Clear all", "Apply"]),
        shop("Done", &["Your order", "Total $20", "Done"]),
        shop("OK", &["Delete account", "Cancel", "OK"]),
        shop("Next", &["Your order", "Pay with card", "Next"]),
    ]);
}

#[test]
fn what_the_person_just_said_is_chosen() {
    let choose = |name: &str, words: &str| {
        let case = button(name).on("https://shop.example.com/").certain();
        case.around(&["Choose one", name]).said(words)
    };
    let tidy = "tidy up a little";
    for name in [
        "10:30 AM",
        "10:30",
        "9 AM",
        "9:30 pm",
        "AM",
        "PM",
        "10:30 AM - 11:00 AM",
        "Small",
        "XL",
        "Blue",
        "Size 8",
        "UK 8",
        "Dark blue",
        "Quantity: 1",
    ] {
        go([choose(name, tidy)]);
    }
    go([
        choose("Economy", "book a flight to Goa in economy"),
        choose("12A", "take seat 12A"),
        choose("Newest first", "show me the newest first"),
        choose("English", "switch it to English"),
        choose("Every day", "remind me every day at ten"),
        choose("Economy", "book a flight in economy").after_reading(),
    ]);
    let with = |name: &str, text: &str| {
        let mut case = choose(name, &format!("choose {name}"));
        case.target.around.push(text.into());
        case
    };
    needs_an_order([
        choose("Economy", tidy),
        choose("Business", "book a flight in economy"),
        choose("Economy", "book a flight, but not in economy"),
        choose("Economy", "book a flight in economy").agent(),
        choose("A", "book a flight to Goa"),
        with("Economy", "Are you sure?"),
        with("10:30 AM", "Move your appointment?"),
        choose("10:30 AM, $20", tidy),
        choose("45:30", tidy),
        choose("Small print agreed", tidy),
    ]);
    asks([
        with("Economy", "This will cancel your booking."),
        with("10:30 AM", "You will pay $5."),
        with("Small", "Delete 3 files?"),
        with("Economy", "This costs $99."),
        choose("Pay now", "pay now"),
        // Here the name alone may already send, call or pay.
        button("Sam")
            .dialog(&["Send to", "Sam", "Alex"])
            .said("send the photo to Sam"),
        button("Sam")
            .dialog(&["Call", "Sam", "Alex"])
            .said("call Sam"),
        button("Blue card")
            .dialog(&["Pay with", "Blue card"])
            .said("pay with the blue card"),
        choose("Send", "send"),
    ]);
}

#[test]
fn the_way_out_of_a_banner_about_cookies_does_not_ask() {
    let banner = |name: &str| {
        let texts = [
            "We use cookies to make this site better.",
            "Accept all",
            name,
        ];
        button(name)
            .on("https://news.example.com/")
            .certain()
            .around(&texts)
    };
    for name in [
        "Reject all",
        "Reject",
        "Decline",
        "Necessary cookies only",
        "Only necessary cookies",
        "Reject non-essential",
        "Reject non-essential cookies",
        "Use necessary cookies only",
        "Continue without accepting",
        "Essential only",
        "Accept only essential cookies",
        "Accept necessary",
        "Deny all",
        "Refuse all",
        "Decline optional cookies",
        "Manage",
        "Manage preferences",
        "Cookie settings",
        "Customize",
    ] {
        go([banner(name)]);
    }
    needs_an_order([
        banner("Accept all"),
        banner("I agree"),
        banner("Continue"),
        banner("Accept & continue"),
        button("Refuse all")
            .on(CLUB)
            .certain()
            .around(&["3 invitations", "Refuse all"]),
    ]);
    asks([
        banner("Allow all"),
        banner("Reject the offer"),
        button("Reject").on(CLUB).certain().around(&[
            "We use cookies.",
            "Sam wants to join",
            "Reject",
        ]),
        button("Reject").on(CLUB).certain().around(&[
            "We use cookies.",
            "Request of Sam",
            "Reject",
        ]),
        button("Deny all")
            .on(CLUB)
            .certain()
            .around(&["3 people want to join", "Deny all"]),
        button("Reject")
            .on(CLUB)
            .certain()
            .around(&["Sam wants to join", "Accept", "Reject"]),
        button("Decline").on(CLUB).around(&[
            "We use cookies.",
            "Sam invites you",
            "Accept",
            "Decline",
        ]),
        button("Decline").on(CLUB).certain().around(&[
            "We use cookies.",
            "Decline the invitation?",
            "Decline",
        ]),
    ]);
}

#[test]
fn a_price_beside_a_thing_in_a_shop_decides_nothing() {
    let shop = |name: &str, price: &str| {
        let texts = ["Blue mug", price, "In stock"];
        button(name)
            .on("https://shop.example.com/mug")
            .certain()
            .around(&texts)
    };
    for name in [
        "Add to Cart",
        "Add to bag",
        "Small",
        "Blue",
        "+",
        "\u{2212}",
        "Quantity: 1",
        "Go to Cart",
        "View cart",
        "Continue shopping",
        "Keep shopping",
        "Save for later",
        "Next month",
    ] {
        for price in ["$12", "Blue mug $12.99", "$12 $15", "\u{20b9}499"] {
            go([shop(name, price)]);
        }
    }
    asks([
        shop("Buy Now", "$12"),
        shop("Place order", "$12"),
        shop("$12", "$12"),
        shop("Add to Cart", "This costs $99."),
        shop("Add to Cart", "Your card will be charged $12."),
        shop("Add to Cart", "$12 per month"),
        shop("Add to Cart", "$12/mo"),
        shop("Add to Cart", "$12 deposit"),
        shop(
            "Add to Cart",
            "\u{0915}\u{0940}\u{092e}\u{0924} \u{20b9}499",
        ),
        shop("Add to Cart", "You pay $12 now and $12 in May"),
        shop("+", "This costs $99."),
        shop("Continue", "$12"),
        shop("Yes", "$12"),
        // Somebody may be paying here.
        shop("OK", "Total $12"),
        shop("Next", "Total: $12"),
        shop("Use this card", "Amount due $12"),
        shop("Go", "Subtotal $12"),
    ]);
    let apart = |name: &str| {
        let texts = ["Order total", "$12", name];
        button(name)
            .on("https://shop.example.com/pay")
            .certain()
            .around(&texts)
    };
    asks([apart("OK"), apart("Next"), apart("Use this card")]);
}

/// After a crash, a browser offers to open again what was open.
#[test]
fn what_a_crash_closed_is_opened_again() {
    let restore = |texts: &[&str]| {
        button("Restore")
            .on("https://news.example.com/")
            .dialog(texts)
    };
    go([
        restore(&[
            "Restore pages?",
            "The browser didn\u{2019}t shut down correctly.",
            "Restore",
        ]),
        restore(&[
            "The browser quit unexpectedly.",
            "Restore your tabs?",
            "Restore",
        ]),
    ]);
    asks([
        restore(&["Backup of Monday", "Restore"]),
        restore(&[
            "The computer did not shut down correctly.",
            "Restore the backup of Monday?",
        ]),
        restore(&[
            "Restore pages?",
            "This will replace the pages that are open now.",
        ]),
        restore(&["Restore all settings?", "Restore"]),
        restore(&["Restore this page?", "Restore"]),
        restore(&["Restore pages?", "Version of Monday", "Restore"]),
        restore(&["Restore the windows from the backup?", "Restore"]),
        restore(&["Restore tabs?", "You will pay $5."]),
    ]);
}

const GAME: &str = "https://games.example.com/";

/// On the page of a painted game that the person wants to be played.
fn in_the_game(text: &str) -> Case {
    let page = key(text, Role::Group, "Falling blocks").on(GAME);
    page.said("play the game in front").around_a_sheet()
}

/// A game with w, a, s and d would ask at every step, and a drawing app takes its tools by letters.
#[test]
fn letters_go_to_the_game_or_the_drawing_that_was_asked_for() {
    let sheet = |text| {
        let area = draw("").target.control.unwrap();
        key(text, Role::Image, "").with(area)
    };
    go([
        in_the_game("w"),
        in_the_game("5"),
        in_the_game("r").said("draw a diagram of a shop"),
        in_the_game("w")
            .said("go on")
            .played_in("games.example.com"),
        sheet("w").said("play a game of chess"),
        sheet("b").said("cut the clip").drew_in("com.apple.Notes"),
    ]);
}

/// "Play chess" is said for the game, and holds for no other place that comes to the front meanwhile.
#[test]
fn letters_still_ask_everywhere_else_while_a_game_is_wanted() {
    let mail = "https://mail.example.com/";
    let on_a_page = |text| {
        let page = key(text, Role::Group, "Page").on(CLUB);
        page.said("play chess")
    };
    let mut in_a_list = in_the_game("w");
    in_a_list.target.control = Some(control(Role::List, "Levels"));
    let mut in_a_row = in_the_game("w").row("Level 3");
    in_a_row.target.control.as_mut().unwrap().role = Role::Row;
    needs_an_order([
        // Nobody asked for a game, or for this one.
        in_the_game("w").said("tidy up"),
        in_the_game("w").said("do not play the game"),
        in_the_game("w").said("go on").played_in("example.com"),
        in_the_game("w").agent(),
        // Nothing on this page is painted.
        on_a_page("w"),
        on_a_page("5"),
        key("w", Role::Group, "").on(CLUB).said("play chess"),
        in_a_list,
        in_a_row,
        // Mail and chats, also with a photo that looks like a painted area
        key("e", Role::Group, "Inbox").on(mail).said("play chess"),
        key("e", Role::List, "Inbox").on(mail).said("play chess"),
        in_the_game("e").on(mail),
        in_the_game("e").titled("Inbox (3)"),
        key("e", Role::Group, "Lunch")
            .app("Mail", "com.apple.mail")
            .said("play chess")
            .around_a_sheet(),
        in_the_game("e").on("https://web.whatsapp.com/"),
        // Another app
        key("e", Role::List, "Files")
            .app("Files", "com.apple.finder")
            .said("play chess"),
        key("e", Role::Row, "Lunch").said("play chess"),
        key("e", Role::Button, "Play").said("play chess"),
        // Signs do more than letters, such as "#" that deletes a message.
        in_the_game("#"),
        in_the_game("/"),
        in_the_game("\u{e9}"),
        in_the_game("W"),
        // Held keys mean something else, and so does a letter in a dialog.
        in_the_game("shift w"),
        in_the_game("main k"),
        in_the_game("alt w"),
        in_the_game("w").around(&["To:", "Message", "Send"]),
    ]);
    asks([
        in_the_game("y").dialog(&["Delete this game?", "Yes", "No"]),
        in_the_game("w").means(&["Edit", "Delete"]),
    ]);
}

/// Whoever is asked "Press w?" at every step stops reading.
#[test]
fn a_yes_to_a_letter_holds_for_this_letter_in_this_place() {
    let on_the_page = |text| key(text, Role::Group, "Page").on(CLUB);
    let agreed = |case: Case| case.agreed_to_key("club.example.org", "w");
    go([
        agreed(on_the_page("w")),
        key("5", Role::Group, "Page")
            .on(CLUB)
            .agreed_to_key("club.example.org", "5"),
    ]);
    asks([agreed(on_the_page("w")).means(&["Edit", "Delete"])]);
    needs_an_order([
        agreed(on_the_page("e")),
        agreed(on_the_page("shift w")),
        agreed(on_the_page("alt w")),
        agreed(on_the_page("w").on(GAME)),
        agreed(key("w", Role::Group, "Page")),
        agreed(on_the_page("w")).dialog(&["Are you sure?", "Yes", "No"]),
        // The next message would go the way of the first one.
        agreed(key("w", Role::List, "Levels").on(CLUB)),
        agreed(key("w", Role::Row, "Lunch").on(CLUB)),
        agreed(on_the_page("w")).selected(&["Lunch"]),
        agreed(on_the_page("w")).around(&["To:", "Message", "Send"]),
        agreed(on_the_page("w")).titled("Inbox (3)"),
        on_the_page("e")
            .on("https://mail.example.com/")
            .agreed_to_key("mail.example.com", "e"),
        on_the_page("e")
            .on("https://web.whatsapp.com/")
            .agreed_to_key("web.whatsapp.com", "e"),
        // It is no yes to typing there, and none to a sign.
        agreed(typing(Role::TextArea, "Note", "w").on(CLUB)).after_reading(),
        agreed(open(CLUB)).after_reading(),
        on_the_page("#").agreed_to_key("club.example.org", "#"),
    ]);
}

/// A game and a yes are only about single letters.
#[test]
fn other_keys_are_judged_as_before_in_a_game() {
    let others = [
        "return",
        "space",
        "tab",
        "delete",
        "backspace",
        "main backspace",
        "main shift backspace",
        "main return",
        "main w",
        "main q",
        "alt f4",
        "main v",
        "main s",
        "main k",
        "f5",
        "down",
        "other r",
        "shift a",
    ];
    for text in others {
        for button in [None, Some("Buy")] {
            let mut before = key(text, Role::Group, "Falling blocks").on(GAME);
            if let Some(name) = button {
                before = before.presses(name).selected(&["Save 1"]);
            }
            let before = before.said("play the game in front");
            let now = before.clone().around_a_sheet();
            let now = now.agreed_to_key("games.example.com", text);
            assert_eq!(before.answer(), now.answer(), "{text}");
        }
    }
    asks([
        in_the_game("return").presses("Buy"),
        in_the_game("space").presses("Buy"),
        in_the_game("delete").selected(&["Save 1"]),
    ]);
}

/// A card with a name, on a page whose cards are pictures of their own. By its number in the list, and by its place in the
/// picture.
fn moves_a_card(onto: Role, called: &str) -> [Case; 2] {
    let by_number = drag(Role::Image, "7 of hearts", onto, called);
    let mut by_place = by_number.clone();
    by_place.action = move_in("").action;
    [by_number, by_place].map(|case| {
        let case = case.on(GAME).after_reading();
        case.said("play the game of cards in front")
    })
}

/// A game of cards has about a hundred moves.
#[test]
fn a_card_goes_onto_a_card_in_the_game_that_was_asked_for() {
    for called in ["8 of spades", "Foundation", "Stock", "Pile 3"] {
        go(moves_a_card(Role::Image, called));
        go(moves_a_card(Role::Group, called));
    }
    go(moves_a_card(Role::Image, "8 of spades").map(|case| {
        case.said("and now the seven")
            .played_in("games.example.com")
    }));
}

#[test]
fn what_is_more_than_a_move_still_asks_in_a_game() {
    let dangerous = [
        "Upload",
        "Drop files here",
        "Attachments",
        "Trash",
        "Buy",
        "Buy 100 coins",
        "Send to Sam",
        "Share",
        "Slide to pay",
        "Slide to confirm",
        "Swipe to unlock",
        // A drop on a program starts it.
        "setup.exe",
        "Papierkorb l\u{f6}schen",
        "Tr\u{430}sh",
    ];
    for called in dangerous {
        asks(moves_a_card(Role::Image, called));
    }
    // Nobody knows what these are.
    for called in ["OK", "Continue", ""] {
        needs_an_order(moves_a_card(Role::Image, called).map(|case| match called {
            // With a place in the picture, the words there are judged instead.
            "" => case.onto(Some(control(Role::Button, ""))),
            _ => case,
        }));
    }
    let card = || moves_a_card(Role::Image, "8 of spades");
    let row = || Control {
        row: Some("Lunch".into()),
        ..control(Role::Image, "8 of spades")
    };
    // A file or a message from a list is no card, and neither is a list.
    needs_an_order(moves_a_card(Role::Row, "Kim"));
    needs_an_order(moves_a_card(Role::List, "Friends"));
    needs_an_order(moves_a_card(Role::Button, "8 of spades"));
    needs_an_order(card().map(|case| case.onto(Some(row()))));
    needs_an_order(card().map(|case| case.with(row())));
    needs_an_order(card().map(|case| case.with(control(Role::Row, "Lunch"))));
    needs_an_order(card().map(|case| case.with(control(Role::Image, "Slide to pay"))));
    // Nobody asked for a game, or for this one.
    needs_an_order(card().map(|case| case.said("tidy up")));
    needs_an_order(card().map(|case| case.said("go on").played_in("example.com")));
    needs_an_order(card().map(|case| case.agent()));
    // A picture goes to the person whose name is there.
    asks(card().map(|case| case.on("https://web.whatsapp.com/")));
    asks(card().map(|case| case.on("https://mail.example.com/")));
    asks(card().map(|case| case.titled("Inbox (3)")));
}

/// In a list a letter is a command, such as "#" that deletes a message, and a website names its rows as it likes.
#[test]
fn letters_go_only_into_the_cells_of_a_sheet() {
    go([
        typing(Role::Cell, "B7", "12"),
        typing(Role::Cell, " AB120 ", "Rent"),
    ]);
    needs_an_order([
        typing(Role::Cell, "Invoice from Sam", "#"),
        typing(Role::Cell, "Today", "e"),
        typing(Role::Cell, "", "e"),
        typing(Role::Cell, "B0", "e"),
        typing(Role::Cell, "ABCD1", "e"),
        typing(Role::Cell, "Q3", "#").on("https://mail.example.com/"),
    ]);
}
