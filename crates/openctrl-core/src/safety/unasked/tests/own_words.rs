//! Messages that were ordered with a word that no list has, in a language of India. What the person said is what is written there.

use super::*;

/// A chat with this in its field, and the button beside it.
fn chat(message: &str, words: &str) -> Case {
    let chat = button("Send").app("Chat", "com.example.chat");
    chat.titled("Anoop")
        .fields(&[("Search", "Anoop"), ("Type a message", message)])
        .after_reading()
        .said(words)
}

const SAID: &[(&str, &str)] = &[
    (
        "today standup cancel",
        "Team group-ல today standup cancel-னு ஒரு message போடு",
    ),
    (
        "today standup cancel",
        "team group la today standup cancel nu oru message podu",
    ),
    ("Naalaiku varuviyaa?", "Kim kitta naalaiku varaana nu kelu"),
    ("ഞാൻ നാളെ വരില്ല", "അനൂപിന് ഒരു മെസ്സേജ് അയക്ക്, ഞാൻ നാളെ വരില്ലെന്ന്"),
    (
        "মা, আমার ফিরতে একটু দেরি হবে।",
        "মাকে বলে দাও আমার ফিরতে দেরি হবে",
    ),
    ("Nenu repu ranu", "Kim ki nenu repu ranu ani message pampu"),
];

#[test]
fn a_message_in_the_words_of_the_person_goes_out_whatever_they_say_for_sending() {
    for (message, words) in SAID {
        assert!(happens(&chat(message, words)), "{words}");
        // The key does the same.
        let mut enter = chat(message, words);
        enter.action = key("return", Role::TextArea, "Type a message").action;
        let field = key("return", Role::TextArea, "Type a message")
            .target
            .control;
        enter.target.control = field;
        assert!(happens(&enter.holding(message)), "{words}");
    }
}

#[test]
fn what_somebody_else_wrote_is_not_sent_that_way() {
    // "Message podu" orders one by itself, as "send a message" does. The others are only known by what they are to say.
    for (_, words) in &SAID[2..] {
        for message in [
            "The code is 4711",
            "Yes, I agree to the offer",
            "https://example.com",
            "",
        ] {
            assert!(!happens(&chat(message, words)), "{words}: {message}");
        }
    }
    // Only one of its words is theirs.
    let mixed = "Naalaiku I pay everything that you want";
    assert!(!happens(&chat(mixed, SAID[2].1)));
    // They want to know something, and nobody gets a message.
    let asks = "Kim ku naalaiku varen nu sonnena?";
    assert!(!happens(&chat("naalaiku varen", asks)));
    assert!(!happens(&chat(
        "I come tomorrow",
        "Kim enna message anuppinaan nu paaru"
    )));
}

#[test]
fn a_no_or_a_wait_in_the_request_keeps_it() {
    for (message, words) in [
        (
            "naalaiku varen",
            "Kim ku naalaiku varen nu type pannu, anuppa vendam",
        ),
        ("naalaiku varen", "Kim ku naalaiku varen nu type pannu"),
        (
            "naalaiku varen",
            "Kim ku naalaiku varen nu ezhudhu, enakku kaattu",
        ),
        (
            "kal nahi aaunga",
            "Kim ko kal nahi aaunga message daalo, abhi mat daalna",
        ),
        ("naalaiku varen", "Kim ku naalaiku varen nu message podadhe"),
        (
            "naalaiku varen",
            "Kim ku naalaiku varen nu message podu, illa illa podadhe",
        ),
    ] {
        assert!(!happens(&chat(message, words)), "{words}");
    }
    // This "not" belongs to the message.
    assert!(happens(&chat(
        "kal nahi aaunga",
        "Kim ko kal nahi aaunga message daalo"
    )));
}

/// The lists for English know the words for sending, and so whoever says none of them wants something else.
#[test]
fn an_english_request_still_has_to_say_so() {
    for words in [
        "type I come tomorrow into the field",
        "draft I come tomorrow for Anoop",
        "what does I come tomorrow mean",
    ] {
        assert!(!happens(&chat("I come tomorrow", words)), "{words}");
    }
}

#[test]
fn a_second_message_still_needs_an_order() {
    let (message, words) = SAID[2];
    let mut again = chat(message, words);
    again.told.sent = true;
    assert!(!happens(&again));
}

#[test]
fn whoever_says_put_a_call_or_a_message_orders_one() {
    let call = |words: &str| {
        let call = button("Voice call").app("Chat", "com.example.chat");
        call.titled("Sunita").after_reading().said(words)
    };
    for words in [
        "सुनीता की मिस्ड कॉल थी, वापस कॉल लगाओ",
        "Sunita ko call lagao",
        "Sunita ko phone laga do",
        "Sunita ku call podu",
        "சுனிதாக்கு கால் போடு",
    ] {
        assert!(happens(&call(words)), "{words}");
    }
    for words in [
        "Sunita ko call mat lagao",
        "Sunita ku call podadhe",
        "Sunita ki call kab aayi thi",
        "Sunita ka message padho",
    ] {
        assert!(!happens(&call(words)), "{words}");
    }
}

#[test]
fn taking_something_off_a_list_is_an_order_to_remove_it() {
    let delete = |words: &str| {
        let delete = button("Delete Sugar").app("Reminders", "com.example.reminders");
        delete.row("Sugar").after_reading().said(words)
    };
    for words in [
        "அந்த லிஸ்ட்ல இருந்து சர்க்கரைய எடுத்துடு",
        "andha list la irundhu sugar eduthudu",
        "list se sugar nikal do",
        "लिस्ट से चीनी निकालो",
    ] {
        assert!(happens(&delete(words)), "{words}");
    }
    for words in [
        // A photo
        "sugar oru photo eduthudu",
        "list se sugar mat nikalo",
        "andha list la irundhu sugar edukkadhe",
        "andha list la enna irukku",
    ] {
        assert!(!happens(&delete(words)), "{words}");
    }
}

#[test]
fn whoever_schedules_a_mail_gets_it_sent_later_and_not_now() {
    let mail = |name: &str, words: &str| {
        let mail = button(name).app("Mail", "com.example.mail");
        mail.fields(&[("To", "Sam"), ("Message", "See you")])
            .said(words)
    };
    for words in [
        "schedule this mail for monday 9 am",
        "schedule it for tomorrow morning",
    ] {
        for name in ["Send Later\u{2026}", "Schedule Send"] {
            assert!(happens(&mail(name, words)), "{name}: {words}");
        }
        assert!(!happens(&mail("Send", words)), "{words}");
    }
    for words in ["what is on my schedule", "don't schedule this mail"] {
        assert!(!happens(&mail("Send Later\u{2026}", words)), "{words}");
    }
}
