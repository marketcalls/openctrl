//! When a presentation counts as open, which one the person sees in the end, and that nobody claims more than openctrl has seen.

use super::*;
use crate::hands::{LONGEST, PersonDid};
use std::time::Duration;

/// A window of the app that shows presentations.
fn of_the_app(number: u64, title: &str) -> Pane {
    let mut pane = pane(number, "Slides", title, vec![text("Something")]);
    pane.window.app = slides_app("Slides", "example.slides");
    pane
}

fn sign_in() -> Pane {
    let mut pane = of_the_app(91, "Sign in to your account");
    pane.window.dialog = true;
    pane
}

/// They write on and on, for so long.
fn types_for(stage: &mut Stage, long: Duration) {
    let until = Instant::now() + long;
    stage.world.borrow_mut().hands = Some(Box::new(move || PersonDid {
        typed: Some(Instant::now().min(until)),
        ..PersonDid::default()
    }));
}

/// The app would take the rest of their sentence, and that could write over a slide.
#[test]
fn a_finished_presentation_does_not_come_up_under_their_keys() {
    let (mut stage, presents) = desk([
        says([makes("Water", 8), done("Your presentation is open.")]),
        says([done("It is ready.")]),
    ]);
    types_for(&mut stage, Duration::from_secs(3_600));
    let report = stage.play(ORDERED);
    assert_eq!(presents.calls(), ["write 8 into Water"]);
    assert_eq!(front(&stage), "Shopping");
    contains(&stage.told_ai(1), "It is saved in Documents as \"Water\"");
    contains(
        says_done(&report),
        "You were typing, so I left the presentation closed.",
    );
    contains(says_done(&report), "in Documents as \u{201c}Water\u{201d}.");

    // After a pause it opens all the same.
    let (mut stage, presents) = desk([says([makes("Water", 8), done("It is open.")])]);
    types_for(&mut stage, LONGEST / 2);
    let report = stage.play(ORDERED);
    assert_eq!(
        presents.calls(),
        ["write 8 into Water", "open Water in Slides"]
    );
    assert_eq!(says_done(&report), "It is open.");
}

/// "No, make it about rivers instead": what was given up must not lie on top of what was ordered.
#[test]
fn what_was_given_up_does_not_open_over_the_other_one() {
    let first = || says([order(portion("Maps", 1..=10, true))]);
    let rivers = || says([makes("Rivers", 8), done("Your presentation is open.")]);
    let (mut stage, presents) = desk([first(), rivers()]);
    stage.person.adds = [
        vec![],
        vec![],
        vec!["no, make it about rivers instead".into()],
    ]
    .into();
    let report = stage.play("make a presentation with sixty slides about maps");
    assert_eq!(
        presents.calls(),
        [
            "write 10 into Maps",
            "write 8 into Rivers",
            "open Rivers in Slides"
        ]
    );
    assert_eq!(front(&stage), "Rivers - Slides");
    // Nothing is lost, and they hear of it.
    assert_eq!(
        says_done(&report),
        "Your presentation is open.\n\u{201c}Maps\u{201d} is in Documents, with 10 slides."
    );
}

#[test]
fn another_presentation_of_the_same_app_is_not_the_new_one() {
    let (mut stage, presents) = desk([
        says([makes("Water", 8), done("It is open.")]),
        says([done("It is there.")]),
        says([done("It is there.")]),
    ]);
    let sam = of_the_app(90, "From Sam - Slides");
    stage.world.borrow_mut().show(sam);
    *presents.shows.borrow_mut() = vec![of_the_app(90, "From Sam - Slides")];
    let report = stage.play(ORDERED);
    let told = stage.told_ai(1);
    contains(&told, "It was handed over to \"Slides\"");
    contains(&told, "shows something else: \"From Sam - Slides\"");
    assert!(!told.contains("It is open in"), "{told}");
    // And the person hears that openctrl does not know it.
    let end = format!("{:?}", report.outcome);
    contains(&end, "openctrl could not see what came of the last step.");
}

#[test]
fn a_window_for_signing_in_is_not_the_presentation() {
    let after = |panes: Vec<Pane>| {
        let (mut stage, presents) = desk([
            says([makes("Water", 8), done("It is open.")]),
            says([done("It is open.")]),
            says([done("It is open.")]),
        ]);
        *presents.shows.borrow_mut() = panes;
        stage.play(ORDERED);
        stage.told_ai(1)
    };
    let told = after(vec![sign_in()]);
    contains(&told, "shows something else: \"Sign in to your account\"");
    assert!(!told.contains("It is open in"), "{told}");
    // There it is, and the window lies on it.
    let told = after(vec![of_the_app(92, "Water - Slides"), sign_in()]);
    contains(
        &told,
        "It is open in \"Slides\", and something lies in front of it",
    );
    contains(&told, "sign in nowhere");
}

/// Some write only their own name above their windows. Then a new window is the best that openctrl can see, and the AI has to look.
#[test]
fn an_app_that_never_shows_the_name_is_looked_at() {
    let (mut stage, presents) = desk([
        says([makes("Water", 8), done("It is open.")]),
        says([done("It is open.")]),
    ]);
    *presents.shows.borrow_mut() = vec![of_the_app(93, "Slides")];
    let report = stage.play(ORDERED);
    contains(&stage.told_ai(1), "does not say whether it is this one");
    assert_eq!(says_done(&report), "It is open.");
    assert_eq!(stage.requests(), 2);
}

