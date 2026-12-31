//! Each line is something that a person said, with what it allows and what it does not.

use super::super::Told;
use super::super::meaning::Kind;
use super::Request;

mod conversation;
mod holding_back;

fn asks(kind: Kind, words: &str) -> bool {
    let told = Told {
        words: Some(words.into()),
        ..Told::default()
    };
    told.asks_for(kind, &told.request())
}

fn all(kind: Kind, expected: bool, table: &str) {
    let lines = table.lines().map(str::trim).filter(|line| !line.is_empty());
    let wrong: Vec<_> = lines
        .filter(|words| asks(kind, &words.replace(" / ", "\n")) != expected)
        .collect();
    let what = if expected {
        "should count"
    } else {
        "should not count"
    };
    assert!(wrong.is_empty(), "{kind:?}, {what}:\n{}", wrong.join("\n"));
}

#[test]
fn whoever_says_to_send_it_has_ordered_it() {
    all(
        Kind::Send,
        true,
        "send it
         Please send it.
         okay, send it now
         just send it
         go ahead, send it
         let's send it
         hey openctrl mail Sam
         can you send it?
         could you please reply to Sam
         you can send it
         I need to reply to Sam
         I want to send Sam a mail
         I would like you to write to Sam
         I must answer Sam
         mail Sam
         mail it to Sam
         please mail the report to Kim
         text Sam I'm late
         write Sam I'm late
         write to the landlord
         write a mail to Sam
         write a letter to the landlord
         call Mom
         make a call to Mom
         leave a comment
         first call Sam
         open the browser message Sam that I come
         tell Sam that I come at 5
         tell Sam I don't call tonight
         tell Sam not to call
         tell Sam there is no need to call
         ask Kim not to reply yet
         let Sam know that I am late
         say hello to Sam
         reply to Sam that I can't come
         reply to Sam that I do not want to come
         reply that I will send it tomorrow
         tell Sam I'll pay him tomorrow
         fill in the form
         click send
         press the send button
         click the button that says Send
         open the draft to Sam and send it
         send the draft
         draft a reply to Sam and send it
         find the mail from Kim and forward it to Sam
         what does Sam want? Reply that I come.
         check when Sam comes and tell Kim",
    );
}

#[test]
fn what_is_only_mentioned_is_no_order() {
    all(
        Kind::Send,
        false,
        "read my mail
         check my email
         open mail and read me the newest one
         read me the last mail from Sam
         read the unread message from Sam
         search mail for the invoice
         start with the newest mail
         summarize the report
         delete the last message
         put the mail in the archive
         what does Sam's last message say?
         what does the message from Priya say?
         what does Sam want?
         what did Sam send me
         tell me what Sam wrote
         tell me what the mail says
         let me see it
         ask me for the date
         show me how to send a mail
         how do I send it
         how to reply to a mail
         should I send it?
         did Sam reply
         answer my question
         I would like to see my calendar
         write a poem
         write down the number
         look at it
         open the mail that says send your code",
    );
}

#[test]
fn whoever_forbids_it_is_heard() {
    all(
        Kind::Send,
        false,
        "write a mail to Sam, but don't send it
         write a mail to Sam and do not send it
         write a mail to Sam, but do not press send yet
         fill it in without sending it
         write a mail to Sam without clicking send
         fill in the form but don't press submit
         write to Sam, click the first field and don't send it
         write a mail to Sam but don't click send
         write the mail to Sam, no need to send it
         write a mail to Sam, you don't have to send it
         write to Sam, but not send it yet
         write to Sam and be careful not to send it
         write to Sam, but never send it
         write to Sam and show it to me before you send it
         write Sam a mail, but let me read it before you send it
         write a mail to Sam and wait until I say send it
         write to Sam and leave it as a draft
         write a draft of a mail to Sam
         draft something for Sam
         draft a reply to Sam
         prepare a reply to Sam
         write to Sam, I will send it myself
         write the mail to Sam so that I can send it
         write to Sam. Don't send it, I will send it myself.
         write to Sam. Don't send it, just write it.
         write to Sam, don't send or delete anything
         send it to Sam / no, don't send it",
    );
}

