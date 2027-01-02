//! Cutting a recording of 48 seconds, and looking at single pixels.

use super::*;
use crate::{Thing, ThingKind};
use openctrl_core::editor::{Amount, Area, At, Corner, Side, Spot};
use openctrl_core::film::{
    Back, By, CameraForm, CameraSize, Changes, CutKind, Event, Grow, Millis, Moment, Order, Part,
    Pointed, Recorded, Recording, Said, Speed, Steps, Stretch, Track, Tracks, Trail, Use,
    understand,
};
use std::sync::Arc;

const SECOND: fn(u64) -> Millis = Millis::of_seconds;

fn part(from: u64, to: u64) -> Part {
    Part::between(SECOND(from), SECOND(to))
}

fn recorded() -> Recorded {
    Recorded {
        width: 100,
        height: 60,
        length: SECOND(48),
        tracks: Tracks {
            voice: true,
            pointer: true,
            ..Tracks::default()
        },
        own_commands: vec![part(46, 48)].into(),
        marks: vec![SECOND(30)].into(),
        ..Recorded::default()
    }
}

fn cutter() -> Cutter {
    let recorded = recorded();
    let changes = Changes::first(&recorded);
    Cutter::new(Arc::new(recorded), changes, Steps::default())
}

fn from_to(from: u64, to: u64) -> Stretch {
    Stretch::Between(Moment::At(SECOND(from)), Moment::At(SECOND(to)))
}

fn is_changed(done: &Done) -> bool {
    matches!(done, Done::Changed(_))
}

/// As the design shows it: 0:48, and 6 seconds less after the cut.
#[test]
fn a_part_is_cut_out_and_comes_back() {
    let mut cutter = cutter();
    let here = SECOND(21);
    assert_eq!(
        cutter.length(),
        SECOND(46),
        "the word \u{201c}stop\u{201d} is out"
    );
    assert!(is_changed(
        &cutter.carry_out(&Order::CutOut(from_to(12, 18)), here)
    ));
    assert_eq!(cutter.length(), SECOND(40));
    assert_eq!(cutter.finished(here), SECOND(15));
    assert_eq!(cutter.in_recording(SECOND(15)), here);
    assert_eq!(cutter.finished(SECOND(14)), SECOND(12));
    assert!(!cutter.is_kept());

    cutter.carry_out(&Order::BringBack(Back::Last), here);
    assert_eq!(cutter.length(), SECOND(46));
    cutter.carry_out(&Order::BringBack(Back::OwnCommands), here);
    assert_eq!(cutter.length(), SECOND(48));

    for (order, length) in [
        (Order::Undo(1), 46),
        (Order::Undo(1), 40),
        (Order::Redo(2), 48),
        (Order::Original, 46),
        (Order::Undo(9), 46),
    ] {
        cutter.carry_out(&order, here);
        assert_eq!(cutter.length(), SECOND(length), "{order:?}");
    }
    assert!(!cutter.can_undo() && cutter.can_redo() && cutter.is_kept());
}

/// Two cuts lie over each other, and one of them over "stop". Only the last one comes back, and nothing that was out before it.
#[test]
fn bringing_back_a_cut_brings_back_nothing_else() {
    let mut cutter = cutter();
    let here = SECOND(20);
    let last = Order::BringBack(Back::Last);
    for (order, length) in [
        (Order::CutOut(from_to(10, 20)), 36),
        (Order::CutOut(from_to(15, 25)), 31),
        (Order::CutOut(from_to(40, 48)), 25),
        (Order::BringBack(Back::OwnCommands), 25),
        (last.clone(), 33),
        (Order::CutOwnCommands, 31),
        (last.clone(), 36),
        (last.clone(), 46),
        // What was cut off comes back in the same way.
        (Order::TrimStart(Moment::Here), 26),
        (Order::TrimEnd(Moment::Mark(1)), 10),
        (last.clone(), 26),
        (last.clone(), 46),
        (Order::KeepOnly(from_to(10, 15)), 5),
        (Order::BringBack(Back::Start), 15),
        (Order::BringBack(Back::End), 46),
    ] {
        let done = cutter.carry_out(&order, here);
        assert!(is_changed(&done), "{order:?} {done:?}");
        assert_eq!(cutter.length(), SECOND(length), "{order:?}");
    }
}

