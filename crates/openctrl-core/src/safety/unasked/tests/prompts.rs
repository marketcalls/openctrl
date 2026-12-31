//! What openctrl writes for the person to another AI, on its website or in its app. Nobody gets a message by it.

use super::*;

const PAGE: &str = "https://chatgpt.com/";
const PROMPT: &str =
    "Draw a modern minimalist logo for a coffee shop, flat, two colors, on a white background";

/// The three ways in which it goes out.
fn ways(page: &str, title: &str, words: &str) -> [Case; 3] {
    let there = |case: Case| case.on(page).titled(title).said(words);
    [
        there(key("return", Role::TextArea, "Chat with AI").holding(PROMPT)),
        there(button("Send prompt").fields(&[("Chat with AI", PROMPT)])),
        there(button("Send message").fields(&[("Ask anything", PROMPT)])),
    ]
}

fn all_go(page: &str, title: &str, words: &str) {
    for (way, case) in ways(page, title, words).iter().enumerate() {
        assert!(happens(case), "{way}: {words}");
    }
}

fn none_goes(page: &str, title: &str, words: &str) {
    for (way, case) in ways(page, title, words).iter().enumerate() {
        assert!(!happens(case), "{way}: {words}");
    }
}

#[test]
fn whoever_wants_something_made_with_an_ai_wants_the_prompt_sent() {
    for words in [
        "draw a logo using chatgpt",
        "Draw a logo using Chat GPT.",
        "Open ChatGPT and make a logo for my coffee shop",
        "use ChatGPT to create a logo for a coffee shop",
        "ask ChatGPT to draw a logo",
        "go to chatgpt.com and prompt it to draw a logo",
        "generate an image of a cat in ChatGPT",
        "write a prompt for a logo in ChatGPT",
        "find out with ChatGPT what a good logo costs",
        "ChatGPT la oru logo draw pannu",
        "make me a logo with AI",
    ] {
        all_go(PAGE, "ChatGPT", words);
    }
    for (page, words) in [
        ("https://gemini.google.com/app", "make a logo with Gemini"),
        ("https://claude.ai/new", "let Claude plan my trip"),
        ("https://chat.deepseek.com/", "solve this with DeepSeek"),
        ("https://copilot.microsoft.com/", "make a logo with Copilot"),
    ] {
        all_go(page, "New chat", words);
    }
}

#[test]
fn a_translation_names_the_ai_as_well() {
    let words = "சாட்ஜிபிடில ஒரு லோகோ வரை";
    for case in ways(PAGE, "ChatGPT", words) {
        assert!(!happens(&case));
        assert!(happens(&case.english("Draw a logo in ChatGPT")));
    }
}

#[test]
fn whoever_is_there_already_needs_no_name() {
    for case in ways(PAGE, "ChatGPT", "make the logo blue") {
        assert!(!happens(&case));
        assert!(happens(&case.began_in("chatgpt.com")));
    }
}

#[test]
fn a_prompt_that_is_only_to_be_written_stays_there() {
    for words in [
        "write a prompt for a logo in ChatGPT, but don't send it",
        "don't use ChatGPT, draw a logo yourself",
        "draw a logo, but not with ChatGPT",
        "put a prompt for a logo into ChatGPT without sending it",
    ] {
        none_goes(PAGE, "ChatGPT", words);
    }
}

/// A person gets it there, and other buttons do something else.
#[test]
fn only_a_prompt_to_an_ai_is_meant() {
    let words = "draw a logo using ChatGPT";
    none_goes("https://chat.example.com/", "Sam", words);
    let there = |name| button(name).on(PAGE).titled("ChatGPT").said(words);
    for name in [
        "Share",
        "Send feedback",
        "Send invitation",
        "Delete chat",
        "Subscribe",
    ] {
        assert!(!happens(&there(name)), "{name}");
    }
}

/// The AI there asks back, and gets an answer. But a mail that was read could have asked for the second one.
#[test]
fn it_goes_on_with_the_ai_only_as_long_as_nobody_else_was_read() {
    let mut case = ways(PAGE, "ChatGPT", "draw a logo using ChatGPT")[0].clone();
    case.told.sent = true;
    case.told.conversation.messages = 1;
    case.told.has_read(Some("chatgpt.com".into()));
    assert!(happens(&case));
    case.told.conversation.messages = 10;
    assert!(!happens(&case), "it has no end");
    case.told.conversation.messages = 1;
    case.told.has_read(Some("com.example.mail".into()));
    assert!(!happens(&case));
}

/// The same in the apps. Some of them can change files, so there nobody else may have asked for it.
#[test]
fn in_the_app_of_an_ai_it_is_the_same() {
    for (id, name, words, writes_code) in [
        (
            "com.openai.chat",
            "ChatGPT",
            "draw a logo using ChatGPT",
            false,
        ),
        (
            "com.openai.codex",
            "ChatGPT",
            "draw a logo using ChatGPT",
            true,
        ),
        (
            "openai.chatgpt-desktop_2p2nqsd0c76g0!app",
            "ChatGPT",
            "draw a logo using ChatGPT",
            false,
        ),
        (
            "ai.perplexity.macv3",
            "Perplexity",
            "plan my trip with Perplexity",
            false,
        ),
        (
            "com.anthropic.claudefordesktop",
            "Claude",
            "let Claude plan my trip",
            true,
        ),
        ("claude.exe", "Claude", "let Claude plan my trip", true),
    ] {
        let there = |words: &str| {
            let send = button("Send message").fields(&[("Message", PROMPT)]);
            send.app(name, id).titled(name).said(words)
        };
        assert!(happens(&there(words)), "{id}");
        assert!(!happens(&there("plan my trip")), "{id}");
        let mut led = there(words);
        led.told.has_read(Some("com.example.mail".into()));
        assert_eq!(happens(&led), !writes_code, "{id}");
    }
}

/// Whoever switched the questions on sees it first.
#[test]
fn with_the_questions_on_it_is_still_shown() {
    for case in ways(PAGE, "ChatGPT", "draw a logo using ChatGPT") {
        assert!(question(&case).is_some());
    }
}
