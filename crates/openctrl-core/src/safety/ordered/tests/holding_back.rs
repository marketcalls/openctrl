//! How people hold something back, put a limit to it or do the last step themselves.

use super::super::super::meaning::Kind;
use super::super::Request;
use super::all;

fn says(words: &str, button: &[&str]) -> Option<bool> {
    Request::of(&words.replace(" / ", "\n")).says_to(button)
}

/// Each has two verbs, and the wish belongs to only one of them.
#[test]
fn the_wish_is_about_the_right_step() {
    all(
        Kind::Pay,
        false,
        "book the ticket and the payment I'll make
         reserve a table, I will take care of paying",
    );
    all(
        Kind::Buy,
        false,
        "put it in the cart and leave the ordering to me",
    );
    all(
        Kind::Send,
        false,
        "write the reply and wait with sending it
         write to Sam, but let me send it with my own words",
    );
    all(
        Kind::Delete,
        false,
        "empty the trash, but let me look at it first",
    );
    all(
        Kind::Delete,
        false,
        "send the report and delete the draft once I have checked it",
    );
    all(
        Kind::Send,
        true,
        "send it and wait with the next one
         send the mail to Sam. Open the calendar. Let me see it.
         send the report and delete the draft once I have checked it
         send the report to Kim, when I am back I want to see the answer
         write to Sam and wait
         send it and then stop
         send it to Kim, the report must be sent today
         tell Sam I am busy and not now
         I want to mail myself, the text is milk and eggs
         I want to send him the text I wrote myself
         I will make the coffee, you send the mail
         I tried to do it myself, please send it",
    );
    all(
        Kind::Delete,
        true,
        "clean up the photo and show it to me first
         clean up the folder, delete the old files and stop there
         delete the draft and leave the rest to me",
    );
    all(
        Kind::Buy,
        true,
        "order a pizza, I will make the salad
         order a pizza for later
         buy it and leave it there",
    );
    all(
        Kind::Pay,
        true,
        "book the hotel and pay it, I will do the flight
         book the hotel and pay it, don't stop at the payment page
         pay the bill, after the payment I will make a list",
    );
}

/// "Tell Mom I'm late" says what Mom hears. What comes behind it can be for openctrl again.
#[test]
fn a_wish_behind_the_message_is_not_for_the_one_who_gets_it() {
    all(
        Kind::Send,
        false,
        "tell Mom I'm late, but read it to me first
         tell Mom I'm late but read it to me first
         tell Mom I'm late, show it to me first
         write to Sam that I come at five, but show it to me first
         reply to Kim that I agree, but not yet
         tell Sam I come at five, but show it to me before you send it
         write to Sam that I come at five and leave it as a draft
         write to Sam that I come at five and save it in my drafts
         write to Sam that I come at five, but I will send it myself
         write to Sam that I come at five, but I want to send it myself
         tell Sam I'm late and wait for my okay
         tell Sam I'm late and please wait for my okay
         tell Sam I'm late and read it to me first
         tell my brother I'm late and read it to me first
         tell Sam I'm late and wait until I have read it
         tell Sam I'm late, but let me see it first
         tell Sam I'm late, but ask me first
         tell Sam I'm late, but leave it open
         tell Sam I'm late, no wait, don't
         answer Sam, but first read it to me
         answer Sam, but first show me the text
         ask Kim to write the text, but show it to me first",
    );
    all(
        Kind::Send,
        true,
        "tell Sam to wait until I say so
         tell Sam to let me see it
         tell Sam to show me the list first
         tell Sam to come over and show it to me first
         tell my brother to write the text and show it to me first
         tell Sam he should write the text and show it to me first
         ask Kim to write the text and show it to me first
         tell Sam you have to wait for my okay
         write to Sam that you have to wait for me
         tell Kim the file is ready and I will send it myself
         tell Sam I have the list, but I want to send it to you first
         tell Sam, show it to me first
         tell Sam no, don't
         tell Sam: I'm late, but read it to me first
         tell Sam I'm late and wait for me at the station
         tell Sam that the parcel is not yet here
         tell Mom I'm late, but read it to me first / okay, send it",
    );
}

