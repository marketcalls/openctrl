//! What is not for the window for cutting, and sentences as no person says them.

use super::*;

#[test]
fn what_is_about_something_else_goes_on() {
    for text in [
        "",
        "...",
        "what time is it",
        "how long is the video",
        "open the browser",
        "send the video to Sam",
        "write a mail to Sam about the video",
        "mute",
        // Nobody wants only its sound gone who says this.
        "turn off the computer",
        "louder",
        "quieter",
        "unmute",
        "volume up",
        "delete the mail",
        "record this window",
        "thanks",
        "scroll down",
        "make a presentation about tea",
        "delete slide 4",
        "தண்ணீர் பத்தி ஒரு ppt பண்ணு",
        "what is a second",
        "yes",
    ] {
        assert_eq!(understand(text, &seen()), Said::NotForTheVideo, "{text}");
    }
}

/// Every word has to fit, so nothing is cut out because of half a sentence.
#[test]
fn what_has_to_be_thought_about_is_for_an_ai() {
    for text in [
        "cut out all the pauses",
        "make the video shorter",
        "cut out the part where I say hello",
        "cut out from 0:12",
        "cut out from the door to the window",
        "hide the part with my name in the video",
        "make my voice sound better",
        "cut out the boring minutes",
        "trim the silence",
        "the camera blue",
    ] {
        assert_eq!(understand(text, &seen()), Said::ForTheAi, "{text}");
    }
}

/// "Delete it" can mean the whole recording, as long as no part is chosen. And "do not" turns everything around.
#[test]
fn what_could_cost_something_is_not_guessed() {
    for text in [
        "delete it",
        "delete",
        "remove this",
        "don't cut out from 0:12 to 0:18",
        "do not save it",
        "hide everything",
        "never mute the computer",
        "delete the video",
        "save it to the desktop",
        "save it as lesson one and cut out the boring bit",
        "cut out everything from 0:12 to 0:18 except the middle",
    ] {
        let said = understand(text, &seen());
        assert!(!matches!(said, Said::Orders(_)), "{text}: {said:?}");
    }
    let chosen = Seen {
        is_chosen: true,
        ..seen()
    };
    let expected = Said::Orders(vec![Order::CutOut(Stretch::Chosen)]);
    for text in ["delete it", "remove this", "cut it out", "delete this part"] {
        assert_eq!(understand(text, &chosen), expected, "{text}");
    }
}

/// Words of orders in any order. Nothing may end the app, and nothing may take long.
#[test]
fn no_mixture_of_words_is_a_problem() {
    use crate::task::random::Chance;
    const WORDS: [&str; 46] = [
        "cut",
        "out",
        "from",
        "to",
        "0:12",
        "18",
        "seconds",
        "one",
        "twenty",
        "the",
        "start",
        "end",
        "and",
        "then",
        "save",
        "it",
        "as",
        "a",
        "gif",
        "camera",
        "smaller",
        "bottom",
        "left",
        "my",
        "voice",
        "louder",
        "hide",
        "top",
        "right",
        "corner",
        "marker",
        "second",
        "last",
        "first",
        "play",
        "back",
        "bring",
        "before",
        "after",
        "here",
        "half",
        "minute",
        "99999",
        "\u{201c}x y\u{201d}",
        "काट",
        ",",
    ];
    let begin = std::time::Instant::now();
    for seed in 0..200 {
        let chance = Chance::new(seed);
        let many = 1 + chance.below(24);
        let words: Vec<_> = (0..many)
            .filter_map(|_| chance.one(&WORDS))
            .copied()
            .collect();
        let text = words.join(" ");
        let _ = (understand(&text, &seen()), read(&text), during(&text));
    }
    println!("200 mixtures in {:?}", begin.elapsed());
    // Each "and" could be the end of a name, and the last word spoils all of it.
    for all in [
        "save it as lesson and cut ",
        "hide the price and hide ",
        "cut out from 0:12 to 0:18 and ",
    ] {
        let mut text = all.repeat(40);
        text.truncate(
            text.match_indices(' ')
                .nth(98)
                .map_or(text.len(), |it| it.0),
        );
        let begin = std::time::Instant::now();
        let said = understand(&format!("{text} nonsense"), &seen());
        println!(
            "{all}: {:?} {}",
            begin.elapsed(),
            matches!(said, Said::Orders(_))
        );
    }
    let long = "cut out from 0:12 to 0:18 and ".repeat(400);
    assert!(!matches!(understand(&long, &seen()), Said::Orders(_)));
}

/// What is said about the picture there is about one that does not exist yet, and not about the video.
#[test]
fn a_picture_of_the_screen_is_not_for_the_video_in_front() {
    for text in [
        "take a picture of the screen",
        "take a picture of the screen and save it",
        "take a picture of this window and copy it",
        "पूरी स्क्रीन की फोटो लो और सेव करो",
        "முழு screen-ஐயும் படம் எடுத்து சேமி",
    ] {
        assert_eq!(understand(text, &seen()), Said::NotForTheVideo, "{text}");
    }
}
