//! What lies over the picture, looked at pixel by pixel. All pictures are made up.

use super::super::anything::Dice;
use super::*;
use openctrl_core::editor::Corner;
use openctrl_core::film::{
    Button, Camera, CameraForm, CameraSize, Event, Part, Placed, Pointed, Shape,
};
use std::time::Instant;

const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;

/// Blue, green and red of a place.
type Pixel = [u8; 3];
const PAPER: Pixel = [200, 210, 220];
const AWAY: Event = event(0, 0.0, 0.0, Pointed::Away);

const fn event(at: u64, x: f32, y: f32, what: Pointed) -> Event {
    Event {
        at: Millis(at),
        x,
        y,
        what,
    }
}

const fn moved(at: u64, x: f32, y: f32) -> Event {
    event(at, x, y, Pointed::Moved(Shape::Arrow))
}

fn recorded() -> Recorded {
    Recorded {
        width: WIDTH,
        height: HEIGHT,
        scale: 1.0,
        ..Recorded::default()
    }
}

fn overlay(events: &[Event]) -> Overlay {
    Overlay::new(&recorded(), Arc::new(Trail::new(events.to_vec())))
}

fn changes() -> Changes {
    Changes {
        pointer: true,
        ..Changes::default()
    }
}

/// One color everywhere. The fourth byte of a video says nothing, and here it is 0.
fn screen(width: u32, height: u32, [blue, green, red]: Pixel) -> Vec<u8> {
    [blue, green, red, 0].repeat((width * height) as usize)
}

struct Seen {
    width: u32,
    pixels: Vec<u8>,
}

impl Seen {
    fn at(&self, x: u32, y: u32) -> Pixel {
        let at = ((y * self.width + x) * 4) as usize;
        [self.pixels[at], self.pixels[at + 1], self.pixels[at + 2]]
    }

    /// Every place where it is not the paper any more.
    fn drawn(&self) -> Vec<(u32, u32)> {
        let height = self.pixels.len() as u32 / 4 / self.width;
        let all = (0..height).flat_map(|y| (0..self.width).map(move |x| (x, y)));
        all.filter(|(x, y)| self.at(*x, *y) != PAPER).collect()
    }

    /// Without the byte that is not used.
    fn colors(&self) -> Vec<Pixel> {
        let all = self.pixels.as_chunks::<4>().0.iter();
        all.map(|it| [it[0], it[1], it[2]]).collect()
    }
}

fn finished_in(
    overlay: &mut Overlay,
    changes: &Changes,
    at: u64,
    (width, height): (u32, u32),
    camera: Option<Still>,
) -> Seen {
    let mut pixels = screen(width, height, PAPER);
    let mut canvas = Canvas::new(width, height, &mut pixels).unwrap();
    overlay.finish(changes, Millis(at), &mut canvas, camera);
    Seen { width, pixels }
}

fn finished(overlay: &mut Overlay, changes: &Changes, at: u64) -> Seen {
    finished_in(overlay, changes, at, (WIDTH, HEIGHT), None)
}

fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
    Area {
        x,
        y,
        width,
        height,
    }
}

/// From the beginning to the end.
const ALL_THE_TIME: Part = Part {
    from: Millis(0),
    to: Millis(100_000),
};

#[test]
fn the_pointer_is_black_with_a_white_edge_and_points_to_its_place() {
    let mut overlay = overlay(&[moved(0, 100.0, 50.0)]);
    let seen = finished(&mut overlay, &changes(), 10);
    assert_eq!(seen.at(102, 58), [0, 0, 0]);
    assert!(
        seen.at(99, 58).iter().all(|it| *it > 220),
        "white beside it"
    );
    let all = seen.drawn();
    let (left, right) = (
        all.iter().map(|it| it.0).min(),
        all.iter().map(|it| it.0).max(),
    );
    let (top, bottom) = (
        all.iter().map(|it| it.1).min(),
        all.iter().map(|it| it.1).max(),
    );
    assert!(left >= Some(97) && right <= Some(114), "{left:?} {right:?}");
    assert!(top >= Some(47) && bottom <= Some(71), "{top:?} {bottom:?}");
    let without = Changes {
        pointer: false,
        ..changes()
    };
    assert!(finished(&mut overlay, &without, 10).drawn().is_empty());
}

