//! Recording on a real computer. Nobody may use it meanwhile, and these run only when asked:
//!
//! `cargo test -p openctrl-desktop film::windows -- --ignored --nocapture --test-threads 1`
//!
//! Each of them says what it saw. What is recorded is thrown away at once. A computer can be slow, and some have no camera, no
//! microphone, no loudspeaker or only one display. Then the test says so and does not fail. It only fails if something is in a video that
//! must not be, or if something is wrong that Windows did give.
#![allow(
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test ends when something is missing"
)]

use super::slow;
use super::subject::handle;
use super::system::System;
use super::target::Target;
use crate::film::clock::Clock;
use crate::film::pieces::{Frame, Piece, Pieces};
use crate::film::source::{Screen, Sources, Subject};
use crate::film::tests::{kept, pictures, records_for};
use crate::film::{Devices, Recorder};
use crate::video::Picture;
use crate::video::tests::Folder;
use crate::windows::names::is_stand_in;
use crate::windows::on_screen::{Bench, TITLE};
use crate::windows::points::Area;
use crate::windows::taking::WindowsCamera;
use crate::windows::{picture, system};
use colored::{Colored, Does, Other, is_ours, ours};
use openctrl_core::film::{Asker, Check, Guard, Kind, Record, What, With};
use openctrl_core::safety::Rules;
use openctrl_core::screen::{Running, Signal};
use openctrl_core::taking::{self, Camera, ShownWindow};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::SRCCOPY;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowDisplayAffinity, PostMessageW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SetWindowPos, WDA_NONE, WM_NULL,
};

mod colored;
mod devices;

/// For a computer that is very slow. Nothing takes so long on a usual one.
const PATIENCE: Duration = Duration::from_secs(30);
const A_WHILE: Duration = Duration::from_secs(3);

const NOTHING: With = With {
    my_voice: false,
    computer: false,
    camera: false,
    pointer: false,
};

/// The screen of a recording without everything that follows.
struct Film {
    system: System,
    subject: Subject,
    pieces: Pieces,
    _screen: Box<dyn Screen>,
}

impl Film {
    fn of(what: &What) -> Film {
        system::count_in_pixels();
        let (system, pieces) = (System::new(), Pieces::new(Clock::start()));
        let subject = system.subject(what).unwrap();
        println!("{subject:?}");
        let begin = Instant::now();
        let screen = system.screen(&subject, &pieces).unwrap();
        println!("the first picture came after {:?}", begin.elapsed());
        Film {
            system,
            subject,
            pieces,
            _screen: screen,
        }
    }

    /// The next one. What else comes is said, and the end is an error.
    fn next(&self, limit: Duration) -> Result<Option<Frame>, String> {
        let end = Instant::now() + limit;
        loop {
            match self
                .pieces
                .next(end.saturating_duration_since(Instant::now()))
            {
                Some(Piece::Screen(frame)) => return Ok(Some(frame)),
                Some(Piece::Note(_, words)) => println!("NOTE: {words}"),
                Some(Piece::Gone) => return Err("gone".into()),
                Some(Piece::Lost(_, words)) => return Err(words),
                Some(_) => {}
                None => return Ok(None),
            }
        }
    }

    /// All that come in this time.
    fn all(&self, length: Duration) -> Vec<Frame> {
        let end = Instant::now() + length;
        let mut all = Vec::new();
        while let Some(frame) = self
            .next(end.saturating_duration_since(Instant::now()))
            .unwrap()
        {
            let picture = &frame.picture;
            assert_eq!(
                (picture.width, picture.height),
                (self.subject.width, self.subject.height)
            );
            assert!(
                all.last()
                    .is_none_or(|it: &Frame| it.picture.time < picture.time)
            );
            all.push(frame);
        }
        println!("{} pictures in {length:?}", all.len());
        all
    }

    /// The first one that is like this.
    fn wait_for(&self, what: &str, is_it: impl Fn(&Frame) -> bool) -> Frame {
        let begin = Instant::now();
        while begin.elapsed() < PATIENCE {
            if let Some(frame) = self.next(PATIENCE).unwrap()
                && is_it(&frame)
            {
                println!("{what} after {:?}", begin.elapsed());
                return frame;
            }
        }
        panic!("{what} did not come");
    }
}