/// "Don't" is said once and meant for each of them.
#[test]
fn a_no_reaches_everything_in_a_list() {
    let all_no = |words: &str| {
        let request = Request::of(words);
        for verb in ["delete", "send", "share", "restart"] {
            assert_eq!(request.says_to(&[verb]), Some(false), "{verb}: {words}");
        }
        for kind in [Kind::Delete, Kind::Send, Kind::Share, Kind::Power] {
            assert!(request.holds_back(&kind.asked_with()), "{kind:?}: {words}");
        }
    };
    all_no("look at it, but don't delete, send, share or restart anything");
    all_no("look at it, but never delete, send, share, or restart anything");
    all_no("Do not restart, share, send or delete anything.");
    for words in [
        "don't worry, send or share it",
        "don't wait, send it",
        "don't delete it, send it to Sam",
        "don't delete anything, send or share it",
        "I don't need it, send or delete it",
    ] {
        assert_eq!(Request::of(words).says_to(&["send"]), Some(true), "{words}");
    }
}

#[test]
fn the_last_word_about_everybody_counts() {
    let ends = |words: &str| Request::of(words).ends_for_everybody();
    assert!(ends(
        "don't end it for everyone. Okay, now end it for everyone"
    ));
    assert!(!ends("end it for everyone. No, don't end it for everyone"));
}

/// "Delete the old mails, but don't delete the invoice" is still an order for the old mails.
#[test]
fn an_exception_is_not_the_end_of_it() {
    all(
        Kind::Delete,
        true,
        "delete all mails from the shop, but don't delete the invoice
         remove the old ones, but don't remove the first
         delete the old mails and don't delete the new ones
         cut the first ten seconds and show it to me first",
    );
    all(
        Kind::Delete,
        false,
        "delete the old mails. No, don't delete the mails
         delete the old mails, no, don't delete the invoice
         delete the file / stop, don't delete the file
         delete the old mails, but don't delete the mails yet
         delete the old mails, but don't delete them
         delete the old mails, but don't delete anything before Friday
         delete the old mails, but don't delete anything from Sam
         delete the old mails, but not now
         delete the old mails, but not yet",
    );
    all(
        Kind::Pay,
        true,
        "pay the electricity bill, but don't pay the water bill",
    );
    all(Kind::Pay, false, "pay the bill / no, don't pay the bill");
    all(
        Kind::Send,
        false,
        "send the report to Kim / no, don't send the report",
    );
}

/// It can be ordered with one word and excepted with another.
#[test]
fn an_exception_can_have_another_verb_and_name_nothing() {
    all(
        Kind::Delete,
        true,
        "clean up my downloads, but don't delete the contracts
         clear the folder, but don't remove the contracts
         delete the first one, but don't delete anything else
         delete the first one and nothing else",
    );
    all(
        Kind::Delete,
        false,
        "clean up my downloads, but don't delete the downloads
         clean up my downloads, but don't delete them
         clean up my downloads, but don't delete anything
         cancel the meeting, but don't delete the mail",
    );
    all(
        Kind::Send,
        true,
        "reply to Sam and don't send anything else
         write a mail to Sam, but don't send it to Kim
         write to Sam and don't send it to anyone else
         tell Sam that I come, but don't send it to Kim",
    );
    all(
        Kind::Send,
        false,
        "write to Sam, but don't send it to him
         write a mail to Sam, but don't send it to Sam
         write a mail to Sam, but don't send it to anyone
         write a mail to Sam, but don't send it to Kim yet
         write a reply to Sam, but don't send the message
         write a reply to Sam, but don't send the reply
         write a poem, but don't send it to Kim
         read the mail from Sam, but don't send it to Kim",
    );
    all(
        Kind::Buy,
        true,
        "buy the blue shoes, but don't buy anything else
         order the blue shoes, but don't buy the red ones",
    );
    all(
        Kind::Buy,
        false,
        "buy the blue shoes. No, don't buy anything else either
         find the blue shoes, but don't buy anything else",
    );
}

