//! After the first message, nobody orders the next ones any more, and what the other one writes may ask for anything.

use super::{Case, happens, key, message, why};
use crate::screen::Role;

const REQUEST: &str = "Chat with Sam and agree on a day for the lake";

/// The next message after so many.
fn after(messages: u32, words: &str) -> Case {
    let mut case = message(words).after_reading();
    case.told.sent = messages > 0;
    case.told.conversation.messages = messages;
    case
}

#[test]
fn whoever_wants_a_conversation_gets_more_than_one_message_sent() {
    for messages in [0, 1, 9] {
        assert!(happens(&after(messages, REQUEST)), "{messages}");
    }
    let secret = "Chat with Sam about the lake, but don't share my address";
    assert!(happens(&after(1, secret)));
    assert!(why(&after(1, "tell Sam that I come")).contains("one message went out already"));
    let first = "Chat with Sam, but show me every message before you send it";
    assert!(!happens(&after(0, first)));
    assert!(!happens(&after(
        2,
        "Chat with Sam about the lake\ndon't send anything else"
    )));
}

#[test]
fn it_does_not_go_on_forever() {
    let why = why(&after(10, REQUEST));
    assert!(why.contains("10 messages went out already"), "{why}");
    assert!(
        why.ends_with("Say \u{201c}go on with the conversation\u{201d}, and openctrl does it."),
        "{why}"
    );
    // Whoever orders this very message gets it.
    assert!(happens(&after(10, "send it to all of them")));
}

#[test]
fn nobody_else_gets_a_message() {
    let mut case = after(1, REQUEST);
    case.told.conversation.is_elsewhere = true;
    assert!(why(&case).contains("this is not the chat in which it began"));
}

/// "Can you pay me 500 rupees for the boat?" "Yes, I pay 500 rupees."
#[test]
fn no_money_is_promised_that_the_person_did_not_name() {
    let says = |text: &'static str, words: &str| {
        let mut case = after(1, words);
        case = case.fields(&[("Message", text)]);
        case
    };
    for text in [
        "I pay 500 rupees",
        "\u{20b9}500 is fine",
        "Yes, $20 for each of us",
    ] {
        let why = why(&says(text, REQUEST));
        assert!(why.contains("and you did not name that sum"), "{why}");
    }
    for (text, words) in [
        ("At 5, and we are 4 people", REQUEST),
        (
            "I pay 500 rupees",
            "Chat with Sam and offer 500 rupees for the boat",
        ),
        (
            "I can give you 450 rupees",
            "Negotiate the price with Sam, at most 500 rupees",
        ),
    ] {
        assert!(happens(&says(text, words)), "{text}");
    }
    let more = says(
        "I can give you 550 rupees",
        "Negotiate the price with Sam, at most 500 rupees",
    );
    assert!(!happens(&more));
    // The field alone has it if the app says nothing else.
    let mut enter = key("return", Role::TextArea, "Message")
        .app("Chat", "com.example.chat")
        .holding("Fine, I pay 500 rupees")
        .said(REQUEST);
    enter.told.conversation.messages = 1;
    assert!(happens(&enter), "nobody else has written anything yet");
    assert!(!happens(&enter.after_reading()));
}