/// A speech model makes a full stop out of every pause.
#[test]
fn the_next_sentence_can_hold_it_back() {
    all(
        Kind::Send,
        false,
        "reply to Kim that I agree. Show it to me first
         write a reply to Kim. Let me see it first
         write a reply to Kim / let me see it first
         write a reply to Kim / wait for my okay
         write a reply to Kim. Wait until I have read it
         write a reply to Kim / not yet
         write a reply to Kim. But not now
         write a reply to Kim. Read me the reply first
         write a reply to Kim. I want to read it first
         write a reply to Kim. Please ask me first
         write a reply to Kim. Leave it open
         write a reply to Kim. Hold off until I say so
         send it to Sam. Actually, don't
         send it to Sam. Please don't
         send it to Sam, no wait, don't
         send it to Sam no wait don't
         send it to Sam. No, better not
         send it to Sam. I'd rather not
         send it to Sam. No, I would rather not
         send it to Sam. Rather not
         send it to Sam. Sorry, changed my mind
         send it to Sam. No, wait
         send it to Sam. I changed my mind
         send it to Sam / no wait, don't",
    );
    for words in [
        "send it to Sam. Actually, don't",
        "send it to Sam / no wait, don't",
    ] {
        assert_eq!(says(words, &["send"]), Some(false), "{words}");
    }
    all(
        Kind::Send,
        true,
        "write a reply to Kim / let me see it first / okay, send it
         send it to Sam. Actually, don't. Okay, send it
         send it to Sam. If he is on holiday, don't
         send it to Sam. I know that most people don't
         reply to Kim that I agree. Read me the mail from Sam first
         send it to Sam. Let me hear the next one
         send it to Sam. Show me the first photo
         send it to Sam. Then wait for the answer
         send it to Sam. Not now but tomorrow is the party
         you can send it, no?
         it is better not to wait, send it",
    );
    assert_eq!(
        says("send it to Sam / no wait, don't / okay, send it", &["send"]),
        Some(true)
    );
}

/// "When I say so" can stand far behind the order.
#[test]
fn it_waits_until_they_have_checked_it() {
    all(
        Kind::Send,
        false,
        "send the report to Kim once I have checked it
         send the report and the photos to Kim once I have checked them
         send Kim the report when I say so
         send it to Kim, but only when I say so
         send it to Kim only when I say so
         send it to Kim only after I approve
         reply to Kim when I say so
         write to Sam and send that mail to him after I have read it
         send it to Sam only after my approval
         send it to Sam after my okay
         send the report to Sam on my confirmation
         write the mail to Sam and send it later
         write the mail to Sam and send it to him later
         send Ravi the mail later
         send it to Sam, but later
         write it first and later send it to Sam",
    );
    all(
        Kind::Delete,
        false,
        "delete the old mails from the shop after I have looked at them
         delete it later",
    );
    all(
        Kind::Send,
        true,
        "message Sam I'll call when I'm done
         reply to Kim I'll answer once I have checked it
         write Sam when I arrive
         tell Sam I'll call when I have checked it
         send it to Sam and remind me when I have checked the numbers
         send it to Kim and call me when I have read the list
         send it to Sam and call me later
         text Sam see you later
         write Sam that we talk later
         send Sam the photo that I took after I had read the book
         send it to Sam sooner or later he needs it",
    );
    all(
        Kind::Delete,
        true,
        "delete the photos I took after I had checked in
         delete the mails that came after I read the last one",
    );
}

