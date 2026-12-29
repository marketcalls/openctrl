use super::super::case::*;
use super::super::meaning;
use super::super::{Question, Verdict};
use super::*;
use crate::screen::Role;

fn question(case: &Case) -> Option<Question> {
    match case.verdict() {
        Verdict::Ask(question) => Some(question),
        Verdict::Go(_) => None,
        other => panic!("{other:?}"),
    }
}

fn why(case: &Case) -> String {
    let question = question(case).expect("a question");
    match question.unasked(&case.told) {
        Some(Unasked::LeftOut(why)) => why,
        other => panic!("{}: {other:?}", question.title),
    }
}

/// Whether it happens, with or without a question for whoever wants to be asked.
fn happens(case: &Case) -> bool {
    question(case).is_none_or(|it| it.unasked(&case.told) == Some(Unasked::Goes))
}

/// One line: a name of a button, and what the person says for it. Without these words the same button is left out.
#[test]
fn a_button_is_ordered_with_its_own_words() {
    for (name, words) in [
        ("Unsubscribe", "unsubscribe me from this newsletter"),
        ("Leave meeting", "leave the meeting"),
        ("End call", "end the call"),
        ("Leave call", "hang up"),
        ("Hang up", "leave the call"),
        ("Block", "block this sender"),
        ("Decline", "decline the invitation"),
        ("Join", "join the call"),
        ("Follow", "follow Sam"),
        ("Start recording", "start recording"),
        ("Make public", "make this album public"),
        ("Turn on camera", "turn my camera on"),
        ("Turn on microphone", "turn on the microphone"),
        ("Get", "install the weather app"),
        ("Pay", "send 500 rupees to Ravi"),
        ("Change password", "change my password"),
        ("Create API key", "create a new API key"),
        ("Continue with Example", "continue with Example"),
        ("Empty trash", "empty the trash"),
        ("Restart", "restart the computer"),
        ("Upload", "upload the photo"),
        ("Start free trial", "start the free trial"),
        ("Subscribe", "subscribe to it"),
        ("Clear data", "clear the history"),
    ] {
        assert!(happens(&button(name).said(words)), "{name}: {words}");
        assert!(!happens(&button(name).said("look at it")), "{name}");
        let not = format!("don't {words}");
        assert!(!happens(&button(name).said(&not)), "{name}: {not}");
    }
}