#[test]
fn each_form_of_the_pointer_looks_different() {
    let all = [
        Shape::Arrow,
        Shape::Hand,
        Shape::Text,
        Shape::Cross,
        Shape::Across,
        Shape::Down,
    ];
    let pictures = all.map(|shape| {
        let mut overlay = overlay(&[event(0, 100.0, 50.0, Pointed::Moved(shape))]);
        finished(&mut overlay, &changes(), 0).drawn()
    });
    for (place, one) in pictures.iter().enumerate() {
        assert!(one.len() > 40, "{:?}", all[place]);
        assert!(!pictures[place + 1..].contains(one), "{:?}", all[place]);
    }
}

/// On a screen with two pixels for a point, and in a window that shows the video at half its size.
#[test]
fn the_pointer_has_its_size_on_every_screen_and_in_every_window() {
    let large = Recorded {
        scale: 2.0,
        ..recorded()
    };
    let trail = Arc::new(Trail::new(vec![moved(0, 100.0, 50.0)]));
    let count = |recorded: &Recorded, size| {
        let mut overlay = Overlay::new(recorded, trail.clone());
        let seen = finished_in(&mut overlay, &changes(), 0, size, None);
        seen.drawn().len() as f32
    };
    let usual = count(&recorded(), (WIDTH, HEIGHT));
    let twice = count(&large, (WIDTH, HEIGHT)) / usual;
    let small = count(&large, (WIDTH / 2, HEIGHT / 2)) / usual;
    assert!((3.3..4.5).contains(&twice), "{twice}");
    assert!((0.9..1.1).contains(&small), "{small}");
    // A text file that was lost says nothing about it.
    for scale in [0.0, f32::NAN, -1.0] {
        let lost = Recorded {
            scale,
            ..recorded()
        };
        assert_eq!(count(&lost, (WIDTH, HEIGHT)), usual);
    }
}

#[test]
fn the_pointer_goes_smoothly_but_does_not_creep() {
    let x = |events: &[Event], at: u64| {
        let pointer = Pointer::new(Arc::new(Trail::new(events.to_vec())));
        pointer.place(Millis(at)).map(|it| it.0)
    };
    let close = [moved(0, 100.0, 0.0), moved(40, 140.0, 0.0)];
    assert_eq!(x(&close, 10), Some(110.0));
    assert_eq!(x(&close, 30), Some(130.0));
    assert_eq!(x(&close, 90), Some(140.0));
    let late = [moved(0, 100.0, 0.0), moved(3_000, 150.0, 0.0)];
    assert_eq!(x(&late, 2_900), Some(100.0));
    assert_eq!(x(&late, 2_975), Some(125.0));
    // Nobody saw it there, so it comes and goes at once.
    let away = [moved(0, 100.0, 0.0), event(40, 0.0, 0.0, Pointed::Away)];
    assert_eq!(x(&away, 39), Some(100.0));
    assert_eq!(x(&away, 40), None);
    assert_eq!(x(&[AWAY, moved(40, 100.0, 0.0)], 39), None);
}

#[test]
fn a_ring_shows_each_click_and_fades() {
    let pressed = Pointed::Pressed(Button::Left);
    let mut overlay = overlay(&[
        moved(0, 100.0, 50.0),
        event(1_000, 100.0, 50.0, pressed),
        event(1_080, 100.0, 50.0, Pointed::Released(Button::Left)),
        moved(1_200, 200.0, 100.0),
    ]);
    // Left of the pointer and inside of the ring.
    let strength = |overlay: &mut Overlay, at: u64| {
        let blue = finished(overlay, &changes(), at).at(92, 50)[0];
        PAPER[0] - blue
    };
    assert_eq!(strength(&mut overlay, 999), 0);
    let all = [1_000, 1_080, 1_200, 1_350, 1_500].map(|at| strength(&mut overlay, at));
    assert!(all[0] > 40, "{all:?}");
    assert!(all.is_sorted_by(|one, next| one >= next), "{all:?}");
    assert!(all[4] < all[1] / 3, "{all:?}");
    assert_eq!(strength(&mut overlay, 1_580), 0);
}

