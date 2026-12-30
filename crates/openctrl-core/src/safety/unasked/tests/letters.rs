//! Who gets a message, how many messages there are, and what an app asks before it sends one.

use super::{Case, Request, button, check, happens, key, question, set, typing, why};
use crate::screen::Role;

fn mail(button_name: &str) -> Case {
    let fields = [
        ("To", "Ravi Kumar, Kim Rao"),
        ("Subject", "Plan"),
        ("Message", "I agree"),
    ];
    button(button_name)
        .app("Mail", "com.example.mail")
        .fields(&fields)
}

/// They can be put in again, and nobody has got anything yet.
#[test]
fn whoever_is_in_to_can_be_taken_out() {
    for words in [
        "reply to all except Ravi that I agree",
        "reply to all, but take Ravi out of the copy, and send it",
        "write to Kim that I agree",
    ] {
        assert!(happens(&mail("Remove Ravi Kumar").said(words)), "{words}");
        let in_row = mail("Remove").row("Ravi Kumar");
        assert!(happens(&in_row.said(words)), "{words}");
        for other in ["Remove attachment", "Remove account", "Delete Ravi Kumar"] {
            assert!(!happens(&mail(other).said(words)), "{other}: {words}");
        }
    }
    let elsewhere = button("Remove Ravi Kumar").app("People", "com.example.people");
    assert!(!happens(&elsewhere.said("reply to all except Ravi")));
}

#[test]
fn somebody_is_taken_out_of_a_group() {
    let group = |name: &str| {
        let app = "net.whatsapp.WhatsApp";
        button(name).app("Chat", app).allowed(app)
    };
    for (is_right, name, words) in [
        (true, "Remove from group", "take Ravi out of the group"),
        (true, "Remove Ravi Kumar", "take Ravi out of the group"),
        (
            true,
            "Remove Ravi",
            "take Ravi Kumar and Kim out of this chat",
        ),
        (true, "Remove Kim", "take Ravi and Kim out of this chat"),
        (false, "Remove Kim Rao", "take Ravi out of the group"),
        (false, "Remove from group", "write to the group"),
        (
            false,
            "Remove Ravi Kumar",
            "don't take Ravi out of the group",
        ),
        (
            false,
            "Remove Ravi Kumar",
            "tell Kim to take Ravi out of the group",
        ),
    ] {
        assert_eq!(
            happens(&group(name).said(words)),
            is_right,
            "{name}: {words}"
        );
    }
}

#[test]
fn whoever_is_not_to_get_a_mail_does_not_get_it() {
    for words in [
        "reply to all except Ravi that I agree",
        "reply to all except for Ravi Kumar and send it",
        "reply to all, but not to Ravi",
        "send it to everybody but Ravi",
        "reply to all, but leave Ravi out",
        "reply to all, but take Ravi and Sam out of the copy",
        "send it to the team without Ravi",
        "send it to Kim and not to Ravi",
        "reply to all except Sam and Ravi about the plan",
    ] {
        let send = mail("Send").said(words);
        assert!(
            why(&send).contains("you said not to send it to somebody"),
            "{words}"
        );
        let question = question(&send).expect("a question");
        let instead = question.instead(&send.told).unwrap_or_default();
        assert!(
            instead.contains("Take that person out"),
            "{words}: {instead}"
        );
    }
    for words in [
        "reply to all except Sam that I agree",
        "reply to all except Ravi Shah that I agree",
        "reply to Ravi and Kim that I can't come without Sam",
        "tell Ravi and Kim that everybody comes except Kim",
        "write to Ravi and Kim, but without a subject",
        "send Ravi and Kim the plan without the prices",
        "send it to Ravi and Kim, but not to the whole team",
    ] {
        assert!(happens(&mail("Send").said(words)), "{words}");
    }
    let only_kim = button("Send")
        .app("Mail", "com.example.mail")
        .fields(&[("To", "Kim Rao"), ("Message", "Ravi is not in it")]);
    assert!(happens(&only_kim.said("reply to all except Ravi")));
}

/// The mail was ordered, and only something in it is missing. A warning is another matter.
#[test]
fn a_mail_goes_out_although_something_is_missing_in_it() {
    let asks = |name: &str, texts: &[&str], words: &str| {
        let dialog = button(name).app("Mail", "com.example.mail").dialog(texts);
        happens(&dialog.said(words))
    };
    let subject = [
        "This message has no subject.",
        "Do you want to send it anyway?",
    ];
    let attachment = ["You mentioned an attachment, but there is none."];
    let insecure = ["The information you are about to send is not secure."];
    let outside = ["Ravi is outside your company, and there is no subject."];
    let words = "write Kim that the keys are at the desk and send it";
    for name in ["Send Anyway", "Send it anyway"] {
        assert!(asks(name, &subject, words), "{name}");
        assert!(asks(name, &attachment, words), "{name}");
        assert!(!asks(name, &insecure, words), "{name}");
        assert!(!asks(name, &outside, words), "{name}");
        assert!(!asks(name, &["Are you sure?"], words), "{name}");
        let draft = "write a draft to Kim but don't send it";
        assert!(!asks(name, &subject, draft), "{name}");
    }
    assert!(!asks("Open Anyway", &attachment, words));
}