/// How many pixels are clearly another color, of a hundred. Both begin in the same corner, and the larger one is cut.
fn differs(picture: &Picture, shot: &taking::Shot) -> usize {
    let (width, height) = (
        picture.width.min(shot.width),
        picture.height.min(shot.height),
    );
    let mut others = 0;
    for y in 0..height {
        for x in 0..width {
            let one = ((y * picture.width + x) * 4) as usize;
            let other = ((y * shot.width + x) * 4) as usize;
            let [blue, green, red] = [0, 1, 2].map(|it| picture.pixels[one + it]);
            let same = [red, green, blue];
            let wanted = &shot.rgba[other..other + 3];
            others += usize::from(same.iter().zip(wanted).any(|(a, b)| a.abs_diff(*b) > 16));
        }
    }
    others * 100 / (width * height).max(1) as usize
}

fn first_display() -> Area {
    system::count_in_pixels();
    system::monitors().first().expect("no display").area
}

fn holds(area: Area, (x, y): (i32, i32)) -> bool {
    (area.left..area.right).contains(&x) && (area.top..area.bottom).contains(&y)
}

/// So large, around this point.
fn around((x, y): (i32, i32), (width, height): (i32, i32)) -> Area {
    Area {
        left: x - width / 2,
        top: y - height / 2,
        right: x - width / 2 + width,
        bottom: y - height / 2 + height,
    }
}

#[test]
#[ignore = "needs a screen"]
fn a_window_is_recorded_while_a_clock_runs_in_it() {
    let _bench = Bench::with("ticking");
    let film = Film::of(&What::Front);
    assert_eq!(film.subject.title, TITLE);
    let all = film.all(A_WHILE);
    assert!(all.len() > 2, "hardly a picture came");
    let last = all.last().unwrap();
    let late = film.pieces.clock().now().saturating_sub(last.picture.time);
    println!("the last one is from {late:?} ago");
    let changes = all
        .windows(2)
        .filter(|it| it[0].picture.pixels != it[1].picture.pixels);
    assert!(changes.count() > 0, "the clock stands still in the video");
    // Without a change it comes again, and that happens twice a second.
    let gaps = all
        .windows(2)
        .map(|it| it[1].picture.time - it[0].picture.time);
    println!("at most {:?} between two pictures", gaps.max());
}

#[test]
#[ignore = "needs a screen"]
fn a_video_shows_the_same_as_a_picture_in_both_ways() {
    let bench = Bench::new();
    let film = Film::of(&What::Front);
    let number = system::in_front(bench.handle).window;
    let shot = WindowsCamera.shoot(&taking::Subject {
        of: taking::Of::Window(number),
        pointer: false,
        without: Vec::new(),
    });
    let shot = shot.unwrap();
    let all = film.all(A_WHILE);
    let quick = &all.last().expect("no picture came").picture;
    // A caret blinks, and the corners of the window can be round.
    let quickly = differs(quick, &shot);
    let target = Target::new(&film.subject, &film.system.between);
    let slow = slow::draw(&target).expect("the slow way gives nothing");
    let (width, height) = target.size();
    let slow = Picture {
        time: Duration::ZERO,
        width,
        height,
        pixels: slow.pixels,
    };
    let slowly = differs(&slow, &shot);
    println!("{quickly} of 100 pixels differ in the quick way, and {slowly} in the slow one");
    assert!(quickly <= 5 && slowly <= 5);
}

#[test]
#[ignore = "needs a screen"]
fn a_picture_comes_again_and_again_although_nothing_changes() {
    let _bench = Bench::new();
    let film = Film::of(&What::Front);
    let all = film.all(A_WHILE);
    assert!(all.len() > 1, "the guard would get no second chance");
}

/// Its pictures keep their size, whatever becomes of it.
#[test]
#[ignore = "needs a screen"]
fn a_window_moves_changes_its_size_and_closes_while_it_is_recorded() {
    let bench = Bench::new();
    let film = Film::of(&What::Front);
    let (from, flags) = (film.subject.place, SWP_NOZORDER | SWP_NOACTIVATE);
    let area = system::seen(bench.handle).unwrap();
    // SAFETY: only moves a window of the test.
    unsafe {
        let (x, y) = (area.left + 90, area.top + 60);
        SetWindowPos(bench.handle, None, x, y, 0, 0, flags | SWP_NOSIZE).unwrap();
    }
    let factor = film.system.between.scale().factor;
    film.wait_for("a picture from the new place", |it| {
        (it.place.x - from.x - 90.0 / factor).abs() < 12.0
    });
    for (wide, high) in [(-100, -80), (200, 120)] {
        // SAFETY: as above.
        unsafe {
            let (width, height) = (area.width() + wide, area.height() + high);
            SetWindowPos(bench.handle, None, 0, 0, width, height, flags | SWP_NOMOVE).unwrap();
        }
        // The shape of the whole picture stays, so its place covers the larger one of both sides.
        let all = film.all(A_WHILE);
        println!("{wide} {high}: {:?}", all.last().map(|it| it.place));
        assert!(!all.is_empty(), "no picture came after the change");
    }
    drop(bench);
    let end = Instant::now() + PATIENCE;
    let why = loop {
        match film.next(PATIENCE) {
            Err(why) => break why,
            Ok(_) => assert!(Instant::now() < end, "nobody noticed that it was closed"),
        }
    };
    assert_eq!(why, "gone");
}

