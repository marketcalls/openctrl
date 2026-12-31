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
