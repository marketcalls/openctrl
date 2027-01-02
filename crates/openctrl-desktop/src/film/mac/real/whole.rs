//! Whole recordings of a window and of a display, looked at picture by picture.

use super::stage::{PLACE, Pointer, Seen, Stage, apart, longest, millis, seen};
use super::{begins, kept, records, with};
use crate::film::{Recorder, picture_at};
use crate::video::tests::Folder;
use crate::video::{Picture, Reader};
use openctrl_core::film::{Changes, End, Recording, Trail, What};
use openctrl_core::safety::Rules;
use std::thread;
use std::time::Duration;

/// So much later than its clock says a picture can be: the system draws a window up to two pictures after it has changed.
const LATE: i64 = 120;

/// Goes round, as a hand would do it, and says when it was where.
fn points(recorder: &Recorder, pointer: &Pointer) -> Vec<(Duration, (f32, f32))> {
    let places = [(500.0, 400.0), (700.0, 300.0), (350.0, 520.0)];
    places
        .into_iter()
        .map(|(x, y)| {
            pointer.goes_to(x, y);
            thread::sleep(Duration::from_millis(500));
            let at = recorder.state().length.into();
            // When it is drawn, it is on its way to the next place already shortly before that.
            thread::sleep(Duration::from_millis(500));
            (at, (x, y))
        })
        .collect()
}

/// Whether the clock in the video is always the one of the computer, and how many pictures there are.
fn is_in_step(seen: &[Seen], since: u64) {
    let unread = seen.iter().filter(|it| it.drawn.is_none()).count();
    // The first one is seen from the beginning, also if it came a little later.
    let mut all = apart(&seen[1..]);
    all.sort_unstable();
    let (least, most) = (all[0], all[all.len() - 1]);
    let late = since as i64 - all[all.len() / 2];
    println!(
        "{} pictures, {unread} without a clock, the clock goes off by {} ms at most and is {late} ms late in the middle, {:?} at most \
         between two pictures",
        seen.len(),
        most - least,
        longest(seen)
    );
    assert_eq!(unread, 0);
    assert!(most - least < LATE, "{least} to {most}");
    assert!((-20..LATE).contains(&late), "{late}");
    assert!(longest(seen) < Duration::from_millis(700));
}

/// The pointer is drawn only into the finished video.
fn has_the_pointer(recording: &Recording, points: &[(Duration, (f32, f32))], corner: (f32, f32)) {
    let (trail, scale) = (Trail::read(&recording.pointer()), recording.recorded.scale);
    let changes = Changes::first(&recording.recorded);
    let without = Changes {
        pointer: false,
        ..changes.clone()
    };
    for (at, (x, y)) in points {
        let wanted = ((x - corner.0) * scale, (y - corner.1) * scale);
        let (x, y, _) = trail.at(millis(*at)).unwrap();
        println!("the pointer is at {x} {y} after {at:?}, and should be at {wanted:?}");
        assert!((x - wanted.0).abs() <= 1.0 && (y - wanted.1).abs() <= 1.0);
        let [with, without] =
            [&changes, &without].map(|it| picture_at(recording, it, millis(*at)).unwrap());
        let (near, far) = differs(&with, &without, (x, y));
        println!("{near} pixels are others near it, and {far} elsewhere");
        assert!(near > 60 && far == 0);
    }
}

/// How many pixels differ around this one, and in the rest of the picture.
fn differs(one: &Picture, other: &Picture, (x, y): (f32, f32)) -> (usize, usize) {
    let (mut near, mut far) = (0, 0);
    let pairs = one.pixels.as_chunks::<4>().0.iter();
    let pairs = pairs.zip(other.pixels.as_chunks::<4>().0);
    for (index, _) in pairs.enumerate().filter(|(_, (one, other))| one != other) {
        let place = index as u32;
        let (across, down) = (place % one.width, place / one.width);
        let is_near = (across as f32 - x).abs() < 60.0 && (down as f32 - y).abs() < 60.0;
        *if is_near { &mut near } else { &mut far } += 1;
    }
    (near, far)
}

fn is_as_it_was(what: What, corner: (f32, f32), size: (f32, f32)) {
    let folder = Folder::new();
    let pointer = Pointer::hold();
    let recorder = records(what, with(false, true), Rules::default(), &folder);
    let since = begins(&recorder);
    let points = points(&recorder, &pointer);
    while recorder.state().length.0 < 20_000 {
        thread::sleep(Duration::from_millis(5));
    }
    recorder.stop();
    let (left_out, notes) = {
        recorder.wait();
        let state = recorder.state();
        (state.left_out, state.notes)
    };
    let recording = kept(&recorder, End::Stopped);
    println!("{left_out} pictures left out, {notes:?}");
    assert!(notes.is_empty());
    let recorded = &recording.recorded;
    let about = Reader::open(&recording.screen()).unwrap().about().clone();
    println!("{about:?} at a scale of {}", recorded.scale);
    let size = [size.0, size.1].map(|it| (it * recorded.scale).round() as u32);
    assert_eq!([about.width, about.height], size);
    assert!(
        (20_000..20_200).contains(&recorded.length.0),
        "{recorded:?}"
    );
    assert!(about.length.abs_diff(recorded.length.into()) < Duration::from_millis(60));
    is_in_step(&seen(&recording.screen(), &[recorded.scale]), since);
    has_the_pointer(&recording, &points, corner);
}

#[test]
#[ignore = "records a window of the test app for 20 seconds and moves the pointer"]
fn a_video_of_a_window_is_in_step_and_has_the_pointer() {
    let stage = Stage::open(&[]);
    let what = What::Window(stage.window().number.into());
    is_as_it_was(what, (PLACE.x, PLACE.y), (PLACE.width, PLACE.height));
}

/// The whole display is covered by the test app, so nothing of the person is in it.
#[test]
#[ignore = "covers the display, records it for 20 seconds and moves the pointer"]
fn a_video_of_a_display_is_in_step_and_has_the_pointer() {
    let stage = Stage::everywhere(&[]);
    let place = stage.window().place;
    assert_eq!((place.x, place.y), (0.0, 0.0));
    is_as_it_was(What::Display(1), (0.0, 0.0), (place.width, place.height));
}