/// Nobody can list all the words for "it is open" in all languages.
#[test]
fn nobody_hears_that_it_is_open_if_nothing_could_open_it() {
    for claim in [
        "प्रेजेंटेशन खुली है।",
        "प्रेजेंटेशन खुल गई है।",
        "பிரசன்டேஷன் திறந்திருக்கு.",
        "presentation khul gayi hai",
        "You can see it on the screen now.",
        "ప్రెజెంటేషన్ తెరిచి ఉంది.",
    ] {
        for as_done in [true, false] {
            let cue = |text: &str| {
                if as_done {
                    done(text)
                } else {
                    step(Step::Say(text.into()))
                }
            };
            let more = "No number for your house was there, so slide 3 has none.";
            let (mut stage, presents) = desk([
                says([makes("Water", 8)]),
                says([cue(claim)]),
                // Only whoever may have claimed it, in words that openctrl does not know, is asked again.
                says([cue(more)]),
            ]);
            presents.apps.borrow_mut().clear();
            let report = stage.play(ORDERED);
            let told = match &report.outcome {
                Outcome::Done(text) | Outcome::Said(text) => text.clone(),
                other => panic!("{other:?}"),
            };
            assert!(!told.contains(claim.trim_end_matches(['.', '।'])), "{told}");
            contains(&told, "No app on this computer shows presentations.");
            contains(&told, "It is in Documents as \u{201c}Water\u{201d}.");
        }
    }
    // What else they have to know stays.
    let (mut stage, presents) = desk([
        says([makes("Water", 8)]),
        says([done(
            "The presentation is open. Slide 3 has no number, because I found none.",
        )]),
    ]);
    presents.apps.borrow_mut().clear();
    let report = stage.play(ORDERED);
    contains(
        says_done(&report),
        "Slide 3 has no number, because I found none.",
    );
    assert!(!says_done(&report).contains("is open"), "{report:?}");
}

/// They are writing something else, and a window that comes to the front takes the keyboard away from them.
#[test]
fn whoever_does_not_want_it_opened_hears_where_it_is() {
    for words in [
        "make a presentation about tea but don't open it",
        "make a presentation about tea without opening it",
        "make a presentation about tea and do not open the file",
        "चाय पर प्रेजेंटेशन बनाओ पर खोलना मत",
        "चाय पर प्रेजेंटेशन बनाओ, उसे मत खोलना",
        "chai par presentation banao par kholna mat",
        "டீ பத்தி ஒரு பிரசன்டேஷன் பண்ணு, ஆனா திறக்க வேண்டாம்",
        "tea pathi oru ppt pannu, aana open panna vendam",
    ] {
        let (mut stage, presents) = desk([says([makes("Tea", 3), done("It is open.")])]);
        let report = stage.play(words);
        assert_eq!(presents.calls(), ["write 3 into Tea"], "{words}");
        assert_eq!(front(&stage), "Shopping");
        assert_eq!(
            says_done(&report),
            "\u{201c}Tea\u{201d} is in Documents, with 3 slides.",
            "{words}"
        );
    }
    // The AI has understood it, in words that openctrl does not know.
    let (mut stage, presents) = desk([says([
        order(Order::Make(Portion {
            name: "Tea".into(),
            slides: titled(1..=3),
            stays_closed: true,
            ..Portion::default()
        })),
        done("It is ready."),
    ])]);
    let report = stage.play("make a presentation about tea in the background, I am writing");
    assert_eq!(presents.calls(), ["write 3 into Tea"]);
    contains(says_done(&report), "It is ready.");
    contains(says_done(&report), "is in Documents, with 3 slides.");
    // Everybody else sees it.
    for words in [
        "make a presentation about tea and open it",
        "don't open my mail, just make a presentation about tea",
        "make a presentation about why shops don't open on Sunday",
    ] {
        let (mut stage, presents) = desk([says([makes("Tea", 3), done("It is open.")])]);
        stage.play(words);
        assert_eq!(presents.calls().len(), 2, "{words}");
    }
}

/// Nobody takes the second half of a request for done because the first one is.
#[test]
fn what_was_to_be_sent_as_well_is_not_forgotten() {
    for words in [
        "make a presentation about tea and send it to Mara",
        "make a ppt about tea and mail it to Mara",
        "चाय पर एक प्रेजेंटेशन बनाकर मारा को भेजो",
        "டீ பத்தி ஒரு ppt பண்ணி மாராவுக்கு அனுப்பு",
    ] {
        let (mut stage, _) = desk([
            says([makes("Tea", 3), done("The presentation is open.")]),
            says([done(
                "It is open. I could not send it, because there is no mail app.",
            )]),
        ]);
        let report = stage.play(words);
        contains(&stage.told_ai(1), "They also wanted it sent");
        contains(says_done(&report), "I could not send it");
        assert_eq!(stage.requests(), 2, "{words}");
    }
    for words in [
        "make a presentation about tea",
        "make a presentation about how to send a parcel",
        "make a presentation about tea, but don't send it to anybody",
    ] {
        let (mut stage, _) = desk([says([makes("Tea", 3), done("It is open.")])]);
        stage.play(words);
        assert_eq!(stage.requests(), 1, "{words}");
    }
}
