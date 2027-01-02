//! A real recording that is cut by the same orders as in the window for cutting, saved, and read again.

use super::heard::{beeps, goes_on_until};
use super::stage::{Seen, Stage, color, seen};
use super::{begins, kept, records, with};
use crate::film::save::tests::play;
use crate::film::{Job, Saving};
use crate::keep::Where;
use crate::video::tests::Folder;
use crate::video::{Picture, Reader};
use openctrl_core::editor::{Area, At};
use openctrl_core::film::{
    Changes, Cuts, End, Format, Millis, Moment, Order, Recording, Size, Steps, Stretch, What,
};
use openctrl_core::safety::Rules;
use openctrl_picture::film::{Cutter, Done};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// In pixels of the picture, over the large clock and the circle, and not over the squares.
const HIDDEN: Area = Area {
    x: 10.0,
    y: 110.0,
    width: 500.0,
    height: 300.0,
};
/// What is cut out and where something is hidden, in thousandths of a second of the recording.
const CUT: (u64, u64) = (3_000, 6_500);
const HIDES: (u64, u64) = (7_200, 9_100);
/// So much can lie between the clock in a picture and the time of it, see `whole.rs`.
const LATE: u64 = 120;

fn between((from, to): (u64, u64)) -> Stretch {
    Stretch::Between(Moment::At(Millis(from)), Moment::At(Millis(to)))
}

fn carry_out(cutter: &mut Cutter, order: &Order) {
    let done = cutter.carry_out(order, Millis(0));
    println!("{order:?}: {done:?}");
    assert!(matches!(done, Done::Changed(_)));
}

fn save(recording: &Recording, changes: &Changes, format: Format, folder: &Folder) -> PathBuf {
    let job = Job {
        recording: recording.clone(),
        changes: changes.clone(),
        format,
        size: Size::Usual,
        name: "openctrl stage".into(),
        place: Where::Path(folder.file("")),
        replaces: false,
    };
    Saving::start(job).unwrap().wait().unwrap().file
}

/// Whether all of this place is black, none of it, or only a part.
fn is_hidden(picture: &Picture) -> Option<bool> {
    let scale = picture.width as f32 / super::stage::PLACE.width;
    let from = |at: f32, more: f32| ((at + more) * scale) as u32;
    let (wide, high) = (HIDDEN.width, HIDDEN.height);
    let down = (from(HIDDEN.y, 2.0)..from(HIDDEN.y, high - 2.0)).step_by(5);
    let across = (from(HIDDEN.x, 2.0)..from(HIDDEN.x, wide - 2.0)).step_by(5);
    let all = down.flat_map(|y| across.clone().map(move |x| (x, y)));
    let is_black = all.map(|(x, y)| color(picture, x, y).unwrap().iter().all(|it| *it < 24));
    let (black, other): (Vec<_>, Vec<_>) = is_black.partition(|it| *it);
    match (black.len(), other.len()) {
        (_, 0) => Some(true),
        // The large letters are black, too, and nothing else is.
        (black, other) if black < other / 4 => Some(false),
        _ => None,
    }
}

/// Everything that is wrong with these pictures of a finished video, by their clocks. `since` is what the clock showed when the
/// recording began.
fn is_right(pictures: impl Iterator<Item = (Duration, Picture)>, cuts: &Cuts, since: u64) {
    let (mut hidden, mut others) = (0, 0);
    for (at, picture) in pictures {
        let drawn = Seen::of(&picture, &[1.0, 2.0]).drawn.expect("no clock");
        let drawn = drawn.saturating_sub(since);
        let wanted = cuts.in_file(at).as_millis() as u64;
        assert!(
            drawn.abs_diff(wanted) < LATE + 100,
            "{drawn} instead of {wanted}"
        );
        let is_gone = CUT.0 + LATE < drawn && drawn < CUT.1 - LATE;
        assert!(!is_gone, "one still sees {drawn} at {at:?}");
        // By the time of the recording and not by the clock, because that is what the person chose. A GIF has steps of 10.
        let is_in = (HIDES.0 + 10..HIDES.1 - 10).contains(&wanted);
        let is_out = wanted + 10 < HIDES.0 || wanted > HIDES.1 + 10;
        match is_hidden(&picture) {
            Some(true) if !is_out => hidden += 1,
            Some(false) if !is_in => others += 1,
            other => panic!("{other:?} at {at:?}, which is {wanted} of the recording"),
        }
    }
    println!("{hidden} pictures with the hidden place, and {others} without");
    assert!(hidden > 5 && others > 20);
}

