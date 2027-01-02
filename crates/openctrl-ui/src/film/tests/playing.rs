//! Playing, the line for now, and the picture.

use super::*;
use image::{Rgba, RgbaImage};

fn with_pictures(cx: &mut TestAppContext) -> Desk {
    let played = Played::default();
    let ground = RgbaImage::from_pixel(390, 239, Rgba([90, 140, 200, 255]));
    played.lock().ground = Some(Arc::new(ground));
    played.lock().small = 48;
    Desk::with(to_cut("Our cabin", &played), played, cx)
}

#[gpui::test]
fn it_plays_and_stands_still_with_the_button_and_the_space_bar(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.click("Play", cx);
    assert!(desk.played.lock().plays);
    desk.click("Pause", cx);
    assert!(!desk.played.lock().plays);
    desk.click("desk", cx); // the button does not have the keyboard any more
    desk.keys("space", cx);
    assert!(desk.played.lock().plays);
    desk.keys("space", cx);
    assert!(!desk.played.lock().plays);
    assert!(desk.host.kept.borrow().is_empty());
}

#[gpui::test]
fn it_goes_one_picture_on_and_back(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.goes_to(10, cx);
    desk.click("One picture further", cx);
    assert_eq!(desk.time(), Millis(10_033));
    desk.click("One picture back", cx);
    desk.click("One picture back", cx);
    assert_eq!(desk.time(), Millis(9_967));
    desk.keys("right", cx);
    assert_eq!(desk.time(), Millis(10_000));
    desk.keys("end", cx);
    assert!(desk.time().0 >= 47_900, "{:?}", desk.time());
    desk.keys("home", cx);
    assert_eq!(desk.time(), Millis(0));
    desk.click("Frame", cx);
    desk.click("One further", cx);
    desk.click("This moment as a picture", cx);
    assert_eq!(*desk.host.pictures.borrow(), [Millis(33)]);
}

/// To read all words of a picture takes a second, and a held key comes thirty times in that.
#[gpui::test]
fn a_held_key_reads_only_where_it_stops(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.stands_still(cx);
    let (reads, sizes) = (&desk.host.reads, &desk.host.sizes);
    assert_eq!((reads.take(), sizes.take().len()), (vec![Millis(0)], 1));
    for _ in 0..30 {
        desk.keys("right", cx);
    }
    assert!(reads.borrow().is_empty());
    let last = desk.time();
    desk.stands_still(cx);
    assert_eq!((reads.take(), sizes.take().len()), (vec![last], 0));
    // The same for one change after the other.
    for second in [10, 20, 30] {
        desk.says(
            &format!("cut out from {second} to {} seconds", second + 1),
            cx,
        )
        .unwrap();
    }
    assert!(reads.borrow().is_empty() && sizes.borrow().is_empty());
    desk.stands_still(cx);
    assert_eq!((reads.take().len(), sizes.take().len()), (1, 1));
}

#[gpui::test]
fn the_line_goes_where_the_mouse_is(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.click_at(desk.at(20_000, cx), cx);
    assert!(desk.time().0.abs_diff(20_000) < 60, "{:?}", desk.time());
    desk.click("Play", cx);
    let to = desk.at(30_000, cx);
    desk.down(desk.at(25_000, cx), Modifiers::default(), cx);
    desk.pull(to, cx);
    assert!(
        !desk.played.lock().plays,
        "it does not run away while somebody pulls"
    );
    assert!(desk.time().0.abs_diff(30_000) < 60, "{:?}", desk.time());
    desk.up(to, cx);
    assert!(desk.played.lock().plays, "and then it goes on");
    // Nothing can be read in every picture on the way, only in the one where it stands still.
    assert!(desk.host.reads.borrow().len() <= 2);
}

#[gpui::test]
fn listening_plays_only_the_part(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("choose from 12 to 18 seconds", cx).unwrap();
    desk.click("Listen first", cx);
    assert_eq!(desk.played.lock().listens, Some(part(12_000, 18_000)));
    assert_eq!(desk.cuts(cx), []);
}

/// The player makes the picture as large as it is seen, and nothing is made larger or smaller again.
#[gpui::test]
fn the_picture_is_sharp_at_every_scale(cx: &mut TestAppContext) {
    let desk = with_pictures(cx);
    for scale in [1.0, 1.25, 1.5, 2.0] {
        desk.view(cx).simulate_scale_factor_change(scale);
        cx.run_until_parked();
        let place = desk
            .window
            .update(cx, |film, window, _| film.place(window))
            .unwrap();
        let shown = desk.read(cx, |film| {
            let shown = film.screen.picture().unwrap();
            (shown.width as f32, shown.height as f32)
        });
        assert_eq!(shown, (place.width, place.height), "with {scale}");
        let (left, top, ..) = place.in_points();
        for side in [left * scale, top * scale] {
            assert!(
                (side - side.round()).abs() < 0.01,
                "between two pixels with {scale}"
            );
        }
    }
}