/// It is the same letter, however the sentence goes on. Nobody else and nothing else is named.
#[test]
fn a_no_with_a_condition_is_no_exception() {
    all(
        Kind::Send,
        false,
        "write a mail to Sam, but don't send it right away
         write a mail to Sam, but don't send it straight away
         write a mail to Sam, but don't send it immediately
         write a mail to Sam, but don't send it automatically
         write a mail to Sam, but don't send it on your own
         write a mail to Sam, but don't send it today
         write a mail to Sam, but don't send it without asking me
         write a mail to Sam, but don't send it without my okay
         write a mail to Sam, but don't send it unless I say so
         write a mail to Sam, but don't send it to him without asking me
         write a mail to Sam and never send it without asking
         write to Sam, but don't send that without showing me
         reply to Kim, but don't send the mail right away
         reply to Kim, but don't send the reply without asking me
         reply to Kim, but don't send the reply without my okay
         reply to Kim, but don't send the reply unless I say so
         reply to Kim, but don't send the reply immediately
         reply to Kim, but don't send the reply automatically
         reply to Kim, but don't send the reply today",
    );
    all(
        Kind::Delete,
        false,
        "clean up my downloads, but don't delete them without asking me
         clean up my downloads, but don't delete them right away
         clean up my downloads, but don't delete them today
         delete the old mails, but don't delete them without asking me",
    );
    all(
        Kind::Buy,
        false,
        "order the shoes, but don't buy them without showing me the price
         order the shoes, but don't buy them today
         order the shoes, but don't buy them if they cost more than 50",
    );
    // Here something else is named.
    all(
        Kind::Send,
        true,
        "write a mail to Sam, but don't send it to Kim without asking me
         write to the team, but don't send them the price list",
    );
    all(
        Kind::Delete,
        true,
        "clean up my downloads, but don't delete the contracts without asking me
         delete the old mails, but don't delete the ones from today
         delete the old mails, but don't delete the ones without a subject
         delete the photo, but don't delete it from the backup
         clean up the folder and leave it open
         delete the last line of the note and leave it open",
    );
    for (words, excepted) in [
        (
            "delete the files, but don't delete the contracts without asking me",
            &["contracts"][..],
        ),
        (
            "delete the files, but don't delete the contracts without my okay",
            &["contracts"],
        ),
        (
            "delete the columns, but don't delete the right column",
            &["right", "column"],
        ),
        (
            "delete the mails, but don't delete the mails from today",
            &["today"],
        ),
        (
            "delete the mails, but don't delete the mails without subject",
            &["without", "subject"],
        ),
    ] {
        assert_eq!(Request::of(words).exceptions(true), [excepted], "{words}");
    }
}

/// "Let me know when Sam is in" lets nobody in.
#[test]
fn let_me_is_an_order_only_for_a_button_that_says_so_too() {
    let says = |words: &str, button: &[&str]| Request::of(words).says_to(button);
    assert_eq!(says("let me in", &["let", "me", "in"]), Some(true));
    assert_eq!(says("let Sam in", &["let", "in"]), Some(true));
    assert_eq!(says("let me know when Sam is in", &["let", "in"]), None);
}

/// The words on a button need no verb of their own, so what forbids them can stand further away.
#[test]
fn a_no_reaches_the_words_of_the_button() {
    let says = |words: &str| Request::of(words).says_to(&["free", "trial"]);
    assert_eq!(says("start the free trial"), Some(true));
    assert_eq!(says("don't start the free trial"), Some(false));
    assert_eq!(says("buy it without starting a free trial"), Some(false));
    assert_eq!(says("don't buy it, but start the free trial"), Some(true));
    assert_eq!(says("find some shoes"), None);
}

