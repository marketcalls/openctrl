use super::super::stage::{Happens, Long, Stage, pixel_of_page, place};
use super::super::{Take, Then, What};
use super::*;
use crate::screen::Role;

/// 200 points wide and 150 high, in the window at 100, 100.
const VIEW: Place = Place {
    x: 150.0,
    y: 130.0,
    width: 200.0,
    height: 150.0,
};

fn stage(scale: f32, rows: usize) -> Stage {
    let stage = Stage::new(scale);
    // The others lie where the page is.
    stage.world().controls.truncate(2);
    stage.world().long = Some(Long {
        view: VIEW,
        rows,
        later: 0,
        offset: 0,
        header: 0,
        footer: 0,
        faster: 1.0,
        controls: Vec::new(),
    });
    stage
}

/// The rows that differ from the page, apart from the bars of the window.
fn wrong_rows(taken: &Taken, header: usize, footer: usize) -> Vec<usize> {
    let (width, height) = (taken.width as usize, taken.height as usize);
    let rows = header..height - footer;
    rows.filter(|row| {
        (0..width).any(|x| taken.rgba[(row * width + x) * 4..][..4] != pixel_of_page(x, *row))
    })
    .collect()
}

fn offset(stage: &Stage) -> usize {
    stage.world().long.as_ref().unwrap().offset
}

#[test]
fn the_whole_page_without_a_seam_and_back_to_where_it_was() {
    for (scale, rows) in [(1.0, 500), (1.25, 420), (1.5, 600), (2.0, 800)] {
        let stage = stage(scale, rows);
        stage.world().long.as_mut().unwrap().offset = 133;
        let taken = stage.take(What::LongPage).unwrap();
        assert_eq!(taken.width, (200.0 * scale) as u32);
        assert_eq!(taken.height, rows as u32, "{scale}");
        assert_eq!(wrong_rows(&taken, 0, 0), [0; 0], "{scale}");
        assert_eq!(taken.incomplete, None);
        // In whole pixels.
        let near = |a: f32, b: f32| (a - b).abs() < 1.0 / scale;
        assert!(near(taken.place.x, VIEW.x) && near(taken.place.y, VIEW.y));
        assert_eq!(taken.place.height, rows as f32 / scale);
        assert_eq!(taken.app, "Notes");
        let offset = offset(&stage);
        assert!(offset.abs_diff(133) <= 3, "{scale}: {offset}");
    }
}

#[test]
fn bars_that_stay_are_in_it_once() {
    let stage = stage(1.0, 900);
    {
        let mut world = stage.world();
        let long = world.long.as_mut().unwrap();
        (long.header, long.footer) = (20, 15);
    }
    let taken = stage.take(What::LongPage).unwrap();
    assert_eq!(taken.height, 900);
    assert_eq!(wrong_rows(&taken, 20, 15), [0; 0]);
    let pixel = |row: usize| &taken.rgba[row * 200 * 4..][..3];
    assert_eq!(
        (pixel(0), pixel(899)),
        (&[200, 60, 60][..], &[60, 160, 60][..])
    );
}

/// Nobody can trust a wheel. If it goes too far, a smaller step fits again.
#[test]
fn a_wheel_that_goes_farther_than_it_should() {
    for faster in [0.5, 1.4, 2.2] {
        let stage = stage(1.0, 500);
        stage.world().long.as_mut().unwrap().faster = faster;
        let taken = stage.take(What::LongPage).unwrap();
        assert_eq!(
            (taken.height, taken.incomplete.clone()),
            (500, None),
            "{faster}"
        );
        assert_eq!(wrong_rows(&taken, 0, 0), [0; 0], "{faster}");
        assert!(offset(&stage) <= 20, "{faster}: {}", offset(&stage));
    }
}

#[test]
fn a_page_that_loads_more_at_its_end() {
    let stage = stage(1.0, 400);
    {
        let mut world = stage.world();
        world.long.as_mut().unwrap().later = 500;
        // One step up, and three down to the end.
        world.then.insert(4, Happens::Loads);
    }
    let taken = stage.take(What::LongPage).unwrap();
    assert_eq!(taken.height, 900);
    assert_eq!(wrong_rows(&taken, 0, 0), [0; 0]);
}

#[test]
fn a_page_that_is_not_longer_than_its_window() {
    let stage = stage(2.0, 300);
    let taken = stage.take(What::LongPage).unwrap();
    // Nothing goes on, so this is the window.
    assert_eq!((taken.width, taken.height), (600, 400));
    assert_eq!(taken.incomplete, None);
}