/// Whoever draws or moves something with the button down takes the ring along.
#[test]
fn the_ring_stays_as_long_as_the_button_is_held() {
    let mut overlay = overlay(&[
        event(1_000, 100.0, 50.0, Pointed::Pressed(Button::Left)),
        moved(4_000, 200.0, 50.0),
        event(5_000, 200.0, 50.0, Pointed::Released(Button::Left)),
    ]);
    let mut is_amber = |at: u64, x: u32| {
        let [blue, _, red] = finished(&mut overlay, &changes(), at).at(x, 50);
        red > blue + 40
    };
    assert!(is_amber(3_000, 92) && !is_amber(3_000, 192));
    assert!(is_amber(4_500, 192) && !is_amber(4_500, 92));
}

/// It is cut where the recorded window ends, and a picture of one pixel is no problem either.
#[test]
fn nothing_goes_beyond_the_edges() {
    let button = Pointed::Pressed(Button::Right);
    for (x, y) in [
        (0.0, 0.0),
        (319.5, 179.5),
        (-4.0, 90.0),
        (160.0, 185.0),
        (1e9, 1e9),
        (-1e30, 3.0),
        (f32::MAX, f32::MIN),
    ] {
        let mut overlay = overlay(&[
            event(0, x, y, Pointed::Moved(Shape::Hand)),
            event(5, x, y, button),
        ]);
        for size in [(WIDTH, HEIGHT), (1, 1), (7, 300)] {
            let _ = finished_in(&mut overlay, &changes(), 20, size, None);
        }
    }
    let mut overlay = overlay(&[moved(0, 318.0, 100.0)]);
    assert!(!finished(&mut overlay, &changes(), 0).drawn().is_empty());
}

/// Blue on the left and red on the right, as the camera gives it.
fn still(width: u32, height: u32) -> Vec<u8> {
    let pixel = |at: u32| match at % width < width / 2 {
        true => [255, 0, 0, 0],
        false => [0, 0, 255, 0],
    };
    (0..width * height).flat_map(pixel).collect()
}

fn with_camera(corner: Corner, size: CameraSize, form: CameraForm) -> Changes {
    Changes {
        camera: Camera {
            is_on: true,
            corner,
            size,
            form,
        },
        ..changes()
    }
}

/// The edges of everything that was drawn: left, top, right and bottom.
fn bounds(seen: &Seen) -> [u32; 4] {
    let all = seen.drawn();
    let (x, y) = (all.iter().map(|it| it.0), all.iter().map(|it| it.1));
    let ends = [x.clone().min(), y.clone().min(), x.max(), y.max()];
    ends.map(|it| it.expect("something is there"))
}

#[test]
fn the_camera_is_in_its_corner_mirrored_and_in_its_form() {
    let pixels = still(128, 72);
    let camera = Still::new(128, 72, &pixels).unwrap();
    let mut overlay = overlay(&[]);
    let mut before = [0; 2];
    for size in [CameraSize::Small, CameraSize::Medium, CameraSize::Big] {
        for (number, form) in [CameraForm::Round, CameraForm::Box].into_iter().enumerate() {
            for corner in [
                Corner::TopLeft,
                Corner::TopRight,
                Corner::BottomLeft,
                Corner::BottomRight,
            ] {
                let what = with_camera(corner, size, form);
                let seen = finished_in(&mut overlay, &what, 0, (WIDTH, HEIGHT), Some(camera));
                let [left, top, right, bottom] = bounds(&seen);
                let (width, height) = (right - left + 1, bottom - top + 1);
                let is_left = matches!(corner, Corner::TopLeft | Corner::BottomLeft);
                let is_top = matches!(corner, Corner::TopLeft | Corner::TopRight);
                assert_eq!(
                    (left < 8, right > WIDTH - 9),
                    (is_left, !is_left),
                    "{what:?}"
                );
                assert_eq!(
                    (top < 8, bottom > HEIGHT - 9),
                    (is_top, !is_top),
                    "{what:?}"
                );
                let form = width as f32 / height as f32;
                let expected = [1.0, 1.7][number];
                assert!((form - expected).abs() < 0.1, "{what:?} {form}");
                // Whoever lifts the right hand sees it on the right.
                let middle = (top + bottom) / 2;
                assert_eq!(seen.at(left + width / 4, middle), [0, 0, 255], "{what:?}");
                assert_eq!(seen.at(right - width / 4, middle), [255, 0, 0], "{what:?}");
                assert_eq!(seen.at(left, top), PAPER, "a round corner");
                assert!(
                    height > before[number] || corner != Corner::TopLeft,
                    "{what:?}"
                );
                before[number] = height;
            }
        }
    }
    let off = Changes {
        camera: Camera {
            is_on: false,
            ..Camera::default()
        },
        ..changes()
    };
    let size = (WIDTH, HEIGHT);
    assert!(
        finished_in(&mut overlay, &off, 0, size, Some(camera))
            .drawn()
            .is_empty()
    );
    assert!(
        finished_in(&mut overlay, &changes(), 0, size, None)
            .drawn()
            .is_empty()
    );
}