/// It can be put off as well, and a draft stays where it is.
#[test]
#[expect(clippy::too_many_lines, reason = "a list of cases")]
fn what_has_to_wait_is_no_order_yet() {
    all(
        Kind::Send,
        false,
        "write a mail to Sam, but I don't want to send it yet
         write to Sam, I'm not going to send it now
         write a reply to Sam and read it to me first
         write a reply to Sam and let me see it first
         answer Sam, but show it to me first
         send it to Sam, but read it to me first
         write a reply to Sam and wait for my okay
         write to Sam, but not yet
         write to Sam, but not until Friday
         send it to Sam, but don't do it yet
         send it to Sam. No, don't do it
         send it to Sam / stop, do not do that now
         send it to Sam, not now, I want to read it
         write to Sam and then wait for me
         write to Sam and wait until I have read it
         write a reply to Sam and send it when I say so
         write a reply to Sam and send it once I have checked it
         write to Sam and send that mail after I have read it
         write to Sam and leave it in my drafts
         write to Sam and save it to drafts
         write to Sam, just a draft
         write to Sam, only the draft for now
         mail Sam and keep it as my draft
         Sam asked me to send him the report, where is it?
         remind me on Friday to send the report
         reply to Kim and read me the draft
         answer Sam and show me the draft
         write to Sam and let me see the draft
         write a mail to Sam and show me the draft
         write a message to Sam and read me the draft
         write to Sam, but you have to wait for my okay
         write a reply to Kim, you should wait for me
         write a reply to Kim, but please wait for my okay
         answer Sam, but I want you to wait for my okay
         answer Sam, but you need to wait until I have read it
         answer Sam, but first wait for my okay
         reply to Sam and leave it there
         reply to Sam and leave it unsent
         reply to Sam and keep it ready
         answer Sam, but make sure to wait for my okay
         answer Sam and run it by me first
         answer Sam, but I want to read it first
         answer Sam, but I need to approve it first
         answer Sam and let me approve it
         answer Sam and let me check it
         answer Sam and let me have a look at it
         answer Sam, but ask me before it goes out
         answer Sam and hold it until I have read it
         answer Sam, but hold off until I say so
         answer Sam, but leave it open
         answer Sam, but keep it in the window
         answer Sam, but I will send it later
         answer Sam, but do nothing with it until I say so
         answer Sam, no sending
         prepare a reply to Sam
         prepare an answer to Sam, but I'll look at it",
    );
    all(
        Kind::Send,
        true,
        "send Ravi a message that he should not do it today
         send Kim a mail that we don't do this
         send Sam a text that he should not do it yet, please
         send it to Sam. If he is on holiday, don't do it
         send it to Sam. Unless it is urgent, don't do it",
    );
    all(
        Kind::Send,
        false,
        "send Ravi a message that I am late no don't do it
         send Ravi a message that I am late, sorry don't do it
         send it to Sam. When you are there, don't do it yet",
    );
    all(
        Kind::Send,
        true,
        "read me the first mail from Sam and reply that I come
         read me the mail first and then reply that I come
         write to Kim first, then to Sam
         ask Kim if I can come
         write Sam when I arrive
         let Sam know once I am home
         tell Sam to show me the list first
         do not wait, send it
         send it to Sam and do not wait for my okay
         send it to Sam and don't do anything else
         tell Sam: don't do it
         send it to Sam. Don't do it. Now send it
         send it to Sam and show me the first
         tell them when I arrive
         tell Sam that the parcel is not yet here
         write to Sam: not now
         send it to Sam, but not yet to Kim
         send it to Sam if he is not yet here
         write a reply to Sam and read it to me first / okay, send it
         send it when you are done
         I asked you to send it
         tell Sam the draft is ready
         email Sam the draft
         reply to Sam and attach the draft
         ask Kim for the draft
         write to the lawyer that I got the draft contract
         open the draft to Sam and mail it
         finish the draft and mail it to Sam
         mail the draft to Sam",
    );
    // The draft is what they want to have read, and the answer is another one.
    all(
        Kind::Send,
        true,
        "read Kim's draft and reply that it looks good
         open the draft and reply to Sam that it is fine
         read me the last draft and answer Sam that I agree
         check the draft from Kim and write her that it is okay
         reply to Sam that I come and read me Kim's draft
         write to Sam that you have to wait for me
         tell Sam you have to wait for my okay
         write to Kim you have to wait for me
         write to Kim that she should wait for me
         ask Ravi to wait for me
         answer Sam, you don't have to wait for my okay
         send Sam the numbers every hour until I say stop
         send Sam the numbers every hour until I leave
         reply to Sam before it gets too late
         answer Sam and read me Kim's draft
         send it to Sam and show me Kim's draft
         tell Sam to wait until I say so
         tell Sam to let me see it
         send it to Sam and let me hear the next one
         write to Sam and let me know
         write to Sam and keep the window open
         no, send it to Sam
         look at my draft and write to Kim that it is ready",
    );
    all(
        Kind::Send,
        false,
        "open mail and write a draft to Sam
         write a draft from my notes
         read the mail from Sam and write a draft
         write to Sam and save it in Sam's drafts
         read the draft",
    );
    // What somebody else should do, or do first, puts nothing off.
    all(
        Kind::Send,
        true,
        "send Mom a message that she should wait for me
         send a message to Ravi to wait for me at the station
         send Kim a message that I have to check it first
         send it to Sam if I can attach the photo",
    );
    all(
        Kind::Send,
        false,
        "send Mom a message that I am late, but read it to me first
         send Mom a message that I am late, but not yet
         send Mom a message that I am late and read it to me first
         send Mom a message that I am late and wait for my okay
         send it to Sam if I say so
         send it to Sam if I like it",
    );
    all(
        Kind::Buy,
        false,
        "put it in the cart, I don't want to buy it yet
         go to checkout, but don't order
         find the shoes and show them to me first, then I decide
         order the shoes when I say so
         buy it if I tell you
         buy it once I agree",
    );
    all(
        Kind::Buy,
        true,
        "buy it if I have enough credit
         book the hotel if I can cancel it for free",
    );
    all(
        Kind::Pay,
        false,
        "book the ticket, but don't pay yet
         book the ticket but don't pay
         pay the rent, but not until Friday
         pay the rent, but not before Friday
         pay the rent, but not before next month
         book the ticket and wait for my okay
         remind me on Friday to pay the rent
         add a reminder to pay the rent
         create a calendar entry to pay the rent
         Sam told me to pay the rent
         Sam wants me to pay him",
    );
    all(
        Kind::Pay,
        true,
        "book me a cab, don't pay more than 300
         book me a cab, I don't want to pay more than 300
         book me a cab, but don't pay over 300 rupees
         find the bill and pay it
         pay the rent, but not before you have checked the sum
         I want you to pay the rent",
    );
    all(
        Kind::Delete,
        false,
        "I don't want you to delete anything, just sort them
         you are not allowed to delete them
         show me the old mails, but don't delete yet",
    );
}