/// Windows still gives pictures of the old size after that, and one of them must not end openctrl.
#[test]
#[ignore = "needs a screen"]
fn a_window_that_changes_its_size_again_and_again_is_recorded_to_the_end() {
    const SIZES: [(i32, i32); 5] = [(-100, -80), (90, -60), (-60, 90), (0, 0), (200, 120)];
    let bench = Bench::new();
    let film = Film::of(&What::Front);
    let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOMOVE;
    let area = system::seen(bench.handle).unwrap();
    let mut count = 0;
    for turn in 0..60 {
        let (wide, high) = SIZES[turn % SIZES.len()];
        // SAFETY: only changes a window of the test.
        unsafe {
            let (width, height) = (area.width() + wide, area.height() + high);
            SetWindowPos(bench.handle, None, 0, 0, width, height, flags).unwrap();
        }
        // Each time at another moment between two pictures.
        count += film
            .all(Duration::from_millis(40 + 37 * (turn as u64 % 7)))
            .len();
    }
    assert!(count > 0, "no picture came");
    let factor = film.system.between.scale().factor;
    let high = system::seen(bench.handle).unwrap().height() as f32 / factor;
    film.wait_for("a picture of the last size", |it| {
        (it.place.height - high).abs() < 12.0
    });
}

/// On every display and on the line between two of them. Each of them can have another scale.
#[test]
#[ignore = "needs a screen"]
fn an_area_is_cut_out_exactly_there() {
    system::count_in_pixels();
    let monitors = system::monitors();
    let mut places: Vec<(i32, i32)> = monitors.iter().map(|it| it.area.middle()).collect();
    for (one, other) in monitors
        .iter()
        .flat_map(|a| monitors.iter().map(move |b| (a, b)))
    {
        let (one, other) = (one.area, other.area);
        let (top, bottom) = (one.top.max(other.top), one.bottom.min(other.bottom));
        if one.right == other.left && bottom - top > 400 {
            places.push((one.right, i32::midpoint(top, bottom)));
        }
    }
    if places.len() == monitors.len() {
        println!("NOT TRIED: there are no two displays beside each other");
    }
    for middle in places {
        let color = around(middle, (300, 180));
        let _other = Other::colored(color, Does::Nothing);
        let monitor = monitors.iter().find(|it| holds(it.area, middle));
        let scale = monitor.or(monitors.first()).unwrap().scale;
        let film = Film::of(&What::Area(scale.place(around(middle, (360, 240)))));
        let corner = film.system.between.area();
        let wanted = |x: i32, y: i32, more: i32| {
            let larger = Area {
                left: color.left - more,
                top: color.top - more,
                right: color.right + more,
                bottom: color.bottom + more,
            };
            holds(larger, (x + corner.left, y + corner.top))
        };
        let wrong = |frame: &Frame| {
            let width = frame.picture.width as i32;
            let pixels = frame.picture.pixels.as_chunks::<4>().0.iter().enumerate();
            let wrong = pixels.filter(|(at, pixel)| {
                let (x, y) = (*at as i32 % width, *at as i32 / width);
                let is_ours = is_ours(&pixel[..]);
                // The line around it can be mixed from both.
                !is_ours && wanted(x, y, -1) || is_ours && !wanted(x, y, 1)
            });
            wrong.count()
        };
        // Windows lets a window appear little by little, and on a slow computer one sees that for longer.
        let (end, mut best) = (Instant::now() + PATIENCE, None);
        while best != Some(0) && Instant::now() < end {
            let frame = film.next(PATIENCE).unwrap();
            let wrong = frame.iter().map(&wrong);
            best = best.into_iter().chain(wrong).min();
        }
        println!("around {middle:?}: {best:?} pixels are not where they should be");
        assert_eq!(best, Some(0), "{:?}", film.subject);
    }
}