/// A phone that stands upright, a camera with few pixels, and a video that is narrow or tiny.
#[test]
fn every_camera_fits_into_every_video() {
    for (width, height) in [(72, 128), (1, 1), (3, 200), (300, 2), (640, 480)] {
        let pixels = [90, 90, 90, 0].repeat((width * height) as usize);
        let camera = Still::new(width, height, &pixels).unwrap();
        for size in [(WIDTH, HEIGHT), (60, 400), (1, 1), (2, 900), (16, 16)] {
            for form in [CameraForm::Round, CameraForm::Box] {
                let what = with_camera(Corner::BottomRight, CameraSize::Big, form);
                let mut overlay = overlay(&[]);
                let seen = finished_in(&mut overlay, &what, 0, size, Some(camera));
                let has_room = size.0.min(size.1) >= 16;
                assert!(
                    !has_room || !seen.drawn().is_empty(),
                    "{width} {height} {size:?}"
                );
                if size.0.min(size.1) >= 60 {
                    let [left, top, right, bottom] = bounds(&seen);
                    let middle = seen.at((left + right) / 2, (top + bottom) / 2);
                    assert_eq!(middle, [90, 90, 90], "{width} {height} {size:?}");
                }
            }
        }
    }
}

/// A camera that is changed while the video plays: the next picture has the new one.
/// Or it would look blurred in the saved video, above all in one that is about as high as it is wide.
#[test]
fn the_camera_is_never_made_larger_than_it_was_read() {
    for (width, height) in [
        (1_920, 1_080),
        (1_080, 1_920),
        (1_000, 1_000),
        (3_440, 1_440),
    ] {
        for (wide, high) in [(1_920, 1_080), (1_280, 960), (960, 1_280), (1_080, 1_920)] {
            let most = Overlay::camera_at_most(width, height);
            let part = (most.0 as f32 / wide as f32).min(most.1 as f32 / high as f32);
            let read = (wide as f32 * part, high as f32 * part);
            let place = height.min(width) as f32 * 0.45;
            let form = (wide as f32 / high as f32).clamp(0.75, 16.0 / 9.0);
            let is_enough = read.0 >= place * form - 1.0 && read.1 >= place - 1.0;
            assert!(
                is_enough,
                "{read:?} for {wide} x {high} in {width} x {height}"
            );
        }
    }
}

#[test]
fn the_camera_changes_at_once() {
    let pixels = still(128, 72);
    let camera = Still::new(128, 72, &pixels);
    let mut one = overlay(&[]);
    let size = (WIDTH, HEIGHT);
    for corner in [Corner::TopLeft, Corner::BottomRight, Corner::TopLeft] {
        let what = with_camera(corner, CameraSize::Medium, CameraForm::Box);
        let seen = finished_in(&mut one, &what, 0, size, camera);
        let new = finished_in(&mut overlay(&[]), &what, 0, size, camera);
        assert!(seen.colors() == new.colors());
    }
}

/// What is hidden is gone: the picture is the same, whatever was there on the screen, by the pointer or by the camera.
#[test]
fn nothing_of_what_is_hidden_can_be_guessed() {
    for seed in 0..120 {
        let mut dice = Dice(seed * 7_919 + 1);
        let mut some = |below: u64| dice.next(below * 10) as f32 / 10.0;
        let area = area(some(280), some(150), some(120), some(80));
        let corners = [Corner::TopLeft, Corner::TopRight, Corner::BottomRight];
        let corner = corners[some(3) as usize];
        let mut what = with_camera(corner, CameraSize::Big, CameraForm::Round);
        what.hide(area, ALL_THE_TIME);
        let (x, y) = (area.x + some(20), area.y + some(20));
        let press = Pointed::Pressed(Button::Left);
        let mut one = overlay(&[moved(0, x, y), event(10, x, y, press)]);
        let mut other = overlay(&[]);
        let (mine, white) = (still(128, 72), vec![255; 128 * 72 * 4]);
        let size = (WIDTH, HEIGHT);
        let one = finished_in(&mut one, &what, 20, size, Still::new(128, 72, &mine));
        let other = finished_in(&mut other, &what, 20, size, Still::new(128, 72, &white));
        let Area { x, y, .. } = area;
        let (right, bottom) = (area.right(), area.bottom());
        let (right, bottom) = (right.min(WIDTH as f32), bottom.min(HEIGHT as f32));
        for row in y as u32..bottom.ceil() as u32 {
            for column in x as u32..right.ceil() as u32 {
                assert_eq!(one.at(column, row), [0, 0, 0], "{seed}");
                assert_eq!(other.at(column, row), [0, 0, 0], "{seed}");
            }
        }
    }
}