/// Nobody asks for a picture while nothing changes, or the computer would never rest.
#[gpui::test]
fn nothing_happens_while_nothing_changes(cx: &mut TestAppContext) {
    let desk = with_pictures(cx);
    desk.played.lock().strip = Arc::new(StripNow {
        is_complete: true,
        ..StripNow::default()
    });
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    let asked = desk.played.lock().asked;
    cx.executor().advance_clock(Duration::from_secs(60));
    cx.run_until_parked();
    assert_eq!(desk.played.lock().asked, asked);
    assert!(desk.read(cx, |film| !film.screen.waits() && !film.timeline.waits()));
    desk.click("Play", cx);
    for _ in 0..30 {
        cx.executor().advance_clock(Duration::from_millis(34));
        cx.run_until_parked();
    }
    let since = desk.played.lock().asked - asked;
    assert!((30..70).contains(&since), "{since} in one second");
}

/// A picture that the graphics card keeps for somebody who is gone is never seen again.
#[gpui::test]
fn closing_lets_go_of_everything(cx: &mut TestAppContext) {
    let desk = with_pictures(cx);
    let (shown, small) = desk.read(cx, |film| {
        let shown = Arc::downgrade(&film.screen.picture().unwrap().picture);
        (shown, film.timeline.kept())
    });
    assert!(!small.is_empty());
    desk.keys("secondary-w", cx);
    assert!(desk.window.update(cx, |_, _, _| ()).is_err());
    assert_eq!(desk.played.lock().closed, 2);
    cx.update(|_| ()); // what was let go goes now
    assert!(shown.upgrade().is_none());
    assert!(small.iter().all(|it| it.upgrade().is_none()));
}

/// Also if nobody has let go of the mouse yet.
#[gpui::test]
fn what_is_pulled_when_the_window_closes_is_kept(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.click("Trim", cx);
    desk.down(desk.at(0, cx), Modifiers::default(), cx);
    desk.pull(desk.at(5_000, cx), cx);
    assert!(desk.host.kept.borrow().is_empty());
    desk.window
        .update(cx, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    assert_eq!(desk.host.kept.borrow().len(), 1);
    assert_eq!(desk.host.closed.get(), 1);
}

#[gpui::test]
fn why_it_does_not_go_on_is_said_once(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.played.lock().trouble = Some("The video cannot be read.".into());
    desk.goes_to(3, cx);
    desk.goes_to(4, cx);
    assert_eq!(*desk.host.told.borrow(), ["The video cannot be read."]);
}

/// Windows gives what two fingers do to the side in the same way as a wheel that tilts, and never as pixels.
#[gpui::test]
fn a_wheel_that_tilts_goes_along_the_timeline(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.goes_to(20, cx);
    desk.keys("secondary-+ secondary-+", cx);
    let at = desk.at(20_000, cx);
    let wide = |cx: &mut TestAppContext| desk.at(21_000, cx).x - desk.at(20_000, cx).x;
    let before = wide(cx);
    for (x, goes_left) in [(-1.0, true), (1.0, false), (1.0, false)] {
        let was = desk.at(20_000, cx).x;
        let mut view = desk.view(cx);
        view.simulate_event(gpui::ScrollEvent {
            position: at,
            delta: gpui::ScrollDelta::Lines(point(x, 0.0)),
            ..Default::default()
        });
        view.run_until_parked();
        let now = desk.at(20_000, cx).x;
        assert_eq!((now < was, now > was), (goes_left, !goes_left), "{x}");
        let now = f32::from(wide(cx) - before);
        assert!(now.abs() < 0.01, "it only moves");
    }
}

/// Of an hour one sees only a part when one goes closer, and it stays where the mouse is.
#[gpui::test]
fn one_can_go_closer_and_back(cx: &mut TestAppContext) {
    let long = Recorded {
        length: Millis(3_600_000),
        ..recorded()
    };
    let desk = Desk::changed(long, |_| (), cx);
    assert!(!desk.shows("Show all of it", cx));
    let at = desk.at(1_800_000, cx);
    let mut view = desk.view(cx);
    for _ in 0..10 {
        view.simulate_event(gpui::ScrollEvent {
            position: at,
            delta: gpui::ScrollDelta::Lines(point(0.0, 1.0)),
            ..Default::default()
        });
    }
    view.run_until_parked();
    let now = desk.at(1_800_000, cx);
    assert!(
        f32::from(now.x - at.x).abs() < 2.0,
        "{now:?} and not {at:?}"
    );
    let far = desk.at(1_860_000, cx).x - now.x;
    assert!(f32::from(far) > 60.0, "a minute is {far:?} wide");
    desk.click("Show all of it", cx);
    assert!(desk.read(cx, |film| film.timeline.close.is_all()));
    desk.goes_to(1_000, cx);
    desk.keys("secondary-+ secondary-+ secondary-+", cx);
    assert!(desk.shows("Show all of it", cx));
    // What the keys go to comes into view.
    desk.keys("home", cx);
    assert!(f32::from(desk.at(0, cx).x) >= editors::TOOLS);
    desk.keys("secondary-0", cx);
    assert!(!desk.shows("Show all of it", cx));
    // The same without a hand.
    let is_all = |cx: &mut TestAppContext| desk.read(cx, |film| film.timeline.close.is_all());
    for (closer, back) in [("zoom in", "zoom out"), ("closer", "show all of it")] {
        desk.says(closer, cx).unwrap();
        assert!(!is_all(cx), "{closer}");
        desk.says(back, cx).unwrap();
        assert!(is_all(cx), "{back}");
    }
}