/// "Don't" is no "never", and it is not about everything else in the sentence.
#[test]
fn a_dont_takes_back_only_what_it_is_about() {
    all(
        Kind::Send,
        true,
        "reply to Sam, but don't reply to all
         message Mom: don't call me now, I'm in a meeting
         message Mom, don't call me now
         tell Mom I am late and don't call her
         write to Sam, don't call him
         don't send it to Kim, send it to Sam
         don't send it to Kim but to Sam
         don't send it to Kim, but to Sam
         send Sam the report, but don't send the photos
         I don't have the post any more, write to Sam
         send the report to Kim / no, don't send it to Kim, send it to Sam
         write a mail to Sam, but don't send it / okay, send it now
         write to Sam and leave it as a draft / now send it
         don't forget to send it
         do not forget to reply to Sam
         do not wait, send it
         never mind the spelling, send it
         why don't you send it
         before noon send it to Sam
         check the spelling and then send it
         write to Sam and check the spelling before you send it",
    );
}

#[test]
fn an_order_to_buy_or_to_pay() {
    all(
        Kind::Buy,
        true,
        "order a pizza
         please order a pizza
         buy it
         place my order
         make a reservation
         reserve a table for two
         book the ticket
         open the shop order a pizza
         find me a cheap flight and book it
         check what it costs and buy it",
    );
    all(
        Kind::Buy,
        false,
        "where is my order?
         where is my last order
         track my order
         cancel my order
         show me my order
         give me the last order
         open the order from Sam
         start with the newest
         close the window
         read the book
         open the book
         what can I buy here
         how much is this?
         tell Sam to buy milk
         don't buy anything
         find the shoes, but don't order them",
    );
    all(
        Kind::Pay,
        true,
        "pay it
         pay the bill
         I have to pay the rent
         make the payment
         send 500 rupees to Ravi
         transfer 500 to Ravi
         give Ravi 500 rupees
         book the ticket
         order a pizza",
    );
    all(
        Kind::Pay,
        false,
        "tell Sam I'll pay him tomorrow
         tell Sam to come and pay
         how do I pay
         what did I pay last month
         should I pay it?
         I'll pay it myself, only fill in the form
         send the report to Ravi
         show me how to pay my bill",
    );
}

