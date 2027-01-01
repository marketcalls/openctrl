use super::ask::EXAMPLES;
use super::*;

#[test]
fn every_example_for_the_ai_is_understood() {
    for line in EXAMPLES {
        let said = understand(line, &seen());
        assert!(matches!(said, Said::Orders(_)), "{line}");
        let request = request("make it nicer", &seen());
        assert!(request.contains(line), "{line}");
    }
}

#[test]
fn an_ai_gets_the_wish_and_nothing_of_the_video() {
    let text = request("make it\n\"nicer\"", &seen());
    assert!(text.contains("The person said: \"make it 'nicer'\""));
    assert!(text.contains("0:48 long") && text.contains("is at 0:21"));
}

#[test]
fn the_answer_of_an_ai_counts_only_as_a_whole() {
    let orders = answer(
        "- cut out from 0:12 to 0:18\n2. mute the computer\n",
        &seen(),
    );
    assert_eq!(orders.map(|it| it.len()), Ok(2));
    for text in [
        "",
        "nothing",
        "Nothing.",
        "I would cut out the pauses.",
        "cut out from 0:12 to 0:18\nI hope this helps!",
        // Only the person decides what leaves openctrl, and what can be seen again.
        "cut out from 0:12 to 0:18\nsave it",
        "copy it",
        "send",
        "show it again",
        "undo",
        "start over",
        "close",
    ] {
        assert!(answer(text, &seen()).is_err(), "{text}");
    }
}