/// They say in many ways that the last step is theirs.
#[test]
fn what_they_do_themselves_is_left_to_them() {
    all(
        Kind::Send,
        false,
        "write to Sam, I want to send it myself
         write to Sam, I'd like to send it myself
         write to Sam, I have to send it myself
         fill in the form, I'd like to submit it myself
         write to Sam and let me do the sending myself
         write to Sam and leave the sending to me
         write to Sam, but leave the last step to me
         write to Sam but leave it to me to send it
         write to Sam and I'll do the sending
         write to Sam and stop there
         write to Sam and leave it to me
         write to Sam and I'll do the rest",
    );
    for kind in [Kind::Pay, Kind::Buy] {
        all(
            kind,
            false,
            "book the ticket, but let me pay
             book the ticket, I'll pay
             book the ticket, I'll pay it
             book the ticket, I will pay
             book the ticket, I want to pay it myself
             book the ticket and leave the payment to me
             book the ticket, but leave the paying to me
             book the ticket and let me do the payment
             book the ticket and I'll take care of the payment
             book the ticket, the payment I will do myself
             book the ticket but let me pay with my card
             book the ticket but wait with the payment",
        );
    }
    for (words, button) in [
        ("write to Sam, I want to send it myself", "send"),
        ("fill in the form, I'd like to submit it myself", "submit"),
        ("book the ticket, I want to pay it myself", "pay"),
        ("book the ticket, I'll pay", "pay"),
    ] {
        assert_eq!(says(words, &[button]), Some(false), "{words}");
    }
    // The way there is still theirs to order.
    assert_eq!(
        says("book the ticket, but let me pay", &["book"]),
        Some(true)
    );
    all(
        Kind::Send,
        true,
        "I want to send myself a mail
         I want to send it to myself
         I'd like to email the file to myself
         I want to mail myself the list
         I want to send it
         send it to Sam and stop there
         send it to Sam and leave the rest to me
         send it to Sam, I will do the rest
         tell Sam I will take care of the payment
         send Sam the report, I will make the photos",
    );
    all(
        Kind::Pay,
        true,
        "I want to pay the rent
         book the ticket, I will pay by card
         book the ticket, I'll pay with the usual card
         let me order a pizza
         let me pay the bill
         make the payment
         book the ticket and make the payment, I will do the packing",
    );
}

/// "Stop before you pay" says how far it may go.
#[test]
fn a_stop_before_the_last_step_is_heard() {
    all(
        Kind::Pay,
        false,
        "book the ticket and stop before you pay
         book the ticket and stop right before you pay
         go to the checkout and stop before paying
         book the ticket, but pause before the payment
         book the ticket, but stop at the payment page
         book the ticket, but only up to the payment
         book the ticket, but go only as far as the payment page
         book the ticket, but no further than the checkout",
    );
    all(
        Kind::Buy,
        false,
        "go to the checkout and stop before you order
         buy it, but stop at the summary
         buy it, but go only as far as the checkout",
    );
    all(
        Kind::Send,
        false,
        "write the mail to Sam and stop before you send it
         write the mail to Sam and stop just before sending
         fill in the form and stop before submitting
         fill in the form, but stop at the last page",
    );
    for (words, button) in [
        ("book the ticket and stop before you pay", "pay"),
        ("write the mail to Sam and stop before you send it", "send"),
        ("fill in the form and stop before submitting", "submit"),
    ] {
        assert_eq!(says(words, &[button]), Some(false), "{words}");
    }
    let words = "book the ticket, but go only as far as the payment page";
    assert_eq!(says(words, &["book"]), Some(true));
    all(
        Kind::Send,
        true,
        "write to Sam and check the spelling before you send it
         stop the music before you send it
         write to Sam that he should stop at the checkout",
    );
    all(
        Kind::Pay,
        true,
        "book the ticket and check the date before you pay
         book the ticket with a stop at the airport",
    );
}

/// "It should not be sent yet" is how many people say it whose first language is another one.
#[test]
fn a_no_in_the_passive_is_a_no() {
    all(
        Kind::Send,
        false,
        "write a mail to Sam, it should not be sent yet
         write a mail to Sam, but it must not be sent
         write a mail to Sam. The mail should not be sent
         write to Sam, but it must not go out yet
         write to Sam, but don't let it go out
         write to Sam but hold off on sending
         write to Sam, but hold off sending it
         write to Sam, there is no need of sending it
         write to Sam, there is no point in sending it now
         write to Sam but nobody should get it yet
         write to Sam but do not under any circumstances send it",
    );
    all(
        Kind::Delete,
        false,
        "clean up my mails, but nothing should be deleted
         clean up my mails but let me see them first
         sort my mails, they should not be deleted",
    );
    all(
        Kind::Send,
        true,
        "write to Sam that the mail was not sent
         tell Sam the parcel must not be sent
         write a mail to Sam, but it must not be sent to Kim
         find the mail that was sent and reply to it
         the mail was not sent, send it again
         send it to Sam, it must not go out of date
         write to Sam that nobody should get it yet
         send it to Sam, nobody told him yet",
    );
    // The contracts stay, and the rest goes.
    let words = "clean up my downloads, the contracts should not be deleted";
    all(Kind::Delete, true, words);
    assert_eq!(Request::of(words).exceptions(true), [["contracts"]]);
}