/// Start and end were cut off, and one of them came back by its name. The other one comes back after that, and then there is nothing left.
#[test]
fn bring_it_back_takes_nothing_away_that_is_back_already() {
    let (start, end) = (Order::TrimStart(Moment::Here), Order::TrimEnd(Moment::Here));
    for (orders, back) in [
        ([(&start, 5), (&end, 40)], Back::Start),
        ([(&start, 5), (&end, 40)], Back::End),
        ([(&end, 40), (&start, 5)], Back::Start),
        ([(&end, 40), (&start, 5)], Back::End),
    ] {
        let mut cutter = cutter();
        let whole = cutter.length();
        for (order, at) in orders {
            cutter.carry_out(order, SECOND(at));
        }
        for order in [Order::BringBack(back), Order::BringBack(Back::Last)] {
            let before = cutter.length();
            let done = cutter.carry_out(&order, SECOND(0));
            assert!(is_changed(&done) && cutter.length() > before, "{done:?}");
        }
        assert_eq!(cutter.length(), whole, "{orders:?}");
        let done = cutter.carry_out(&Order::BringBack(Back::Last), SECOND(0));
        assert!(matches!(done, Done::Not(_)), "{done:?}");
    }
}

/// The ids tell what came last, and what was cut off comes after that.
#[test]
fn bring_it_back_works_in_a_video_that_is_opened_again() {
    let mut first = cutter();
    for order in [
        Order::CutOut(from_to(20, 30)),
        Order::TrimStart(Moment::At(SECOND(5))),
        Order::CutOut(from_to(10, 12)),
    ] {
        first.carry_out(&order, SECOND(0));
    }
    let mut again = Cutter::new(
        Arc::new(recorded()),
        first.changes().clone(),
        Steps::default(),
    );
    let last = Order::BringBack(Back::Last);
    for (length, words) in [(31, "0:10 to 0:12 is back"), (41, "0:20 to 0:30"), (46, "")] {
        let done = again.carry_out(&last, SECOND(0));
        assert!(
            matches!(&done, Done::Changed(said) if said.contains(words)),
            "{done:?}"
        );
        assert_eq!(again.length(), SECOND(length));
    }
    let done = again.carry_out(&last, SECOND(0));
    assert!(
        matches!(done, Done::Not(_)),
        "\u{201c}stop\u{201d} stays out"
    );
}