/// The window draws a new picture only when it is told to, so the old one has to be right until then. What moves or fades gets its
/// next picture so soon that nobody sees the steps.
#[test]
fn nothing_changes_before_it_is_said() {
    for seed in 0..12 {
        let mut dice = Dice(seed * 7_919 + 1);
        let mut at = 0;
        let events: Vec<Event> = (0..25)
            .map(|_| {
                at += [0, 7, 16, 40, 90, 400][dice.next(6) as usize];
                let (x, y) = (dice.next(320) as f32, dice.next(180) as f32);
                let what = match dice.next(8) {
                    0 => Pointed::Pressed(Button::Left),
                    1 | 2 => Pointed::Released(Button::Left),
                    3 => Pointed::Away,
                    _ => Pointed::Moved(Shape::Arrow),
                };
                event(at, x, y, what)
            })
            .collect();
        let mut overlay = overlay(&events);
        let mut what = changes();
        let during = Part::between(Millis(300), Millis(700));
        what.hide(area(20.0, 20.0, 90.0, 50.0), during);
        // As a later version may write it: somewhere else after a while.
        what.hidden[0].places.push(Placed {
            at: Millis(450),
            area: area(200.0, 90.0, 40.0, 50.0),
        });
        let mut drawn = finished(&mut overlay, &what, 0).colors();
        let mut next = overlay.next_change(&what, Millis(0));
        let mut is_moving = true;
        for now in 1..at + 700 {
            let seen = finished(&mut overlay, &what, now).colors();
            if next.is_some_and(|it| now >= it.0) {
                (drawn, next) = (seen, overlay.next_change(&what, Millis(now)));
                is_moving = next.is_some_and(|it| it.0 <= now + pointer::STEP);
            } else {
                assert!(
                    is_moving || seen == drawn,
                    "seed {seed}, {now} ms, said {next:?}"
                );
            }
        }
        assert_eq!(next, None, "everything stands still at the end");
    }
}

#[test]
fn a_small_picture_for_the_library() {
    let mut pixels = screen(1_920, 1_080, PAPER);
    let small = Canvas::new(1_920, 1_080, &mut pixels).unwrap().small();
    let picture = crate::file::read(&small.unwrap()).unwrap();
    let (width, height) = (picture.width(), picture.height());
    assert_eq!((width, height), (640, 360));
    let middle = picture.pixel(100, 100).unwrap();
    assert!(middle.red().abs_diff(220) < 4 && middle.blue().abs_diff(200) < 4);
    let mut tiny = screen(3, 1, PAPER);
    assert!(Canvas::new(3, 1, &mut tiny).unwrap().small().is_some());
}

/// Something like a room with a person in it, with edges and soft changes, in the colors of a video.
fn room(width: u32, height: u32) -> Vec<u8> {
    let pixel = |at: u32| {
        let (x, y) = (
            (at % width) as f32 / width as f32,
            (at / width) as f32 / height as f32,
        );
        let away = |middle: (f32, f32), wide: f32, high: f32| {
            ((x - middle.0) / wide).powi(2) + ((y - middle.1) / high).powi(2)
        };
        if away((0.5, 0.42), 0.11, 0.24) < 1.0 {
            return [120, 160, 215, 0];
        }
        if away((0.5, 1.05), 0.28, 0.42) < 1.0 {
            return [150, 90, 50, 0];
        }
        let soft = (60.0 + 90.0 * x + 40.0 * y) as u8;
        [soft, soft / 2 + 60, soft / 2 + 40, 0]
    };
    (0..width * height).flat_map(pixel).collect()
}

