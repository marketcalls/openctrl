//! Work that openctrl does beside the screen, and work that needs more than the words: only the AI knows of it.

use super::*;

/// openctrl can write slides here, and an app for them is installed.
fn with_slides(stage: &mut Stage) {
    let presents = Presents::new(&stage.world);
    *presents.apps.borrow_mut() = vec![slides_app("Deckmaker", "example.deckmaker")];
    stage.presenter = Some(presents);
}

/// Nobody makes a slide with a press, and a decision model that says "done" would end the order before the first one is there.
#[test]
fn slides_are_for_the_ai_at_once() {
    let orders: [Order; 10] = [
        ("make a presentation about water", None),
        ("ten slides on rivers", None),
        ("add a slide about rain", None),
        ("delete slide 3", None),
        ("make the heading on slide 3 larger", None),
        ("make a Deckmaker about tea", None),
        ("how about making a presentation on water", None),
        ("पानी पर एक प्रेजेंटेशन बनाओ", None),
        ("பிரசன்டேஷன்ல ஒரு ஸ்லைடு சேர்", None),
        ("एक और जोड़ो", Some("add one more slide")),
    ];
    for way in WITH_DECISIONS {
        for order in orders {
            let mut stage = real(letters(), [says([step(Step::Say("Hm.".into()))])]);
            with_slides(&mut stage);
            with(&mut stage, way, [sure("Unread")]);
            play(&mut stage, order);
            assert_eq!(asked(&stage), [""; 0], "{way:?} {order:?}");
            assert_eq!(stage.inputs(), [""; 0], "{way:?} {order:?}");
        }
    }
    // One that is there is opened like anything else.
    let mut stage = real(letters(), [says([press("Unread"), done("Filtered.")])]);
    with_slides(&mut stage);
    with(&mut stage, Deciding::DecisionsFirst, [picks("", 0.0)]);
    play(&mut stage, ("open the presentation", None));
    assert!(!asked(&stage).is_empty());
}

fn after(stage: &mut Stage, words: &str, wish: &str) {
    let before = vec![Earlier {
        wish: wish.into(),
        end: End::Done("It is there.".into()),
        ago: Duration::from_secs(5),
    }];
    stage.world.borrow_mut().words = words.into();
    let told = Told {
        words: Some(words.into()),
        ..Told::default()
    };
    stage.with(|worker| worker.go_on(Rest::new(told).after(before)));
}

/// Nothing in these words says that they are about the slides that were made a moment ago.
#[test]
fn what_is_to_change_in_new_slides_is_for_the_ai() {
    for (before, is_asked) in [
        ("make a presentation about water", false),
        ("open my letters", true),
    ] {
        for words in ["the heading should be Rain", "remove the second one"] {
            let mut stage = real(letters(), [says([step(Step::Say("Hm.".into()))])]);
            with_slides(&mut stage);
            with(&mut stage, Deciding::DecisionsFirst, [picks("", 0.0)]);
            after(&mut stage, words, before);
            assert_eq!(!asked(&stage).is_empty(), is_asked, "{before}: {words}");
        }
    }
}

/// "Send it to Kim" with a picture on the clipboard. A decision model knows nothing of the picture, also after the AI has begun: it would
/// open what it knows of Kim.
#[test]
fn what_goes_along_with_the_words_is_for_the_ai() {
    for (goes_along, is_asked) in [(true, false), (false, true)] {
        let replies = [
            says([press("Write")]),
            says([step(Step::Say("Hm.".into()))]),
        ];
        let mut stage = real(letters(), replies);
        with(
            &mut stage,
            Deciding::DecisionsFirst,
            [picks("", 0.0), picks("", 0.0)],
        );
        let words = "send Kim Stone this";
        stage.world.borrow_mut().words = words.into();
        let told = Told {
            words: Some(words.into()),
            ..Told::default()
        };
        let rest = Rest::new(told);
        let rest = match goes_along {
            true => rest.with_note("There is a picture on the clipboard."),
            false => rest,
        };
        stage.with(|worker| worker.go_on(rest));
        assert_eq!(!asked(&stage).is_empty(), is_asked, "{goes_along}");
    }
}