/// At once, with what it has, and no step more.
#[test]
fn a_stop_keeps_what_is_there() {
    let stage = stage(1.0, 2000);
    stage.world().then.insert(4, Happens::Stop);
    let taken = stage.take(What::LongPage).unwrap();
    assert!((240..=420).contains(&taken.height), "{}", taken.height);
    assert_eq!(wrong_rows(&taken, 0, 0), [0; 0]);
    assert_eq!(taken.incomplete.as_deref(), Some(STOPPED));
    assert_eq!(stage.world().scrolled.len(), 4);
    // Already on the way to the top.
    let early = self::stage(1.0, 2000);
    early.world().then.insert(1, Happens::Stop);
    let taken = early.take(What::LongPage).unwrap();
    assert_eq!(taken.height, 150);
    assert_eq!(taken.incomplete.as_deref(), Some(STOPPED));
}

#[test]
fn another_window_comes_to_the_front() {
    let stage = stage(1.0, 2000);
    stage.world().then.insert(3, Happens::Other);
    let taken = stage.take(What::LongPage).unwrap();
    assert!(taken.incomplete.unwrap().contains("Another window"));
    assert_eq!(stage.world().scrolled.len(), 3, "no input to the other one");
}

/// On the way to the top, on the way down and on the way back. Their click goes into their window, and the wheel never does.
#[test]
fn a_click_into_another_window_does_not_cut_a_long_page_short() {
    for (step, offset_before) in [(1, 0), (2, 0), (4, 0), (1, 900), (14, 900)] {
        let stage = stage(1.0, 1400);
        stage.world().long.as_mut().unwrap().offset = offset_before;
        stage.world().then.insert(step, Happens::Away);
        let taken = stage.take(What::LongPage).unwrap();
        let what = format!("{step} {offset_before}");
        assert_eq!(
            (taken.incomplete.clone(), taken.height),
            (None, 1400),
            "{what}"
        );
        assert_eq!(wrong_rows(&taken, 0, 0), [0; 0], "{what}");
        assert_eq!(stage.world().came_back, 1, "{what}");
        assert!(offset(&stage).abs_diff(offset_before) <= 20, "{what}");
    }
}

/// Then the picture ends where the page was the last time.
#[test]
fn whoever_goes_away_again_and_again_is_left_alone() {
    let stage = stage(1.0, 2000);
    for step in 2..40 {
        stage.world().then.insert(step, Happens::Away);
    }
    let taken = stage.take(What::LongPage).unwrap();
    assert!(taken.incomplete.clone().unwrap().contains("Another window"));
    assert_eq!(wrong_rows(&taken, 0, 0), [0; 0]);
    assert_eq!(stage.world().came_back, 3);
}

/// Nobody takes it away, and nothing of it gets into the picture.
#[test]
fn a_private_window_stays_in_front_of_a_long_page() {
    let stage = stage(1.0, 2000);
    stage.world().then.insert(3, Happens::Away);
    let wanted = Take::of(What::LongPage);
    let taken = stage.take_with(&wanted, &["com.example.mail"]).unwrap();
    assert!(taken.incomplete.is_some());
    let world = stage.world();
    assert_eq!((world.came_back, world.scrolled.len()), (0, 3));
}

/// Each step sees other controls, and some of them twice.
#[test]
fn every_name_of_the_page_is_there_once_and_at_its_place() {
    let stage = stage(2.0, 1000);
    let at = |y: f32| place(20.0, y, 80.0, 16.0);
    let names = ["One", "Two", "Three", "Four", "Five", "Six", "Seven"];
    let places = [5.0, 90.0, 140.0, 230.0, 310.0, 400.0, 480.0];
    let all = names
        .iter()
        .zip(places)
        .map(|(name, y)| (Role::Link, *name, at(y)));
    stage.world().long.as_mut().unwrap().controls = all.collect();
    let taken = stage.take(What::LongPage).unwrap();
    assert_eq!(taken.height, 1000);
    let found: Vec<_> = taken.seen.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(found, names);
    for (seen, y) in taken.seen.iter().zip(places) {
        assert_eq!(taken.area_of(seen).y, y * 2.0, "{}", seen.name);
        assert_eq!(taken.area_of(seen).height, 32.0, "{}", seen.name);
    }
}

/// Nothing in it says what it is or that it goes on. Then the whole window is taken.
#[test]
fn a_window_that_does_not_tell_what_scrolls() {
    let stage = Stage::new(1.0);
    let taken = stage.take(What::LongPage).unwrap();
    assert_eq!(taken.place, place(100.0, 100.0, 300.0, 200.0));
    assert_eq!(taken.seen.len(), 4);
    assert_eq!(taken.incomplete, None);
}

#[test]
fn the_pointer_is_in_no_part() {
    let stage = stage(1.0, 400);
    let take = Take {
        pointer: true,
        then: Then::Save,
        ..Take::of(What::LongPage)
    };
    stage.take_with(&take, &[]).unwrap();
    assert!(stage.world().asked.iter().all(|it| !it.pointer));
}
