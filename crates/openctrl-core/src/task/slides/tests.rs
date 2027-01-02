//! Whole tasks with a recorded AI, a pretend computer and the real rules: what was ordered is there at the end, and nobody was asked.

use super::*;
use crate::Wish;
use crate::ai::{AiTrouble, Step};
use crate::safety::{Rules, Told};
use crate::scene::Scene;
use crate::slides::{Change, Field, Slide};
use crate::task::earlier::{Earlier, End};
use crate::task::fake::*;
use crate::task::memory::Rest;
use crate::task::stage::{Stage, stage};
use crate::task::{Heard, Limit, Report, Visit};
use std::rc::Rc;
use std::time::Instant;

mod again;
mod agents;
mod foreign;
mod meant;
mod opening;
mod questions;
mod troubles;

const ORDERED: &str = "make a presentation with eight slides about water";

/// Notes in front, an app for presentations, and the real rules.
fn desk<const N: usize>(replies: [Says; N]) -> (Stage, Rc<Presents>) {
    let notes = pane(1, "Notes", "Shopping", vec![text("Milk")]);
    let mut stage = stage(vec![notes], replies);
    let presents = Presents::new(&stage.world);
    {
        let mut world = stage.world.borrow_mut();
        world.rules = Some(Rules::default());
        world.closes = Some(Closes::AtOnce);
    }
    stage.presenter = Some(presents.clone());
    (stage, presents)
}

fn titled(numbers: std::ops::RangeInclusive<usize>) -> Vec<Slide> {
    let slide = |number| Slide {
        title: format!("Fact {number}"),
        points: vec!["Water runs downhill".into()],
        ..Slide::default()
    };
    numbers.map(slide).collect()
}

fn portion(name: &str, numbers: std::ops::RangeInclusive<usize>, more: bool) -> Order {
    Order::Make(Portion {
        name: name.into(),
        slides: titled(numbers),
        more,
        ..Portion::default()
    })
}

fn order(order: Order) -> Cue {
    step(Step::Slides(order))
}

fn makes(name: &str, many: usize) -> Cue {
    order(portion(name, 1..=many, false))
}

fn change(name: Option<&str>, changes: Vec<Change>) -> Order {
    Order::Change(Changes {
        name: name.map(Into::into),
        all: changes,
        ..Changes::default()
    })
}

fn adds(behind: usize, title: &str) -> Change {
    Change::AddAfter {
        slide: behind,
        new: Box::new(Slide {
            title: title.into(),
            ..Slide::default()
        }),
    }
}

fn retitles(slide: usize, title: &str) -> Change {
    Change::Edit {
        slide,
        with: vec![Field::Title(title.into())],
    }
}

fn says_done(report: &Report) -> &str {
    match &report.outcome {
        Outcome::Done(text) => text,
        other => panic!("{other:?}"),
    }
}

fn contains(text: &str, part: &str) {
    assert!(text.contains(part), "{part:?} is missing in:\n{text}");
}

fn nobody_was_asked(stage: &Stage) {
    assert_eq!(stage.person.questions, [""; 0]);
}

/// The title of the window in front.
fn front(stage: &Stage) -> String {
    stage.world.borrow().front().window.title.clone()
}

#[test]
fn eight_slides_are_made_and_opened_with_one_request_and_no_question() {
    for wants_no_questions in [false, true] {
        let replies = [says([makes("Water", 8), done("The presentation is open.")])];
        let (mut stage, presents) = desk(replies);
        stage.person.wants_no_questions = wants_no_questions;
        let report = stage.play(ORDERED);
        assert_eq!(says_done(&report), "The presentation is open.");
        assert!(!report.must_be_read);
        assert_eq!(stage.requests(), 1);
        assert_eq!(
            presents.calls(),
            ["write 8 into Water", "open Water in Slides"]
        );
        assert_eq!(front(&stage), "Water - Slides");
        assert_eq!(report.so_far.did, ["Writing 8 slides", "Opening Water"]);
        nobody_was_asked(&stage);
    }
}