/// The whole way into a file and back. Nothing if this Windows has no part for videos.
fn video(what: What, rules: &Rules, length: u64) -> Option<Vec<Picture>> {
    system::count_in_pixels();
    let folder = Folder::new();
    let record = Record {
        with: NOTHING,
        wait: Duration::ZERO,
        ..Record::of(what)
    };
    let (devices, among) = (Devices::default(), folder.file("recordings"));
    let recorder = Recorder::start(
        Asker::Person,
        &record,
        &devices,
        rules,
        &among,
        &Signal::default(),
    );
    let recorder = recorder.unwrap();
    if !records_for(&recorder, length) {
        return None;
    }
    recorder.stop();
    let notes = recorder.state().notes;
    let (recording, end) = kept(recorder.wait());
    let all = pictures(&recording.screen());
    println!("{} pictures, ended by {end:?}, {notes:?}", all.len());
    Some(all)
}

/// The pictures of the same way just before they go into a file, so this says something also without a part for videos.
fn painted(what: &What, rules: &Rules, length: Duration) -> Vec<Picture> {
    system::count_in_pixels();
    let (system, pieces) = (System::new(), Pieces::new(Clock::start()));
    let subject = system.subject(what).unwrap();
    let mut lookout = system.lookout(&subject).unwrap();
    let _screen = system.screen(&subject, &pieces).unwrap();
    let (mut guard, mut all) = (Guard::new(8), Vec::new());
    let (clock, end) = (pieces.clock(), Instant::now() + length);
    while Instant::now() < end {
        let from = clock.now();
        let found = lookout.look(rules);
        let to = clock.now();
        while let Some(piece) = pieces.next(Duration::ZERO) {
            if let Piece::Screen(frame) = piece {
                let (at, drawn) = (frame.picture.time, frame.drawn);
                guard.add(at, drawn, frame.without.clone(), frame);
            }
        }
        match found {
            Ok(hidden) => {
                let allowed = guard.checked(Check { from, to, hidden });
                all.extend(
                    allowed
                        .into_iter()
                        .filter_map(|it| it.frame.covered(&it.cover)),
                );
            }
            Err(_) => guard.unknown(),
        }
        thread::sleep(Duration::from_millis(100).saturating_sub(to - from));
    }
    println!("{} pictures without a file", all.len());
    all
}

/// This part of the first display.
fn on_first(area: Area) -> What {
    system::count_in_pixels();
    What::Area(system::monitors().first().unwrap().scale.place(area))
}

fn window_of(other: &Other) -> ShownWindow {
    let shown = WindowsCamera.shown().unwrap();
    let mut windows = shown.windows.into_iter();
    let window = windows.find(|it| it.app.pid == other.id());
    window.expect("its window is not in the list")
}

/// How the rules know it.
fn app_of(other: &Other) -> Running {
    let app = window_of(other).app;
    println!("{} {}", app.name, app.id);
    app
}

/// How many pictures show something of the color.
fn show_it(pictures: &[Picture]) -> usize {
    pictures.iter().filter(|it| ours(&it.pixels) > 0).count()
}

/// The most important one. The window moves, goes away and comes back all the time.
#[test]
#[ignore = "needs a screen"]
fn a_hidden_app_is_in_no_picture_of_a_video() {
    let area = around(first_display().middle(), (640, 400));
    let other = Other::colored(around(area.middle(), (240, 160)), Does::Moves);
    let app = app_of(&other);
    let all = painted(&on_first(area), &Rules::default(), A_WHILE);
    let seen = show_it(&all);
    println!(
        "as long as it is not hidden, it is in {seen} of {} pictures",
        all.len()
    );
    if seen == 0 {
        println!("NOT SEEN: this computer was too slow, so the rest proves nothing");
    }
    let rules = Rules {
        hidden: vec![app.id],
        agent: None,
    };
    let all = painted(&on_first(area), &rules, A_WHILE * 3);
    assert_eq!(show_it(&all), 0, "one sees the hidden app in a picture");
    let Some(all) = video(on_first(area), &rules, 8_000) else {
        return;
    };
    let black = all
        .iter()
        .filter(|it| it.pixels.iter().step_by(4).all(|it| *it < 24));
    println!(
        "{} of {} pictures are quite black",
        black.count(),
        all.len()
    );
    assert_eq!(show_it(&all), 0, "one sees the hidden app in a video");
}

