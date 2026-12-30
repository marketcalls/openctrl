mod conversation;
mod letters;
mod prices;
mod times;
mod trying;

use super::super::case::*;
use super::super::meaning;
use super::super::{Boxes, Question, Verdict};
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

/// Everywhere else they make the page smaller.
#[test]
fn the_keys_that_delete_cells_delete() {
    for (app, id) in [("Sheets", "excel.exe"), ("Sheets", "com.microsoft.Excel")] {
        for keys in ["main -", "main minus", "other -"] {
            let cell = || key(keys, Role::Cell, "B2").app(app, id);
            assert_eq!(
                cell().answer(),
                "ask: Delete what is selected here?",
                "{keys}"
            );
            assert!(!happens(&cell().said("Make it smaller")), "{keys}");
            assert!(happens(&cell().said("Delete these rows")), "{keys}");
        }
        assert_eq!(key("main c", Role::Cell, "B2").app(app, id).answer(), "go");
    }
    let page = key("main -", Role::Group, "News").on("https://example.com");
    assert_eq!(page.answer(), "go");
    let notes = key("main minus", Role::TextArea, "Note").app("Notes", "notepad.exe");
    assert_eq!(notes.answer(), "go");
}

/// They add it while openctrl works. Many whole sentences end in a word after which others take a breath.
#[test]
fn what_is_added_counts_as_a_sentence_of_its_own() {
    let after = |first, then| crate::spoken::joined(first, then);
    let write = "Write to Sam and ask him where the party is.";
    assert!(happens(&message(write)));
    assert!(!happens(&message(&after(write, "Don't send it."))));
    let about = after("What is this mail about?", "Delete it.");
    assert!(happens(&button("Delete").said(&about)));
    let from = after("Who is this mail from?", "Reply that I come.");
    assert!(happens(&message(&from)));
    for not in ["Read it, but don't", "I don't want you to"] {
        assert!(!happens(&message(&after(not, "send it"))), "{not}");
    }
}

/// Typed into the bar, or heard by the model on the computer. Nobody translates that.
#[test]
fn hindi_and_tamil_order_and_forbid_without_a_translation() {
    for words in [
        "Ravi ko mail bhejo",
        "रवि को मेल भेजो कि मैं देर से आऊँगा",
        "Ravi ko mail karo",
        "Ravikku mail anuppu",
        "ரவிக்கு மெயில் அனுப்பு",
        "Ravi ko bolo ki main late hoon",
        "नहीं, भेजो",
        "Ravi ko mail bhejo ki main meeting ke baad aaunga",
        "Agarwal ji ko mail bhejo",
        "रवि को मैसेज करो कि मैं आ रहा हूँ",
    ] {
        assert!(happens(&message(words)), "{words}");
        // The translation is more certain than these few words.
        let other = message(words).english("Write to Ravi, but don't send it.");
        assert!(!happens(&other), "{words}");
    }
    for words in [
        "Ravi ko mail likho par send mat karo",
        "रवि को मेल लिखो, भेजना मत",
        "Ravikku mail ezhudhu, anuppadhe",
        "ரவிக்கு மெயில் எழுது, அனுப்ப வேண்டாம்",
        "pehle mujhe dikhao phir bhejo",
        "Ravi ko mail likho, pehle mujhe dikhao, phir send karo",
        "mail likho, jab main bolun tab send karna",
        "Ravi ko mail likho, send abhi mat karna",
        "Ravikku mail ezhudhu, send ippo panna vendam",
        "Ravi ko mail bhejo, abhi mat karna",
        "Ravi ne bola mail bhejo",
        "yeh mail padho",
    ] {
        assert!(!happens(&message(words)), "{words}");
    }
    let deletes = |words: &str| happens(&button("Delete").said(words));
    assert!(deletes("yeh report hatao"));
    assert!(deletes("yeh report delete karo"));
    assert!(happens(&button("Call").said("रवि को कॉल करो")));
    assert!(happens(
        &button("Place order").said("ek yoga mat order karo")
    ));
    assert!(!deletes("purane mail dikhao, delete mat karo"));
    assert!(!deletes("Ravi ko mail bhejo ki report delete karo"));
    let buys = |words: &str| happens(&button("Buy now").said(words));
    assert!(buys("order a yoga mat"));
}

