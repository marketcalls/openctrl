//! Cutting a recording of 48 seconds, and looking at single pixels.

use super::*;
use openctrl_core::editor::{Amount, Area, At, Corner, Spot};
use openctrl_core::film::{
    Back, Changes, Event, Hidden, Millis, Moment, Order, Part, Pointed, Recorded, Speed, Stretch,
    Track, Tracks, Trail, Use,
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
        own_commands: vec![part(46, 48)],
        marks: vec![SECOND(30)],
        ..Recorded::default()
    }
}

fn cutter() -> Cutter {
    let recorded = recorded();
    let changes = Changes::first(&recorded);
    Cutter::new(Arc::new(recorded), changes)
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

/// A video is never saved if hiding something in it failed.
#[test]
fn a_sentence_is_one_step_and_ends_where_it_fails() {
    let mut cutter = cutter();
    let save = Order::Use(Use::Save(Default::default(), Default::default()));
    let orders = [
        Order::CutOut(from_to(1, 2)),
        Order::Loudness(None, Amount::Steps(-3.0)),
        Order::Hide(At::Free, Stretch::Everything),
        save.clone(),
    ];
    let done = cutter.carry_out_all(&orders, SECOND(0));
    assert_eq!(done.len(), 3);
    assert!(matches!(done[2], Done::Not(_)));
    assert_eq!(cutter.changes().voice.percent, 40);
    cutter.carry_out(&Order::Undo(1), SECOND(0));
    assert_eq!(cutter.changes(), &Changes::first(&recorded()));
    assert!(matches!(
        cutter.carry_out(&save, SECOND(0)),
        Done::ForTheApp(_)
    ));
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
        (Order::Speed(Speed::Times(99.0)), Watch::Speed(3.0)),
        (Order::Speed(Speed::Slower), Watch::Speed(2.0)),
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

#[test]
fn the_camera_goes_into_corners_only() {
    let mut with_camera = recorded();
    with_camera.tracks.camera = true;
    let mut cutter = Cutter::new(Arc::new(with_camera), Changes::default());
    cutter.carry_out(&Order::Camera(false), SECOND(0));
    assert!(!cutter.changes().camera.is_on);
    cutter.carry_out(&Order::CameraIn(Corner::BottomLeft), SECOND(0));
    let camera = cutter.changes().camera;
    assert!(camera.is_on && camera.corner == Corner::BottomLeft);
    let done = cutter.carry_out(&Order::CameraIn(Corner::Middle), SECOND(0));
    assert!(matches!(done, Done::Not(_)));
}

fn hiding(area: Area) -> Changes {
    Changes {
        hidden: vec![Hidden {
            area,
            during: part(10, 20),
        }],
        ..Changes::default()
    }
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
    let hidden = cutter.changes().hidden[0];
    assert_eq!((hidden.area.x.round(), hidden.area.y), (67.0, 40.0));
    let beside = At::Area(Area {
        x: 90.0,
        y: 50.0,
        width: f32::INFINITY,
        height: 90.0,
    });
    cutter.carry_out(&Order::Hide(beside, Stretch::Everything), SECOND(0));
    let hidden = cutter.changes().hidden[1].area;
    assert_eq!((hidden.width, hidden.height), (10.0, 10.0), "cut off");
    cutter.carry_out(&Order::ShowAgain(Some(1)), SECOND(0));
    assert_eq!(cutter.changes().hidden.len(), 1);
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