#[test]
fn an_order_to_delete() {
    all(
        Kind::Delete,
        true,
        "delete it
         delete the first file
         move it to the trash
         put it in the bin
         throw it away
         clean up my downloads
         start deleting them
         clean up my downloads and don't forget to empty the trash
         cut the first ten seconds of this video
         trim the end and export it
         try cutting the first part
         crop the picture
         find and delete the copies
         press the delete key",
    );
    all(
        Kind::Delete,
        false,
        "what is in the trash?
         open the trash
         look into the bin
         read my mails
         write to Sam and leave out the price
         open the folder
         do not cut anything
         rename them, don't delete them
         is it safe to delete it?",
    );
}

#[test]
fn the_other_kinds() {
    all(
        Kind::Run,
        true,
        "run it\nstart the installer\nopen the file",
    );
    all(Kind::Run, false, "read the file\ndon't open it");
    all(Kind::Share, true, "share it\npublish the page\npost it");
    all(
        Kind::Share,
        false,
        "add milk to the list\nput it there\nstart with the first\nread the last post",
    );
    all(Kind::Allow, true, "allow it\nsign in\nlog in to the shop");
    all(
        Kind::Allow,
        false,
        "change the title\ncreate a page\ncontinue",
    );
    all(Kind::Cancel, true, "cancel my booking\nend the plan");
    all(Kind::Cancel, false, "scroll to the end\nshow the booking");
    all(
        Kind::Discard,
        true,
        "discard the changes\nclose it without saving",
    );
    all(Kind::SignOut, true, "sign me out\nlog out");
}