/// "Write" also orders a text that has to be typed, and here nothing is typed.
#[test]
fn a_presentation_that_was_to_be_written_is_the_work() {
    for words in [
        "write a presentation about water",
        "Write a story about water as a presentation with eight slides",
        "write me a presentation with a summary of our notes",
    ] {
        let end = "Your presentation has eight slides. The third one says how much water a house needs, and there I have left out the \
                   number for yours, because I could not find it anywhere on this computer.";
        let (mut stage, presents) = desk([says([makes("Water", 8), done(end)])]);
        stage.person.wants_no_questions = true;
        let report = stage.play(words);
        assert_eq!(says_done(&report), end, "{words}");
        assert_eq!(stage.requests(), 1, "{words}");
        assert_eq!(presents.calls().len(), 2, "{words}");
    }
}

#[test]
fn sixty_slides_come_in_portions_into_one_file_that_is_opened_once() {
    let part = |ten: usize| order(portion("Maps", ten * 10 - 9..=ten * 10, ten < 6));
    let replies = [
        says([part(1), part(2)]),
        says([part(3), part(4), part(5)]),
        says([part(6), done("Your sixty slides are open.")]),
    ];
    let (mut stage, presents) = desk(replies);
    let report = stage.play("make a presentation with sixty slides about the history of maps");
    assert_eq!(says_done(&report), "Your sixty slides are open.");
    let calls = [
        "write 10 into Maps",
        "write 20 into Maps",
        "write 30 into Maps",
        "write 40 into Maps",
        "write 50 into Maps",
        "write 60 into Maps",
        "open Maps in Slides",
    ];
    assert_eq!(presents.calls(), calls);
    let expected: Vec<_> = (1..=60).map(|number| format!("Fact {number}")).collect();
    assert_eq!(presents.titles("Maps"), expected);
    let told = stage.told_ai(1);
    contains(
        &told,
        "\"Writing slides 1 to 10 of 60\": done. It has 10 slides now.",
    );
    contains(&told, "Send the next ones with the same name.");
    let did = &report.so_far.did;
    assert_eq!(did[1], "Writing slides 11 to 20 of 60");
    assert_eq!(did[5..], ["Writing slides 51 to 60 of 60", "Opening Maps"]);
    nobody_was_asked(&stage);
}

/// What the person sees and hears, as the bar shows it.
#[test]
fn the_bar_says_how_far_it_is() {
    assert_eq!(writing(0, 8, false, Some(8)), "Writing 8 slides");
    assert_eq!(writing(0, 1, false, None), "Writing 1 slide");
    assert_eq!(
        writing(0, 10, true, Some(60)),
        "Writing slides 1 to 10 of 60"
    );
    assert_eq!(writing(20, 10, true, None), "Writing slides 21 to 30");
    assert_eq!(
        writing(50, 10, false, Some(60)),
        "Writing slides 51 to 60 of 60"
    );
    assert_eq!(writing(60, 1, false, Some(60)), "Writing slide 61");
    // Whoever announces more than was ordered knows something that openctrl does not.
    assert_eq!(writing(50, 10, true, Some(60)), "Writing slides 51 to 60");
    for (words, many) in [
        ("make a presentation with sixty slides about maps", Some(60)),
        ("10 slides on rivers", Some(10)),
        ("make a 12 slide deck", Some(12)),
        ("make the heading on slide 3 larger", None),
        ("make a presentation", None),
    ] {
        assert_eq!(all_ordered(words), many, "{words}");
    }
}

/// A task of its own, after another one that was over a while ago.
fn next_task(stage: &mut Stage, words: &str, before: &str, minutes: u64) -> Report {
    stage.world.borrow_mut().words = words.into();
    let told = Told {
        words: Some(words.into()),
        ..Told::default()
    };
    let earlier = Earlier {
        wish: Wish {
            words: before.into(),
            ..Wish::default()
        },
        end: End::Done("The presentation is open.".into()),
        ago: Duration::from_secs(minutes * 60),
    };
    stage.with(|worker| worker.go_on(Rest::new(told).after(vec![earlier])))
}