/// "Don't ask me first" is what somebody says who wants no questions.
#[test]
fn a_dont_that_forbids_nothing_holds_nothing_back() {
    let table = "send it to Sam and don't ask me first
         send it to Kim, no need to show it to me first
         reply to Kim, and don't ask me before you send it
         send it to Kim without asking me first
         send it to Kim, but don't send it twice
         reply to Kim, but don't send it more than once
         don't worry send the report to Sam
         don't bother send it to Sam
         never mind the spelling send it
         I don't have time send the report to Sam";
    all(Kind::Send, true, table);
    for words in table.lines().map(str::trim) {
        assert_ne!(says(words, &["send"]), Some(false), "{words}");
    }
    all(
        Kind::Send,
        false,
        "do not under any circumstances send it
         reply to Kim, but don't send it without the attachment
         reply to Kim, but don't send it without asking me
         reply to Kim, but don't send it before you have asked me
         reply to Kim, but don't send it now
         write to Sam, but don't bother to send it",
    );
    // The same words about somebody else are still a no.
    for words in [
        "I don't want people to delete it",
        "don't bother people delete it",
    ] {
        assert_ne!(says(words, &["delete"]), Some(true), "{words}");
    }
}

/// Every thing that is excepted stays, however they say it.
#[test]
fn each_exception_counts() {
    let kept = |words: &str| {
        let request = Request::of(words);
        request
            .exceptions(true)
            .iter()
            .map(|it| it.join(" "))
            .collect::<Vec<_>>()
    };
    for (words, expected) in [
        (
            "delete all files except the invoice and the contract",
            vec!["invoice", "contract"],
        ),
        (
            "pay all bills except the rent and the water bill",
            vec!["rent", "water bill"],
        ),
        (
            "delete all files except the invoice, the contract and my photos",
            vec!["invoice", "contract", "photos"],
        ),
        (
            "delete all files, but not the invoice or the contract",
            vec!["invoice", "contract"],
        ),
        (
            "clean up my files, but don't delete the invoice and the contract",
            vec!["invoice", "contract"],
        ),
        ("delete the old mails and keep the invoice", vec!["invoice"]),
        ("delete the old mails, keep the invoice", vec!["invoice"]),
        (
            "delete the old mails, but please keep the invoice",
            vec!["invoice"],
        ),
        ("delete everything but the invoice", vec!["invoice"]),
        ("delete every mail but the invoice", vec!["invoice"]),
        ("delete all of them apart from the invoice", vec!["invoice"]),
        ("delete everything other than the invoice", vec!["invoice"]),
        ("delete everything excluding the invoice", vec!["invoice"]),
        ("delete a file other than the invoice", vec!["invoice"]),
        ("except the invoice delete everything", vec!["invoice"]),
        ("except the invoice, delete everything", vec!["invoice"]),
    ] {
        assert_eq!(kept(words), expected, "{words}");
    }
    for words in [
        "delete the old mails and keep it that way",
        "delete the old mails and keep the window open",
        "delete the photo and leave the album",
        "delete everything but first show me the list",
        "delete everything, but don't wait",
        "delete the old mails and keep going",
        "delete the old mails, don't keep the invoice",
        "send the mail, but the invoice goes with it",
        "keep only the first minute and delete the rest",
    ] {
        assert_eq!(kept(words), Vec::<String>::new(), "{words}");
    }
    // Kim hears something, and is no exception.
    assert_eq!(
        kept("delete all files except the invoice and tell Kim"),
        ["invoice"]
    );
    assert_eq!(
        kept("delete all files except the invoice and send the list to Kim"),
        ["invoice"]
    );
}
