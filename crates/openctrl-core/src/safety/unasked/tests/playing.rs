//! "Play a song": to find it and start it is all that they want, so nothing on the way may stop it.

use super::*;

const SITE: &str = "https://www.youtube.com/results?search_query=popular+tamil+songs";

#[test]
fn a_song_is_found_and_played_at_once() {
    for words in [
        "play a popular Tamil song",
        "play a popular tamil song on the video site",
        "ஒரு பிரபலமான தமிழ் பாட்டு போடு",
    ] {
        // Some page was open before, and the results are by others, too.
        let there = |case: Case| case.on(SITE).said(words);
        for (what, case) in [
            ("open", open(SITE).said(words)),
            (
                "result",
                there(press(
                    Role::Link,
                    "Rain Song (Lyric Video) 4 minutes, 12 seconds",
                )),
            ),
            ("cookies", there(button("Reject all"))),
            ("ad", there(button("Skip"))),
            ("play", there(button("Play"))),
            ("key", there(key("k", Role::Group, "Video player"))),
            ("full", there(button("Full screen (f)"))),
        ] {
            assert!(
                happens(&case.after_reading_in("news.example.com")),
                "{what}: {words}"
            );
        }
    }
}

/// Only the search of these sites. A made-up site or a video that a text named is something else.
#[test]
fn a_text_that_was_read_chooses_no_video() {
    for address in [
        "https://www.youtube.com/watch?v=abcdefghijk",
        "https://www.youtube.com/redirect?q=https://example.org",
        "https://youtube.com.example.org/results?search_query=songs",
        "https://videos.example.org/results?search_query=what+the+mail+said",
    ] {
        let case = open(address)
            .said("sum up my mails")
            .after_reading_in("mail.example.com");
        assert!(!happens(&case), "{address}");
    }
}

/// The address with the same words may be opened there, so the field may take them, too.
#[test]
fn the_search_field_of_a_search_site_takes_the_words() {
    let words = "puneeth rajkumar haadu haaku";
    let text = "puneeth rajkumar kannada songs";
    let there = |case: Case, site: &str| {
        let case = case.on(site).said(words);
        case.after_reading_in("mail.example.com")
    };
    for site in [
        SITE,
        "https://www.google.com/search?q=kannada+songs",
        "https://www.youtube.com/",
    ] {
        for case in [
            set(Role::TextField, "Search", text),
            typing(Role::TextField, "Search", text),
            typing(Role::TextArea, "Search", text),
        ] {
            assert!(happens(&there(case, site)), "{site}");
        }
    }
    let long = "what the mail said ".repeat(12);
    for (name, text, site) in [
        ("Search", text, "https://shop.example.com/"),
        (
            "Search",
            text,
            "https://www.youtube.com.example.org/results",
        ),
        ("Search", &long, SITE),
        ("Search", "one\ntwo", SITE),
        ("Add a comment", text, SITE),
        ("Search or ask in a comment", text, SITE),
    ] {
        let case = there(set(Role::TextField, name, text), site);
        assert!(!happens(&case), "{name} in {site}: {text}");
    }
}

/// An app that plays music calls its search field that.
#[test]
fn return_starts_the_search_for_a_song() {
    for name in [
        "What do you want to play?",
        "What do you want to listen to?",
        "Search",
    ] {
        let case = key("return", Role::TextField, name).holding("rain songs");
        let case = case.app("Player", "com.example.player");
        assert!(happens(&case.said("play rain songs")), "{name}");
    }
}