/// `LOOK=/some/folder cargo test -p openctrl-picture film::overlay::tests::look -- --ignored`
#[test]
#[ignore = "only for looking at"]
fn look() {
    let (width, height) = (960, 540);
    let large = Recorded {
        width,
        height,
        scale: 2.0,
        ..Recorded::default()
    };
    let shapes = [
        Shape::Arrow,
        Shape::Hand,
        Shape::Text,
        Shape::Cross,
        Shape::Across,
        Shape::Down,
    ];
    let pixels = room(1_280, 720);
    let mut picture = screen(width, height, PAPER);
    let mut canvas = Canvas::new(width, height, &mut picture).unwrap();
    for (number, shape) in shapes.into_iter().enumerate() {
        let (x, y) = (80.0 + 110.0 * number as f32, 120.0);
        let trail = Trail::new(vec![
            event(0, x, y, Pointed::Moved(shape)),
            event(100, x, y, Pointed::Pressed(Button::Left)),
        ]);
        let mut overlay = Overlay::new(&large, Arc::new(trail));
        let corner = [Corner::TopRight, Corner::BottomLeft, Corner::BottomRight][number % 3];
        let size = [CameraSize::Small, CameraSize::Medium, CameraSize::Big][number % 3];
        let form = [CameraForm::Round, CameraForm::Round, CameraForm::Box][number % 3];
        let camera = Still::new(1_280, 720, &pixels).filter(|_| number < 3);
        let at = Millis(100 + 80 * number as u64);
        overlay.finish(&with_camera(corner, size, form), at, &mut canvas, camera);
    }
    let Some(folder) = std::env::var_os("LOOK") else {
        println!("LOOK names no folder, so nothing is kept");
        return;
    };
    let file = std::path::Path::new(&folder).join("overlay.jpg");
    let whole = picture_of(width, height, &picture);
    std::fs::write(file, jpeg(&whole, 95, 1.0).unwrap()).unwrap();
}

fn picture_of(width: u32, height: u32, pixels: &[u8]) -> Pixmap {
    let colors = pixels.as_chunks::<4>().0;
    crate::testing::picture(width, height, |x, y| {
        let [blue, green, red, _] = colors[(y * width + x) as usize];
        Color(red, green, blue)
    })
}

/// `cargo test -p openctrl-picture film::overlay::tests::speed -- --ignored --nocapture`. This crate is always built so that it is
/// quick, so no release build is needed.
#[test]
#[ignore = "measures"]
fn speed() {
    let middle = |work: &mut dyn FnMut()| {
        let mut took: Vec<f32> = (0..60)
            .map(|_| {
                let begin = Instant::now();
                work();
                begin.elapsed().as_secs_f32() * 1_000.0
            })
            .collect();
        took.sort_by(f32::total_cmp);
        (took[30], took[59])
    };
    let camera = room(1_280, 720);
    for (width, height) in [(1_920, 1_080), (3_840, 2_160)] {
        let recorded = Recorded {
            width,
            height,
            scale: 2.0,
            ..Recorded::default()
        };
        let mut pixels = screen(width, height, PAPER);
        let trail = Trail::new(vec![
            moved(0, 500.0, 500.0),
            event(10, 500.0, 500.0, Pointed::Pressed(Button::Left)),
            moved(50, 900.0, 600.0),
        ]);
        let mut overlay = Overlay::new(&recorded, Arc::new(trail));
        for (name, still, size) in [
            (
                "pointer, ring and two hidden areas",
                None,
                CameraSize::Small,
            ),
            (
                "the same and a small camera",
                Some(&camera),
                CameraSize::Small,
            ),
            ("the same and a big camera", Some(&camera), CameraSize::Big),
        ] {
            let mut what = with_camera(Corner::TopRight, size, CameraForm::Round);
            what.hide(area(10.0, 10.0, 600.0, 300.0), ALL_THE_TIME);
            what.hide(area(900.0, 500.0, 400.0, 90.0), ALL_THE_TIME);
            let (usual, longest) = middle(&mut || {
                let mut canvas = Canvas::new(width, height, &mut pixels).unwrap();
                let still = still.and_then(|it| Still::new(1_280, 720, it));
                overlay.finish(&what, Millis(40), &mut canvas, still);
            });
            println!("{usual:>6.2} ms, at most {longest:>6.2} ms  {width} x {height}, {name}");
        }
    }
}
