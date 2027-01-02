//! The real screen and the real sound, with the window of the test app and nothing else that matters.
//!
//! Each takes some seconds, writes into a folder that is deleted at its end, and runs only when asked:
//!
//! `cargo test -p openctrl-desktop --lib film::mac::real -- --ignored --test-threads=1 --nocapture`
//!
//! The terminal from which they are started needs the permission to record the screen.

use super::System;
use crate::film::clock::Clock;
use crate::film::pieces::{Frame, Piece, Pieces};
use crate::film::source::Sources;
use crate::film::{Devices, Recorder, open};
use crate::mac::on_screen::program;
use crate::mac::system::{self, Listed};
use crate::video::Reader;
use crate::video::tests::Folder;
use openctrl_core::film::{Asker, End, Over, Phase, RATE, Record, Recording, What, With};
use openctrl_core::safety::Rules;
use openctrl_core::screen::Signal;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

mod changing;
mod cut;
mod heard;
mod killed;
mod stage;
mod whole;

/// Much longer than it should take.
const PATIENCE: Duration = Duration::from_secs(5);

struct App(Child);

impl App {
    fn new(with: &str) -> App {
        let mut app = Command::new(program());
        App(app.arg(with).stdout(Stdio::null()).spawn().unwrap())
    }

    fn window(&self) -> Listed {
        let since = Instant::now();
        loop {
            let mut all = system::windows().into_iter();
            if let Some(window) = all.find(|it| it.pid == self.0.id() && it.layer == 0) {
                return window;
            }
            assert!(since.elapsed() < PATIENCE, "the test app has no window");
            thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn frame(pieces: &Pieces) -> Frame {
    let since = Instant::now();
    loop {
        if let Some(Piece::Screen(frame)) = pieces.next(Duration::from_millis(50)) {
            return frame;
        }
        assert!(since.elapsed() < PATIENCE, "no picture came");
    }
}

/// What one sees of the window, in every eighth pixel.
fn part(frame: &Frame, window: &Listed) -> Vec<[u8; 4]> {
    let scale = frame.picture.width as f32 / frame.place.width;
    let pixel = |at: f32, from: f32, most: u32| (((at - from) * scale).max(0.0) as u32).min(most);
    let place = window.place;
    let (all, picture) = (frame.place, &frame.picture);
    let from = (
        pixel(place.x, all.x, picture.width),
        pixel(place.y, all.y, picture.height),
    );
    let to = (
        pixel(place.x + place.width, all.x, picture.width),
        pixel(place.y + place.height, all.y, picture.height),
    );
    let rows = (from.1..to.1).step_by(8);
    let all = rows.flat_map(|y| (from.0..to.0).step_by(8).map(move |x| (x, y)));
    all.map(|(x, y)| {
        let at = (y * picture.width + x) as usize * 4;
        [0, 1, 2, 3].map(|it| picture.pixels[at + it])
    })
    .collect()
}

/// How much of it is another color than before. A moving background makes it larger, and never small.
fn changed(before: &[[u8; 4]], now: &[[u8; 4]]) -> f32 {
    let other = before.iter().zip(now).filter(|(one, other)| {
        let apart = one
            .iter()
            .zip(*other)
            .map(|(one, other)| one.abs_diff(*other));
        apart.max() > Some(12)
    });
    other.count() as f32 / before.len().max(1) as f32
}

/// How long the system takes for a new filter stands nowhere in its documentation, so this prints it.
#[test]
#[ignore = "records the screen and opens a window"]
fn a_window_that_has_to_go_is_in_no_picture_any_more() {
    let app = App::new("--controls");
    let window = app.window();
    thread::sleep(Duration::from_secs(1)); // until it has unfolded
    let pieces = Pieces::new(Clock::start());
    let subject = System.subject(&What::Screen).unwrap();
    let mut screen = System.screen(&subject, &pieces).unwrap();
    let first = frame(&pieces);
    assert_eq!(
        (first.picture.width, first.picture.height),
        (subject.width, subject.height)
    );
    let before = part(&first, &window);
    assert!(!before.is_empty(), "the test app is on another display");
    let number = u64::from(window.number);
    let asked = pieces.clock().now();
    screen.leave_out(&[number]);
    let after = loop {
        let frame = frame(&pieces);
        if frame.picture.time > asked && frame.without.contains(&number) {
            break frame;
        }
        // One from before may still be on its way, but none that was taken after the wish and has the window in it.
        assert!(frame.picture.time <= asked, "{:?}", frame.picture.time);
        assert!(
            pieces.clock().now() < asked + PATIENCE,
            "the filter never came"
        );
    };
    let took = after.picture.time - asked;
    let changed = changed(&before, &part(&after, &window));
    println!("the new filter took {took:?}, and {changed:.2} of the place looks different");
    assert!(changed > 0.2, "the window is still there");
}

#[test]
#[ignore = "records the screen"]
fn a_screen_on_which_nothing_moves_gives_pictures_all_the_time() {
    let pieces = Pieces::new(Clock::start());
    let subject = System.subject(&What::Screen).unwrap();
    let _screen = System.screen(&subject, &pieces).unwrap();
    let (mut last, mut longest, mut count) = (frame(&pieces).picture.time, Duration::ZERO, 0);
    let (mut late, end) = (
        Duration::ZERO,
        pieces.clock().now() + Duration::from_secs(4),
    );
    while pieces.clock().now() < end {
        let time = frame(&pieces).picture.time;
        late = late.max(pieces.clock().now().saturating_sub(time));
        longest = longest.max(time.saturating_sub(last));
        (last, count) = (time, count + 1);
    }
    println!("{count} pictures, {longest:?} between two at most, {late:?} late at most");
    assert!((6..=130).contains(&count), "{count}");
    assert!(longest < Duration::from_secs(1), "{longest:?}");
}

#[test]
#[ignore = "plays a quiet tone, opens a window, and needs the permission to record the screen"]
fn the_sound_of_the_computer_arrives_without_a_gap() {
    let _app = App::new("--tone");
    thread::sleep(Duration::from_secs(2));
    let (loudest, apart) = listen(Rules::default());
    println!("at most {apart:?} between two pieces, and {loudest} loud");
    assert!(loudest > 0.05, "{loudest}");
    assert!(apart < Duration::from_millis(40), "{apart:?}");
}

#[test]
#[ignore = "plays a quiet tone, opens a window, and needs the permission to record the screen"]
fn the_sound_of_a_hidden_app_is_not_recorded() {
    let app = App::new("--tone");
    thread::sleep(Duration::from_secs(2));
    let hidden = vec![system::running(app.0.id()).id];
    let (loudest, _) = listen(Rules {
        hidden,
        agent: None,
    });
    println!("{loudest} loud");
    assert!(loudest < 0.001, "{loudest}");
}

/// For three seconds. How loud it was at most, and how far two pieces were apart.
fn listen(rules: Rules) -> (f32, Duration) {
    let pieces = Pieces::new(Clock::start());
    let rules = move || rules.clone();
    let computer = System.computer(&pieces, Box::new(rules)).unwrap();
    let (mut loudest, mut apart) = (0.0_f32, Duration::ZERO);
    let (mut next, end) = (None, pieces.clock().now() + Duration::from_secs(3));
    while pieces.clock().now() < end {
        let Some(Piece::Computer(sound)) = pieces.next(Duration::from_millis(50)) else {
            continue;
        };
        if let Some(next) = next {
            apart = apart.max(sound.time.abs_diff(next));
        }
        let seconds = sound.samples.len() as f64 / 2.0 / f64::from(RATE);
        next = Some(sound.time + Duration::from_secs_f64(seconds));
        loudest = sound
            .samples
            .iter()
            .fold(loudest, |most, it| most.max(it.abs()));
    }
    drop(computer);
    (loudest, apart)
}

/// Never my voice and never the camera.
fn with(computer: bool, pointer: bool) -> With {
    With {
        my_voice: false,
        computer,
        camera: false,
        pointer,
    }
}

/// Without a countdown, into the folder `recordings`.
fn records(what: What, with: With, rules: Rules, folder: &Folder) -> Recorder {
    records_into(what, with, rules, &folder.file("recordings"))
}

fn records_into(what: What, with: With, rules: Rules, among: &Path) -> Recorder {
    let record = Record {
        with,
        wait: Duration::ZERO,
        ..Record::of(what)
    };
    let (devices, signal) = (Devices::default(), Signal::default());
    Recorder::start(Asker::Person, &record, &devices, &rules, among, &signal).unwrap()
}

/// Waits until it records, and gives back what the [`stage`] showed when that began.
fn begins(recorder: &Recorder) -> u64 {
    let since = Instant::now();
    loop {
        let state = recorder.state();
        assert!(!matches!(state.phase, Phase::Over(_)), "{state:?}");
        if state.length.0 > 0 {
            return stage::now() - state.length.0;
        }
        assert!(since.elapsed() < 2 * PATIENCE, "{state:?}");
        thread::sleep(Duration::from_millis(5));
    }
}

fn kept(recorder: &Recorder, wanted: End) -> Recording {
    let over = recorder.wait();
    let Over::Kept(folder, end) = over else {
        panic!("{over:?}");
    };
    assert_eq!(end, wanted);
    open(&folder).unwrap()
}

/// Everything but the microphone and the camera, from the countdown to the files.
#[test]
#[ignore = "records the screen and the sound of the computer"]
fn a_recording_of_the_screen_can_be_opened() {
    let folder = Folder::new();
    let recorder = records(What::Screen, with(true, true), Rules::default(), &folder);
    let since = Instant::now();
    while recorder.state().length.0 < 3_000 {
        let state = recorder.state();
        assert!(!matches!(state.phase, Phase::Over(_)), "{state:?}");
        assert!(since.elapsed() < 2 * PATIENCE, "{state:?}");
        thread::sleep(Duration::from_millis(20));
    }
    let state = recorder.state();
    println!("{} pictures left out, {:?}", state.left_out, state.notes);
    recorder.stop();
    let recording = kept(&recorder, End::Stopped);
    println!("{:?}", recording.recorded);
    assert!((2_900..6_000).contains(&recording.recorded.length.0));
    let reader = Reader::open(&recording.screen()).unwrap();
    let first = reader.pictures_from(Duration::ZERO, None).unwrap().next();
    let first = first.unwrap().unwrap();
    assert_eq!(first.width, recording.recorded.width);
}
