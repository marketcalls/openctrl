use super::ask::EXAMPLES;
use super::*;
use crate::film::{Changes, CutState, Part};

#[test]
fn every_example_for_the_ai_is_understood_and_allowed() {
    for line in EXAMPLES {
        let said = understand(line, &seen());
        assert!(matches!(said, Said::Orders(_)), "{line}");
        assert!(answer(line, &seen()).is_ok(), "{line}");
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
        "bring back number 3",
        "mute the computer\nbring back from 0:12 to 0:18",
        "bring back everything",
        "close",
    ] {
        assert!(answer(text, &seen()).is_err(), "{text}");
    }
    let why = |text: &str| answer(text, &seen()).unwrap_err();
    let strange = why("cut out from 0:12 to 0:18\n- make it \"sparkle\"");
    assert!(
        strange.contains("\u{201c}make it 'sparkle'\u{201d}"),
        "{strange}"
    );
    let save = why("save it");
    assert!(
        save.contains("save it") && save.contains("Only you"),
        "{save}"
    );
}

#[test]
fn an_ai_knows_the_numbers_of_the_cuts() {
    let mut changes = Changes::default();
    for (from, to) in [(40, 45), (12, 18)] {
        changes.cut_out(Part::between(
            Millis::of_seconds(from),
            Millis::of_seconds(to),
        ));
    }
    changes.set_cut(1, CutState::Back);
    let seen = Seen {
        cuts: changes.cuts.to_vec(),
        ..seen()
    };
    let text = request("bring back the one in the middle", &seen);
    assert!(
        text.contains("\n1. 0:12 to 0:18\n2. 0:40 to 0:45, brought back\n"),
        "{text}"
    );
}