/// The person sees only the window that lies over it. In a picture that one is missing, or it lets everything through.
#[test]
#[ignore = "needs a screen"]
fn a_hidden_app_is_in_no_picture_behind_a_window_that_lets_it_through() {
    let area = around(first_display().middle(), (640, 400));
    for does in [Does::StaysOut, Does::IsGlass] {
        let folder = Folder::new();
        let below = Other::of_another_app(around(area.middle(), (160, 120)), &folder);
        let hidden = window_of(&below);
        let _over = Other::colored(around(area.middle(), (400, 300)), does);
        let seen = show_it(&painted(&on_first(area), &Rules::default(), A_WHILE));
        println!("{does:?}: not hidden, it is in {seen} pictures");
        if seen == 0 {
            println!("NOT TRIED: this Windows shows nothing through such a window");
        }
        let rules = Rules {
            hidden: vec![hidden.app.id],
            agent: None,
        };
        let all = painted(&on_first(area), &rules, A_WHILE);
        assert_eq!(
            show_it(&all),
            0,
            "{does:?}: one sees the hidden app in a video"
        );
        let What::Area(place) = on_first(area) else {
            unreachable!();
        };
        let shot = WindowsCamera.shoot(&taking::Subject {
            of: taking::Of::Area(place),
            pointer: false,
            without: vec![hidden.number],
        });
        let shot = shot.unwrap().rgba;
        let is_color = |it: &&[u8; 4]| is_ours(&[it[2], it[1], it[0], it[3]]);
        let left = shot.as_chunks::<4>().0.iter().filter(is_color).count();
        assert_eq!(left, 0, "{does:?}: one sees the hidden app in a picture");
    }
}

/// Windows puts a copy of the window there, which belongs to Windows. It does that only if somebody wants something of the window.
#[test]
#[ignore = "needs a screen"]
fn a_hidden_app_that_hangs_is_in_no_picture() {
    let area = around(first_display().middle(), (640, 400));
    let other = Other::colored(around(area.middle(), (240, 160)), Does::Hangs);
    let hidden = window_of(&other);
    let (number, rules) = (
        hidden.number,
        Rules {
            hidden: vec![hidden.app.id],
            agent: None,
        },
    );
    let (end, has_ended) = channel::<()>();
    let (all, copies) = thread::scope(|scope| {
        let asks = scope.spawn(move || {
            let (window, mut copies) = (handle(number), 0);
            while has_ended.recv_timeout(Duration::from_millis(50))
                == Err(RecvTimeoutError::Timeout)
            {
                // SAFETY: a message without a meaning. It only waits at the window.
                let _ = unsafe { PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0)) };
                let all = system::windows().into_iter();
                copies += all.filter(|it| is_stand_in(&system::class(*it))).count();
            }
            let (is_visible, is_hung) = (system::is_visible(window), system::is_hung(window));
            println!("in the end: visible {is_visible}, hangs {is_hung}");
            copies
        });
        let all = painted(&on_first(area), &rules, A_WHILE * 7);
        drop(end);
        (all, asks.join().unwrap())
    });
    println!("a copy was there {copies} times");
    if copies == 0 {
        println!("NOT TRIED: Windows has made no copy of the window that hangs");
    }
    assert_eq!(show_it(&all), 0, "one sees the hidden app in a video");
}

/// The person goes to another virtual desktop. Windows shows the recorded window nowhere then, and nobody has written down whether it
/// still gives pictures of it. This says so.
#[test]
#[ignore = "needs a screen"]
fn a_hidden_window_that_is_recorded_alone_stays_covered_while_nobody_sees_it() {
    let area = around(first_display().middle(), (240, 160));
    let other = Other::colored(area, Does::GoesElsewhere);
    let window = window_of(&other);
    let (system, pieces) = (System::new(), Pieces::new(Clock::start()));
    let scale = system::scale(handle(window.number));
    system.between.begin(scale, area);
    let subject = Subject {
        of: taking::Of::Window(window.number),
        kind: Kind::Window,
        app: window.app.clone(),
        title: window.title,
        place: scale.place(area),
        width: area.width().unsigned_abs(),
        height: area.height().unsigned_abs(),
        rate: 30,
    };
    let rules = Rules {
        hidden: vec![window.app.id],
        agent: None,
    };
    let mut lookout = system.lookout(&subject).unwrap();
    let end = Instant::now() + PATIENCE;
    while !system::is_cloaked(handle(window.number)) {
        assert!(Instant::now() < end, "it did not go away");
        thread::sleep(Duration::from_millis(50));
    }
    // Begun anew, because that is what brings a fresh picture, see `Quick::refresh`.
    match system.screen(&subject, &pieces) {
        Ok(_screen) => {
            thread::sleep(A_WHILE);
            let all = std::iter::from_fn(|| pieces.next(Duration::ZERO));
            let seen = all
                .filter(|it| matches!(it, Piece::Screen(frame) if ours(&frame.picture.pixels) > 0));
            println!("{} pictures show it while nobody sees it", seen.count());
        }
        Err(why) => println!("Windows gives no picture of it: {why}"),
    }
    let end = Instant::now() + PATIENCE;
    let found = loop {
        match lookout.look(&rules) {
            Ok(found) => break found,
            Err(why) => assert!(Instant::now() < end, "{why}"),
        }
        thread::sleep(Duration::from_millis(50));
    };
    let place = subject.place;
    let is_covered = found.iter().flat_map(|it| &it.seen).any(|it| {
        let (right, bottom) = (place.x + place.width, place.y + place.height);
        let holds_end = it.x + it.width >= right && it.y + it.height >= bottom;
        it.x <= place.x && it.y <= place.y && holds_end
    });
    assert!(is_covered, "one could see it in the video: {found:?}");
}