/// One after the other, because all of them together do not fit into the memory of a small computer.
fn pictures(file: &Path) -> impl Iterator<Item = (Duration, Picture)> {
    let file = Reader::open(file).unwrap();
    let all = file.pictures_from(Duration::ZERO, None).unwrap();
    all.map(|it| it.unwrap()).map(|it| (it.time, it))
}

/// Each beep that was not cut out is heard at its new place, and no other.
fn is_heard(file: &Path, before: &[Duration], cuts: &Cuts) {
    let stays = |at: &&Duration| !(CUT.0..CUT.1).contains(&(at.as_millis() as u64));
    let wanted: Vec<_> = before
        .iter()
        .filter(stays)
        .map(|it| cuts.seen_at(*it))
        .collect();
    let heard = beeps(file);
    println!("beeps at {before:?}, and then at {heard:?}");
    assert_eq!(heard.len(), wanted.len());
    let pairs = heard.iter().zip(&wanted);
    assert!(
        pairs
            .clone()
            .all(|(one, other)| one.abs_diff(*other) < Duration::from_millis(5))
    );
}

#[test]
#[ignore = "records a window of the test app for twelve seconds, with quiet beeps"]
fn what_is_cut_out_is_gone_and_what_is_hidden_is_black() {
    let folder = Folder::new();
    let stage = Stage::open(&["--beeps"]);
    let what = What::Window(stage.window().number.into());
    let recorder = records(what, with(true, true), Rules::default(), &folder);
    let since = begins(&recorder);
    goes_on_until(&recorder, 12_000);
    recorder.stop();
    let recording = kept(&recorder, End::Stopped);
    drop(stage);
    let (recorded, first) = (&recording.recorded, Changes::first(&recording.recorded));
    let before = beeps(&recording.screen());

    let mut cutter = Cutter::new(Arc::new(recorded.clone()), first.clone(), Steps::default());
    carry_out(&mut cutter, &Order::CutOut(between(CUT)));
    carry_out(&mut cutter, &Order::Hide(At::Area(HIDDEN), between(HIDES)));
    let cuts = cutter.cuts();
    let wanted = recorded.length.0 - (CUT.1 - CUT.0);
    assert_eq!(cutter.length().0, wanted);

    let video = save(&recording, cutter.changes(), Format::Mp4, &folder);
    let length = Reader::open(&video).unwrap().about().length;
    println!(
        "{:?} is {length:?} long, and {wanted} ms were wanted",
        video.file_name()
    );
    assert!(length.abs_diff(Millis(wanted).into()) < Duration::from_millis(40));
    is_right(pictures(&video), &cuts, since);
    is_heard(&video, &before, &cuts);

    let gif = save(&recording, cutter.changes(), Format::Gif, &folder);
    println!(
        "{:?} has {} bytes",
        gif.file_name(),
        gif.metadata().unwrap().len()
    );
    is_right(play(&gif).into_iter(), &cuts, since);

    carry_out(&mut cutter, &Order::Undo(2));
    assert_eq!(*cutter.changes(), first);
    let whole = save(&recording, cutter.changes(), Format::Mp4, &folder);
    let all = seen(&whole, &[recorded.scale]);
    let is_back = |it: &&Seen| (CUT.0..CUT.1).contains(&it.drawn.unwrap().saturating_sub(since));
    println!(
        "after undo {} pictures of the cut part are back",
        all.iter().filter(is_back).count()
    );
    assert!(all.iter().filter(is_back).count() > 50);
    assert!(pictures(&whole).all(|it| is_hidden(&it.1) == Some(false)));
    assert_eq!(beeps(&whole).len(), before.len());
}