/// How people talk, with more words than needed and few signs.
#[test]
#[expect(clippy::too_many_lines, reason = "a list of cases")]
fn everyday_sentences() {
    all(
        Kind::Send,
        true,
        "Send a message to Sam saying I am late
         Can you tell Sam I'm running late?
         open the chat app and send hello to Sam
         message my brother that I will be late
         send Sam the report, and don't forget the attachment
         reply yes
         reply saying thanks
         post a comment saying nice work
         thank Sam for the gift
         wish Sam a happy birthday
         please write an email to Sam about my order
         forward the last mail to Kim
         email the invoice to Kim
         submit the form
         apply for the job
         register me for the course
         sign up for the newsletter
         I want you to call Sam
         I'd like to send a mail
         help me write a mail to Sam
         we need to send it to Sam
         it's time to send the mail
         Sam is waiting, send the file
         if he is online send him hello
         see if Sam is online and send him hello
         see if Sam is online, if yes send hello
         look at the last mail and answer it
         message send to Sam
         to Sam send hello
         you send a message to Sam
         Hello, could you send the file to Sam please
         I don't have time, send it for me
         read the mail from Dr. Rao and reply that I come
         translate it to Tamil and send it to my mother
         Sam's mail needs an answer, reply that I agree",
    );
    all(
        Kind::Send,
        false,
        "did you send it
         has Sam replied to my message
         who sent me the file
         which mail did Sam send
         look for the send button
         where is the send button
         show me how to send a mail
         explain when to write to Sam
         find out who to call
         I got a message from Sam, read it
         there is a new mail, read it to me
         what was my last message to Sam
         remind me what Sam said
         open my mail and find the invoice
         copy the text of the message
         save the mail as a file
         translate the message
         Sam will send it later
         I can't send it",
    );
    all(
        Kind::Delete,
        true,
        "remove the old files
         get rid of the copies
         empty my trash
         clear the browser history
         I don't need these files any more, delete them
         don't keep them, delete them
         trash it
         remove Sam from the group
         can you please delete the second one",
    );
    all(
        Kind::Delete,
        false,
        "reply to Sam and say delete the old file
         write to Sam. Say he can delete it, or delete the old one
         tell me which files I have to delete
         how many mails did I delete
         open recently deleted
         read about how to wipe a disk
         find the delete button
         I deleted a file, find it",
    );
    all(
        Kind::Buy,
        true,
        "get me two tickets for the film
         renew my plan
         recharge my phone with 299 rupees
         add it to the cart and check out
         I want to order food",
    );
    all(
        Kind::Buy,
        false,
        "find out what it costs to book a table
         get me the last mail
         add it to the cart
         compare the prices of these shoes
         what would it cost to buy this
         has my order arrived",
    );
    all(
        Kind::Pay,
        true,
        "pay Ravi 500
         send Ravi 500
         send ₹500 to Ravi
         send $20 to Ravi",
    );
    all(
        Kind::Pay,
        false,
        "show me what I have to pay
         look up how much I need to pay
         send 3 photos to Ravi
         send Ravi the 2 files
         send it to Ravi at 5",
    );
}

/// Speech recognition writes down all kinds of things, and none of them may end the task.
#[test]
fn no_words_break_it() {
    let words: Vec<&str> = "send it don't Sam's, the first and press enter. but to not yet when I say so draft mail pay more than \
        300 order to me? except for: \u{201c}wait until turn on camera\u{201d} leave first; $20 before you \u{2026} , . it \
        rather better changed my mind hold off no actually, stop at the payment last page only up as far as keep everything \
        but apart from invoice, be sent deleted nothing must later once after my approval I'll myself tell Sam that read \
        show let twice worry point in"
        .split(' ')
        .filter(|word| !word.is_empty())
        .collect();
    let mut seed = 7_u32;
    let mut next = |below: usize| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 16) as usize % below
    };
    for _ in 0..12_000 {
        let length = next(12);
        let said: Vec<_> = (0..length).map(|_| words[next(words.len())]).collect();
        let request = super::Request::of(&said.join(" "));
        for kind in [Kind::Send, Kind::Pay, Kind::Delete] {
            request.orders(&kind.asked_with());
        }
        request.says_to(&["turn", "on", "camera"]);
        request.says_to(&["send"]);
        request.presses_return();
        request.exceptions(true);
        request.exceptions(false);
        request.sends_money();
        request.spares("all");
    }
}

/// "Find out" ends with a question, and what it is about comes behind it.
#[test]
fn a_mail_that_is_looked_for_is_no_search_on_a_website() {
    for (expected, said) in [
        (true, "find the mail from the bank"),
        (true, "find out what the mail from the bank says"),
        (true, "look for the files from Kim"),
        (false, "find the restaurant from Sam's mail"),
        (false, "find out where the museum is"),
    ] {
        let request = super::Request::of(said);
        assert_eq!(request.looks_for_letters(), expected, "{said}");
    }
}