#[test]
fn an_hour_later_a_slide_is_added_and_all_others_stay() {
    let (mut stage, presents) = desk([
        says([makes("Water", 8), done("It is open.")]),
        says([order(Order::Read { name: None })]),
        says([
            order(change(
                None,
                vec![adds(8, "What it costs"), retitles(3, "Rain")],
            )),
            done("The slide about costs is there."),
        ]),
    ]);
    stage.play(ORDERED);
    let report = next_task(&mut stage, "add a slide about costs", ORDERED, 60);
    assert_eq!(says_done(&report), "The slide about costs is there.");
    let titles = presents.titles("Water");
    let expected = [
        "Fact 1", "Fact 2", "Rain", "Fact 4", "Fact 5", "Fact 6", "Fact 7", "Fact 8",
    ];
    assert_eq!(titles[..8], expected);
    assert_eq!(titles[8..], ["What it costs"]);
    assert_eq!(
        presents.calls()[2..],
        ["write 9 into Water", "open Water in Slides"]
    );
    // The window was closed before, so there is one and not two.
    let inputs = stage.inputs();
    contains(&inputs.join("\n"), "Close the window in Water - Slides");
    let world = stage.world.borrow();
    let windows = world
        .panes
        .iter()
        .filter(|it| it.window.title == "Water - Slides");
    assert_eq!(windows.count(), 1);
    drop(world);
    let told = stage.told_ai(2);
    contains(&told, "This is \"Water\", with 8 slides and the look");
    contains(
        &told,
        "| 3 {\"title\":\"Fact 3\",\"points\":[\"Water runs downhill\"]}",
    );
    assert!(!told.contains("taken"), "{told}");
    nobody_was_asked(&stage);
}

/// Whoever speaks of "it" means what is in front, or what it was about a moment ago.
#[test]
fn make_it_shorter_is_about_the_presentation() {
    for words in [
        "make it shorter",
        "translate it into Tamil",
        "add one about costs",
    ] {
        for closes_it in [false, true] {
            let (mut stage, presents) = desk([
                says([makes("Water", 2), done("It is open.")]),
                says([
                    order(change(None, vec![retitles(1, "Rain")])),
                    done("Changed."),
                ]),
            ]);
            stage.play(ORDERED);
            if closes_it {
                stage.world.borrow_mut().panes.pop();
            }
            let report = next_task(&mut stage, words, ORDERED, 1);
            assert_eq!(says_done(&report), "Changed.", "{words}");
            assert_eq!(presents.titles("Water"), ["Rain", "Fact 2"]);
        }
    }
}

#[test]
fn two_presentations_on_one_day_are_two_files() {
    let (mut stage, presents) = desk([
        says([makes("Water", 8), done("It is open.")]),
        says([makes("Tea", 3), done("It is open.")]),
        says([makes("Water", 4), done("It is open.")]),
        // Without a name it is the newest, and with one the newest of those that are called like that.
        says([
            order(change(Some("water"), vec![retitles(1, "Rain")])),
            done("Changed."),
        ]),
        says([
            order(change(Some("Tea"), vec![retitles(1, "Leaves")])),
            done("Changed."),
        ]),
    ]);
    for words in [
        ORDERED,
        "make a presentation about tea",
        "make a new presentation about water with four slides",
        "change the first title of the presentation about water to Rain",
        "change the first title of the presentation about tea to Leaves",
    ] {
        stage.play(words);
    }
    assert_eq!(presents.titles("Water").len(), 8);
    assert_eq!(
        presents.titles("Water (2)"),
        ["Rain", "Fact 2", "Fact 3", "Fact 4"]
    );
    assert_eq!(presents.titles("Tea"), ["Leaves", "Fact 2", "Fact 3"]);
    assert_eq!(
        presents.calls()[4..6],
        ["write 4 into Water (2)", "open Water (2) in Slides"]
    );
}