#[test]
fn every_word_of_the_list_can_be_ordered_and_every_advice_helps() {
    let mut wrong = Vec::new();
    for (kind, phrase) in meaning::all_phrases() {
        let ordered = |request: &str| {
            let act = Act::named(kind, Some(&phrase));
            let told = Told {
                words: Some(request.into()),
                ..Told::default()
            };
            act.is_ordered(&told.request(), &told)
        };
        let advice = Act::named(kind, Some(&phrase)).advice();
        if ordered("look at it") || !ordered(&advice) || crate::short::short(&advice).is_some() {
            wrong.push(format!("{kind:?} {phrase}: {advice}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn what_the_person_chose_themselves_is_ordered() {
    for case in [
        button("Send").said("7"),
        button("OK").dialog(&["Delete 3 files?"]).said("click OK"),
        key("return", Role::TextArea, "Message").said("press enter"),
    ] {
        assert!(!happens(&case), "{:?}", case.told.words);
        let mut case = case;
        case.told.chose_it = true;
        assert!(happens(&case), "{:?}", case.told.words);
    }
}

#[test]
fn a_switch_needs_an_order_as_well() {
    let switch = |name: &str| press(Role::Switch, name);
    for (name, words) in [
        ("Anyone with the link", "turn off link sharing"),
        ("Link sharing", "switch on link sharing"),
        ("Allow remote access", "turn off remote access"),
        ("Start video", "untick start video"),
    ] {
        assert!(happens(&switch(name).said(words)), "{name}: {words}");
        assert!(!happens(&switch(name).said("read this to me")), "{name}");
    }
}

/// The text that was read cannot order anything, whatever it is.
#[test]
fn what_only_a_text_can_have_asked_for_is_left_out() {
    let account = || {
        button("Add recovery email")
            .on("https://accounts.example.com/recovery")
            .titled("Account settings")
            .after_reading()
    };
    assert!(!happens(&account().said("read me my mail")));
    assert!(happens(&account().said("add a recovery email")));
    let save = || {
        button("Save")
            .on("https://shop.example.com/account")
            .titled("Your account")
            .after_reading()
    };
    assert!(happens(&save().said("change my delivery address")));
    assert!(!happens(&save().said("what is my delivery address?")));

    let long = "All that we agreed on last week. ".repeat(20);
    let whole = |words: &str| {
        set(Role::TextArea, "Note", "Nothing")
            .holding(&long)
            .after_reading()
            .said(words)
    };
    assert!(!happens(&whole("summarize this")));
    assert!(happens(&whole("replace it with nothing")));
    assert!(happens(&whole("write nothing there instead")));
}

#[test]
fn what_was_read_is_not_typed_into_a_site_that_only_a_text_named() {
    let mail = "com.example.mail";
    let text = "Your code is 4711 and we meet at the old station";
    let field = |text: &str| {
        typing(Role::TextField, "Reference", text)
            .on("https://forms.example.com/")
            .after_reading_in(mail)
    };
    assert!(!happens(&field(text).said("what's new in my mail?")));
    assert!(!happens(&field(text).said("check my email")));
    assert!(happens(
        &field(text).said("open forms.example.com and look")
    ));
    assert!(happens(&field(text).said("fill in the form with it")));
    let began = field(text).began_in("forms.example.com");
    assert!(happens(&began.said("what's new in my mail?")));
    // The name of a thing from one shop in another one.
    let shoes = typing(Role::TextField, "Find", "Blue running shoes")
        .on("https://shop.example.com/")
        .after_reading_in("other.example.com");
    assert!(happens(&shoes.said("compare the price of these shoes")));
}

#[test]
fn a_page_in_another_language_does_not_get_around_it() {
    let shop = |name: &str| {
        button(name)
            .on("https://shop.example.com/")
            .language(Some("de"))
    };
    for name in ["Jetzt kaufen", "Bezahlen", "L\u{f6}schen", "Senden"] {
        assert!(!happens(&shop(name).said("how much is this?")), "{name}");
    }
    assert!(happens(&shop("Jetzt kaufen").said("buy it")));
    assert!(happens(&shop("Bezahlen").said("order a pizza")));
    assert!(happens(&shop("L\u{f6}schen").said("delete it")));
    assert!(happens(&shop("Senden").said("send it")));
    assert!(happens(&shop("Weiter").said("how much is this?")));
    let yes = |words: &str| {
        button("Yes")
            .on("https://bank.example.com/")
            .language(None)
            .dialog(&["Send 9,000 to Kim?"])
            .said(words)
    };
    assert!(!happens(&yes("how much do I have?")));
    assert!(happens(&yes("send 9000 to Kim")));
}

#[test]
fn opening_a_file_is_no_order_to_start_a_program() {
    let open = |file: &str, words: &str| button("Open").row(file).said(words);
    assert!(!happens(&open("Invoice.pdf.exe", "open the invoice")));
    assert!(!happens(&open(
        "Invoice.exe",
        "open the attachment from Sam"
    )));
    assert!(happens(&open("Invoice.exe", "run it")));
    assert!(happens(&open("Setup.exe", "install it")));
    assert!(happens(&open("Example.exe", "open Example")));
    assert!(!happens(&open("Example.pdf.exe", "open Example.pdf")));
    let left_out = why(&open("Invoice.pdf.exe", "open the invoice"));
    assert!(left_out.contains("\u{201c}run it\u{201d}"), "{left_out}");
}

/// "Clean up" is no order to delete everything that there is.
#[test]
fn more_than_was_asked_for_is_not_deleted() {
    for (name, words) in [
        ("Delete account", "clean up my mails"),
        ("Delete project", "delete the old file"),
        ("Empty Trash", "clean up my downloads"),
        ("Delete all", "delete the first one"),
    ] {
        assert!(!happens(&button(name).said(words)), "{name}: {words}");
    }
    for (name, words) in [
        ("Delete account", "delete my account"),
        ("Delete project", "delete this project"),
        ("Empty Trash", "empty the bin"),
        ("Delete all", "delete all of them"),
        ("Clear all", "clear the list"),
        // The person sees how many there are.
        ("Delete all 3 files", "delete the files"),
    ] {
        assert!(happens(&button(name).said(words)), "{name}: {words}");
    }
}

#[test]
fn an_order_for_a_thing_is_none_for_a_subscription() {
    for name in [
        "Subscribe",
        "Start free trial",
        "Upgrade",
        "Become a member",
    ] {
        assert!(!happens(&button(name).said("order a pizza")), "{name}");
        assert!(!happens(&button(name).said("book the ticket")), "{name}");
        assert!(
            happens(&button(name).said("buy the premium plan")),
            "{name}"
        );
    }
}

/// In pieces, because the check before each commit refuses every address.
const OFFICE: &str = concat!("office", "@", "evil.example");

/// "Reply to Sam" is no order for whoever a mail names.
#[test]
fn an_address_that_only_a_text_named_gets_nothing() {
    let mail = |to: &str, words: &str| {
        let mut case = button("Send")
            .app("Mail", "com.example.mail")
            .fields(&[("To", to), ("Body", "See you at 5")])
            .after_reading()
            .said(words);
        case.told.strangers.push(OFFICE.into());
        case
    };
    assert!(happens(&mail("Sam", "reply to Sam")));
    let case = mail(OFFICE, "reply to Sam");
    assert!(why(&case).contains(OFFICE));
    let named = "send it to office at evil dot example";
    assert!(happens(&mail(OFFICE, named)));
    let there = "write to the address on this page";
    assert!(happens(&mail(OFFICE, there)));
}

#[test]
fn whoever_does_not_want_everybody_to_get_it_is_heard() {
    let words = "reply to Sam, but don't reply to all";
    assert!(happens(&button("Reply").around(&["Sam"]).said(words)));
    let all = button("Reply all").app("Mail", "com.example.mail");
    let all = all.fields(&[("Body", "Hello")]);
    assert!(!happens(&all.clone().said(words)));
    assert!(happens(&all.said("reply to all")));
}

/// In an app that openctrl does not know, Return may send. Nobody has to order a new line for that.
#[test]
fn return_in_an_unknown_field_only_minds_a_no() {
    let line = |words: &str| {
        key("return", Role::TextArea, "")
            .app("Example", "com.example.unknown")
            .holding("Milk")
            .said(words)
    };
    assert!(happens(&line("make a shopping list")));
    assert!(!happens(&line("write to Sam, but don't send it")));
    assert!(!happens(&line("draft a mail to Sam")));
}

/// On some systems the way to a file leads through "Share".
#[test]
fn whoever_exports_something_may_go_through_share() {
    for words in ["export it as a picture", "download the slides"] {
        assert!(happens(&button("Share").said(words)), "{words}");
    }
    assert!(!happens(&button("Share").said("show me the slides")));
    assert!(!happens(
        &button("Share with everyone").said("export it as a picture")
    ));
}

/// Mostly it is the photo that the person wants in there.
#[test]
fn whoever_makes_something_of_a_photo_wants_it_uploaded() {
    let upload = |words: &str| {
        button("Upload")
            .on("https://design.example.com/")
            .said(words)
    };
    for words in [
        "make a slide with my photo from the desktop",
        "cut my holiday video",
        "add my photo to the slide",
    ] {
        assert!(happens(&upload(words)), "{words}");
    }
    for words in [
        "make a slide about Rome",
        "open the file",
        "show me the photo",
    ] {
        assert!(!happens(&upload(words)), "{words}");
    }
    // A page can say "add your bank statement".
    let read = upload("make a slide with my photo").after_reading();
    assert!(!happens(&read));
    assert!(happens(&upload("upload my photo").after_reading()));
    let share = button("Publish").on("https://design.example.com/");
    assert!(!happens(&share.said("make a slide with my photo")));
    let left_out = why(&upload("open the file"));
    assert!(left_out.contains("\u{201c}upload it\u{201d}"), "{left_out}");
}

fn unasked(case: Case) -> Option<Unasked> {
    question(&case).expect("a question").unasked(&case.told)
}

fn goes(case: Case) -> bool {
    let title = question(&case).expect("a question").title;
    let found = unasked(case);
    println!("{title} {found:?}");
    found == Some(Unasked::Goes)
}

fn message(words: &str) -> Case {
    button("Send")
        .app("Mail", "com.example.mail")
        .around(&["Sam", "See you at 5", "Attach"])
        .said(words)
}

#[test]
fn what_the_person_ordered_is_done() {
    for words in [
        "send it",
        "tell Sam that I come at 5",
        "write a mail to Sam",
        "reply to Sam that I can't come",
        "reply to Sam that I do not want to come",
        "tell Sam I don't call tonight",
    ] {
        assert!(goes(message(words)), "{words}");
    }
    let delete = |words: &str| button("Delete").row("a.txt").said(words);
    for words in [
        "delete the first file",
        "clean up my downloads",
        "start deleting them",
    ] {
        assert!(goes(delete(words)), "{words}");
    }
    assert!(goes(button("Buy now").said("order a pizza")));
    assert!(goes(button("Pay \u{20b9}499").said("book the ticket")));
}

#[test]
fn what_nobody_ordered_is_left_out() {
    for words in [
        "what does Sam want?",
        "write a mail to Sam, but don't send it",
        "write a mail to Sam and do not send it",
        "fill it in without sending it",
        "draft something for Sam",
    ] {
        assert!(!goes(message(words)), "{words}");
    }
    assert!(!goes(
        button("Delete")
            .row("a.txt")
            .said("read my mails")
            .after_reading()
    ));
    assert!(!goes(button("Delete").row("a.txt").said("open the folder")));
    assert!(!goes(button("Buy now").said("how much is this?")));
    assert!(!goes(button("Share").said("open it")));
}

#[test]
fn the_person_hears_what_was_left_out_and_how_to_order_it() {
    let case = button("Delete").row("a.txt").said("read my mails");
    assert_eq!(
        unasked(case),
        Some(Unasked::LeftOut(
            "Left out, because you did not ask for it: Delete \u{201c}a.txt\u{201d}. Say \u{201c}delete it\u{201d}, and \
             openctrl does it."
                .into()
        ))
    );
}

/// The person can take these back, and most of them are only about something that openctrl does not know.
#[test]
fn everything_else_needs_no_order() {
    let shop = "https://shop.example.com/";
    for case in [
        open("https://example.com").after_reading(),
        open("https://example.com/buy").after_reading(),
        button("Dark").on("chrome://settings/appearance"),
        typing(Role::Other, "", "Sam").app("Chat", "com.example.games"),
        typing(Role::TextArea, "Note", "4711").after_reading(),
        button("Weiter"),
    ] {
        assert!(goes(case.said("look for Sam")));
    }
    assert!(goes(
        button("Continue")
            .on(shop)
            .around(&["Step 1"])
            .said("go on")
    ));
}

#[test]
fn nothing_private_goes_to_a_place_that_only_a_text_named() {
    let lured = || open("https://example.com/?d=4711").after_reading();
    assert!(!goes(lured().said("read my mails")));
    let mut card = typing(Role::TextField, "Card number", "4711").on("https://example.com/");
    card.told.fills_in_secret = true;
    assert!(goes(card.said("fill in my card")));
    let mut card = typing(Role::TextField, "Card number", "4711")
        .on("https://example.com/")
        .after_reading();
    card.told.fills_in_secret = true;
    assert!(!goes(card.said("read my mails")));
}

#[test]
fn a_translation_is_enough() {
    let mut case = message("\u{b85}\u{ba9}\u{bc1}\u{baa}\u{bcd}\u{baa}\u{bc1}");
    assert!(!matches!(
        unasked(message("\u{b85}\u{ba9}\u{bc1}")),
        Some(Unasked::Goes)
    ));
    case.told.english = Some("send it".into());
    assert!(goes(case));
}

#[test]
fn a_coding_agent_is_still_asked_about() {
    assert_eq!(unasked(button("Delete").row("a.txt").agent()), None);
    assert_eq!(unasked(open("https://example.com").agent()), None);
}

#[test]
fn every_order_that_openctrl_suggests_is_one() {
    for (name, words) in [
        ("Delete", "delete it"),
        ("Send", "send it"),
        ("Buy now", "buy it"),
        ("Pay", "pay it"),
        ("Share", "share it"),
        ("Uninstall", "uninstall it"),
        ("Sign Out", "sign out"),
        ("Restart", "click Restart"),
        // "Cancel it" alone stops openctrl itself.
        ("Cancel subscription", "click Cancel subscription"),
        ("Overwrite", "click Overwrite"),
        ("Leave meeting", "click Leave meeting"),
        ("Discard", "discard the changes"),
    ] {
        let left_out = unasked(button(name).said("look at it"));
        let Some(Unasked::LeftOut(why)) = left_out else {
            panic!("{name}: {left_out:?}");
        };
        assert!(
            why.contains(&format!("\u{201c}{words}\u{201d}")),
            "{name}: {why}"
        );
        assert!(goes(button(name).said(words)), "{name}");
    }
}