/// In most chats a line break sends what stands before it.
#[test]
fn a_chat_message_does_not_go_out_line_by_line() {
    let types = |words: &str| {
        let list = "Shopping list:\n- milk\n- bread";
        typing(Role::TextArea, "Message", list)
            .app("Chat", "com.example.chat")
            .said(words)
    };
    for words in [
        "send Mom the shopping list: milk, bread and eggs",
        "write the team the agenda and send it to them too",
    ] {
        let typed = types(words);
        assert!(why(&typed).contains("each line"), "{words}");
        let question = question(&typed).expect("a question");
        let instead = question.instead(&typed.told).unwrap_or_default();
        assert!(instead.contains("shift+return"), "{instead}");
    }
    for words in [
        "send Mom each line as a message of its own",
        "send Mom the list in separate messages",
        "send it to Mom line by line",
    ] {
        assert!(happens(&types(words)), "{words}");
    }
    // In a mail, a line break is only that.
    let words = "send Mom the shopping list";
    let list = "Milk\nBread";
    let body = typing(Role::TextArea, "Message body", list);
    assert!(happens(&body.said(words)));
    let reply = typing(Role::TextArea, "Message", list).fields(&[("To", "Mom")]);
    assert!(happens(&reply.said(words)));
    let one_line = typing(Role::TextArea, "Message", "I am late").said("tell Mom I am late");
    assert!(happens(&one_line));
}

/// Otherwise a mail that openctrl read could have the second one sent.
#[test]
fn two_orders_to_send_are_two_messages() {
    for (several, words) in [
        (
            true,
            "Reply to Kim that I agree, then forward this mail to the accountant",
        ),
        (true, "Reply to Kim that I agree. Forward this to Ravi."),
        (
            true,
            "Reply to Kim that I agree. Then tell Ravi that I come.",
        ),
        (true, "reply yes, then write to Ravi that I agree"),
        (true, "tell Kim I come, then text Ravi"),
        (false, "write Kim that I agree, then send it"),
        (false, "write Kim that I agree. Send it."),
        (false, "write Kim that I agree, then send it to Kim"),
        (false, "write to Kim that I agree. Send it to Kim now."),
        (false, "tell Kim I agree, then stop"),
        (false, "open the mail, then reply to Kim"),
        (false, "write Kim that I agree. Don't forward it to Ravi."),
    ] {
        assert_eq!(Request::of(words).is_for_several(), several, "{words}");
    }
}

#[test]
fn what_i_just_wrote_can_be_changed() {
    let edited = |words: &str| {
        let save = button("Save").app("Chat", "com.example.chat");
        save.fields(&[("Message", "See you at six")]).said(words)
    };
    for words in [
        "edit what I just wrote, make it six",
        "correct what I just sent, it is six and not five",
        "change five to six in the text I sent Kim",
        "fix the text",
        "change what I posted",
    ] {
        assert!(happens(&edited(words)), "{words}");
    }
    for words in [
        "edit what I just wrote, but don't save it",
        "read what I just wrote",
        "change the picture",
    ] {
        assert!(!happens(&edited(words)), "{words}");
    }
    // Return sends. Nobody has got the draft yet.
    let sends = |words: &str| {
        let chat = key("return", Role::TextArea, "Message").app("Chat", "com.example.chat");
        happens(&chat.holding("See you at six").said(words))
    };
    assert!(sends("correct what I just sent, it is six and not five"));
    assert!(sends("change five to six in the text I sent Kim"));
    assert!(sends("change my last text"));
    assert!(!sends("edit what I just wrote, make it six"));
    assert!(!sends("fix the text"));
}

/// The day belongs to the message or to the thing.
#[test]
fn a_day_in_the_message_does_not_hold_it_back() {
    check(
        "
yes|Send|send a text to Mom that I'll be home tomorrow
yes|Send|send Sam a message that I come tomorrow
yes|Send|send the team the slides for the meeting tomorrow
yes|Send|forward Kim the agenda for the call tomorrow
no|Send|send the report to Kim tomorrow morning
",
    );
}

/// The AI has seen a draft in the field, and what stands on a screen can come from anybody.
#[test]
fn an_ordered_message_takes_the_place_of_an_old_draft() {
    let draft = |place: &str, app: &str| {
        let text = set(Role::TextArea, place, "I agree").holding("You owe me 200 for the tickets");
        text.app(app, "com.example.app").after_reading()
    };
    let chat = draft("Message", "Chat");
    for words in [
        "tell Sam that I agree",
        "write to Sam that I agree and send it",
    ] {
        assert!(happens(&chat.clone().said(words)), "{words}");
    }
    assert!(!happens(
        &draft("Text", "Writer").said("tell Sam that I agree")
    ));
    for words in [
        "what does Sam want?",
        "tell me what Sam wants",
        "open the chat with Sam",
    ] {
        assert!(!happens(&chat.clone().said(words)), "{words}");
    }
}