/// "Back to the original" was heard wrongly, and then the window was closed. The work of an hour is one word away.
#[test]
fn undo_still_knows_everything_after_the_window_was_closed() {
    let folder = std::env::temp_dir().join(format!("openctrl-test-{}-steps", std::process::id()));
    let recording = Recording::create(&folder, recorded()).unwrap();
    let open = || {
        let changes = recording.changes().unwrap();
        let steps = recording.steps(&changes);
        Cutter::new(Arc::new(recorded()), changes, steps)
    };
    let mut cutter = open();
    for order in [
        Order::CutOut(from_to(10, 20)),
        Order::Loudness(None, Amount::To(30.0)),
        Order::Original,
    ] {
        cutter.carry_out(&order, SECOND(0));
        recording
            .keep_changes(cutter.changes(), &cutter.steps())
            .unwrap();
    }
    let mut cutter = open();
    let done = cutter.carry_out(&Order::Undo(1), SECOND(0));
    assert!(is_changed(&done), "{done:?}");
    assert_eq!(cutter.length(), SECOND(36));
    assert_eq!(cutter.changes().voice.percent, 30);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// From left to right among all cuts, also those that are back, and the sentences to openctrl. So is the list for the window.
#[test]
fn a_cut_comes_back_by_its_number() {
    let mut cutter = cutter();
    let back = |number| Order::BringBack(Back::Number(number));
    let done = Cutter::new(Arc::default(), Changes::default(), Steps::default())
        .carry_out(&back(1), SECOND(0));
    assert_eq!(done, Done::Not("Nothing is cut out of this video.".into()));
    for (from, to) in [(30, 35), (10, 20), (15, 25)] {
        cutter.carry_out(&Order::CutOut(from_to(from, to)), SECOND(0));
    }
    let numbers = |cutter: &Cutter| -> Vec<(u64, bool)> {
        let cuts = cutter.changes().cuts.iter();
        cuts.map(|it| (it.part.from.0 / 1_000, it.is_out()))
            .collect()
    };
    let all = [(10, true), (15, true), (30, true), (46, true)];
    assert_eq!(numbers(&cutter), all);
    assert_eq!(cutter.length(), SECOND(26));

    let done = cutter.carry_out(&back(3), SECOND(0));
    let words = "Number 3 is back. It is 0:31 long now.";
    assert_eq!(done, Done::Changed(words.into()));
    // The numbers of the others stay.
    let done = cutter.carry_out(&back(2), SECOND(0));
    let words = "Number 2 is back. But number 1 still takes out some of it. It is 0:36 long now.";
    assert_eq!(done, Done::Changed(words.into()));
    let all = [(10, true), (15, false), (30, false), (46, true)];
    assert_eq!(numbers(&cutter), all);
    for (number, why) in [
        (2, "Number 2 is back already."),
        (5, "There are only the numbers 1 to 4."),
        (0, "There are only the numbers 1 to 4."),
    ] {
        let done = cutter.carry_out(&back(number), SECOND(0));
        assert_eq!(done, Done::Not(why.into()));
    }
    let Said::Orders(said) = understand("bring back number 4", &cutter.seen(SECOND(0), false))
    else {
        panic!("nobody understands it");
    };
    assert!(is_changed(&cutter.carry_out(&said[0], SECOND(0))));
    assert_eq!(cutter.length(), SECOND(38), "also \u{201c}stop\u{201d}");
    cutter.carry_out(&Order::Undo(1), SECOND(0));
    assert_eq!(numbers(&cutter), all);
}

/// What they cut out may be the reason why nobody else gets to see it. An AI can also do it with an order that only cuts something off.
#[test]
fn an_ai_brings_nothing_back_that_the_person_cut_out() {
    let mut cutter = cutter();
    let at = |second| Moment::At(SECOND(second));
    for order in [
        Order::CutOut(from_to(10, 20)),
        Order::TrimStart(at(5)),
        Order::TrimEnd(at(40)),
    ] {
        assert!(is_changed(&cutter.carry_out(&order, SECOND(0))));
    }
    let before = cutter.changes().clone();
    for order in [
        Order::BringBack(Back::Number(1)),
        Order::BringBack(Back::Everything),
        Order::TrimStart(at(2)),
        Order::TrimEnd(at(41)),
        Order::KeepOnly(from_to(4, 30)),
    ] {
        let both = [Order::Pointer(false), order.clone()];
        let why = cutter.carry_out_all(&both, SECOND(0), By::Ai).unwrap_err();
        assert!(why.why.contains("Only you"), "{order:?}: {why}");
        assert_eq!(cutter.changes(), &before, "{order:?}");
    }
    for order in [
        Order::KeepOnly(from_to(8, 30)),
        Order::CutOut(from_to(22, 23)),
    ] {
        let done = cutter.carry_out_all(&[order], SECOND(0), By::Ai).unwrap();
        assert!(is_changed(&done[0]), "{done:?}");
    }
    let done = cutter.carry_out(&Order::TrimStart(at(2)), SECOND(0));
    assert!(is_changed(&done), "the person may: {done:?}");
}

/// What somebody was told about one cut is never true for another one.
#[test]
fn an_id_is_never_given_again() {
    let mut cutter = cutter();
    let last = |cutter: &Cutter| cutter.changes().cuts.iter().map(|it| it.id).max().unwrap();
    assert_eq!(last(&cutter), 1);
    cutter.carry_out(&Order::CutOut(from_to(1, 2)), SECOND(0));
    assert_eq!(last(&cutter), 2);
    cutter.carry_out(&Order::Undo(1), SECOND(0));
    assert!(cutter.is_kept(), "an id that was used up is no change");
    cutter.carry_out(&Order::CutOut(from_to(1, 2)), SECOND(0));
    assert_eq!(last(&cutter), 3);
    cutter.carry_out(&Order::Original, SECOND(0));
    cutter.carry_out(
        &Order::Hide(At::Spot(Spot::Top), Stretch::Everything),
        SECOND(0),
    );
    assert_eq!(cutter.changes().hidden[0].id, 4);
    let again = Cutter::new(
        Arc::new(recorded()),
        cutter.changes().clone(),
        Steps::default(),
    );
    assert_eq!(again.changes().clone().new_id(), 5);
}

#[test]
fn the_list_knows_who_cut() {
    let mut cutter = cutter();
    let order = [Order::CutOut(from_to(1, 2))];
    cutter.carry_out_all(&order, SECOND(0), By::Ai).unwrap();
    cutter.carry_out(&Order::CutOut(from_to(4, 5)), SECOND(0));
    let by: Vec<(&By, &CutKind)> = cutter
        .changes()
        .cuts
        .iter()
        .map(|it| (&it.by, &it.kind))
        .collect();
    assert_eq!(
        by,
        [
            (&By::Ai, &CutKind::Said),
            (&By::Person, &CutKind::Said),
            (&By::Openctrl, &CutKind::OwnCommand)
        ]
    );
}

#[test]
fn start_and_end_can_be_trimmed_by_every_way_to_say_a_place() {
    let mut cutter = cutter();
    let here = SECOND(40);
    for (order, length) in [
        (Order::TrimStart(Moment::At(SECOND(6))), 40),
        // Two more seconds, because the beginning is at 0:06 now
        (Order::TrimStart(Moment::AfterStart(SECOND(2))), 38),
        (Order::TrimEnd(Moment::BeforeEnd(SECOND(3))), 35),
        (Order::TrimEnd(Moment::Here), 32),
        (Order::TrimEnd(Moment::Mark(1)), 22),
        (Order::TrimStart(Moment::At(SECOND(0))), 30),
        (Order::BringBack(Back::Everything), 48),
    ] {
        let done = cutter.carry_out(&order, here);
        assert!(is_changed(&done), "{order:?} {done:?}");
        assert_eq!(cutter.length(), SECOND(length), "{order:?}");
    }
}

#[test]
fn what_makes_no_sense_changes_nothing_and_says_why() {
    let mut cutter = cutter();
    for order in [
        Order::CutOut(Stretch::Everything),
        Order::CutOut(Stretch::Chosen),
        Order::CutOut(from_to(5, 5)),
        Order::CutOut(from_to(5, 500)),
        Order::TrimStart(Moment::Mark(2)),
        Order::BringBack(Back::Part(from_to(1, 2))),
        Order::Loudness(Some(Track::Computer), Amount::To(50.0)),
        Order::Camera(true),
        Order::ShowAgain(None),
        Order::Hide(At::Named("Save".into()), Stretch::Everything),
        Order::Undo(1),
    ] {
        let done = cutter.carry_out(&order, SECOND(3));
        assert!(
            matches!(&done, Done::Not(why) if why.ends_with('.')),
            "{order:?} {done:?}"
        );
        assert!(cutter.is_kept() && !cutter.can_undo(), "{order:?}");
    }
}

/// A video is never saved if hiding something in it failed, and never half cut.
#[test]
fn a_sentence_is_one_step_and_counts_only_as_a_whole() {
    let mut cutter = cutter();
    let save = Order::Use(Use::Save(Default::default(), Default::default()));
    let orders = [
        Order::CutOut(from_to(1, 2)),
        Order::Loudness(None, Amount::Steps(-3.0)),
        Order::Hide(At::Free, Stretch::Everything),
        save.clone(),
    ];
    cutter.carry_out(&Order::CutOut(from_to(30, 31)), SECOND(0));
    cutter.carry_out(&Order::CutOut(from_to(40, 41)), SECOND(0));
    cutter.carry_out(&Order::Undo(1), SECOND(0));
    let before = cutter.changes().clone();
    let why = cutter.carry_out_all(&orders, SECOND(0), By::Person);
    let why = why.unwrap_err();
    assert_eq!(why.index, 2);
    let words = why.to_string();
    assert!(words.contains("\u{201c}hide this area\u{201d}"), "{words}");
    assert!(words.contains("Draw the area"), "{words}");
    assert_eq!(cutter.changes(), &before);
    assert!(cutter.can_undo() && cutter.can_redo());
    // What was chosen, how fast it plays and what was taken back within the list is as before, too.
    let orders = [
        Order::Undo(1),
        Order::Choose(Moment::At(SECOND(1)), Moment::At(SECOND(2))),
        Order::Speed(Speed::Times(2.0)),
        Order::CutOut(from_to(3, 300)),
    ];
    let why = cutter.carry_out_all(&orders, SECOND(0), By::Ai);
    assert!(why.unwrap_err().to_string().contains("0:03 to 5:00"));
    assert_eq!((cutter.changes(), cutter.chosen()), (&before, None));
    let faster = cutter.carry_out(&Order::Speed(Speed::Faster), SECOND(0));
    assert_eq!(faster, Done::Watch(Watch::Speed(1.25)));
    cutter.carry_out(&Order::Redo(1), SECOND(0));
    assert_eq!(cutter.length(), SECOND(44));

    cutter.carry_out(&Order::Undo(9), SECOND(0));
    let orders = [
        Order::CutOut(from_to(1, 2)),
        Order::Loudness(None, Amount::Steps(-3.0)),
    ];
    let done = cutter.carry_out_all(&orders, SECOND(0), By::Person);
    assert_eq!(done.unwrap().len(), 2);
    assert_eq!(cutter.changes().voice.percent, 40);
    cutter.carry_out(&Order::Undo(1), SECOND(0));
    assert_eq!(cutter.changes(), &Changes::first(&recorded()));
    assert!(matches!(
        cutter.carry_out(&save, SECOND(0)),
        Done::ForTheApp(_)
    ));
}

/// "Go to 0:30 and cut off the end": the end from there, and not from where the person was before.
#[test]
fn after_going_to_a_place_here_is_that_place() {
    let mut cutter = cutter();
    let seen = cutter.seen(SECOND(40), false);
    let Said::Orders(orders) = understand("go to 0:30 and cut off the end", &seen) else {
        panic!("nobody understands it");
    };
    let done = cutter.carry_out_all(&orders, SECOND(40), By::Person);
    assert_eq!(done.unwrap()[0], Done::Watch(Watch::GoTo(SECOND(30))));
    assert_eq!(cutter.length(), SECOND(30));
}

/// A newer openctrl may have hidden something in a way that nobody here knows.
#[test]
fn a_video_that_nobody_here_understands_is_not_passed_on() {
    let mut changes = Changes::first(&recorded());
    changes.unknown.insert("silent".into(), 7.into());
    let mut cutter = Cutter::new(Arc::new(recorded()), changes, Steps::default());
    let save = Order::Use(Use::Save(Default::default(), Default::default()));
    // "As it was recorded" does not make it understood either.
    for order in [Order::CutOut(from_to(1, 2)), Order::Original] {
        assert!(is_changed(&cutter.carry_out(&order, SECOND(0))));
        for order in [
            save.clone(),
            Order::Use(Use::Copy),
            Order::Use(Use::Insert),
            Order::Picture(Moment::Here),
        ] {
            let done = cutter.carry_out(&order, SECOND(0));
            assert!(
                matches!(&done, Done::Not(why) if why.contains("newer openctrl") && why.ends_with('.')),
                "{order:?} {done:?}"
            );
        }
        assert_eq!(cutter.changes().unknown.len(), 1);
    }
    let close = cutter.carry_out(&Order::Use(Use::Close), SECOND(0));
    assert_eq!(close, Done::ForTheApp(Use::Close));
}

#[test]
fn nothing_can_be_chosen_again() {
    let mut cutter = cutter();
    let choose = Order::Choose(Moment::At(SECOND(12)), Moment::At(SECOND(18)));
    cutter.carry_out(&choose, Millis(0));
    assert_eq!(cutter.chosen(), Some(part(12, 18)));
    let before = cutter.changes().clone();
    let done = cutter.carry_out(&Order::LetGo, Millis(0));
    assert_eq!(done, Done::Watch(Watch::LetGo));
    assert_eq!((cutter.chosen(), cutter.changes()), (None, &before));
    assert!(!cutter.can_undo(), "there is nothing to take back");
}

#[test]
fn the_marked_places_around_the_person_are_found() {
    let recorded = Recorded {
        marks: vec![SECOND(10), SECOND(20), SECOND(30)].into(),
        ..recorded()
    };
    let mut cutter = Cutter::new(
        Arc::new(recorded.clone()),
        Changes::first(&recorded),
        Steps::default(),
    );
    let mut go_to = |moment, here| match cutter.carry_out(&Order::GoTo(moment), here) {
        Done::Watch(Watch::GoTo(place)) => Some(place),
        _ => None,
    };
    assert_eq!(go_to(Moment::NextMark, SECOND(10)), Some(SECOND(20)));
    assert_eq!(go_to(Moment::NextMark, SECOND(30)), None);
    assert_eq!(go_to(Moment::MarkBefore, SECOND(20)), Some(SECOND(10)));
    // While it plays, the place that was just passed is not the one before.
    assert_eq!(go_to(Moment::MarkBefore, Millis(20_400)), Some(SECOND(10)));
    assert_eq!(go_to(Moment::MarkBefore, SECOND(25)), Some(SECOND(20)));
    assert_eq!(go_to(Moment::MarkBefore, SECOND(10)), None);
}

#[test]
fn watching_changes_nothing() {
    let mut cutter = cutter();
    let here = SECOND(20);
    for (order, watch) in [
        (Order::Play, Watch::Play),
        (Order::GoTo(Moment::By(-5_000)), Watch::GoTo(SECOND(15))),
        (Order::GoTo(Moment::By(-50_000)), Watch::GoTo(SECOND(0))),
        (Order::Listen(from_to(12, 18)), Watch::Listen(part(12, 18))),
        (Order::Speed(Speed::Faster), Watch::Speed(1.25)),
        (Order::Speed(Speed::Times(1.1)), Watch::Speed(1.1)),
        (Order::Speed(Speed::Slower), Watch::Speed(1.0)),
        (
            Order::Choose(Moment::Here, Moment::At(SECOND(18))),
            Watch::Chosen(part(18, 20)),
        ),
    ] {
        let done = cutter.carry_out(&order, here);
        assert_eq!(done, Done::Watch(watch), "{order:?}");
    }
    assert!(!cutter.can_undo());
    cutter.carry_out(&Order::CutOut(Stretch::Chosen), here);
    assert_eq!(cutter.length(), SECOND(44));
}

/// Exactly those that the player can play, and each exactly as it was said.
#[test]
fn every_speed_that_can_be_played_can_be_said() {
    let mut cutter = cutter();
    let mut say = |text: &str| match understand(text, &cutter.seen(SECOND(0), true)) {
        Said::Orders(orders) => cutter.carry_out(&orders[0], SECOND(0)),
        other => panic!("{text}: {other:?}"),
    };
    for hundredths in 1..=500 {
        let speed = hundredths as f32 / 100.0;
        let done = say(&format!("{speed} times the speed"));
        match Speed::PLAYED.contains(&speed) {
            true => assert_eq!(done, Done::Watch(Watch::Speed(speed))),
            false => assert_eq!(done, Done::Not(format!("{}.", Speed::BEYOND)), "{speed}"),
        }
    }
    for (first, word, steps) in [("0.25", "faster", 8), ("4", "slower", 8)] {
        say(&format!("{first} times the speed"));
        for _ in 0..steps {
            let done = say(word);
            let Done::Watch(Watch::Speed(speed)) = done else {
                panic!("{word}: {done:?}");
            };
            assert!(Speed::PLAYED.contains(&speed));
        }
        assert!(matches!(say(word), Done::Not(_)), "there is no more");
    }
}

#[test]
fn the_camera_goes_into_corners_only() {
    let mut with_camera = recorded();
    with_camera.tracks.camera = true;
    let mut cutter = Cutter::new(Arc::new(with_camera), Changes::default(), Steps::default());
    cutter.carry_out(&Order::Camera(false), SECOND(0));
    assert!(!cutter.changes().camera.is_on);
    cutter.carry_out(&Order::CameraIn(Corner::BottomLeft), SECOND(0));
    let camera = cutter.changes().camera;
    assert!(camera.is_on && camera.corner == Corner::BottomLeft);
    let done = cutter.carry_out(&Order::CameraIn(Corner::Middle), SECOND(0));
    assert!(matches!(done, Done::Not(_)));
    for (order, corner) in [
        (Order::CameraTo(Side::Right), Corner::BottomRight),
        (Order::CameraTo(Side::Above), Corner::TopRight),
        (Order::CameraTo(Side::Above), Corner::TopRight),
        (Order::CameraTo(Side::Left), Corner::TopLeft),
        (Order::CameraTo(Side::Below), Corner::BottomLeft),
    ] {
        cutter.carry_out(&order, SECOND(0));
        assert_eq!(cutter.changes().camera.corner, corner);
    }
    for (grow, size) in [
        (Grow::Bigger, CameraSize::Medium),
        (Grow::Bigger, CameraSize::Big),
        (Grow::Bigger, CameraSize::Big),
        (Grow::Smaller, CameraSize::Medium),
        (Grow::To(CameraSize::Small), CameraSize::Small),
    ] {
        cutter.carry_out(&Order::CameraSize(grow), SECOND(0));
        assert_eq!(cutter.changes().camera.size, size);
    }
    cutter.carry_out(&Order::CameraForm(CameraForm::Box), SECOND(0));
    assert_eq!(cutter.changes().camera.form, CameraForm::Box);
}

fn hiding(area: Area) -> Changes {
    let mut changes = Changes::default();
    changes.hide(area, part(10, 20));
    changes
}

/// Draws it on white, and gives back which pixels are still white.
fn still_white(changes: &Changes, at: Millis, (width, height): (u32, u32)) -> Vec<(u32, u32)> {
    let mut pixels = vec![255; (width * height * 4) as usize];
    let mut canvas = Canvas::new(width, height, &mut pixels).unwrap();
    let mut overlay = Overlay::new(&recorded(), Arc::default());
    overlay.finish(changes, at, &mut canvas, None);
    let pixels = pixels.as_chunks::<4>().0.iter().enumerate();
    let white = pixels.filter(|(_, it)| it[..3] != [0, 0, 0]);
    white
        .map(|(index, _)| (index as u32 % width, index as u32 / width))
        .collect()
}

/// In every size, every pixel that shows a hair of the area is black, and the one beside it, because two pixels of a video share a
/// color. And only for that time.
#[test]
fn what_is_hidden_is_black_in_every_size() {
    let area = Area {
        x: 20.4,
        y: 10.6,
        width: 30.0,
        height: 20.0,
    };
    let changes = hiding(area);
    for (width, height) in [(100, 60), (50, 30), (37, 22), (200, 120)] {
        let all = (width * height) as usize;
        for at in [SECOND(0), Millis(9_999), SECOND(20)] {
            assert_eq!(still_white(&changes, at, (width, height)).len(), all);
        }
        let (across, down) = (width as f32 / 100.0, height as f32 / 60.0);
        let with_neighbors = area.grown(0.9 / across.max(down));
        for at in [SECOND(10), Millis(19_999)] {
            let white = still_white(&changes, at, (width, height));
            assert!(white.len() > all / 2, "much more than the area is black");
            for (x, y) in white {
                let pixel = Area {
                    x: x as f32 / across,
                    y: y as f32 / down,
                    width: 1.0 / across,
                    height: 1.0 / down,
                };
                assert_eq!(pixel.shared_with(&with_neighbors), None, "{width} {x} {y}");
            }
        }
    }
}

/// If nobody knows how large the recording was, nobody knows where the area is.
#[test]
fn without_a_size_nothing_is_shown() {
    let changes = hiding(Area {
        x: 1.0,
        y: 1.0,
        width: 2.0,
        height: 2.0,
    });
    let lost = Recorded {
        width: 0,
        ..recorded()
    };
    let mut pixels = vec![255; 40 * 40 * 4];
    let mut canvas = Canvas::new(40, 40, &mut pixels).unwrap();
    Overlay::new(&lost, Arc::default()).finish(&changes, SECOND(15), &mut canvas, None);
    let all = pixels.as_chunks::<4>().0;
    assert!(all.iter().all(|it| *it == [0, 0, 0, 255]));
    assert!(Canvas::new(40, 41, &mut pixels).is_none());
}

#[test]
fn hiding_by_voice_takes_a_ninth_of_the_picture() {
    let mut cutter = cutter();
    let order = Order::Hide(At::Spot(Spot::BottomRight), from_to(3, 4));
    assert!(is_changed(&cutter.carry_out(&order, SECOND(0))));
    let hidden = cutter.changes().hidden[0].places[0].area;
    assert_eq!((hidden.x.round(), hidden.y), (67.0, 40.0));
    let beside = At::Area(Area {
        x: 90.0,
        y: 50.0,
        width: f32::INFINITY,
        height: 90.0,
    });
    cutter.carry_out(&Order::Hide(beside, Stretch::Everything), SECOND(0));
    let hidden = cutter.changes().hidden[1].places[0].area;
    assert_eq!((hidden.width, hidden.height), (10.0, 10.0), "cut off");
    cutter.carry_out(&Order::ShowAgain(Some(1)), SECOND(0));
    assert_eq!(cutter.changes().hidden.len(), 1);
}

/// The words of the picture that the person sees, as the recognition gives them.
fn words(all: &[(&str, f32, f32)]) -> Vec<Thing> {
    let words = all.iter().map(|(name, x, y)| Thing {
        name: (*name).into(),
        kind: ThingKind::Word { first: true },
        area: Area {
            x: *x,
            y: *y,
            width: 20.0,
            height: 4.0,
        },
    });
    words.collect()
}

#[test]
fn something_is_hidden_by_what_it_is_called() {
    let mut cutter = cutter();
    let hide = |name: &str| Order::Hide(At::Named(name.into()), from_to(5, 9));
    let places = |cutter: &Cutter| -> Vec<(f32, f32)> {
        let all = cutter.changes().hidden.iter();
        all.map(|it| it.places[0].area)
            .map(|it| (it.x.round(), it.y.round()))
            .collect()
    };
    let done = cutter.carry_out(&hide("Price"), SECOND(6));
    assert!(matches!(done, Done::Not(why) if why.contains("area")));
    cutter.sees(words(&[
        ("Price", 10.0, 10.0),
        (concat!("anna", "@", "example.org"), 30.0, 30.0),
        ("Price", 60.0, 20.0),
    ]));
    // Nobody is asked which one. Too much that is hidden can be seen and taken back.
    assert!(is_changed(&cutter.carry_out(&hide("price"), SECOND(6))));
    assert_eq!(places(&cutter), [(7.0, 7.0), (57.0, 17.0)]);
    let hidden = &cutter.changes().hidden[0];
    let width = hidden.places[0].area.width;
    assert_eq!((width, hidden.during), (26.0, part(5, 9)));
    cutter.carry_out(&Order::Undo(1), SECOND(6));
    for at in [At::Private, At::Named("the mail address".into())] {
        cutter.carry_out(&Order::Hide(at, Stretch::Everything), SECOND(6));
        assert_eq!(places(&cutter), [(27.0, 27.0)]);
        cutter.carry_out(&Order::Undo(1), SECOND(6));
    }
    let done = cutter.carry_out(&hide("Total"), SECOND(6));
    assert!(matches!(done, Done::Not(why) if why.contains("Total")));
    // Another picture has other words.
    cutter.sees(Vec::new());
    assert!(!is_changed(&cutter.carry_out(&hide("price"), SECOND(6))));
}

/// The words of another picture would hide another place, and what should be hidden could be seen.
#[test]
fn something_is_hidden_where_it_stands_in_that_picture() {
    let mut cutter = cutter();
    let hide = |name: &str| Order::Hide(At::Named(name.into()), Stretch::Everything);
    let go_to = |second: u64| Order::GoTo(Moment::At(SECOND(second)));
    let free = Order::Hide(At::Spot(Spot::Middle), Stretch::Everything);
    let here = SECOND(6);
    assert!(cutter.has_to_read(&[free, go_to(8)], here).is_empty());
    assert_eq!(cutter.has_to_read(&[hide("price")], here), [here]);
    // Also where something is cut off before, and the beginning is another place then.
    let orders = [
        Order::TrimStart(Moment::At(SECOND(3))),
        Order::GoTo(Moment::AfterStart(SECOND(0))),
        hide("price"),
        go_to(8),
        hide("total"),
    ];
    let wanted = [SECOND(3), SECOND(8)];
    assert_eq!(cutter.has_to_read(&orders, here), wanted);
    assert!(cutter.is_kept(), "nothing has happened yet");

    cutter.sees(words(&[("Price", 90.0, 50.0), ("Total", 90.0, 70.0)]));
    let done = cutter.carry_out_all(&orders, here, By::Person);
    assert!(done.is_err(), "that is another picture");
    cutter.sees_at(SECOND(3), words(&[("Price", 10.0, 10.0)]));
    cutter.sees_at(
        SECOND(8),
        words(&[("Price", 30.0, 30.0), ("Total", 60.0, 20.0)]),
    );
    cutter.carry_out_all(&orders, here, By::Person).unwrap();
    let hidden = cutter.changes().hidden.iter().map(|it| it.places[0].area);
    let places: Vec<_> = hidden.map(|it| (it.x.round(), it.y.round())).collect();
    assert_eq!(places, [(7.0, 7.0), (57.0, 17.0)]);
}

#[test]
fn a_picture_changes_although_the_screen_stands_still() {
    let event = Event {
        at: SECOND(12),
        x: 1.0,
        y: 1.0,
        what: Pointed::Away,
    };
    let overlay = Overlay::new(&recorded(), Arc::new(Trail::new(vec![event])));
    let mut changes = hiding(Area::default());
    for (after, next) in [(0, Some(10)), (10, Some(12)), (12, Some(20)), (20, None)] {
        assert_eq!(
            overlay.next_change(&changes, SECOND(after)),
            next.map(SECOND)
        );
    }
    changes.pointer = false;
    assert_eq!(overlay.next_change(&changes, SECOND(10)), Some(SECOND(20)));
}