#[test]
fn what_the_ai_hears_names_the_file_and_what_to_do_next() {
    let (mut stage, presents) = desk([
        says([makes("Water", 8), step(Step::Look)]),
        says([done("It is open.")]),
    ]);
    presents.divides.set(Some(4));
    stage.play(ORDERED);
    let told = stage.told_ai(1);
    for part in [
        "\"Writing 8 slides\": done. It is saved in Documents as \"Water\", with 9 slides.",
        "Slide 4 was too long and became slides 4 and 5.",
        "\"Opening Water\": done. It is open in \"Slides\". Change it with change_slides.",
        "For a PDF, use the save or export window of the app.",
        "sign in nowhere",
    ] {
        contains(&told, part);
    }
}

/// A picture that was made in openctrl a moment ago
#[test]
fn the_newest_picture_goes_onto_the_slide() {
    let with_picture = || {
        let mut slides = titled(1..=2);
        slides[1].picture = Some(Picture::Newest);
        order(Order::Make(Portion {
            name: "Water".into(),
            slides,
            ..Portion::default()
        }))
    };
    let (mut stage, presents) = desk([says([with_picture(), done("It is open.")])]);
    *presents.picture.borrow_mut() = Some("river".into());
    stage.play(ORDERED);
    let kept = presents.kept.borrow()[0].presentation.slides[1]
        .picture
        .clone();
    assert_eq!(kept, Some(Picture::Kept("river".into())));

    let (mut stage, presents) = desk([
        says([with_picture()]),
        says([makes("Water", 2), done("It is open.")]),
    ]);
    stage.play(ORDERED);
    contains(&stage.told_ai(1), "not done. openctrl has no picture yet");
    assert_eq!(presents.calls().len(), 2);
}

/// "No picture yet" would be wrong, because the person sees it in front of them.
#[test]
fn a_full_disk_is_not_taken_for_no_picture() {
    let mut slides = titled(1..=2);
    slides[1].picture = Some(Picture::Newest);
    let with_picture = Order::Make(Portion {
        name: "Water".into(),
        slides,
        ..Portion::default()
    });
    let (mut stage, presents) = desk([
        says([order(with_picture)]),
        says([makes("Water", 2), done("It is open, without the picture.")]),
    ]);
    *presents.picture.borrow_mut() = Some("river".into());
    presents.keeps_nothing.set(true);
    stage.play(ORDERED);
    let told = stage.told_ai(1);
    contains(&told, "not done. There is a picture");
    contains(&told, "no room on the disk");
    assert!(!told.contains("no picture yet"), "{told}");
}

/// Otherwise they say "add a slide" tomorrow, and openctrl knows nothing of it.
#[test]
fn what_cannot_be_changed_tomorrow_is_told() {
    let steps = || {
        [
            says([makes("Water", 2)]),
            says([order(change(None, vec![retitles(1, "Rain")]))]),
            says([done("It is open.")]),
        ]
    };
    for keeps_nothing in [false, true] {
        let (mut stage, presents) = desk(steps());
        presents.keeps_nothing.set(keeps_nothing);
        stage.play(ORDERED);
        for turn in 1..=2 {
            let told = stage.told_ai(turn);
            assert_eq!(told.contains("only until openctrl ends"), keeps_nothing);
        }
    }
}

/// Only an AI that can use the steps has anything of the rules for them.
#[test]
fn the_rules_speak_of_presentations_only_where_somebody_writes_them() {
    for writes in [false, true] {
        let (mut stage, _) = desk([says([done("Hello.")])]);
        if !writes {
            stage.presenter = None;
        }
        stage.play("hello");
        let has = stage
            .told_ai(0)
            .contains("never written as an outline into an answer");
        assert_eq!(has, writes);
    }
}