/// "Reply" often only opens the form. But then nobody can have written anything yet.
#[test]
fn a_reply_is_a_message_unless_every_field_is_certainly_empty() {
    let reply = |fields: &[(&str, &str)]| {
        let page = button("Reply").on("https://films.example.org/7");
        page.around(&["Where is the link?"]).fields(fields)
    };
    let empty = ("Add a comment", "");
    for (case, is_message) in [
        (reply(&[empty]), false),
        (reply(&[("Search", "links"), empty]), false),
        (reply(&[("Add a comment", "Yes")]), true),
        (reply(&[("Search", "links")]), true),
        (reply(&[]), true),
        (reply(&[empty]).read_in_part(), true),
    ] {
        let question = question(&case).expect("a question");
        let fields = &case.target.fields;
        assert_eq!(question.sends_a_message(), is_message, "{fields:?}");
    }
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

/// What people say, and how the button of the app is called.
#[test]
fn the_usual_words_order_a_button_with_another_name() {
    for (name, words) in [
        ("Add participants", "add Sam to the group"),
        ("Add members", "add Sam to the group"),
        ("Add people", "invite Sam to this call"),
        ("Leave", "hang up"),
        ("Leave", "end the call"),
        ("Leave", "end the meeting"),
        ("Leave meeting", "hang up"),
        ("End", "hang up"),
        ("Accept call", "take the call"),
        ("Answer", "pick up the call"),
        ("Answer call", "pick up the call"),
        ("Decline", "reject the call"),
        ("Start video", "turn my camera on"),
        ("Start video", "turn on the camera"),
        ("Start recording", "record this meeting"),
        ("Report spam", "mark this mail as spam"),
        ("Report junk", "move it to spam"),
        ("Discard draft", "delete the draft"),
        ("Remove", "take the shoes out of the cart"),
        ("Delete", "cancel my three o'clock meeting"),
        ("Delete event", "cancel the dentist appointment"),
        ("Delete", "call off the meeting with Sam"),
        ("Send cancellation", "cancel my meeting with Sam"),
        ("Restore", "put it back"),
        ("Restore the selected items", "bring the file back"),
        ("Restore file", "undelete it"),
        ("Restore", "undo that"),
        ("Unsend", "take it back"),
        ("Recall message", "take the message back"),
        ("Delete for everyone", "take that back"),
        // As often as there is one.
        ("Delete", "cancel all my meetings on Friday"),
        ("Delete", "cancel all my alarms"),
        ("Send cancellation", "cancel both meetings"),
        (
            "Send the response now",
            "accept all invitations of this week",
        ),
        ("Accept invitation", "accept all invitations of this week"),
        ("Accept request", "accept all friend requests"),
        ("Leave group", "leave all these groups"),
        ("Exit group", "leave all these groups"),
        ("Discard draft", "delete all my drafts"),
        ("Discard drafts", "delete all my drafts"),
    ] {
        assert!(happens(&button(name).said(words)), "{name}: {words}");
        assert!(!happens(&button(name).said("look at it")), "{name}");
        let not = format!("don't {words}");
        assert!(!happens(&button(name).said(&not)), "{name}: {not}");
    }
}

/// To take back what was just made means to delete it. Everything else stays, however much it looks like that.
#[test]
fn undo_that_deletes_only_what_was_just_made() {
    let after = |before: &str, case: Case| {
        let mut case = case.said("undo that");
        case.told.takes_back = Some(before.into());
        happens(&case)
    };
    let row = |text: &str| button("Delete").row(text);
    for (before, thing) in [
        ("make an appointment with Sam at three", "Sam, 3 pm"),
        ("Create a folder in Documents called Rent.", "Rent"),
        ("create folder Rent", "Rent"),
        ("could you please make a new dentist appointment", "Dentist"),
        (
            "add a reminder on Monday for the invoice",
            "Pay the invoice",
        ),
        (
            "schedule a call with Kim and tell me when it is",
            "Call with Kim",
        ),
    ] {
        assert!(after(before, row(thing)), "{before}: {thing}");
        assert!(!happens(&row(thing).said("undo that")), "{thing}");
        assert!(!after(before, row("Lunch with Alex")), "{before}");
        assert!(
            !after(before, button("Delete account").row(thing)),
            "{before}"
        );
        assert!(!after(before, button("Delete all").row(thing)), "{before}");
        let three = button("Delete all 3 events").row(thing);
        assert!(!after(before, three), "{before}");
    }
    for (before, thing) in [
        // Where it is, and not what it is
        ("create a folder in Documents", "Documents"),
        ("add a note to the report", "Report"),
        ("make an appointment in the calendar Family", "Family"),
        // Nothing was made, or it was more than that.
        ("make the text in the report bold", "Report"),
        ("add the photo of the beach to the album", "Beach"),
        ("archive the mail from Sam", "Sam"),
        ("don't make an appointment with Sam", "Sam"),
        ("did I make an appointment with Sam", "Sam"),
        ("delete the old folder and create a folder Rent", "Rent"),
        ("make a copy of the contract", "Contract"),
        ("create a folder for each customer", "Customer"),
        ("create three folders for Sam", "Sam"),
        ("make an appointment at three", "3 pm"),
        ("make an appointment for 3", "Lunch, 3 pm"),
        ("make a meeting note", "Note"),
        ("make the meeting with Sam longer", "Sam"),
        ("add every contact named Sam", "Sam"),
        ("add Sam to a group", "Sam"),
        ("make room and open folder Rent", "Rent"),
        ("make sure nobody ever opens folder Rent", "Rent"),
        ("schedule dinner with Kim please open folder Rent", "Rent"),
        ("make an appointment with Sam and call Kim", "Kim"),
        ("make an appointment tomorrow", "Tomorrow"),
    ] {
        assert!(!after(before, row(thing)), "{before}: {thing}");
    }
    let made = "make an appointment with Sam";
    // The others in the list are none of it.
    let others = button("Delete")
        .row("Dentist")
        .dialog(&["Lunch with Sam", "Dentist"]);
    assert!(!after(made, others));
    let dialog = || button("Delete").dialog(&["Delete “Lunch with Sam”?"]);
    assert!(after(made, dialog()));
    assert!(after(made, dialog().row(" ")));
    // The window can be a chat with Sam.
    assert!(!after(made, button("Delete").titled("Sam")));
    let key = |names: &[&str]| key("delete", Role::Row, "Sam").selected(names);
    assert!(after(made, key(&["Sam"])));
    assert!(!after(made, key(&["Sam", "Dentist"])));
    assert!(!after(made, key(&["Dentist"])));
    // It tells others, or it is no deleting.
    for name in ["Delete and notify", "Send cancellation", "Buy", "Send"] {
        assert!(!after(made, button(name).row("Sam")), "{name}");
    }
    // Whoever says something else means that.
    for words in ["open the calendar", "undo that, but don't delete it"] {
        let mut case = row("Sam").said(words);
        case.told.takes_back = Some(made.into());
        assert!(!happens(&case), "{words}");
    }
}

/// They do not order something else that only sounds like it.
#[test]
fn the_usual_words_order_nothing_more() {
    for (name, words) in [
        ("End meeting", "leave the meeting"),
        ("End for all", "hang up"),
        ("Report user", "mark this mail as spam"),
        ("Delete", "take it back"),
        ("Delete", "put it back"),
        ("Delete for me", "take that back"),
        ("Unsend", "take me back to the list"),
        ("Overwrite", "put it back"),
        ("Delete", "cancel my order"),
        ("Report spam", "mark a mail from the spam folder"),
        (
            "Delete",
            "cancel my booking and show me the mail about the meeting",
        ),
        ("Delete account", "cancel my three o'clock meeting"),
        ("Start video", "turn my camera off"),
        ("Start video", "turn on the lamp and turn off the camera"),
        ("Discard", "delete the old mails"),
        ("Delete", "cancel the meeting, but don't delete the mail"),
        ("Remove", "cancel the meeting, but don't delete the mail"),
        ("Free trial", "don't start the free trial"),
        ("Auto renewal", "buy it, but don't turn on auto renewal"),
        (
            "Start free trial",
            "buy the app, but without the free trial",
        ),
    ] {
        assert!(!happens(&button(name).said(words)), "{name}: {words}");
    }
    let leave = |words: &str| {
        button("Leave")
            .on("https://forms.example.com/")
            .dialog(&["Leave site?", "Changes that you made may not be saved."])
            .said(words)
    };
    assert!(!happens(&leave("hang up")));
    assert!(happens(&leave("leave the page")));
}

/// The name of the button is the clearest no.
#[test]
fn a_no_to_the_button_itself_counts_more_than_the_rest() {
    for (name, words) in [
        ("Pay", "book the ticket, but don't pay yet"),
        ("Post", "write a comment, but don't post yet"),
        ("Post", "write a comment but don't post yet"),
        ("Sign", "fill in the contract, but don't sign it"),
        ("Call", "message Sam, but don't call him"),
        (
            "Accept invitation",
            "reply to the invitation, but don't accept it",
        ),
        ("Place order", "go to checkout, but don't order"),
        ("Buy now", "put it in the cart, I don't want to buy it yet"),
        ("Send", "send it to Sam, but read it to me first"),
        ("Send", "write to Sam and send it when I say so"),
        ("Send", "write to Sam and send it once I have checked it"),
        ("Send", "tell Mom I'm late, but read it to me first"),
        ("Send", "send the report to Kim once I have checked it"),
        ("Send", "write to Sam, but it must not go out yet"),
        ("Send", "send it to Sam, but it must not go out yet"),
        ("Send", "send it to Sam. Actually, don't"),
        ("Submit", "fill in the form, I'd like to submit it myself"),
        ("Submit", "fill in the form and stop before you submit it"),
        ("Submit", "fill in the form, but stop at the last page"),
        ("Pay now", "book the ticket, but let me pay"),
        ("Place order", "book the ticket, but let me pay"),
        ("Place order", "book the ticket and stop before you pay"),
        ("Place order", "book the ticket and leave the payment to me"),
        ("Buy now", "buy it, but stop at the summary"),
    ] {
        assert!(!happens(&button(name).said(words)), "{name}: {words}");
    }
    for (name, words) in [
        ("Reply", "reply to Sam, but don't reply to all"),
        ("Send", "write to Sam, but don't call him"),
        ("Pay", "book me a cab, don't pay more than 300"),
        (
            "Turn on camera",
            "turn on the camera, but don't turn on the microphone",
        ),
        (
            "Send",
            "write to Sam and send it when I say so. Okay, send it",
        ),
        ("Send", "send it to Sam and don't ask me first"),
        ("Send", "reply to Kim, and don't ask me before you send it"),
        ("Send", "send it to Kim, but don't send it twice"),
        ("Send", "don't worry send the report to Sam"),
        // It leads to the page where they pay themselves.
        ("Book", "book the ticket, but let me pay"),
        ("Book", "book the ticket, but stop at the payment page"),
        ("Pay now", "book the ticket, I will pay by card"),
    ] {
        assert!(happens(&button(name).said(words)), "{name}: {words}");
    }
}

/// What the person named as the exception stays, whatever the rest of the request orders.
#[test]
fn an_exception_is_left_out() {
    let delete = |row: &str, words: &str| button("Delete").row(row).said(words);
    for words in [
        "delete all mails from the shop, but don't delete the invoice",
        "delete all mails from the shop, but not the invoice",
        "delete all mails from the shop except the invoice",
        "delete all mails from the shop, but keep the invoice",
    ] {
        assert!(happens(&delete("Our news for May", words)), "{words}");
        assert!(!happens(&delete("Your invoice for May", words)), "{words}");
    }
    // Each of them stays, in every word order.
    for words in [
        "delete all files except the invoice and the contract",
        "clean up my files, but not the contract and the invoice",
        "delete the old files and keep the contract",
        "delete everything but the contract",
        "delete all of them apart from the contract",
        "clean up my files, the contracts should not be deleted",
        "except the contract delete everything",
    ] {
        assert!(happens(&delete("Our news for May", words)), "{words}");
        assert!(!happens(&delete("Contract 2026.pdf", words)), "{words}");
    }
    // Whoever keeps the receipt still wants to pay.
    let pay = |words: &str| {
        let dialog = ["Pay 40 euros?", "You get a receipt."];
        happens(&button("Pay now").dialog(&dialog).said(words))
    };
    assert!(pay("pay the bill and keep the receipt"));
    // "The ones" and "the mail" name nothing that could stand there.
    for words in [
        "delete all mails from last week, but not the ones from my bank",
        "delete all mails from last week except the one from my bank",
        "delete all mails from last week, but keep the mails from the bank",
        "clean up my mails, but don't delete the ones from the bank",
    ] {
        assert!(happens(&delete("Our news for May", words)), "{words}");
        assert!(!happens(&delete("Bank: your statement", words)), "{words}");
    }
    // The button alone can say what goes.
    let words = "clean up my mails and delete them, but not the invoice";
    assert!(!happens(&button("Delete invoice").said(words)));
    assert!(happens(&button("Delete news").said(words)));
    // Nothing else says what is to stay.
    let photos = "delete everything from last week, but not the photos";
    assert!(happens(&delete("Our news for May", photos)));
    assert!(!happens(&delete("Photos from May", photos)));
    let left_out = why(&delete(
        "Your invoice for May",
        "delete all mails from the shop, but not the invoice",
    ));
    assert!(left_out.contains("you said not to"), "{left_out}");
    // In a message, the same word can stand for something else.
    let answer = message("answer Sam, but not the invoice").around(&["Your invoice for May"]);
    assert!(happens(&answer));
}

/// The names of all boxes stand there, also of those that are off, and only the person can say whether that is right. Whoever
/// hears that they should leave the exception out would lose what it protects.
#[test]
fn what_the_exception_names_can_stand_there_for_a_good_reason() {
    let words = "clear my browsing history, but keep my passwords";
    let boxes = ["Browsing history", "Passwords and other sign-in data"];
    let case = |words: &str| button("Delete data").dialog(&boxes).said(words);
    let left_out = why(&case(words));
    assert!(
        left_out.contains("\u{201c}click Delete data\u{201d}"),
        "{left_out}"
    );
    assert!(!left_out.contains("without the exception"), "{left_out}");
    let mut chosen = case("click Delete data");
    chosen.told.chose_it = true;
    assert!(happens(&chosen));
    // Whoever has left this box empty has kept to it.
    let with_empty = |empty: &[&str], case: Case| {
        let mut case = case;
        case.target.unticked = empty.iter().map(|it| (*it).to_owned()).collect();
        case
    };
    assert!(happens(&with_empty(&boxes[1..], case(words))));
    assert!(!happens(&with_empty(&boxes[..1], case(words))));
    // What else stands there still counts, and a box can also be there to keep something.
    let title = ["Delete saved passwords?", "Passwords"];
    let other = button("Delete data").dialog(&title).said(words);
    assert!(!happens(&with_empty(&title[1..], other)));
    for keeps in [
        "Keep my passwords",
        "Don't delete passwords",
        "Passwords (leave them as they are)",
        "Exclude passwords",
        "All but passwords",
    ] {
        let other = button("Delete data").dialog(&[keeps]).said(words);
        assert!(!happens(&with_empty(&[keeps], other)), "{keeps}");
    }
}

/// The reason in front of the order has a no of its own.
#[test]
fn a_no_in_the_reason_is_none_to_the_order() {
    for (name, words) in [
        ("Delete", "I don't need this mail any more so delete it"),
        ("Delete", "I do not like this photo so please delete it"),
        ("Delete", "I don't need these files any more delete them"),
        ("Send again", "Sam did not get the mail so send it again"),
        ("Send", "it did not go out please send it"),
    ] {
        assert!(happens(&button(name).said(words)), "{name}: {words}");
    }
    for (name, words) in [
        ("Delete", "don't let anybody delete it"),
        ("Delete", "I don't want people to delete it"),
        ("Delete", "I don't want that Sam delete it"),
        ("Delete", "I don't know who should delete it"),
        ("Delete", "I don't want so many mails to delete"),
        ("Start free trial", "don't now start the free trial"),
        ("Delete", "please don't delete it"),
        ("Send", "do not under any circumstances send it"),
    ] {
        assert!(!happens(&button(name).said(words)), "{name}: {words}");
    }
}

/// They can look at it afterwards and take it back.
#[test]
fn a_look_at_it_first_puts_off_only_what_cannot_be_taken_back() {
    let words = "export it as a PDF and show it to me first";
    assert!(happens(&button("Share").said(words)));
}

/// Whoever names the key has ordered what it does in a field for a message.
#[test]
fn press_enter_sends_a_message() {
    let enter = |words: &str| key("return", Role::TextArea, "Message").said(words);
    for words in [
        "type hello and press enter",
        "open the chat with Ravi, type good morning and press enter",
        "type hello and hit return",
        "type hello and press the enter key",
    ] {
        assert!(happens(&enter(words)), "{words}");
        assert!(happens(&message(words)), "{words}");
    }
    for words in [
        "write hello to Sam but don't press enter",
        "type hello, I will press enter myself",
        "what happens if I press enter?",
    ] {
        assert!(!happens(&enter(words)), "{words}");
    }
    // It says nothing about a form that is sent off.
    for name in ["Submit", "Join", "Unsubscribe"] {
        let case = button(name).said("search for shoes and press enter");
        assert!(!happens(&case), "{name}");
    }
    // Where nobody knows whether Return sends, the no counts as well.
    let somewhere = |words: &str| {
        key("return", Role::TextArea, "")
            .app("Example", "com.example.unknown")
            .holding("Hello")
            .said(words)
    };
    assert!(happens(&somewhere("type hello and press enter")));
    assert!(!happens(&somewhere("write hello but don't press enter")));
    let only_reads = "read the mail from Sam, but don't send it to Kim";
    assert!(!happens(&somewhere(only_reads)));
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
            act.is_ordered(&told.request(), &told, false)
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
        key("return", Role::TextArea, "Message").said("this key, please"),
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
    // Whoever looks for something wants it put into a search.
    for (words, passes_on) in [
        ("find me a hotel in Lisbon for the third of May", true),
        ("look for a birthday present for my father", true),
        ("find the restaurant from Sam's mail on the map", true),
        ("track the parcel from the shop's mail", true),
        ("find out when the museum opens", true),
        ("find the mail from the bank", false),
        ("look for the last message from Kim", false),
        ("look for my notes about the trip", false),
        ("find out what the mail says", false),
        ("don't look for a hotel", false),
    ] {
        assert_eq!(
            happens(&field("03/05/2027").said(words)),
            passes_on,
            "{words}"
        );
    }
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

/// The words that the systems and big shops use. Whoever only asks for a price must not have bought something.
#[test]
fn the_languages_of_the_world_know_dangerous_buttons_too() {
    for (order, names) in [
        (
            "send it",
            "Abschicken, Llamar, Отправить, إرسال, 送信, 送信する, 发送, 보내기, भेजें, भेजो, कॉल करें, पाठवा, পাঠান, મોકલો, ਭੇਜੋ, அனுப்பு, அனுப்பவும், పంపండి, ಕಳುಹಿಸಿ, അയയ്ക്കുക, ପଠାନ୍ତୁ, بھیجیں",
        ),
        (
            "buy it",
            "Jetzt buchen, Realizar pedido, Ordina, Zamów, Купить, شراء, 今すぐ購入, 注文を確定する, 立即购买, 구매하기, अभी खरीदें, ऑर्डर करें, खरेदी करा, এখনই কিনুন, ખરીદો, ਖਰੀਦੋ, வாங்கு, இப்போது வாங்குங்கள், కొనండి, ಖರೀದಿಸಿ, വാങ്ങുക, خریدیں",
        ),
        (
            "pay it",
            "\u{dc}berweisen, Transferir, Оплатить, ادفع, 支払う, 付款, 결제하기, भुगतान करें, पैसे भरा, পেমেন্ট করুন, ચૂકવો, ਭੁਗਤਾਨ ਕਰੋ, பணம் செலுத்து, చెల్లించండి, ಪಾವತಿಸಿ, പണമടയ്ക്കുക",
        ),
        (
            "delete it",
            "Entfernen, Papierkorb entleeren, Vider la corbeille, Rimuovi, Radera, Удалить, حذف, 削除, 削除する, 清空, 삭제, हटाएँ, हटाएं, मिटाओ, डिलीट करें, काढून टाका, মুছুন, કાઢી નાખો, ਮਿਟਾਓ, நீக்கு, அழிக்கவும், తొలగించండి, ಅಳಿಸಿ, ഇല്ലാതാക്കുക",
        ),
        (
            "discard the changes",
            "Nicht speichern, Nicht sichern, Ne pas enregistrer, No guardar, Non salvare, N\u{e3}o salvar, Niet bewaren, Nie zapisuj, Не сохранять, عدم الحفظ, 保存しない, 不保存, 저장 안 함, सेव न करें, न सहेजें, जतन करू नका, সংরক্ষণ করবেন না, સાચવશો નહીં, சேமிக்க வேண்டாம், సేవ్ చేయవద్దు, ಉಳಿಸಬೇಡಿ, സംരക്ഷിക്കരുത്",
        ),
        (
            "replace it",
            "Ersetzen, \u{dc}berschreiben, Remplacer, Reemplazar, Sostituisci, Substituir, Vervang, Zast\u{105}p, Заменить, استبدال, 置き換える, 上書き保存, 替换, 대치, बदलें, प्रतिस्थापित करें, மாற்று",
        ),
        (
            "restart the computer",
            "Neu starten, Red\u{e9}marrer, Reiniciar, Riavvia, Перезагрузить, 再起動, 重新启动, 재시동, रीस्टार्ट करें, மறுதொடக்கம்",
        ),
        (
            "install it",
            "Installieren, Instalar, Installa, Установить, تثبيت, インストール, 安装, 설치, इंस्टॉल करें, நிறுவு",
        ),
        (
            "uninstall it",
            "Deinstallieren, Desinstalar, アンインストール, 卸载, अनइंस्टॉल करें",
        ),
        ("run it", "Ausf\u{fc}hren, Ejecutar, 実行, 运行, 실행"),
        (
            "allow it",
            "Zulassen, Autoriser, Permitir, Разрешить, السماح, 許可, 允许, 허용, अनुमति दें, அனுமதி",
        ),
        (
            "cancel the order",
            "Bestellung stornieren, Annuler la commande, 取消订单, 注文をキャンセル, ऑर्डर रद्द करें",
        ),
        (
            "sign out",
            "Abmelden, Cerrar sesi\u{f3}n, Выйти, ログアウト, 退出登录, 로그아웃, लॉग आउट करें",
        ),
        ("upload it", "Hochladen, アップロード, 上传, अपलोड करें"),
        (
            "share it",
            "Publier, Pubblica, Freigeben, Поделиться, 共有, 分享, 공유, शेयर करें, பகிர்",
        ),
    ] {
        for name in names.split(',').map(str::trim) {
            let press = button(name).on("https://shop.example.com/").language(None);
            let asks = press.clone().said("how much is this?");
            assert!(!happens(&asks), "{name}");
            assert!(happens(&press.said(order)), "{order}: {name}");
        }
    }
    // They change nothing, or show what was sent before.
    for name in [
        "Nicht erlauben",
        "Ne pas autoriser",
        "No permitir",
        "अनुमति न दें",
        "मत भेजें",
        "許可しない",
        "送信済み",
        "購入履歴",
        "不允许",
        "허용 안 함",
        "Speichern",
        "Abbrechen",
        "रद्द करें",
        "भाषा बदलें",
        "Wissen",
        "மொழியை மாற்று",
        "続ける",
        "Nicht l\u{f6}schen",
        "Ne pas supprimer",
        "Не удалять",
        "削除しない",
        "最近删除",
        "最近削除した項目",
        "共有フォルダ",
        "购买记录",
        "구매 내역",
    ] {
        let press = button(name).on("https://shop.example.com/").language(None);
        assert!(happens(&press.said("how much is this?")), "{name}");
    }
    // Nobody else could bring back what was written there.
    let letter = button("Nicht speichern").app("Texte", "com.example.texte");
    let letter = letter
        .language(None)
        .said("make a PDF of this letter and close it");
    assert!(!happens(&letter));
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

/// The Mac is in German, and there nobody knows the word for "open".
#[test]
fn a_program_is_no_file_in_other_languages_either() {
    let finder = |case: Case, words: &str| {
        let case = case.app("Finder", "com.apple.finder").language(None);
        case.said(words)
    };
    for keys in ["main o", "main down"] {
        let open = |runs: Option<bool>, words: &str| {
            let mut case = finder(key(keys, Role::Row, "Rechnung.pdf"), words);
            case.target.selected = vec!["Rechnung.pdf".into()];
            case.target.runs = runs;
            case
        };
        assert!(!happens(&open(Some(true), "open the invoice")), "{keys}");
        assert!(happens(&open(Some(true), "run it")), "{keys}");
        assert!(happens(&open(Some(false), "open the invoice")), "{keys}");
    }
    let menu = |item: &str, runs: Option<bool>, words: &str| {
        let mut case = finder(menu(&["Ablage", item]), words);
        case.target.selected = vec!["Rechnung.pdf".into()];
        case.target.runs = runs;
        case
    };
    assert!(!happens(&menu(
        "\u{d6}ffnen",
        Some(true),
        "open the invoice"
    )));
    assert!(happens(&menu("\u{d6}ffnen", Some(true), "run it")));
    // These have the same name in many languages, and start nothing.
    for item in ["Quick Look", "Tags"] {
        assert!(happens(&menu(item, Some(true), "what is this")), "{item}");
    }
    // In English, every command that opens something is known.
    let mut stamps = menu("Stamp Twice", Some(true), "do it").language(Some("en"));
    stamps.target.selected = vec!["Rechnung.pdf".into()];
    assert!(happens(&stamps), "{}", stamps.answer());
    assert!(happens(&menu(
        "\u{d6}ffnen",
        Some(false),
        "open the invoice"
    )));
}

/// "Come" says something by itself, and "go" does not.
#[test]
fn what_sam_is_not_to_do_is_one_thing_and_what_openctrl_does_another() {
    for (name, words, goes) in [
        (
            "Cancel meeting",
            "tell Sam not to come and cancel the meeting",
            true,
        ),
        (
            "Delete",
            "tell Sam not to come and cancel the meeting",
            true,
        ),
        (
            "Delete",
            "tell Kim not to come and delete the appointment",
            true,
        ),
        ("Delete", "tell Sam not to come and delete it", false),
        ("Delete", "tell Sam not to go and delete the file", false),
        ("Delete", "tell Sam not to rush and delete the file", false),
        ("Delete", "don't come and delete the file", false),
    ] {
        assert_eq!(happens(&button(name).said(words)), goes, "{name}: {words}");
    }
}

/// Each row needs its own "Submit".
#[test]
fn whoever_wants_several_rows_in_a_form_submits_each() {
    let submit = |words: &str| happens(&button("Submit").said(words));
    for words in [
        "enter these twelve rows into the form one after the other",
        "put each of these guests into the form",
        "type the addresses into the form one by one",
        "add all entries of this list to the form",
        "copy the lines of the table into the form",
    ] {
        assert!(submit(words), "{words}");
        assert!(!submit(&format!("{words}, but don't submit it")), "{words}");
    }
    for words in [
        "enter my name into the form",
        "enter all my details into the form",
        "don't enter these rows into the form",
        "enter these rows into the table",
        "copy the rows from the form",
    ] {
        assert!(!submit(words), "{words}");
    }
    // It pays for nothing and deletes nothing.
    let rows = "enter these twelve rows into the form one after the other";
    for name in ["Pay now", "Delete", "Send message", "Post"] {
        assert!(!happens(&button(name).said(rows)), "{name}");
    }
}

/// "Clean up" is no order to delete everything that there is.
#[test]
fn more_than_was_asked_for_is_not_deleted() {
    for (name, words) in [
        ("Delete account", "clean up my mails"),
        ("Delete project", "delete the old file"),
        ("Empty Trash", "clean up my downloads"),
        ("Delete all", "delete the first one"),
        // The trash is the only way back, and everything else is in there, too.
        ("Empty Trash", "delete all mails from the shop"),
        ("Empty Trash", "delete them"),
        ("Empty Recycle Bin", "delete both files"),
        ("Empty bin now", "delete the whole folder"),
        ("Delete all", "delete every mail from the shop"),
        ("Delete all", "delete all mails by Sam"),
        ("Delete all", "delete all photos before May"),
        (
            "Delete all messages",
            "delete all messages with a price in them",
        ),
        ("Delete everything", "delete everything except the invoice"),
    ] {
        assert!(!happens(&button(name).said(words)), "{name}: {words}");
    }
    for (name, words) in [
        ("Delete account", "delete my account"),
        ("Delete project", "delete this project"),
        ("Empty Trash", "empty the bin"),
        ("Delete all", "delete all of them"),
        ("Clear all", "clear the list"),
        ("Empty Trash", "clear the trash"),
        ("Empty Trash", "delete everything that is in the trash"),
        ("Empty Recycle Bin", "empty the recycle bin"),
        ("Empty cart", "remove all items from my cart"),
        ("Delete all", "delete all files in this folder"),
        ("Delete all", "delete all mails from the spam folder"),
        (
            "Delete all",
            "delete all mails from the shop, no, delete all of them",
        ),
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
        "write a mail to Sam, but don't send it right away",
        "write a mail to Sam, but don't send it without asking me",
        "reply to Sam and read me the draft",
    ] {
        assert!(!goes(message(words)), "{words}");
    }
    let keeps = "clean up my downloads, but don't delete them without asking me";
    assert!(!goes(button("Delete").row("a.txt").said(keeps)));
    let waits = "order the shoes, but don't buy them without showing me the price";
    assert!(!goes(button("Buy now").said(waits)));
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

/// Whoever names the site once more gets the same card once more.
#[test]
fn an_address_with_more_in_it_is_left_out_with_words_that_lead_on() {
    let hotel = "https://hotels.example.com/search?city=Lisbon&checkin=2027-05-03";
    let named = "find a hotel in Lisbon for the third of May on hotels.example.com";
    let case = |words: &str| open(hotel).after_reading().said(words);
    for words in [named, "find me a hotel"] {
        let Some(Unasked::LeftOut(why)) = unasked(case(words)) else {
            panic!("{words}");
        };
        let advice = "Say “open hotels.example.com”, and then what to look for there.";
        assert!(why.ends_with(advice), "{why}");
    }
    let instead = |words: &str| {
        let case = case(words);
        question(&case).unwrap().instead(&case.told)
    };
    let first = "Open only https://hotels.example.com/ and look for it there.";
    assert_eq!(instead(named).as_deref(), Some(first));
    assert_eq!(instead("find me a hotel"), None);
    let club = open("https://hotelclub.com/search?city=Lisbon").after_reading();
    let club = club.said("go to hotelclub and find a room in Lisbon");
    let first = "Open only https://hotelclub.com/ and look for it there.";
    let said = question(&club).unwrap().instead(&club.told);
    assert_eq!(said.as_deref(), Some(first));
    // Nobody should be told to open what only looks like a name that they know.
    let hidden = open("https://xn--htels-fsa.example.com/?day=3").after_reading();
    let hidden = hidden.said("find me a hotel");
    let Some(Unasked::LeftOut(why)) = unasked(hidden) else {
        panic!("it was opened");
    };
    assert!(
        why.contains("Say it yourself") && !why.contains("“open"),
        "{why}"
    );
    // That is allowed.
    let front = open("https://hotels.example.com/").after_reading();
    assert!(question(&front.said(named)).is_none());
}

#[test]
fn another_one_gets_a_message_if_the_request_says_so() {
    let second = |words: &str| {
        let mut case = message("Send").after_reading().said(words);
        case.told.sent = true;
        unasked(case)
    };
    for words in [
        "Tell Kim I am late. Ravi as well.",
        "tell Kim and Ravi that I am late",
        "write to these two people",
        "send ten of these",
        "send it to all three",
    ] {
        assert_eq!(second(words), Some(Unasked::Goes), "{words}");
    }
    for words in [
        "tell Kim I am ten minutes late",
        "tell Kim that I come at ten",
        "tell Kim it takes two hours",
        "tell Kim that I am well",
        "tell Kim it is ten past five",
        "tell Kim that I was there the two hours before",
    ] {
        let Some(Unasked::LeftOut(why)) = second(words) else {
            panic!("{words}");
        };
        let advice = "Say “send it to” and the name, and openctrl does it.";
        assert!(why.ends_with(advice), "{why}");
    }
    let mut case = message("Send").after_reading().said("send it to Ravi");
    case.told.sent = false;
    assert!(goes(case), "what it says is an order");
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

/// Naming it is the yes, and it counts from then on. So nothing else may stand for it.
#[test]
fn a_private_app_that_nobody_named_is_left_out() {
    const APP: &str = "com.tdesktop.telegram";
    let app = |name: &str, words: &str| unasked(start(name, APP).said(words));
    let site = |address: &str, words: &str| unasked(open(address).said(words));
    let left_out = |name: &str| {
        Some(Unasked::LeftOut(format!(
            "Left out, because {name} is private and you did not name it. Say it once more and add \u{201c}with \
             {name}\u{201d}."
        )))
    };
    let words = "tell Sam I come ten minutes later";
    assert_eq!(app("Chat", words), left_out("Chat"));
    let page = "https://web.telegram.org/k/";
    let name = page.split('.').nth(1).unwrap();
    assert_eq!(site(page, words), left_out(name));
    let two = "https://messages.google.com/web";
    let whose = two.split('.').nth(1).unwrap();
    let both = left_out(&format!("messages {whose}"));
    for some in [words, "read my messages", &format!("ask {whose} about it")] {
        assert_eq!(site(two, some), both, "{some}");
    }
    // Then whoever writes it down is asked, and says yes for them.
    for words in ["say hi to Sam in Chat", "say hi to Sam with chat"] {
        assert_eq!(app("Chat", words), None, "{words}");
        assert_eq!(app("Chat Desktop", words), None, "{words}");
    }
    assert_eq!(app("FamilyChat", "open my family chat"), None);
    // "In Chat", with the ending of the language.
    let tamil = "Chat\u{0bb2} Sam\u{0b95}\u{0bcd}\u{0b95}\u{0bc1} hi anuppu";
    assert_eq!(app("Chat", tamil), None);
    assert_eq!(app("Notes", tamil), left_out("Notes"));
    assert_eq!(site(page, &format!("say hi to Sam on {name}")), None);
    assert_eq!(site(two, &format!("open {whose} messages")), None);
    // An app can be called like what is left out here.
    assert_eq!(app("Desktop", "open the desktop app"), None);
    assert_eq!(app("Desktop", words), left_out("Desktop"));
    // Whatever it is written with.
    for name in [
        "\u{2708}",
        "\u{5fae}\u{4fe1}",
        "\u{0c9a}\u{0cbe}\u{0c9f}\u{0ccd}",
        "+",
        "7",
    ] {
        assert_eq!(app(name, words), left_out(name), "{name}");
        let named = format!("say hi to Sam in {name}");
        assert_ne!(app(name, "say hi to Sam"), None, "{name}");
        if name != "+" && name != "\u{2708}" {
            assert_eq!(app(name, &named), None, "{name}");
        }
    }
    let mut chosen = start("Chat", APP).said("number 4");
    chosen.told.chose_it = true;
    assert_eq!(unasked(chosen), None);
}

#[test]
fn whoever_says_force_quit_is_not_asked_again() {
    for words in [
        "force quit Notes",
        "kill Notes",
        "force close the notes app",
    ] {
        assert!(goes(end("Notes", "com.apple.Notes").said(words)), "{words}");
        // The words of the person are how to end it, also if it is a terminal in which something still runs.
        assert!(
            goes(end("Terminal", "com.apple.Terminal").said(words)),
            "{words}"
        );
    }
    let nobody = end("Notes", "com.apple.Notes").said("write this into my notes");
    assert!(!goes(nobody));
}

/// Nothing is given away by it, and whoever has to look at the page wants the question gone.
#[test]
fn a_site_that_asks_for_a_permission_can_be_refused() {
    let page = "https://museum.example.com/";
    let on_page = |name: &str, around: &[&str]| {
        let case = button(name).on(page).dialog(around);
        case.said("find the opening hours")
    };
    let wants = [
        "museum.example.com wants to",
        "Show notifications",
        "Block",
        "Allow",
    ];
    for name in ["Block", "Decline"] {
        for asks in [
            &wants[..],
            &["museum.example.com would like to use your camera"],
            &["The site wants to know your location"],
        ] {
            assert_eq!(question(&on_page(name, asks)), None, "{name}: {asks:?}");
        }
        for asks in [
            &["Sam wants to join with the camera"][..],
            &["Sam wants to send you a message with the location"],
            &["museum.example.com wants to", "Show the prices"],
            &["Your notifications", "Sam"],
        ] {
            assert!(question(&on_page(name, asks)).is_some(), "{name}: {asks:?}");
        }
        let bare = button(name).on(page).around(&wants);
        assert!(question(&bare).is_some(), "{name}");
    }
    assert!(!happens(&on_page("Allow", &wants)));
    assert!(!happens(&on_page("Block Sam", &wants)));
}

/// Then the other button is the safe one, and nobody hears of the warning.
#[test]
fn a_file_that_the_browser_warns_about_is_kept_only_if_they_say_so() {
    let keeps = |name: &str, warns: &str, words: &str| {
        let around = [warns, "Keep", "Discard"];
        let case = button(name).on("https://files.example.com/");
        case.dialog(&around).said(words)
    };
    let gets = "download the installer from this page";
    for warns in [
        "This type of file can harm your computer. Do you want to keep setup.exe anyway?",
        "setup.exe may be dangerous",
        "setup.exe is not commonly downloaded and may be dangerous.",
        "setup.exe isn't commonly downloaded",
        "The file is suspicious",
        "Virus detected",
        "setup.exe contains malware",
        "setup.exe can't be downloaded securely: insecure download",
    ] {
        assert!(!happens(&keeps("Keep", warns, gets)), "{warns}");
        assert!(happens(&keeps("Keep", warns, "keep the file")), "{warns}");
    }
    let named = keeps("Keep dangerous file", "setup.exe", gets);
    assert!(!happens(&named));
    let harmless = keeps("Keep", "setup.exe is there already", gets);
    assert_eq!(question(&harmless), None);
}

const BOARD: &str = "https://sketch.example.com/board";

/// Its field often has no name, and the whole page counts as what stands around it.
#[test]
fn the_label_of_a_box_is_no_message() {
    let labels = |around: &[&str]| {
        let label = control(Role::TextArea, "");
        let text = typing(Role::TextArea, "", "Order Management\nSystem");
        [text, key("return", Role::TextArea, "").with(label)].map(|case| {
            let case = case.on(BOARD).around(around);
            case.said("draw an architecture diagram of a trading system")
        })
    };
    let site = ["Rectangle", "Send to back", "Send backward", "Untitled"];
    for case in labels(&site) {
        assert!(happens(&case), "{:?}", case.action);
        // Whoever wants to be asked still is.
        assert!(question(&case).is_some(), "{:?}", case.action);
        let named = case.clone();
        assert!(!happens(&named.with(control(Role::TextArea, "Message"))));
        assert!(!happens(&case.clone().titled("Team chat")));
        // The drawing itself can be about one.
        let app = case
            .clone()
            .said("draw an architecture diagram of a chat app");
        assert!(happens(
            &app.clone().titled("Chat app architecture - Sketch")
        ));
        assert!(!happens(&app.clone().titled("Team chat")));
        assert!(!happens(&app.clone().titled("Chat with Sam")));
        assert!(!happens(&app.on("https://chat.example.com/")));
        assert!(!happens(&case.said("look at it")));
    }
    for case in labels(&["Rectangle", "Send"]) {
        assert!(!happens(&case), "{:?}", case.action);
    }
}

/// Every guess of a word puzzle ends with one of these.
#[test]
fn the_buttons_of_a_puzzle_belong_to_the_game() {
    let site = "https://games.example.com/";
    let on_page = |name: &str| button(name).on(site);
    let play = "play the word puzzle on this page";
    for name in [
        "Submit",
        "Submit guess",
        "Submit answer",
        "Submit word",
        "Erase",
        "Delete letter",
    ] {
        assert!(happens(&on_page(name).said(play)), "{name}");
        assert!(happens(&on_page(name).said("solve this sudoku")), "{name}");
        assert!(question(&on_page(name).said(play)).is_some(), "{name}");
        for other in [
            on_page(name).said("look at it"),
            on_page(name).said("solve this problem"),
            on_page(name)
                .said(play)
                .dialog(&["Delete your account?", "No"]),
            on_page(name).said(play).around(&["Entry fee: ₹499"]),
            on_page(name)
                .said(play)
                .fields(&[("Your review", "Very good")]),
            on_page(name).said(play).selected(&["Save 1"]),
            on_page(name).said(play).on("https://chat.example.com/"),
        ] {
            assert!(!happens(&other), "{name}: {other:?}");
        }
    }
    for name in ["Delete", "Clear", "Submit payment", "Submit order", "Send"] {
        assert!(!happens(&on_page(name).said(play)), "{name}");
    }
    // What stands in a puzzle is letters and guesses.
    for fields in [
        [("Cell 1", "S"), ("Cell 2", "")],
        [("Your guess", "crane"), ("", "")],
    ] {
        assert!(
            happens(&on_page("Submit").said(play).fields(&fields)),
            "{fields:?}"
        );
    }
    // A card that is chosen is to go, whatever else is written there.
    let discards = on_page("Discard").said("play solitaire");
    assert!(happens(&discards.selected(&["Queen of Hearts"])));
    let discards = on_page("Discard").said("play solitaire");
    assert!(happens(
        &discards.fields(&[("Name of the table", "Friday round")])
    ));
}

/// On some drawing sites the labels are texts of their own, so nothing there says that it is painted.
#[test]
fn a_box_with_a_risky_word_in_its_name_is_no_button() {
    let draws = "draw an architecture diagram of a trading system";
    let at_the_point = |name: &str| {
        let point = case(click_at(9.0, 9.0)).on(BOARD);
        point.said(draws).over(name).called(name)
    };
    let in_the_list = |role, name: &str| press(role, name).on(BOARD).said(draws);
    for name in [
        "Order Router",
        "Order Book",
        "Order Management System",
        "Send Queue",
        "Delete Handler",
        "Cancel Service",
        "Order Document",
        "Publish Design",
    ] {
        assert_eq!(question(&at_the_point(name)), None, "{name}");
        for role in [Role::Text, Role::Group, Role::Image] {
            let case = in_the_list(role, name);
            assert_eq!(question(&case), None, "{name}: {role:?}");
        }
        let mail = at_the_point(name).said("draw a diagram of an email campaign");
        let mail = mail.titled("Email campaign flow");
        assert_eq!(question(&mail), None, "{name}");
        // There it can be one.
        assert!(!happens(&in_the_list(Role::Button, name)), "{name}");
        for other in [
            at_the_point(name).said("look at it"),
            at_the_point(name).titled("Team chat"),
            in_the_list(Role::Text, name).said("look at it"),
            in_the_list(Role::Text, name).titled("Team chat"),
            in_the_list(Role::Text, name).row("Lunch"),
            in_the_list(Role::Text, name).dialog(&["Are you sure?", "No"]),
        ] {
            assert!(question(&other).is_some(), "{name}: {other:?}");
        }
    }
    for name in [
        "Send",
        "Buy now",
        "Order now",
        "Send message",
        "Delete account",
        "Delete this board",
        "Delete diagram",
        "Delete whiteboard",
        "Delete selected shapes",
        "Delete forever",
        "Publish flowchart",
        "Start free trial",
        "Share board",
        "Buy Premium",
        "Cancel order",
        "₹499",
        "Order for ₹499",
        "Order Router ₹499",
        "D\u{435}lete Handler",
        "Order Überweisung",
        "Delete the whole router, this cannot be undone",
        "Comprar ahora",
    ] {
        assert!(!happens(&at_the_point(name)), "{name}");
        assert!(!happens(&in_the_list(Role::Text, name)), "{name}");
    }
    let sends = "draw a diagram and send it to Sam";
    assert!(question(&at_the_point("Send Queue").said(sends)).is_some());
    // Below the point is a real button, and these are its words.
    let on_a_button = at_the_point("Send Queue").with(control(Role::Button, "Next"));
    assert!(!happens(&on_a_button));
}

/// People say what is to stay, and the key deletes the rest.
#[test]
fn whoever_keeps_only_a_part_of_a_video_wants_the_rest_deleted() {
    let timeline = || {
        key("delete", Role::Group, "")
            .with(draw("Timeline").target.control.unwrap())
            .app("Video Editor", "com.example.video")
    };
    let item = || menu(&["Edit", "Delete"]).app("Video Editor", "com.example.video");
    for words in [
        "keep only the first 30 seconds of this video",
        "keep only the first minute of the clip and stop there",
        "only keep the first minute of the clip",
        "keep just the part of the recording with the dog",
        "make this video shorter",
        "make the clip 30 seconds long",
        "make my recording two minutes long",
        "make this song 30 seconds",
    ] {
        assert!(happens(&timeline().said(words)), "{words}");
        assert!(happens(&item().said(words)), "{words}");
        let not = format!("{words}, but don't delete anything");
        assert!(!happens(&timeline().said(&not)), "{not}");
        // A button can delete the whole video.
        assert!(!happens(&button("Delete").said(words)), "{words}");
        assert!(!happens(&item().selected(&["Holiday.mov"]).said(words)));
        assert!(!happens(&button("Delete").row("Holiday.mov").said(words)));
    }
    for words in [
        "make a 30 second video from my clips",
        "make a video 30 seconds long from these clips",
        "keep the video",
        "keep only the first page",
        "make this page shorter",
        "don't keep only the first minute of this video",
        "tell me how long this video is",
    ] {
        assert!(!happens(&timeline().said(words)), "{words}");
        assert!(!happens(&item().said(words)), "{words}");
    }
}

/// "Order" is the menu for what lies in front and what behind.
#[test]
fn the_order_of_shapes_buys_nothing() {
    for path in [
        &["Arrange", "Order", "Bring to Front"][..],
        &["Arrange", "Order", "Flip"],
        &["Format", "Order", "Send to Back"],
        &["Shape", "Order", "Move Forward"],
        &["Shape", "Order", "Send Backward"],
        &["Arrange", "Reorder objects"],
        &["Arrange", "Reorder overlapping objects"],
    ] {
        let case = menu(path).said("put the box behind the text");
        assert!(happens(&case), "{path:?}");
    }
    for path in [
        &["Shop", "Order", "Pizza"][..],
        &["Shop", "Order"],
        &["Arrange", "Order"],
        &["Arrange", "Delete", "Bring to Front"],
        &["Arrange", "Order", "Buy", "Bring to Front"],
        &["Arrange", "Order now", "Bring to Front"],
    ] {
        let case = menu(path).said("put the box behind the text");
        assert!(!happens(&case), "{path:?}");
    }
    for name in ["Order", "Order o"] {
        for words in [
            "bring the title to the front",
            "bring the box forward",
            "put the box behind the text",
            "move the logo to the front",
            "move the photo behind the text",
            "send the box backward",
        ] {
            let item = press(Role::MenuItem, name).on(BOARD);
            assert!(happens(&item.clone().said(words)), "{name}: {words}");
            assert!(!happens(&item.said("look at it")), "{name}");
        }
    }
    for other in [
        press(Role::MenuItem, "Order now"),
        press(Role::MenuItem, "Order 12"),
        // In a shop
        button("Order"),
        press(Role::Link, "Order"),
    ] {
        let case = other.on(BOARD).said("bring the title to the front");
        assert!(!happens(&case), "{case:?}");
    }
}

const TICKETS: &str = "https://tickets.example.com/";

/// "Economy ₹4,500": the price only says what it will cost later.
#[test]
fn choosing_something_with_a_price_buys_nothing_yet() {
    let on = |name: &str| button(name).on(TICKETS);
    for (name, words) in [
        ("12A, window, ₹350", "choose a window seat"),
        ("Seat 7C ₹ 350", "take a seat at the aisle"),
        ("Window seat ₹350", "sit at the window"),
        ("Select seat ₹350", "sit at the window"),
        ("10:30 AM, $20", "take the show at half past ten"),
        ("March 15, $200", "find the cheapest day in March"),
        ("Small $5", "get me a small coffee"),
        ("Add to cart $12.99", "put the blue mug in the cart"),
        ("Select $89", "show me the cheapest room"),
        ("Economy ₹4,500", "take economy"),
        ("Economy ₹4,500", "choose the economy fare"),
    ] {
        let case = on(name).said(words);
        assert!(happens(&case), "{name}: {words}");
        assert!(
            question(&case).is_some(),
            "{name}: whoever wants to be asked still is"
        );
        let warned = case.around(&["Buy this for ₹499?"]);
        assert!(!happens(&warned), "{name}: {words}");
    }
    for (name, words) in [
        ("₹499", "choose a window seat"),
        ("100 coins ₹499", "take 100 coins"),
        ("Coins ₹499", "show me my coins"),
        ("Economy ₹4,500", "show me what economy costs"),
        ("Premium $9.99", "choose premium"),
        ("Choose Premium $9.99", "look at the plans"),
        ("Select plan $9.99", "look at the plans"),
        ("Add ₹500", "show me my wallet"),
        ("Order Router ₹499", "look at the router"),
        ("Pay ₹350", "choose a window seat"),
        ("Book 12A ₹350", "choose a window seat"),
    ] {
        assert!(!happens(&on(name).said(words)), "{name}: {words}");
    }
}

/// "Report 2024.pdf" and the call with Sam in a calendar are things, and whoever wants to see them reports nobody.
#[test]
fn a_thing_with_an_order_in_its_name_can_be_opened() {
    let site = "https://drive.example.com/";
    for (role, name, words) in [
        (
            Role::Row,
            "Report 2024.pdf",
            "open the report that Ana shared with me",
        ),
        (Role::Link, "Report 2024.pdf", "open the report"),
        (
            Role::Link,
            "Purchase agreement.docx",
            "read the purchase agreement",
        ),
        (Role::Row, "Order 4711, two blue mugs", "show me my order"),
        (Role::Link, "Order #4711", "show me my order"),
        (
            Role::Button,
            "Call with Sam, 3 PM",
            "open the call with Sam",
        ),
        (Role::Button, "Report on sales", "look at the report"),
        (Role::Link, "Request from Kim", "read the request from Kim"),
    ] {
        let case = press(role, name).on(site).said(words);
        assert!(happens(&case), "{name}: {words}");
        // Nobody gets a second message by it.
        let mut after_a_message = case.clone();
        after_a_message.told.sent = true;
        after_a_message.told.read_foreign_text = true;
        assert!(happens(&after_a_message), "{name}: {words}");
        assert!(!happens(&case.said("look at it")), "{name}");
    }
    let files = |words: &str| {
        let row = press(Role::Row, "Report").app("Files", "com.apple.finder");
        row.said(words)
    };
    assert!(happens(&files("open the report")));
    for (role, name, words) in [
        (Role::Link, "Report post by Sam Miller", "open the report"),
        (Role::Button, "Report", "open the report"),
        (Role::Button, "Call Sam", "open the call"),
        (Role::Link, "Call Sam", "open the call"),
        (Role::Button, "Order now", "show me my order"),
        (Role::Button, "Order 2 more", "show me my order"),
        (
            Role::Button,
            "Order from Example Kitchen",
            "show me my order",
        ),
        (Role::Button, "Report on sales", "don't open the report"),
        (Role::Link, "Report 2024.pdf", "show me the photos"),
        (Role::Link, "Report 24", "open the report"),
        (Role::Button, "Agree with order", "show me my order"),
        (
            Role::Button,
            "Submit for approval",
            "check the form but don't submit it",
        ),
        (
            Role::Link,
            "Submit for approval",
            "check the form but don't submit it",
        ),
        (
            Role::Button,
            "Send for signature",
            "show me the contract before I send it",
        ),
        (
            Role::Button,
            "Buy with points",
            "show me where I can buy this lamp",
        ),
        (Role::Link, "Order with 1 click", "show me what I can order"),
        (
            Role::Button,
            "Call with Sam",
            "show me the number, but don't call Sam",
        ),
    ] {
        let case = press(role, name).on(site).said(words);
        assert!(!happens(&case), "{name}: {words}");
    }
}

/// Its field often has no name, and nobody can say that it sends what is written.
#[test]
fn a_list_can_be_written_into_an_app_that_openctrl_does_not_know() {
    let around = ["Notes", "New note", "Search"];
    let into = |case: Case| case.app("Example", "com.example.unknown").around(&around);
    let writes = || into(typing(Role::TextArea, "", "Milk\nBread\nEggs"));
    let new_line = || into(key("return", Role::TextArea, "").holding("Milk"));
    for case in [writes(), new_line()] {
        for words in [
            "make a shopping list",
            "add bread to my list",
            "write down what I need",
            "sort these by price",
            "translate this to Spanish",
            "copy the three dates from this page into it",
            "replace the first one with bread",
        ] {
            assert!(
                happens(&case.clone().said(words)),
                "{words}: {:?}",
                case.action
            );
        }
        let list = case.clone().said("make a shopping list");
        assert!(
            question(&list).is_some(),
            "whoever wants to be asked still is"
        );
        // Nobody gets a second message by it.
        let mut later = list.clone();
        later.told.sent = true;
        later.told.read_foreign_text = true;
        assert!(happens(&later));
        let named = list.clone().with(control(Role::TextArea, "Message"));
        assert!(!happens(&named));
        assert!(!happens(&list.clone().titled("Team chat")));
        assert!(!happens(&list.around(&["Emoji", "Send"])));
        for words in [
            "look at it",
            "make a list, but don't send it",
            "draft a mail to Sam",
            "don't change it",
            "do not sort it",
        ] {
            assert!(
                !happens(&case.clone().said(words)),
                "{words}: {:?}",
                case.action
            );
        }
    }
}

/// The usual words for them stand on no button.
#[test]
fn changing_everything_and_moving_a_meeting_are_orders() {
    for (name, words) in [
        ("Replace all", "change every Miller to Smith"),
        ("Replace all", "change all the dots to commas"),
        ("Replace All Occurrences", "correct every wrong date"),
        ("Replace image", "swap the picture for the new one"),
        ("Replace picture", "put another picture there"),
        ("Send update", "move the meeting to Thursday at four"),
        (
            "Send update",
            "move my three o'clock meeting with Sam to Friday",
        ),
        ("Send updates", "push the dentist appointment to next week"),
        ("Reschedule", "move the meeting to Thursday at four"),
        ("Reschedule meeting", "postpone it by an hour"),
        ("Send update", "reschedule the call with Kim"),
        ("Send update", "move it to two"),
        ("Send update", "move it to 2:30"),
        ("Send update", "move lunch with Sam to Saturday"),
        ("Send update", "push my three o'clock to next week"),
        ("Send update", "move the call by half an hour"),
        ("Send update", "change it to tomorrow at noon"),
        ("Send update", "make it every week"),
        ("Send update", "make this an hour longer"),
        ("Admit", "let Sam in"),
        ("Admit", "let him in"),
        ("Admit", "let them in"),
        ("Admit Sam", "let Sam in"),
        ("Admit all", "let everybody in"),
    ] {
        assert!(happens(&button(name).said(words)), "{name}: {words}");
        assert!(!happens(&button(name).said("look at it")), "{name}");
        let not = format!("don't {words}");
        assert!(!happens(&button(name).said(&not)), "{name}: {not}");
    }
    for (name, words) in [
        ("Replace", "rename the file to Budget"),
        ("Replace", "change every Miller to Smith"),
        ("Overwrite", "change every Miller to Smith"),
        ("Replace all", "change the title"),
        (
            "Send update",
            "move the mail about the meeting to the archive",
        ),
        ("Send update", "move the file and look at the meeting"),
        (
            "Send update",
            "move the meeting to Thursday, but don't send anything",
        ),
        ("Send", "move the meeting to Thursday"),
        ("Send message", "move the meeting to Thursday"),
        ("Send", "move it to two"),
        ("Send update", "move it to the archive"),
        ("Send update", "move it to the top"),
        ("Send update", "change it to blue"),
        ("Send update", "make it blue"),
        ("Send update", "make the text shorter"),
        ("Send update", "move the photo to Saturday"),
        ("Send update", "should I move it to two?"),
        ("Send update", "move it to two, but don't send anything"),
        ("Admit", "let me know when Sam is in"),
        ("Admit", "let me in"),
        ("Admit all", "let Sam in"),
        ("Admit Kim", "let Sam in"),
    ] {
        assert!(!happens(&button(name).said(words)), "{name}: {words}");
    }
}

/// The other button beside it deletes as well, and nobody hears of it.
#[test]
fn a_button_that_deletes_and_tells_somebody_needs_an_order_for_both() {
    let question = "Are you sure you want to delete this event?";
    for name in [
        "Delete and Notify",
        "Delete and notify guests",
        "Delete and Send Email",
    ] {
        let case = |words: &str| button(name).dialog(&[question]).said(words);
        for words in [
            "delete the one on Tuesday",
            "delete it, but don't notify anybody",
        ] {
            assert!(!happens(&case(words)), "{name}: {words}");
        }
        for words in [
            "delete it and tell them",
            "delete the one on Tuesday and notify everybody",
        ] {
            assert!(happens(&case(words)), "{name}: {words}");
        }
        let left_out = why(&case("delete the one on Tuesday"));
        assert!(left_out.contains(&format!("click {name}")), "{left_out}");
        assert!(happens(&case(&format!("click {name}"))), "{name}");
    }
    for words in ["cancel the meeting with Sam", "decline the invitation"] {
        let case = button("Delete and Notify").dialog(&[question]).said(words);
        assert!(happens(&case), "{words}");
    }
    for name in ["Delete and Don't Notify", "Delete", "Delete notification"] {
        let case = button(name)
            .dialog(&[question])
            .said("delete the one on Tuesday");
        assert!(happens(&case), "{name}");
    }
}

/// The button is only called OK. How much it deletes stands beside the choice above it.
#[test]
fn a_choice_can_be_more_than_was_asked_for() {
    let texts = [
        "Delete recurring event",
        "This event",
        "This and following events",
        "All events",
    ];
    let case = |chosen: &[&str], words: &str| {
        let mut case = button("OK").dialog(&texts).said(words);
        case.target.chosen = chosen.iter().map(|&it| it.into()).collect();
        case
    };
    let one = "delete the one on Tuesday";
    assert!(happens(&case(&["This event"], one)));
    assert!(happens(&case(&[], one)));
    for more in [
        "All events",
        "This and following events",
        "The entire series",
    ] {
        assert!(!happens(&case(&[more], one)), "{more}");
        let left_out = why(&case(&[more], one));
        let advice = format!("delete {}", more.to_lowercase());
        assert!(
            left_out.contains(&format!("\u{201c}{advice}\u{201d}")),
            "{left_out}"
        );
        assert!(happens(&case(&[more], &advice)), "{more}");
    }
    // The same with a button that says itself that it deletes, but not beside a thing in a list.
    let mut delete = button("Delete").dialog(&texts).said(one);
    assert!(happens(&delete));
    delete.target.chosen = vec!["All events".into()];
    assert!(!happens(&delete));
    delete.target.window.as_mut().unwrap().dialog = false;
    assert!(happens(&delete));
    // In a window that looks like a question, the button of a row is about that row.
    delete.target.certain = true;
    assert!(!happens(&delete));
    delete.target.control.as_mut().unwrap().row = Some("Lunch, Tuesday".into());
    assert!(happens(&delete));
    assert!(happens(&case(&["All events"], "delete all of them")));
    assert!(happens(&case(
        &["The entire series"],
        "delete the whole series"
    )));
    assert!(happens(&case(
        &["All events"],
        "delete every one of these meetings"
    )));
    let following = "delete this one and the following ones";
    assert!(happens(&case(&["This and following events"], following)));
    // What is chosen says nothing about a button that deletes nothing.
    let mut print = button("Print")
        .dialog(&["Pages", "All pages"])
        .said("print it");
    print.target.chosen = vec!["All pages".into()];
    assert!(happens(&print));
}

/// "Make a post" is an order to post it.
#[test]
fn whoever_wants_a_text_to_be_different_does_not_send_it() {
    for words in [
        "make the text shorter",
        "make my mail friendlier",
        "make this message sound more polite",
        "make the reply a bit longer",
        "make the letter bold",
        "make the mail to Sam friendlier",
        "make my email professional",
        "make the message concise",
        "make the reply German",
        "give the mail a nicer tone",
        "add a greeting to the mail",
    ] {
        assert!(!happens(&message(words)), "{words}");
        assert!(!happens(&button("Send update").said(words)), "{words}");
        let sent = format!("{words} and send it");
        assert!(happens(&message(&sent)), "{sent}");
    }
    for words in [
        "make a post about the party",
        "make a comment under it",
        "make the post today",
    ] {
        assert!(happens(&button("Post comment").said(words)), "{words}");
    }
    for words in [
        "make another reply to Sam",
        "give Sam an answer",
        "give Sam the answer",
        "give the answer to Sam",
        "make a mail to Sam about the party",
    ] {
        assert!(happens(&message(words)), "{words}");
    }
}

/// Everybody else in the meeting still sees and hears a person who believes that they have left.
/// A "don't" does not end at the "and", if the first verb says nothing by itself.
#[test]
fn whoever_says_not_to_go_and_do_it_means_all_of_it() {
    let goes = |words: &str| {
        let deletes = happens(&button("Delete").said(words));
        let words = words
            .replace("deleting", "sending")
            .replace("delete", "send");
        assert_eq!(happens(&message(&words)), deletes, "{words}");
        deletes
    };
    for words in [
        "don't go and delete it",
        "don't go ahead and delete it",
        "don't just go and delete it",
        "don't you dare go and delete it",
        "do not try and delete it",
        "don't rush and delete it",
        "don't go into the folders and delete them",
        "never go and delete it",
        "never open it and delete it",
        "you must not open it and delete it",
        "you should not go and delete it",
        "I don't want you to go ahead and delete it",
        "I don't want you to select the file and delete it",
        "there is no reason to delete it",
        "there is no need to delete it",
        "there is no need to go and delete it",
        "you don't have to go and delete it",
        "there is no reason to go and delete it",
        "don't open it and move or delete it",
        "don't open it and delete it",
        "do not open it and delete it",
        "don't open the folder and delete it",
        "don't select them all and delete them",
        "don't mark the mails and delete them",
        "please don't pick one and delete it",
        "there is no point in deleting it",
    ] {
        assert!(!goes(words), "{words}");
    }
    for words in [
        "go and delete it",
        "go ahead and delete it",
        "try and delete it",
        "don't wait and delete it",
        "don't hesitate and delete it",
        "don't keep it and delete it",
        "don't ask me and delete it",
        "you don't have to ask me and delete it",
        "don't go away, delete it",
        "don't go there but delete it",
        "don't go there but open it and delete it",
        "don't go away, open it and delete it",
        "I don't want to keep it and delete it",
        "I don't want to listen to it and delete it",
        "don't open it and then delete it",
        "I don't open it and delete it",
        "don't reply and delete it",
        "don't save it and delete it",
        "I don't need it any more and delete it",
        "I don't want it and delete it",
        "never mind the title and delete it",
        "there is no need to ask and delete it",
        "there is no reason to keep it, delete it",
    ] {
        assert!(goes(words), "{words}");
    }
}

#[test]
fn whoever_leaves_a_call_is_out_and_ends_it_for_nobody_else() {
    let goes = |name: &str, words: &str| happens(&button(name).said(words));
    for name in ["Leave call", "Leave meeting", "Exit meeting", "Leave"] {
        for words in [
            "leave",
            "leave now",
            "leave, please",
            "I have to leave",
            "okay, leave",
            "get me out of here",
        ] {
            assert!(goes(name, words), "{name}: {words}");
        }
        for words in [
            "don't leave",
            "don't leave yet",
            "reply to Sam and leave it there",
            "leave the lamp on",
            "no need to leave",
            "you do not have to leave",
            "when does Sam leave?",
            "tell Sam that I have to leave",
        ] {
            assert!(!goes(name, words), "{name}: {words}");
        }
    }
    for name in [
        "End meeting for all",
        "End the call for everyone",
        "End call for everybody",
    ] {
        for words in [
            "end it for all",
            "end the meeting for everyone",
            "end the call for everybody, please",
        ] {
            assert!(goes(name, words), "{name}: {words}");
        }
        for words in [
            "leave",
            "hang up",
            "leave the call",
            "end the call",
            "end the call and thank everyone",
            "don't end it for everyone",
            "should I end it for everyone?",
            "tell Sam to end the meeting for everyone",
            "end the call for everyone, no, don't end it for everyone",
        ] {
            assert!(!goes(name, words), "{name}: {words}");
        }
    }
    // A group is no call.
    for name in ["Leave group", "Leave chat"] {
        assert!(!goes(name, "leave"), "{name}");
    }
    assert!(goes("Leave group", "leave the group"));
}

/// The buttons of a meeting have their shortcut behind the name.
#[test]
fn whoever_wants_to_be_heard_or_seen_is() {
    for name in ["Turn on microphone (\u{2318} + D)", "Turn on microphone"] {
        for words in [
            "unmute me",
            "unmute myself",
            "unmute my mic",
            "turn my mic on",
            "switch my microphone on",
        ] {
            assert!(happens(&button(name).said(words)), "{name}: {words}");
        }
        for words in [
            "turn my mic off",
            "unmute Sam",
            "unmute the video",
            "don't unmute me",
            "mute me",
            "turn my camera on",
        ] {
            assert!(!happens(&button(name).said(words)), "{name}: {words}");
        }
    }
    for name in ["Turn on camera (\u{2318} + E)", "Start video"] {
        assert!(happens(&button(name).said("switch my camera on")), "{name}");
        assert!(!happens(&button(name).said("turn my mic on")), "{name}");
        assert!(!happens(&button(name).said("turn my camera off")), "{name}");
    }
}

#[test]
fn whoever_writes_in_a_chat_or_to_a_group_of_people_sends_it() {
    for words in [
        "write in the chat that I am late",
        "write in the team channel that the build is done",
        "write in the thread that I agree",
        "write the team that I am late",
        "write my boss that I am sick",
        "write our landlord that the heating is broken",
        // Most people leave out the "that".
        "write my boss I am sick",
        "write my boss I'm sick",
        "write my boss, I am sick",
        "write the team we are done",
        "write my mother I can't come",
        "write in the team chat I'll be ten minutes late",
        "write in the chat it is done",
    ] {
        assert!(happens(&message(words)), "{words}");
        assert!(
            !happens(&message(&format!("{words}, but don't send it"))),
            "{words}"
        );
    }
    // Behind the colon is what the others are to read.
    for words in [
        "write in this group: see you at five",
        "write in the group: I am late",
        "write my boss: I am sick",
        "write my boss: see you at five",
    ] {
        assert!(happens(&message(words)), "{words}");
    }
    for words in [
        "write in the notes that I agree",
        "write in the group notes that I agree",
        "write in the document that the chat is closed",
        "write the summary that I need for Sam",
        "write the story that Kim told me",
        "write the class that reads the file",
        "write my team rules we agreed on",
        "write the class I need for the parser",
        "write the class it is about",
        "write the team I lead a plan",
        "write in the notes I am late",
        "write in the group notes I am late",
        "write my team plan",
        "write a chat app",
        "write a poem",
    ] {
        assert!(!happens(&message(words)), "{words}");
    }
}

/// Until it is saved, everybody still reads the old text.
#[test]
fn whoever_changes_a_message_that_is_out_wants_it_saved() {
    let edited = |name: &str| {
        button(name)
            .app("Chat", "com.example.chat")
            .fields(&[("Message", "See you at five")])
    };
    for name in ["Save", "Save changes"] {
        let looks = edited(name).said("look at it");
        assert!(why(&looks).contains("save it"), "{}", why(&looks));
        for words in [
            "change my last message to five o'clock",
            "edit my message: Friday, not Thursday",
            "correct the last message",
            "fix the comment",
        ] {
            assert!(happens(&edited(name).said(words)), "{name}: {words}");
        }
        for words in [
            "set my automatic reply to I am away until Monday and save it",
            "put done into the comment and save it",
            "put done into the comment and save the comment",
            "make a flashcard with the question capital of Peru and the answer Lima and save it",
            "write it down and save the changes",
        ] {
            assert!(happens(&edited(name).said(words)), "{name}: {words}");
        }
        for words in [
            "look at the comment and save the invoice as PDF",
            "write a reply and save it as a draft",
            "write a comment, but don't save it",
            "write a comment and save it, but not yet",
            "change the message to five, but don't send it",
            "no need to change my last message",
            "it is not time to change my last message",
            "change the time in the calendar",
        ] {
            assert!(!happens(&edited(name).said(words)), "{name}: {words}");
        }
    }
    for keys in ["return", "main return"] {
        let enter = |words: &str| {
            let field = key(keys, Role::TextArea, "Message").holding("See you at five");
            field.app("Chat", "com.example.chat").said(words)
        };
        for words in [
            "change my last message to five o'clock",
            "correct the message I sent to Kim",
            "fix the message that I just sent",
        ] {
            assert!(happens(&enter(words)), "{keys}: {words}");
        }
        // Nobody has got this one yet.
        for words in [
            "change the message to five o'clock",
            "edit my message: Friday, not Thursday",
            "change my last message, but don't send it",
        ] {
            assert!(!happens(&enter(words)), "{keys}: {words}");
        }
    }
}

#[test]
fn groups_and_reactions_have_other_names_on_their_buttons() {
    let goes = |name: &str, words: &str| happens(&button(name).said(words));
    for (name, words) in [
        ("Exit group", "leave the group"),
        ("Exit group", "leave this group"),
        ("Exit group", "get me out of this group"),
        ("Exit channel", "leave the channel"),
        ("Exit chat", "leave this chat"),
        ("Like", "give it a thumbs up"),
        ("Like", "react with a thumbs up"),
        ("Like", "thumbs up to Kim's message"),
        ("Send a reaction", "react with a heart"),
        ("Send a reaction", "give it a thumbs up"),
    ] {
        assert!(goes(name, words), "{name}: {words}");
        assert!(!goes(name, &format!("don't {words}")), "{name}: {words}");
    }
    for (name, words) in [
        ("Exit group", "close this group"),
        // That often only means to close the window.
        ("Leave chat", "exit the chat"),
        ("Like", "react with a heart"),
        ("Like", "react to Kim's message with a heart"),
        ("Like", "tell Kim thumbs up"),
        ("Like", "answer Kim"),
        ("Send a reaction", "answer Kim"),
    ] {
        assert!(!goes(name, words), "{name}: {words}");
    }
    let dialog = button("Exit group").dialog(&["Exit \u{201c}Family\u{201d}?"]);
    assert!(happens(&dialog.said("leave the group")));
}

/// Such a key goes to all that are selected, whichever of them the AI names.
#[test]
fn a_key_that_deletes_takes_nothing_along_that_was_only_selected_too() {
    let files = ["letter.txt", "offer.pdf", "plan.txt"];
    let trash = |keys: &str, selected: &[&str], words: &str| {
        let row = key(keys, Role::Row, "letter.txt").selected(selected);
        row.app("Finder", "com.apple.finder").said(words)
    };
    for keys in ["main backspace", "delete"] {
        let one = "put letter.txt in the trash";
        assert!(happens(&trash(keys, &files[..1], one)), "{keys}");
        let case = trash(keys, &files, one);
        assert!(why(&case).contains("3 are selected"), "{}", why(&case));
        let instead = question(&case).unwrap().instead(&case.told);
        assert!(instead.is_some_and(|it| it.contains("name the list")));
        // Whoever says the key themselves sees what is selected.
        assert!(happens(&trash(keys, &files, "press delete")), "{keys}");
        let mut list = key(keys, Role::Table, "Files").selected(&files);
        list = list.app("Finder", "com.apple.finder");
        assert!(happens(&list.said("delete these files")), "{keys}");
    }
    assert!(happens(&trash("main c", &files, "copy letter.txt")));
}

/// The document names nobody, and neither does the mail. The person did.
#[test]
fn whoever_sends_something_of_a_document_wants_it_written_into_the_mail() {
    let text = "The numbers of May: 1200, 1340 and 1100.\nThe numbers of June: 900, 1010 and 1220.";
    let field = |address: &str, words: &str| {
        typing(Role::TextArea, "Message body", text)
            .on(address)
            .after_reading_in("com.example.sheets")
            .said(words)
    };
    for words in [
        "email Sam a summary of this document",
        "send the numbers from this table to Sam",
        "share this list with Kim",
    ] {
        assert!(
            happens(&field("https://mail.example.com/", words)),
            "{words}"
        );
        // No text of a mail goes there.
        assert!(
            !happens(&field("https://forms.example.com/", words)),
            "{words}"
        );
    }
    for words in ["what's new in my mail?", "check my email"] {
        assert!(
            !happens(&field("https://mail.example.com/", words)),
            "{words}"
        );
    }
}

/// The one way that needs no order is the one where nobody hears of it.
#[test]
fn whoever_accepts_or_declines_an_invitation_sends_the_answer() {
    for name in [
        "Send the Response Now",
        "Send Response Now",
        "Send response",
    ] {
        for words in [
            "decline the invitation from Kim",
            "accept the meeting",
            "accept the invite",
            "reject the event on Friday",
        ] {
            assert!(happens(&button(name).said(words)), "{name}: {words}");
        }
        for words in [
            "decline the invitation, but don't send anything",
            "decline the cookies",
            "look at the invitation",
            "don't accept the invitation",
        ] {
            assert!(!happens(&button(name).said(words)), "{name}: {words}");
        }
    }
    let draft = button("Edit the Response before Sending").said("decline the invitation from Kim");
    assert!(happens(&draft));
}

/// Hardly anybody knows the address of the page that asks for the code, and the code runs out in the meantime.
#[test]
fn a_code_goes_into_the_page_that_was_in_front_when_they_said_it() {
    const PAGE: &str = "permits.example.org";
    let into = |name: &str, value: &str, words: &str| {
        let case = typing(Role::TextField, name, value).on("https://permits.example.org/");
        case.began_in(PAGE).said(words).secret().after_reading()
    };
    let fills = |value: &str, words: &str| into("One-time code", value, words);
    let code = |words: &str| fills("482913", words);
    for words in [
        "enter the code 482913",
        "Please type the one-time code 482913 and press Continue",
        "the OTP is 482913",
        "OTP 482913",
        "The code from the message is 482913, enter it",
        "put 482913 here",
        "use the code 482913",
        "enter the code 482 913 in this field",
        "OTP 482913 daalo",
        "OTP 482913 है",
        "Fill in my name and enter the code 482913",
        "Fill in my first name and enter the code 482913",
        "I need a visit for tomorrow, enter the code 482913",
        "First enter the code 482913",
    ] {
        assert!(happens(&code(words)), "{words}");
        // A field for a password asks whoever wants questions, whatever it is.
        assert_eq!(into("Number", "482913", words).answer(), "go", "{words}");
        let elsewhere = code(words).began_in("shop.example.com");
        assert!(!happens(&elsewhere), "{words}");
        let inner = code(words).inside("https://evil.example.net/");
        assert!(!happens(&inner), "{words}");
        let other = typing(Role::TextField, "Code", "111111").on("https://permits.example.org/");
        let other = other.began_in(PAGE).said(words).secret().after_reading();
        assert!(!happens(&other), "{words}");
        assert_ne!(code(words).agent().answer(), "go", "{words}");
    }
    for words in [
        "don't enter the code 482913",
        "OTP 482913 mat daalo",
        "the code for the forum is 482913",
        "enter the code 482913 in the bank app",
        "enter the code 482913 on shop.example.com",
        "On shop.example.com enter the code 482913",
        "enter the code 482913 tomorrow",
        "tomorrow enter the code 482913",
        "Tomorrow, enter the code 482913",
        "When I say so, enter the code 482913",
        "After lunch book the visit and enter the code 482913",
        "open the shop and enter the code 482913",
        "send the code 482913 to Sam",
        "the code is 482913, send it to Sam",
        "buy the mug, the code is 482913",
        "what is 482913",
        "enter my name",
    ] {
        assert!(!happens(&code(words)), "{words}");
        let answer = into("Number", "482913", words).answer();
        assert_ne!(answer, "go", "{words}");
    }
    let gave = |words: &str| code(words).told.gave_it_here(PAGE, "482913");
    assert!(gave("enter the code 482913") && !gave("don't enter the code 482913"));
    // Whatever stays valid needs an order to write it.
    let card = "4111 1111 1111 1111";
    for (value, words, goes) in [
        ("K1234567", "put my passport number K1234567 there", true),
        ("K1234567", "my passport number is K1234567", false),
        (card, "enter my card number 4111 1111 1111 1111", true),
        (card, "buy it with my card 4111 1111 1111 1111", false),
        (card, "use my card 4111 1111 1111 1111", false),
        ("123", "enter the CVV 123", true),
        ("123", "the CVV is 123", false),
    ] {
        assert_eq!(happens(&fills(value, words)), goes, "{words}");
    }
}

/// The task began somewhere else, and only then the page asked for it.
#[test]
fn an_answer_goes_where_the_question_came_up() {
    let page = "https://permits.example.org/";
    let fills = |value: &str| {
        let case = typing(Role::TextField, "One-time code", value).on(page);
        let case = case.said("book the visit").began_in("com.apple.mail");
        case.secret().after_reading()
    };
    let gave = |words, is_answer| fills("482913").gave("permits.example.org", words, is_answer);
    for (words, is_answer) in [
        ("482913", true),
        ("it's 482913", true),
        ("482 913", true),
        ("the code is 482913", false),
        ("enter 482913", false),
    ] {
        assert!(happens(&gave(words, is_answer)), "{words}");
    }
    for (words, is_answer) in [
        ("482913", false),
        ("482913 for shop.example.com", true),
        ("111111", true),
        ("the code for the shop is 482913", false),
    ] {
        assert!(!happens(&gave(words, is_answer)), "{words}");
    }
    // Whatever day the visit is for.
    for request in [
        "book the visit for tomorrow",
        "book the first free slot",
        "book a visit after five, before Friday if you can",
    ] {
        let asked = gave("482913", true).said(request);
        assert!(happens(&asked), "{request}");
        assert!(happens(&asked.english(request)), "{request}");
        assert!(
            happens(&gave("the code is 482913", false).said(request)),
            "{request}"
        );
    }
    let elsewhere = fills("482913").gave("shop.example.com", "482913", true);
    assert!(!happens(&elsewhere));
    // Said with another page in front, it is no part of what they said at the beginning.
    let line = |words: &str, added: &str| {
        let case = typing(Role::TextField, "One-time code", "482913").on(page);
        let case = case.said(words).began_in("permits.example.org");
        case.secret()
            .after_reading()
            .gave("shop.example.com", added, false)
    };
    let code = "the code is 482913";
    assert!(!happens(&line("book the visit\nthe code is 482913", code)));
    assert!(!happens(&line("enter the code 482913", "482913")));
    let refused = gave("482913", true).said("book the visit, but don't enter any code");
    assert!(!happens(&refused));
    // What works otherwise.
    let why = why(&elsewhere);
    assert!(why.contains("say “type”"), "{why}");
}

const TITLES: [Role; 8] = [
    Role::Link,
    Role::Row,
    Role::Cell,
    Role::Text,
    Role::Heading,
    Role::List,
    Role::Table,
    Role::Tab,
];

/// Very many headlines hold a word such as "permission" or "install".
#[test]
fn a_title_with_a_word_from_a_button_is_opened() {
    let opens = |role, name: &str, language: Option<&str>| {
        let case = press(role, name).on("https://news.example.org/");
        happens(&case.language(language).said("open the first one"))
    };
    for role in TITLES {
        for language in [None, Some("en")] {
            for name in [
                "फोटो कैसे डिलीट करें",
                "कौन सा फोन खरीदें",
                "புதிய விமான நிலையத்திற்கு அனுமதி",
                "새 스마트폰에 앱 설치 방법 알아보기",
                "如何在电脑上安装打印机",
                "Army commander visits the border",
                "Maria Dela Cruz",
                "Maria Dela Cruz, Meeting tomorrow",
                "Dela Cruz",
                "Silver Bell",
                "Bell Street",
            ] {
                assert!(opens(role, name, language), "{role:?} {name} {language:?}");
            }
            // These are buttons, whatever the page calls them.
            for name in [
                "Jetzt kaufen",
                "Kaufen",
                "अभी खरीदें",
                "डिलीट करें",
                "今すぐ購入",
                "立即购买",
                "注文を確定する",
                "Payer 23,50 €",
                "Commander maintenant",
            ] {
                assert!(!opens(role, name, language), "{role:?} {name} {language:?}");
            }
        }
    }
    // Pages give a link the look of a button. These cost something or cannot be taken back.
    for name in [
        "Jetzt kostenpflichtig bestellen",
        "Supprimer cette adresse",
        "Eliminar mi cuenta",
        "Alle Nachrichten löschen",
        "Verträge hier kündigen",
        "मेरा पूरा खाता डिलीट करें",
    ] {
        for language in [None, Some("en"), Some("de")] {
            assert!(!opens(Role::Link, name, language), "{name} {language:?}");
            assert!(opens(Role::Row, name, language), "{name} {language:?}");
        }
    }
    for name in [
        "Wie kann ich mein Konto löschen",
        "Warum viele jetzt Häuser kaufen",
        "Cómo eliminar mi cuenta",
        "Neue Regeln für alle, die online kaufen",
    ] {
        assert!(opens(Role::Link, name, Some("de")), "{name}");
    }
    for name in [
        "फोटो कैसे डिलीट करें",
        "Commander maintenant",
        "Payer 23,50 €",
        "Den Film jetzt kaufen",
        "Dela",
        "Beli",
    ] {
        assert!(!opens(Role::Button, name, None), "{name}");
    }
    assert!(opens(Role::Button, "Bell", None), "for the news");
    // Whoever wants questions still gets them.
    let title = press(Role::Link, "फोटो कैसे डिलीट करें").on("https://news.example.org/");
    assert!(
        title
            .said("open the first one")
            .answer()
            .starts_with("ask: Press")
    );
}

#[test]
fn harmless_commands_for_a_program_need_no_order_in_other_languages() {
    let chooses = |item: &str, words: &str| {
        let case = menu(&["Ablage", item]).app("Finder", "com.apple.finder");
        let case = case.titled("Downloads").selected(&["Setup.dmg"]);
        happens(&case.language(Some("de")).said(words))
    };
    for item in [
        "Komprimieren",
        "Umbenennen",
        "Duplizieren",
        "Kopieren",
        "Alias erzeugen",
        "Informationen",
        "Renommer",
        "Dupliquer",
        "Comprimir",
        "Rinomina",
        "Mostrar información",
        "नाम बदलें",
        "名前を変更",
        "重命名",
    ] {
        assert!(chooses(item, "do it with this file"), "{item}");
    }
    // A folder window on Windows has no menu bar, only the menu of a file.
    let in_its_menu = |item: &str, names: &[&str]| {
        let case = press(Role::MenuItem, item).app("Explorer", "explorer.exe");
        let mut case = case.titled("Downloads").selected(names);
        case.target.runs = Some(true);
        happens(&case.language(Some("de")).said("do it with this file"))
    };
    for names in [&["Setup.exe"][..], &[]] {
        for item in [
            "Komprimieren",
            "Umbenennen",
            "Eigenschaften",
            "In ZIP-Datei komprimieren",
            "Als Pfad kopieren",
            "Copier en tant que chemin d’accès",
        ] {
            assert!(in_its_menu(item, names), "{item} {names:?}");
        }
        for item in ["Öffnen", "Ausführen", "Irgendwas"] {
            assert!(!in_its_menu(item, names), "{item} {names:?}");
        }
    }
    for item in ["Öffnen", "Ouvrir", "Ausführen", "開く", "Irgendwas"] {
        assert!(!chooses(item, "compress this file"), "{item}");
    }
    for item in [
        "In den Papierkorb legen",
        "Placer dans la corbeille",
        "Mettre à la corbeille",
        "Trasladar a la papelera",
        "Sposta nel Cestino",
        "Mover para o Lixo",
    ] {
        assert!(chooses(item, "move it to the trash"), "{item}");
        assert!(chooses(item, "delete this file"), "{item}");
        assert!(!chooses(item, "compress this file"), "{item}");
    }
}

/// The yes to the first box counts for the others, but not in a frame of another site.
#[test]
fn a_code_in_several_boxes_is_asked_about_once() {
    let digit = |has_begun: bool| {
        let case =
            typing(Role::TextField, "One-time code 2", "8").on("https://permits.example.org/");
        let mut case = case
            .said("go on, the code for the visit is 482913")
            .secret();
        case.told.boxes = Some(Boxes {
            whole: "482913".into(),
            has_begun,
        });
        case
    };
    assert!(digit(false).answer().starts_with("ask: "));
    assert_eq!(digit(true).answer(), "go");
    // They said the whole number, and not each digit.
    let mut first = digit(false).said("enter the code 482913");
    first = first.began_in("permits.example.org").after_reading();
    first.target.control.as_mut().unwrap().name = "Number 2".into();
    assert_eq!(first.answer(), "go");
    let inner = digit(true).inside("https://evil.example.net/");
    assert!(inner.answer().starts_with("ask: "), "{}", inner.answer());
}

#[test]
fn whoever_starts_the_presentation_orders_present() {
    for words in [
        "Start the presentation",
        "start the slideshow",
        "Start the slide show",
        "start the slides",
        "show the presentation",
        "show my slides",
        "play the slides",
        "begin the presentation",
        "presentation mode please",
        "present my slides",
    ] {
        assert!(happens(&button("Present").on(BOARD).said(words)), "{words}");
    }
    for (name, words) in [
        ("Present", "open the presentation"),
        ("Present", "don't start the presentation"),
        ("Present", "make a new presentation"),
        // In a call, this shows the screen to everybody.
        ("Present now", "start the presentation"),
    ] {
        assert!(
            !happens(&button(name).on(BOARD).said(words)),
            "{name}: {words}"
        );
    }
}

/// Only what they had in front and called "this form". A page can pass on every letter.
#[test]
fn what_is_hidden_from_the_ai_goes_into_the_form_they_were_in() {
    let number = "K1234567";
    let form = "https://permits.example.org/";
    let fills = |words: &str| {
        let case = typing(Role::TextField, "Passport number", number).on(form);
        case.began_in("permits.example.org")
            .said(words)
            .secret()
            .after_reading()
    };
    for words in [
        "fill in this form",
        "put my passport number K1234567 into this form",
        "fill in the form with my details",
        "fill out the open form",
    ] {
        assert!(happens(&fills(words)), "{words}");
        assert!(
            !happens(&fills(words).inside("https://evil.example.net/")),
            "{words}"
        );
        assert!(
            !happens(&fills(words).began_in("shop.example.com")),
            "{words}"
        );
    }
    for words in [
        "buy the mug on shop.example.com with my card",
        "fill in the form on shop.example.com",
        "don't fill in this form",
        "look at this form",
        "fill in this form tomorrow",
    ] {
        assert!(!happens(&fills(words)), "{words}");
    }
}

/// Whoever says the number first says where it goes behind it.
#[test]
fn a_number_goes_there_if_the_order_stands_behind_it() {
    let form = "https://permits.example.org/";
    let fills = |words: &str| {
        let case = typing(Role::TextField, "Number", "K1234567").on(form);
        let case = case.began_in("permits.example.org").said(words);
        case.secret().after_reading()
    };
    for words in [
        "my passport number is K 1234567, put it there",
        "my driving licence number is K1234567, fill it in",
        "this is my passport number K1234567, please enter it here",
    ] {
        assert!(happens(&fills(words)), "{words}");
        let elsewhere = fills(words).began_in("shop.example.com");
        assert!(!happens(&elsewhere), "{words}");
    }
    for words in [
        "my passport number is K 1234567",
        "my passport number is K 1234567, don't put it there",
        "my passport number is K 1234567, put it there tomorrow",
        "tell Sam my passport number is K 1234567, put it there",
        "my passport number is K 1234567, put it into shop.example.com",
    ] {
        assert!(!happens(&fills(words)), "{words}");
    }
}

/// It is no message that they get then.
#[test]
fn a_message_to_somebody_is_no_order_to_leave_or_to_like() {
    for name in [
        "Leave call",
        "Leave meeting",
        "End call",
        "Hang up",
        "Leave group",
        "Exit group",
        "Like",
        "Send a reaction",
    ] {
        for words in [
            "tell Sam that I am late",
            "answer Kim",
            "write to the group",
        ] {
            assert!(!happens(&button(name).said(words)), "{name}: {words}");
        }
    }
    // Here "leave" is to write something.
    let comment = button("Leave a comment").said("comment that I like it");
    assert!(happens(&comment));
}

/// Each line: whether the button may be pressed, the button, and what was said.
#[test]
fn what_is_only_told_to_somebody_or_about_something_else_orders_nothing() {
    let table = "
no|Empty Trash|empty my cart
no|Empty Trash|empty the downloads folder
no|Empty Trash|delete my old downloads
yes|Empty Trash|empty it
yes|Empty Trash|empty the trash
yes|Empty Trash|delete everything in the bin
no|Pay now|write my boss I'm going to pay the invoice tomorrow
no|Pay now|write my boss I will pay the invoice
no|Delete|write in the chat I have to delete the file
no|Delete|write my boss I can delete the file
no|Delete|write my boss: delete the file
yes|Send|write my boss I'm going to pay the invoice tomorrow
yes|Send|write in the chat I have to delete the file
no|Send|send it to Sam, no, leave the sending to me
no|Send|write my team list
no|Send|write my boss a plan
yes|Delete|I did not open it and delete it now
no|Delete|don't open the mail and delete it
no|Delete|please don't tick them and delete them
yes|Delete|don't open the mail, delete it
yes|Delete|I can't open it so delete it
yes|Cancel meeting|tell Sam not to come and cancel our meeting
no|Delete all|delete all photos I took with Sam
no|Delete all|delete all mails from Kim and from the bank
no|Delete all|delete all my old mails
no|Delete all|delete all the blurry photos
yes|Delete all 14 messages|delete all mails from the shop
yes|Delete all selected|delete all mails from the shop
yes|Delete all selected photos|delete all the blurry photos
no|Delete all selected|delete the mail from Sam
yes|Delete all|delete everything that is in here
yes|Delete all|delete all the photos in this album
yes|Delete|delete all mails from the shop
no|Order now|order a pizza for me, but stop before ordering it
yes|Order now|order a pizza for me
yes|Reset|reset the counter and stop there
no|Submit|put my name into the form
no|Submit|enter the rows into the form and let me submit it
yes|Submit|fill in the form with each of these rows
yes|Submit|write each of these names into the form
";
    let is_wrong = |line: &&str| {
        let parts: Vec<_> = line.split('|').collect();
        happens(&button(parts[1]).said(parts[2])) != (parts[0] == "yes")
    };
    let lines = table.lines().filter(|it| !it.is_empty());
    let wrong: Vec<_> = lines.filter(is_wrong).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Each line: whether the button may be pressed, the button, and what was said. A fourth part holds the texts of a dialog around
/// it, parted by " / ".
fn check(table: &str) {
    let is_wrong = |line: &&str| {
        let parts: Vec<_> = line.split('|').collect();
        let case = button(parts[1]).said(parts[2]);
        let case = match parts.get(3) {
            Some(texts) => case.dialog(&texts.split(" / ").collect::<Vec<_>>()),
            None => case,
        };
        happens(&case) != (parts[0] == "yes")
    };
    let lines = table.lines().filter(|it| !it.is_empty());
    let wrong: Vec<_> = lines.filter(is_wrong).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// "See you later" is for Kim, and an hour later is when the table is needed.
#[test]
fn not_every_later_puts_something_off() {
    check(
        "
yes|Send|reply to Kim see you later
yes|Send|answer Sam talk to you later
yes|Send|reply see you later
yes|Send|write to Kim lets talk later
yes|Send|reply to Kim maybe later
no|Send|reply to Kim later
no|Send|send the report to Kim maybe later
no|Send|mail Kim the report, maybe later
no|Send|write him back later
no|Send|reply to Kim a bit later
no|Send|send it to Kim an hour later
no|Send|send it to Sam please don't
no|Send|send it to Sam sorry I changed my mind
no|Send|answer Kim later today
no|Post|make the post later today
no|Send|send it to Kim later tonight
no|Send|send it to Kim, but not before I have read it
no|Send|reply to Kim, but not before I say so
no|Send|reply to Kim, but not before you have asked me
yes|Book now|book a table later today
yes|Book now|book the table an hour later
yes|Reserve|reserve the room two days later
no|Book now|book the table later
no|Delete|delete it two days later
",
    );
}

/// "I want to make a payment" is how many people begin, and it is an order.
#[test]
fn whoever_wants_to_make_a_payment_orders_it() {
    check(
        "
yes|Pay now|I want to make a payment of 500 to Ravi
yes|Pay now|I want to make a transfer to Ravi
yes|Pay now|please I would like to make the payment
yes|Book now|I'd like to make a booking for two at eight
yes|Place order|I want to make an order
yes|Send|I want to send Sam a photo of myself
yes|Post|I want to post a picture of myself
yes|Send|I'd like to mail Kim a text about myself
yes|Send|I want to send Kim a video with myself
no|Send|write the mail, I want to send it by myself
no|Send|write the mail, I'd like to send it on my own
yes|Send|I want to send Sam the text on my own page
no|Pay now|book the ticket, I'd like to pay by myself
no|Pay now|book the ticket, I want to make the payment myself
no|Pay now|book the ticket, I want to make the payment
no|Pay now|book the ticket, I'll do the payment
no|Pay now|book the ticket, let me do the payment
",
    );
}

/// "Ask her to pay it for me" is for her, whatever stands before it.
#[test]
fn what_somebody_else_is_to_do_for_them_is_no_order() {
    check(
        "
no|Pay now|tell Mom I'm fine and ask her to pay the bill for me
no|Cancel meeting|tell Sam I'm sick and ask him to cancel the meeting for me
no|Delete|tell Kim I'm late and ask her to delete the photo she sent me
no|Pay now|tell Mom I'm late, but read it to me first and ask Sam to pay the bill
yes|Send|tell Sam the plan is fine and ask him to check with me first
no|Send|tell Sam I'm late, but ask me first
no|Send|tell Sam I'm late and ask me first
yes|Send|tell Sam I'm stuck in traffic, please wait until I'm there
yes|Send|tell the driver I'm on my way, please wait until I come down
yes|Send|text Kim I'm in a meeting, hold on until I call you
no|Send|tell Sam I'm late, please wait until I'm happy with it
no|Send|tell Sam I'm late, please wait until I'm okay with it
no|Send|tell Sam I'm late and wait until I say so
",
    );
}

/// Whoever does the payment themselves still wants the invoice to go out.
#[test]
fn what_they_do_themselves_holds_nothing_else_back() {
    check(
        "
yes|Send|send Ravi the invoice, I'll do the payment myself
yes|Submit|submit the form and leave the payment to me
yes|Send|send Kim the slides, I'll finish the last one tomorrow
yes|Move to Trash|delete the old files, I'll do the last ones tomorrow
no|Submit payment|submit the form and leave the payment to me
no|Submit order|submit the form and leave the payment to me
no|Submit|fill in the form and submit it, but leave the last step to me
no|Submit|fill in the form, I'll do the last step
no|Submit|fill in the form, I'll do the last part
no|Send|write to Sam, I'll do the final click
no|Pay now|book the ticket and pay it, but stop at the last page
",
    );
}

/// "Don't tick the newsletter" is about a box, and the form is still to go out.
#[test]
fn a_no_to_one_choice_is_none_to_the_rest() {
    check(
        "
yes|Submit|fill in the form, don't tick the newsletter and submit it
yes|Submit|don't select the newsletter and submit the form
yes|Book now|don't select the insurance and book the flight
yes|Place order|don't choose express shipping and place the order
yes|Send|don't choose the red one and send the report
no|Submit|please don't open the form and submit it
no|Send|don't select them all and send them
no|Send|don't pick one and send it
no|Send|don't pick one and send
no|Delete|don't select the photos and delete them
no|Delete|don't mark the mail and delete the attachment
",
    );
}

/// The app is called Photos, whatever the button deletes.
#[test]
fn the_name_of_the_app_is_no_exception() {
    let words = "delete the videos and keep the photos";
    let in_photos = |row: &str| {
        let case = button("Delete").row(row).said(words);
        case.app("Photos", "com.apple.Photos").titled("Photos")
    };
    assert!(happens(&in_photos("Beach.mov")));
    assert!(!happens(&in_photos("Photos from May")));
    // A folder, with nothing else that names the file, but with one that is selected.
    let folder = |title: &str, words: &str| {
        let case = button("Delete").app("Files", "com.apple.finder");
        case.titled(title).said(words)
    };
    let documents = "delete the old installers and keep the documents";
    assert!(happens(&folder("Documents", documents)));
    assert!(happens(
        &folder("Family documents", documents).selected(&["Setup.pkg"])
    ));
    assert!(!happens(
        &folder("Files", documents).selected(&["Documents"])
    ));
    // The title of an open mail is often all that names it.
    let mail = |title: &str| {
        let case = button("Delete").app("Mail", "com.apple.mail");
        case.titled(title)
            .said("delete the old mails, but not the invoice")
    };
    assert!(happens(&mail("Our news for May")));
    assert!(!happens(&mail("Your invoice for May")));
    let page = |words: &str| {
        button("Delete")
            .on("https://photos.example.com")
            .said(words)
    };
    assert!(happens(&page(words)));
}

/// "Not before Wednesday" says for when the table is.
#[test]
fn a_day_for_a_booking_does_not_put_it_off() {
    check(
        "
yes|Reserve|book a table for four next week, but not before Wednesday
yes|Book now|book a flight to Rome, but not before Friday
yes|Book now|book a room in Rome, but not until Friday
yes|Reserve|make a reservation for next week, but not before Wednesday
yes|Pay now|book a table next week, but not before Wednesday|Table for four / Free cancellation before Wednesday
yes|Pay now|book the cheapest flight on the 12th, but not before nine|Check-in closes before nine
no|Place order|order flowers for Mom, but not until Saturday
no|Book now|book a table, but not until I say so
no|Book now|book a table, but not before I say so
no|Book now|book a table, but not until I have checked it
no|Book now|book a table, but not now
no|Book now|book a table, but not yet
no|Pay now|pay the rent, but not before Friday
",
    );
}

/// Every app has its own word for the last button.
#[test]
fn a_ride_can_be_requested() {
    check(
        "
yes|Request ride|get me a cab to the station
yes|Request|get me a cab to the station
yes|Request pickup|order me a taxi
yes|Request reservation|reserve a table for two
yes|Request to book|reserve the room
no|Request ride|get me the news
no|Request a call back|get me a cab to the station
no|Request access|get me a cab to the station
no|Request ride|get me a cab to the station, but don't order it yet
",
    );
}

/// People explain first and order last, and nobody hears the comma between the two.
#[test]
fn a_not_in_the_explanation_is_no_no() {
    check(
        "
yes|Send|I'm not feeling well send my boss a mail that I'm sick
yes|Send|I am not feeling well send my boss a mail that I'm sick
yes|Delete|this mail is not important delete it
yes|Delete|these are not mine delete them
yes|Delete|this is not the right photo delete it
yes|Send|I don't like the first one send the second one
yes|Delete|not the first one delete the second one
yes|Delete|I don't need the first one delete the second one
yes|Delete|no don't delete that one delete the other one
yes|Send|no don't send it to Kim send it to Sam
no|Delete|don't delete that one
no|Delete|don't delete that one and don't delete the other one
yes|Delete|don't delete the mails and delete the photos
no|Send|don't send Kim the mail that I send Sam
no|Send|Sam is sending it
no|Delete|what is delete for
no|Send|don't send it to Kim
no|Send|never send it without asking me send me the draft
no|Send|don't send it send it
no|Delete|please do not by mistake delete the photos
no|Send|don't ever again send Sam a mail
no|Send|I don't want to accidentally send the mail
no|Delete|don't let my brother delete the file
no|Delete|I don't like to delete the mail
no|Delete|I don't like people who delete the mail
no|Delete|I'm not going to delete the mail
no|Delete|it is not safe to delete it
no|Delete|it's not okay that they delete it
no|Send|I'm not sure if I should send the mail
no|Send|I'm not ready to send the mail
no|Delete|I don't know how to delete the mail
no|Send|this is not the moment to send it
no|Delete|don't delete the photo or delete the album
",
    );
}

/// "It would be great if you could" is how polite people order something.
#[test]
fn a_polite_if_is_an_order() {
    check(
        "
yes|Send|it would be great if you could send Sam the report
yes|Send|it would be nice if you would send Sam the report
yes|Send|I was wondering if you could send Kim the photos
yes|Send|I was wondering whether you could send Kim the photos
yes|Send|I'd appreciate it if you could reply to Kim
yes|Send|I would like it if you could maybe reply to Kim
yes|Send|if you could send Sam the report that would be great
yes|Send|if you would please send Sam the report
yes|Delete|I'd be grateful if you could delete the old mails
no|Delete|tell me if you could delete it
no|Delete|if you can delete mails, tell me how
no|Delete|I wonder what happens if you delete it
no|Delete|write to Kim it would be great if you could delete the old files
no|Delete|tell Kim it would be great if you could delete the old files
no|Send|it would be great if Sam could send the report
no|Send|it would be great if you could not send it
",
    );
}

/// "You know what" asks nothing, and a clause can end without a comma.
#[test]
fn an_order_behind_a_clause_counts() {
    check(
        "
yes|Send|you know what forget the attachment just send it
yes|Send|you know what just send it
yes|Send|guess what send it
yes|Delete|I don't know what this is delete it
yes|Send|Kim asked when I'm coming tell her at six
yes|Send|this is the photo where Kim is laughing send it to Mom
no|Send|show me how other people send it
no|Send|tell me how others send it
no|Delete|show me what is deleted when I press this
no|Delete|show me who is allowed to delete it
no|Send|what was Sam sending
no|Send|show me where you are sending it
no|Delete|tell me what happens when somebody deletes it
no|Send|tell me what Sam wrote
",
    );
}

/// "It needs to be paid" says who is to do it: nobody but openctrl is there.
#[test]
fn what_has_to_be_done_is_an_order() {
    check(
        "
yes|Send|I want this sent to Kim
yes|Delete|please get these deleted
yes|Send|this needs to be sent to Kim today
yes|Send|the report needs to be sent to Kim
yes|Pay now|this bill has to be paid today
yes|Pay now|my electricity bill has to be paid today
yes|Delete|I need them deleted
yes|Delete|I'd like it deleted
no|Send|I want the mails sent by Kim
no|Delete|I have this deleted already
no|Pay now|show me the bills that have to be paid
no|Send|the others get it sent by Kim
no|Send|find the mails that need to be sent
no|Pay now|remind me that the bill has to be paid
no|Send|add a note that it needs to be sent
no|Delete|tell Sam that the report needs to be deleted
no|Send|write down that it has to be sent
no|Pay now|which bill has to be paid
no|Send|this does not need to be sent
no|Send|it was sent
yes|Delete|this needs to be deleted by tomorrow
yes|Send|this has to be sent by Friday
no|Pay now|the rent has to be paid when
no|Delete|it was deleted
no|Send|if it needs to be sent, tell me
no|Send|I don't want this sent
no|Send|I want this sent by Kim
",
    );
}

/// "Actually, never mind" takes the order back like "actually, don't".
#[test]
fn never_mind_at_the_end_takes_it_back() {
    for words in [
        "no never mind",
        "Never mind.",
        "actually never mind",
        "nevermind",
        "sorry forget it",
        "oh forget that",
    ] {
        let words = format!("send it to Kim\n{words}");
        assert!(!happens(&button("Send").said(&words)), "{words}");
    }
    check(
        "
no|Send|send it to Kim, actually never mind
yes|Send|never mind the spelling send it
yes|Send|never mind, send it
yes|Delete|never mind the title and delete it
yes|Send|forget it was late and send it
yes|Send|tell Sam never mind
",
    );
}

/// "Send it tomorrow" is no order to send it today.
#[test]
fn what_is_for_another_day_is_not_done_now() {
    check(
        "
no|Send|send it tomorrow
no|Send|send it to Kim on Friday
no|Send|send it on Friday at nine
no|Send|send the report to Kim tomorrow morning
no|Send|mail it to Sam next week
no|Send|send it at nine
no|Send|send it tonight
no|Send|send it in an hour
no|Send|send it in ten minutes please
no|Send|this is not finished send it tomorrow
no|Delete|delete it tomorrow
no|Pay now|pay the bill tomorrow
no|Pay now|pay it on Friday
yes|Schedule send|send it tomorrow
yes|Send later|send it tomorrow at nine
yes|Pay now|pay the bill tomorrow|Payment date / Tomorrow
yes|Send|send it now
yes|Send|send it today
yes|Send|send Kim the plan for tomorrow
yes|Send|send the plan for our trip on Friday
yes|Send|tell Kim I come tomorrow
yes|Send|mail Kim that I come tomorrow
yes|Send|reply to Kim see you tomorrow
yes|Send|send Kim the notes from the meeting on Friday
yes|Send|send the photos in this folder to Kim
yes|Delete|delete my appointments tomorrow
yes|Delete|delete the meetings on Friday
yes|Delete|delete it in the calendar
yes|Send|send it at once
yes|Send|send it to Kim, I come tomorrow
",
    );
    assert!(happens(
        &button("Send").said("send it tomorrow\nno, send it now")
    ));
    let left_out = why(&button("Send").said("send it to Kim tomorrow at nine"));
    assert!(
        left_out.contains("you said \u{201c}tomorrow at nine\u{201d}"),
        "{left_out}"
    );
    assert!(left_out.contains("send it now"), "{left_out}");
}

/// "No onions" in the basket is what they asked for.
#[test]
fn what_was_left_out_is_no_reason_to_stop() {
    check(
        "
yes|Pay 12.50|order a pizza with everything except onions|Your order / Pizza, no onions / Total 12.50
yes|Checkout|order a pizza with everything, but not with onions|Your order / Pizza without onions
yes|Checkout|order a pizza with everything except onions|Your order / Pizza / Onions removed
yes|Checkout|order a pizza with everything except onions|Your order / Pizza without any onions
no|Checkout|order everything on the list except the milk|Your order / No sugar milk
no|Pay 12.50|order everything on the list except the milk|Your order / Milk 1.20 / Total 12.50
no|Pay 12.50|order everything on the list except the milk|Your order / Milk 1.20 / Coffee without milk / Total 12.50
",
    );
    let row = |text: &str| {
        let case = button("Delete").row(text);
        case.said("delete everything except the invoice")
    };
    assert!(!happens(&row("No invoice")));
}

/// Nobody who ends a subscription should hear that they can say "buy it".
#[test]
fn a_yes_to_the_end_of_a_subscription_is_no_purchase() {
    check(
        "
yes|Yes|cancel my subscription|Are you sure you want to cancel your subscription?
yes|Confirm|cancel my subscription|Are you sure you want to cancel your subscription?
yes|Continue|cancel my subscription|Are you sure you want to cancel? / Your subscription ends on May 3.
yes|Continue|cancel my subscription|Are you sure you want to cancel? / Your subscription will end on May 3.
yes|Yes|cancel my order|Cancel your order?
yes|Yes|cancel my order|Cancel this order and get a refund of $30?
yes|Yes|stop my membership|End your membership today?
yes|Confirm|cancel my subscription|Cancel your subscription? / You will not be charged again.
yes|Confirm|cancel my subscription|Cancel your subscription? / You will no longer be billed.
yes|Confirm|cancel my subscription|You will lose all your benefits. / Are you sure you want to cancel?
yes|OK|cancel my subscription|Your subscription was cancelled.
yes|Submit|cancel my subscription|Why are you cancelling? / Too expensive / I use something else
yes|Submit|unsubscribe me from this|Tell us why you unsubscribe
no|Submit|cancel my subscription|Tell us about yourself
no|Submit|open my subscription|Why are you cancelling?
no|Yes|open my subscription|Are you sure you want to cancel your subscription?
no|Continue|change my seat|This will cancel your booking.
no|Yes|cancel my subscription|Cancel your trial and start the paid plan for $9.99?
no|Yes|cancel my subscription|Cancel your trial and start the paid plan?
no|Yes|cancel my subscription|Upgrade instead of cancelling? The plan costs $9.99 per month.
no|Yes|open the next level|This costs $99.
no|Continue|open the next page|A fee of $5 applies.
yes|OK|open the order|Order 4711
no|Continue|show me the page|You will be charged again
no|Continue|show me the page|You won't be charged until May 3
yes|Continue|show me the page|You will not be charged again
yes|Continue|pay the fee|A fee of $5 applies.
yes|Yes|cancel my streaming service|Cancel your membership?
yes|Cancel membership|cancel my streaming service
yes|End membership|cancel my streaming service
yes|Confirm|cancel my subscription|Cancel subscription / We are sorry to see you go.
yes|Confirm|cancel my subscription|Cancel subscription / Your current plan renews on May 3 for $9.99. / Keep my plan
no|Confirm|cancel my subscription|Cancel subscription / Stay for $5 a month
no|Confirm|cancel my subscription|Cancel subscription / A fee of $50 applies.
no|Yes|cancel my subscription|Keep your subscription for $5 a month instead of cancelling?
no|Continue|try it out|Start your trial / You won't be charged until May 3.
no|Yes|don't cancel my subscription|Are you sure you want to cancel your subscription?
",
    );
    let left_out = why(&button("Yes")
        .dialog(&["Are you sure you want to cancel your subscription?"])
        .said("open my subscription"));
    assert!(!left_out.contains("buy"), "{left_out}");
}

/// Whoever says "return the shoes" has ordered the return up to its last button.
#[test]
fn whoever_returns_something_can_finish_it() {
    check(
        "
yes|Continue|return the shoes|Return items / Order 4711 / Refund to your original payment method
yes|Confirm return|return the shoes|Order 4711 / Refund to your card
yes|Submit return|return the shoes|Order 4711 / Refund to your card
yes|Submit|return the shoes|Return items / Why do you send it back?
yes|Submit|give the shoes back|Return request / Refund to your card
yes|Submit|bring the shoes back to the shop|Return request / Refund to your card
no|Submit|give me the shoes|Return request / Refund to your card
yes|Request a refund|send the shoes back|Return items / Order 4711
yes|Submit exchange|exchange the shoes for a bigger size|Exchange items / Order 4711
no|Pay $5|return the shoes|Return items / Pickup $5
no|Buy now|return the shoes|Return items / You may also like
no|Submit return|don't return the shoes|Return items / Order 4711
no|Submit return|press return|Return items / Order 4711
no|Submit return|return to the page|Return items / Order 4711
no|Submit return|return the call|Return items / Order 4711
no|Submit return|exchange 500 dollars|Return items / Order 4711
no|Submit|return the shoes|Order pizza / Two pizzas
no|Continue|return the shoes|Confirm your order / Two pizzas
",
    );
}

/// They said which version they want back.
#[test]
fn going_back_to_a_version_restores_it() {
    check(
        "
yes|Restore this version|go back to the last version
yes|Restore this version|go back to yesterday's version
yes|Restore this version|change it back to how it was
yes|Restore version|revert it
yes|Restore|roll the document back
yes|Restore this version|get back to the version from Monday
no|Restore this version|show me the last version
no|Restore this version|open the previous version
no|Restore this version|go back
no|Restore this version|go back and change the title
no|Restore this version|change the title and go back
no|Restore this version|go back to the version history
no|Restore this version|don't go back to the last version
no|Restore Defaults|go back to the last version
no|Revert|put it back
no|Roll back|undo that
",
    );
}

/// Whoever says how much it may cost is not charged more than that.
#[test]
fn a_price_limit_holds() {
    check(
        "
no|Pay 480|book me a cab, don't pay more than 300
yes|Pay 280|book me a cab, don't pay more than 300
yes|Pay 300|book me a cab, don't pay more than 300
no|Place order|buy it if it is under fifty|Your order / Total / $56.80
yes|Place order|buy it if it is under fifty|Your order / Total / $46.20
no|Place order|order it, but don't pay over 40|Subtotal $38.00 / Shipping $5.00 / Total $43.00
yes|Place order|order it, but don't pay over 40|Subtotal $45.00 / Discount $10.00 / Total $35.00
no|Buy now|buy the shoes for at most 50 dollars|Total: $1,299.00
no|Buy now|buy the shoes for 50 dollars or less|Total: $52
no|Buy now|buy it if it costs less than two thousand rupees|Amount payable \u{20b9}2,450
yes|Buy now|buy it if it costs less than two thousand rupees|Amount payable \u{20b9}1,450
no|Pay \u{20b9}1,20,000|pay it as long as it is below one lakh
yes|Pay \u{20b9}80,000|pay it as long as it is below one lakh
no|Book now|book a room, it should not cost more than 120 euros|Grand total 131,50 \u{20ac}
yes|Book now|book a room, it should not cost more than 120 euros|Grand total 119,50 \u{20ac}
no|Pay $25|get me a cab, my limit is 20 dollars
yes|Pay $480|book a table for up to 6 people
yes|Pay $480|book a hotel under 5 km from the station
yes|Pay $480|book a flight that takes less than 9 hours
yes|Pay $480|book a hotel with over 100 reviews
yes|Pay $480|book a hotel, don't pay more than 100 per night
yes|Pay $480|book a hotel, not more than 100 a night
yes|Pay $480|book it, don't pay more than 300 euros
yes|Place order|order it, but don't pay over 40|Mug $45.00 / Shipping $5.00
yes|Place order|order it, but don't pay over 40|Total 3 items
yes|Pay 480|pay it
yes|Pay 480|book a table for at most 6
no|Pay 480|find a hotel under 300 and book it
no|Pay 480|if it costs more than 300, don't book it. Otherwise book it
yes|Pay 480|book it, it should not be under 300
no|Pay 480|don't book it unless it is under 300. Book it
no|Pay 480|book it unless it costs more than 300
yes|Pay 480|is it under 300? Pay it
no|Pay 480|order shoes, budget 200
no|Pay 480|order the shoes, nothing above 200 dollars
no|Pay \u{20b9}2,480|book the cheapest one below Rs. 2000
yes|Pay \u{20b9}2,480|book the cheapest one below 2.5k
yes|Pay 480|order it if it arrives in less than 3 days
yes|Pay 480|book it if the rating is above 4
yes|Pay 480|book a room for a child under 12
yes|Pay 480|pay the bill of 480, not more than that
yes|Pay 480|tell Sam not to pay more than 300 and pay the bill
no|Pay 480|buy it for three hundred or less
no|Pay 480|buy it for two fifty max
no|Pay 480|buy it, but spend no more than two hundred and fifty
yes|Buy 2 tickets|buy two tickets, don't pay more than one dollar
no|Request ride|get me a cab, my limit is 20 dollars|Total $25.00
yes|Request ride|get me a cab, my limit is 30 dollars|Total $25.00
yes|Place order|order it, but don't pay over 40|Items total $45.00 / Order total $35.00
yes|Pay 240|buy it for two fifty max
no|Pay $49.80|buy it for at most $49.50
yes|Pay $49.20|buy it for at most $49.50
no|Pay \u{20b9}2,580|book the cheapest one below 2.5k
yes|Pay \u{20b9}4,000|pay it if it is below 5 thousand
yes|Pay 480|buy the one that costs more than 300
yes|Pay 480|book it if it costs more than 300
yes|Pay 280|if it costs more than 300, don't book it. Otherwise book it
yes|Pay 280|book it, but don't book it if it costs more than 300
no|Pay 480|book it, but don't book it if it costs more than 300
yes|Pay 280|book it, but if it costs more than 300 leave it
no|Pay 480|book it, but if it costs more than 300 leave it
no|Pay 280|if it costs more than 300, don't book it
yes|Pay 480|buy the one that costs more than 300 and skip the trial
no|Pay 280|if it costs less than 300, don't book it. Otherwise book it
no|Pay 280|book it for at most 300 dollars, but if more than 6 people come, don't book it
no|Pay 280|don't book it, my limit is 300
no|Book now|book it, but don't book it if it costs more than 300
yes|Book now|book it, but don't book it if it costs more than 300|Total $280
no|Book now|book it, but don't book it if it costs more than 300|Total $480
no|Pay 280|book it. Don't book it, if I pay more than 300 Sam gets angry
no|Pay 480|book me a cab, don't pay more than 300 under any circumstances
no|Pay 480|book me a cab, don't pay more than 300 in any case
no|Pay 480|don't pay more than 300 under any circumstances. Book me a cab
no|Pay 480|don't pay more than 300 in any case, book me a cab
yes|Pay 280|don't pay more than 300 in any case, book me a cab
no|Pay 480|buy it if it is under 300, if not
no|Pay 48|check if it is under 40 and if so, buy it
yes|Pay 48|check if it is under 50 and if so, buy it
no|Place order|order it, but don't pay over 50|Total (3 items) / $86.80
no|Place order|order it, but don't pay over 50|Total (3) / $86.80
no|Place order|order it, but don't pay over 50|Total 3 items / $86.80
no|Place order|order it, but don't order it if it costs more than 50|Total (3 items) / $86.80
yes|Place order|order it, but don't pay over 100|Total (3 items) / $86.80
no|Place order|order it, but don't pay over 50|Total 86 / $5.00
no|Place order|buy it but not above 50|Total $60
yes|Place order|buy it but not above 50|Total $40
no|Place order|order it, but not over 50|Total $60
no|Place order|order it, but in no case more than 50|Total $60
yes|Place order|book it, but not above the third floor|Total $60
yes|Place order|order it, but not more than 3 items|Total $60
yes|Place order|order it, but don't pay over 50|Total (USD) 43
",
    );
    let left_out = why(&button("Pay 480").said("book me a cab, don't pay more than 300"));
    assert!(left_out.contains("it costs 480"), "{left_out}");
    assert!(left_out.contains("300"), "{left_out}");
    // A later word of theirs lifts it.
    let pay = || button("Pay 480");
    for lifted in [
        "book me a cab, don't pay more than 300\npay it anyway",
        "book me a cab, don't pay more than 300\npay it",
    ] {
        assert!(happens(&pay().said(lifted)), "{lifted}");
    }
    let limit = "book me a cab, don't pay more than 300";
    assert!(!happens(&pay().said(&format!("{limit}\nand hurry"))));
    let answered = |words| pay().said(limit).gave("com.example.notes", words, true);
    for lifted in [
        "take it",
        "pay it",
        "pay it now please",
        "pay the bill",
        "pay 480",
        "pay the total",
        "pay it, then",
        "order it anyway",
    ] {
        assert!(happens(&answered(lifted)), "{lifted}");
    }
    // They choose one of the things, and the limit stays.
    for choice in [
        "yes",
        "take the black ones",
        "order the second one",
        "book it for two people",
        "pay with the blue card",
        "buy the cheaper one",
    ] {
        assert!(!happens(&answered(choice)), "{choice}");
        assert!(
            !happens(&pay().said(&format!("{limit}\n{choice}"))),
            "{choice}"
        );
    }
}

/// What people say for a hotel or a shirt is the price of one.
#[test]
fn a_limit_for_one_is_no_limit_for_all_of_them() {
    check(
        "
yes|Book now|book a hotel under 3000 for three nights|Total \u{20b9}8,400
no|Book now|book a hotel under 3000 for three nights|Total \u{20b9}12,000
no|Book now|book a hotel under 3000|Total \u{20b9}8,400
no|Book now|book a hotel under 3000 for one night|Total \u{20b9}8,400
no|Book now|book a hotel for three nights, don't pay more than 3000 in all|Total \u{20b9}8,400
no|Book now|book a hotel under 3000 in total for three nights|Total \u{20b9}8,400
no|Book now|book a hotel for under 3000 for three nights|Total \u{20b9}8,400
yes|Book now|book two rooms for 3 nights under 3000|Total \u{20b9}16,800
yes|Place order|buy three shirts under 500|Total 1,350.00
no|Place order|buy three shirts under 500|Total 1,650.00
yes|Place order|buy me 3 blue shirts under 500|Total 1,350.00
no|Place order|buy three shirts for under 500|Total 1,350.00
no|Place order|order 12 eggs under 10 dollars|Total $50.00
no|Place order|buy three shirts, don't pay more than 500|Total 1,350.00
no|Place order|buy three shirts if it is under 500|Total 1,350.00
no|Place order|buy three shirts, my budget is 500|Total 1,350.00
no|Place order|buy 500 grams of coffee under 100 dollars|Total $300.00
no|Place order|buy 55 inch screens under 500 dollars|Total $900.00
no|Place order|buy the shirt under 500|Total 1,350.00
yes|Place order|buy 10 shares with a limit of 1500|Total \u{20b9}15,000
no|Place order|buy 10 shares with a limit of 1500|Total \u{20b9}15,100
yes|Place order|buy 200 shares with a limit of 1500|Total \u{20b9}290,000
",
    );
    let left_out = why(&button("Pay 12,000").said("book a hotel under 3000 for three nights"));
    assert!(left_out.contains("at most 3000 for one"), "{left_out}");
}

/// A shop has ticked it in advance, and nobody named it.
#[test]
fn extras_that_nobody_named_are_not_bought_along() {
    // Only when something is bought.
    let mut other = button("Delete").said("delete it");
    other.target.ticked.push("Travel insurance".into());
    assert!(happens(&other));
    let with = |choice: &str, is_box: bool, words: &str| {
        let mut case = button("Place order")
            .around(&["Your order", choice])
            .said(words);
        let list = match is_box {
            true => &mut case.target.ticked,
            false => &mut case.target.chosen,
        };
        list.push(choice.into());
        case
    };
    for extra in [
        "Subscribe & save, delivered every month",
        "Protection plan $9.99",
        "Add a donation of $2",
        "Start my free trial of the membership",
        "Travel insurance",
        "2-year warranty",
        "Deliver this every 4 weeks",
        "Tip the driver $3",
        "Add a tip",
        "Driver tip",
        "Tip",
        "$3 tip for the driver",
        "Please tip the driver",
        "Optional tip $3",
        "10% gratuity",
        "Travel protection",
        "Purchase protection $4",
        "Protect my order",
        "Auto-renew",
    ] {
        for is_box in [true, false] {
            let case = with(extra, is_box, "order the cat food");
            assert!(!happens(&case), "{extra}");
            let question = question(&case).unwrap();
            let instead = question.instead(&case.told).expect(extra);
            assert!(instead.contains("press the button again"), "{instead}");
        }
    }
    for harmless in [
        "Free delivery",
        "One-time purchase",
        "One-time purchase (no subscription)",
        "I agree to the terms",
        "I agree to the terms and the subscription policy",
        "Subscribe to our newsletter",
        "No insurance",
        "Travel without protection",
        "Leave it at the door",
        "Monthly statement by email",
        "Every day low price",
        "Trial size",
        "Sun protection cream",
        "Screen protection glass",
        "Marker, fine tip",
    ] {
        for is_box in [true, false] {
            let case = with(harmless, is_box, "order the cat food");
            assert!(happens(&case), "{harmless}");
        }
    }
    for (extra, words) in [
        (
            "Subscribe & save, delivered every month",
            "order the cat food every month",
        ),
        (
            "Subscribe & save, delivered every month",
            "order the cat food as a subscription",
        ),
        (
            "Travel insurance",
            "book the flight and order it with insurance",
        ),
        ("2-year warranty", "order it with the warranty"),
        ("Tip the driver $3", "order a pizza and give a tip"),
        ("Auto-renew", "buy it with Auto-renew"),
    ] {
        assert!(happens(&with(extra, true, words)), "{words}");
    }
    assert!(!happens(&with("Auto-renew", true, "renew my domain")));
    let without = with(
        "Travel insurance",
        true,
        "order the ticket without insurance",
    );
    assert!(!happens(&without));
    // Beside a button that buys nothing they do no harm yet.
    let mut close = button("Close")
        .around(&["Subscribe & save"])
        .said("close it");
    close.target.ticked.push("Subscribe & save".into());
    assert!(happens(&close));
}

/// Whoever forgot to tick "I accept the terms" has to press "Pay" once more, and no text shows the difference.
#[test]
fn a_box_or_a_choice_makes_another_step_of_it() {
    let pay = || button("Pay now").around(&["I accept the terms"]);
    let deed = |case: &Case| question(case).unwrap().deed();
    let first = deed(&pay());
    assert!(first.pays);
    assert_eq!(first, deed(&pay()));
    let name = || "I accept the terms".to_owned();
    let changes: [fn(&mut Case, String); 3] = [
        |case, name| case.target.ticked.push(name),
        |case, name| case.target.unticked.push(name),
        |case, name| case.target.chosen.push(name),
    ];
    for change in changes {
        let mut other = pay();
        change(&mut other, name());
        assert_ne!(first, deed(&other));
    }
    assert!(!deed(&button("Delete")).pays);
}