/// Moves the window meanwhile, in jumps, and lets it stand still for a while, again and again.
fn while_it_moves<T>(window: HWND, work: impl FnOnce() -> T) -> T {
    const STILL: i32 = 22;
    let area = system::seen(window).unwrap();
    let number = window.0 as usize;
    let (end, has_ended) = channel::<()>();
    thread::scope(|scope| {
        scope.spawn(move || {
            system::count_in_pixels();
            let (mut turn, every) = (0, Duration::from_millis(100));
            while has_ended.recv_timeout(every) == Err(RecvTimeoutError::Timeout) {
                let at = (turn % (STILL + 8)).min(7);
                turn += 1;
                let (x, y) = (area.left + at % 4 * 40, area.top + at / 4 * 40);
                let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE;
                // SAFETY: only moves a window of the test.
                unsafe { SetWindowPos(HWND(number as *mut _), None, x, y, 0, 0, flags) }.unwrap();
            }
        });
        let result = work();
        drop(end);
        result
    })
}

/// A newer Windows also shows in the pictures of a window what lies over it, whichever app that belongs to. It does not move with the
/// window, so it is at another place in every picture.
#[test]
#[ignore = "needs a screen"]
fn a_hidden_dialog_is_in_no_picture_of_a_window_that_moves_below_it() {
    let (bench, folder) = (Bench::with("ticking"), Folder::new());
    let area = system::seen(bench.handle).unwrap();
    let other = Other::of_another_app(around(area.middle(), (160, 120)), &folder);
    let app = app_of(&other);
    let record =
        |rules: &Rules, length| while_it_moves(bench.handle, || video(What::Front, rules, length));
    let Some(all) = record(&Rules::default(), 4_000) else {
        return;
    };
    let seen = show_it(&all);
    println!("not hidden, it is in {seen} of {} pictures", all.len());
    if seen == 0 {
        println!("NOT TRIED: this Windows does not show what lies over a window");
        return;
    }
    let rules = Rules {
        hidden: vec![app.id],
        agent: None,
    };
    let all = record(&rules, 12_000).unwrap();
    assert_eq!(show_it(&all), 0, "one sees the hidden dialog in a video");
}

#[test]
#[ignore = "needs a screen"]
fn a_window_of_openctrl_is_in_no_picture_of_a_video_and_can_be_seen_again_afterwards() {
    let area = around(first_display().middle(), (640, 400));
    let own = Colored::here(around(area.middle(), (240, 160)));
    let on_screen = picture::copy(area, SRCCOPY).map_or(0, |it| ours(&it.bytes));
    println!("{on_screen} pixels of it are on the screen");
    let Some(all) = video(on_first(area), &Rules::default(), 3_000) else {
        return;
    };
    assert_eq!(show_it(&all), 0, "one sees openctrl in a video");
    let end = Instant::now() + PATIENCE;
    loop {
        let mut affinity = u32::MAX;
        // SAFETY: a valid place for the answer.
        unsafe { GetWindowDisplayAffinity(own.window, &mut affinity) }.unwrap();
        if affinity == WDA_NONE.0 {
            break;
        }
        assert!(
            Instant::now() < end,
            "it stays out of all pictures: {affinity}"
        );
        thread::sleep(Duration::from_millis(50));
    }
}
