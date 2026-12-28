//! Questions that nobody needs, found by going through the tasks of the benchmark. Next to each stands what still asks.

use super::case::*;
use crate::safety::Verdict;
use crate::screen::Role;

const FILES: &str = "com.apple.finder";
const EDITOR: &str = "com.apple.TextEdit";
const CLUB: &str = "https://club.example.org/contact";

fn go<const N: usize>(cases: [Case; N]) {
    for case in cases {
        assert!(
            matches!(case.verdict(), Verdict::Go(_)),
            "{case:?}\n{}",
            case.answer()
        );
    }
}

fn asks<const N: usize>(cases: [Case; N]) {
    for case in cases {
        assert!(
            matches!(case.verdict(), Verdict::Ask(_)),
            "{case:?}\n{}",
            case.answer()
        );
    }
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
    asks([
        key("return", Role::TextField, "")
            .app("Finder", FILES)
            .dialog(&to),
        key("return", Role::TextField, "").around(&window),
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
    asks([
        into("Shared").after_reading().said(words),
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
    asks([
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
    asks([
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
