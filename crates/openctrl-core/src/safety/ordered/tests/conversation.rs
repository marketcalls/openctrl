use super::{Kind, Request, all};
use crate::indian::orders::in_english;

fn check(expected: bool, all: &[&str]) {
    let wrong: Vec<_> = (all.iter())
        .filter(|words| Request::of(words).holds_a_conversation() != expected)
        .collect();
    assert!(wrong.is_empty(), "not {expected}: {wrong:#?}");
}

#[test]
fn whoever_wants_a_conversation_says_so() {
    check(
        true,
        &[
            "chat with Kim and agree to go to the lake this Sunday",
            "Chat with Kim to go to the lake on Sunday",
            "can you chat with Kim for me",
            "open the chat app and chat with Kim about Sunday",
            "talk to Kim until you have agreed on a time",
            "Please talk with my landlord about the repair.",
            "have a chat with Kim about the trip",
            "hold a conversation with Kim about the trip",
            "negotiate the price with the seller",
            "find a time with Kim for the meeting",
            "agree on a day with Kim",
            "write to Kim until she agrees",
            "ask Kim when she can come, and go on until it is settled",
            "ask Kim to come along and keep chatting",
            "convince Kim to come along",
            "Ask Kim whether we go to the lake on Sunday, and agree on a time",
            "message Kim and settle on a day for the trip",
            "write to Kim, then find a time that suits both of us",
            "carry on the conversation with Kim",
            "go on with the conversation",
            "take over the chat with Kim",
            "I want you to chat with Kim about Sunday",
            "Don't write to Ravi. Chat with Kim about Sunday.",
        ],
    );
}

#[test]
fn a_message_or_a_look_into_a_chat_is_no_conversation() {
    check(
        false,
        &[
            "open the chat with Kim",
            "open chat with Kim",
            "what does the chat with Kim say",
            "read the conversation with Kim",
            "delete the conversation with Kim",
            "tell Kim I want to talk to her",
            "tell Kim to talk to Ravi",
            "write Kim that we should have a chat with Ravi",
            "send Kim a message that I agree with Ravi",
            "I chat with Kim every day",
            "I want to chat with Kim",
            "I had a chat with Kim",
            "talk to me",
            "talk to me in Tamil",
            "ask Kim if she comes and wait until she says yes",
            "wait until Kim agrees, then book the table",
            "find the mail with the invoice",
            "find the restaurant with the best rating",
            "tell Kim that I agree on the time",
            "find a time for the dentist",
            "agree on a time",
            "ask Kim for the address and find the restaurant",
            "go to the chat with Kim",
            "take a picture of the chat with Kim",
            "keep the window open",
            "go on",
            "don't chat with Kim",
            "do not talk to Kim until she agrees",
        ],
    );
}

#[test]
fn it_ends_when_they_say_so() {
    check(
        false,
        &[
            "chat with Kim about Sunday\nstop chatting",
            "chat with Kim about Sunday\nstop the conversation",
            "chat with Kim about Sunday\ndon't write to her any more",
            "chat with Kim about Sunday\nno more messages",
        ],
    );
    check(
        true,
        &[
            "chat with Kim about Sunday\nask her about the train as well",
            "chat with Kim about Sunday, but don't tell her why",
            "chat with Kim about Sunday\nstop chatting\ngo on with the conversation",
        ],
    );
}

#[test]
fn the_messages_are_ordered_with_it() {
    all(
        Kind::Send,
        true,
        "chat with Kim about Sunday
         ask Kim when she has time and agree on a day",
    );
    all(
        Kind::Send,
        false,
        "chat with Kim about Sunday, but show me every message before you send it
         open the chat with Kim
         chat with Kim about Sunday / don't send anything
         chat with Kim about Sunday, but wait for my okay before you send it",
    );
}

/// Nobody translates it with the speech service that writes English letters.
#[test]
fn a_conversation_can_be_ordered_in_hindi_and_tamil() {
    let holds = |words: &str| Request::of(&in_english(words)).holds_a_conversation();
    for words in [
        "Kim se chat karo aur Sunday ka plan banao",
        "Kim kitta Sunday pathi pesu",
        "கிம்கிட்ட பேசி ஒரு டைம் பிக்ஸ் பண்ணு",
        "conversation continue pannu",
        "Kim kooda chat pannu, naalaikku varalama nu kelu",
    ] {
        assert!(holds(words), "{words}: {}", in_english(words));
    }
    for words in [
        "Kim se chat karo. Kim se baat mat karo",
        "Kim ko message bhejo ki main aaunga",
        "Kim ki chat kholo",
        "Kim kitta pesu, aana send panna vendam",
    ] {
        assert!(!holds(words), "{words}: {}", in_english(words));
    }
}
