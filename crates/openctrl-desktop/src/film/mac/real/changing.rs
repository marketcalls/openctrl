//! What happens to a window while it is recorded: a pause, another place, another size, other windows over it, and its end.

use super::stage::{PLACE, Seen, Stage, apart, longest, now, seen};
use super::{PATIENCE, begins, kept, records, with};
use crate::film::Recorder;
use crate::mac::system;
use crate::video::tests::Folder;
use openctrl_core::film::{End, What};
use openctrl_core::safety::Rules;
use openctrl_core::screen::Place;
use std::thread;
use std::time::{Duration, Instant};

const A_WHILE: Duration = Duration::from_millis(2_500);
/// The system needs this long until a window that changes is in its pictures as it is now.
const SETTLES: u64 = 500;

fn of(stage: &Stage) -> What {
    What::Window(stage.window().number.into())
}

/// The pictures that were drawn between two looks at the clock.
fn between(seen: &[Seen], from: u64, to: u64) -> Vec<Seen> {
    let is_in = |it: &&Seen| it.drawn.is_some_and(|it| (from..to).contains(&it));
    seen.iter().filter(is_in).copied().collect()
}

#[test]
#[ignore = "records a window of the test app"]
fn nothing_of_a_pause_is_in_the_video() {
    let (folder, stage) = (Folder::new(), Stage::open(&[]));
    let recorder = records(of(&stage), with(false, false), Rules::default(), &folder);
    begins(&recorder);
    thread::sleep(A_WHILE);
    let paused = now();
    recorder.pause();
    thread::sleep(A_WHILE);
    recorder.go_on();
    let went_on = now();
    thread::sleep(A_WHILE);
    recorder.stop();
    let recording = kept(&recorder, End::Stopped);
    let pauses = &recording.recorded.pauses;
    let seen = seen(&recording.screen(), &[recording.recorded.scale]);
    println!(
        "{pauses:?}, {:?}, {:?} at most",
        recording.recorded.length,
        longest(&seen)
    );
    assert_eq!(pauses.len(), 1);
    // The window is drawn a little before one sees it, and so is the first picture after the pause.
    let of_the_pause = between(&seen, paused + 20, went_on - 100);
    assert!(of_the_pause.is_empty(), "{of_the_pause:?}");
    assert!(longest(&seen) < Duration::from_millis(700));
    let (before, after) = (
        between(&seen, 0, paused + 20),
        between(&seen, went_on - 100, u64::MAX),
    );
    let (before, after) = (apart(&before), apart(&after));
    let jump = after[after.len() / 2] - before[before.len() / 2];
    println!("the clock jumps by {jump} ms");
    assert!(jump.abs_diff(pauses[0].length.0 as i64) < 60, "{jump}");
}

/// Waits for the next step, and says when it began and ended.
fn step(recorder: &Recorder, name: &str, change: impl FnOnce()) -> (String, u64, u64) {
    change();
    let from = now() + SETTLES;
    thread::sleep(A_WHILE);
    assert!(recorder.state().is_running(), "{:?}", recorder.state());
    (name.into(), from, now())
}

/// Waits until it is over, and says how long that took.
fn ends(recorder: &Recorder) -> Duration {
    let since = Instant::now();
    while recorder.state().is_running() {
        assert!(since.elapsed() < PATIENCE, "{:?}", recorder.state());
        thread::sleep(Duration::from_millis(20));
    }
    since.elapsed()
}

/// A window takes its pictures along, whatever lies over it. At the end it closes, and what was recorded stays.
#[test]
#[ignore = "records a window of the test app that moves, changes its size and closes"]
fn a_window_stays_in_its_video_wherever_it_is() {
    let folder = Folder::new();
    let mut stage = Stage::open(&[]);
    let recorder = records(of(&stage), with(false, false), Rules::default(), &folder);
    begins(&recorder);
    let at = |x, y, width, height| Place {
        x,
        y,
        width,
        height,
    };
    let (larger, smaller) = (
        at(60.0, 60.0, 1_230.0, 840.0),
        at(300.0, 200.0, 600.0, 420.0),
    );
    let mut steps = vec![step(&recorder, "moved", || {
        stage.goes_to(at(700.0, 300.0, PLACE.width, PLACE.height));
    })];
    let mut other = None;
    steps.push(step(&recorder, "behind another one", || {
        let window = Stage::other_app(&folder.file(""));
        window.window();
        other = Some(window);
    }));
    drop(other);
    steps.push(step(&recorder, "larger", || stage.goes_to(larger)));
    steps.push(step(&recorder, "smaller", || stage.goes_to(smaller)));
    steps.push(step(&recorder, "as before", || stage.goes_to(PLACE)));
    stage.does("close");
    println!("it ended {:?} after the window", ends(&recorder));
    let recording = kept(&recorder, End::Gone);
    let (notes, scale) = (recorder.state().notes, recording.recorded.scale);
    println!("{notes:?}, {} pictures left out", recorder.state().left_out);
    // A larger window is made to fit. Everything else keeps its size.
    let fits = (PLACE.width / larger.width).min(PLACE.height / larger.height);
    let seen = seen(&recording.screen(), &[scale, scale * fits]);
    let read = seen.iter().filter(|it| it.drawn.is_some()).count();
    println!("{} pictures, the clock can be read in {read}", seen.len());
    for (name, from, to) in steps {
        let all = between(&seen, from, to);
        println!("{name}: {} pictures", all.len());
        // Two of them a second come also if nothing changes, and here the clock changes all the time.
        assert!(all.len() > 20, "{name}");
        assert!(longest(&all) < Duration::from_millis(700), "{name}");
    }
    assert!(seen.iter().all(|it| it.other_app == 0.0));
    assert!(read + 10 > seen.len(), "only while its size changes");
}

/// Most apps only hide a window that the person closes, and then it has to end, too.
#[test]
#[ignore = "records a window of the test app that is hidden"]
fn a_window_that_its_app_only_hides_ends_the_recording() {
    let folder = Folder::new();
    let mut stage = Stage::open(&[]);
    let recorder = records(of(&stage), with(false, false), Rules::default(), &folder);
    begins(&recorder);
    thread::sleep(A_WHILE);
    stage.does("hide");
    let took = ends(&recorder);
    println!("it ended {took:?} after the window");
    let recording = kept(&recorder, End::Gone);
    assert!(recording.recorded.length.0 >= 2_000);
}

/// One in the Dock can come back, so it goes on, and whoever records hears that nothing new comes meanwhile.
#[test]
#[ignore = "records a window of the test app that goes into the Dock and comes back"]
fn a_window_in_the_dock_does_not_end_the_recording() {
    let folder = Folder::new();
    let mut stage = Stage::open(&[]);
    let recorder = records(of(&stage), with(false, false), Rules::default(), &folder);
    begins(&recorder);
    thread::sleep(A_WHILE);
    stage.does("put away");
    let since = Instant::now();
    while recorder.state().notes.is_empty() {
        assert!(since.elapsed() < 2 * PATIENCE, "{:?}", recorder.state());
        thread::sleep(Duration::from_millis(20));
    }
    println!("{:?} after {:?}", recorder.state().notes, since.elapsed());
    stage.does("bring back");
    let back = now();
    thread::sleep(A_WHILE);
    recorder.stop();
    let recording = kept(&recorder, End::Stopped);
    let seen = seen(&recording.screen(), &[recording.recorded.scale]);
    let after = between(&seen, back + SETTLES, u64::MAX);
    println!(
        "{} pictures, {} of them after it came back",
        seen.len(),
        after.len()
    );
    assert!(after.len() > 20);
}

/// Of an app that the person has hidden, a window opens over everything, moves, goes away and comes back. It is in no picture, and the
/// rest goes on.
#[test]
#[ignore = "covers the display and records it, with another window over it"]
fn a_hidden_app_is_in_no_picture_of_a_display() {
    let folder = Folder::new();
    let _stage = Stage::everywhere(&[]);
    // It has to run to have a name for the rules. During the recording it is started anew.
    let hidden = vec![system::running(Stage::other_app(&folder.file("")).pid()).id];
    println!("hidden: {}", hidden[0].rsplit('/').next().unwrap());
    let rules = Rules {
        hidden,
        agent: None,
    };
    let recorder = records(What::Display(1), with(false, false), rules, &folder);
    begins(&recorder);
    thread::sleep(A_WHILE);
    let opened = now();
    let mut other = Stage::other_app(&folder.file(""));
    other.window();
    thread::sleep(A_WHILE);
    for place in [(700.0, 200.0), (300.0, 420.0), (900.0, 500.0)] {
        other.goes_to(Place {
            x: place.0,
            y: place.1,
            width: 640.0,
            height: 420.0,
        });
        thread::sleep(Duration::from_millis(600));
    }
    other.does("put away");
    thread::sleep(A_WHILE);
    other.does("bring back");
    thread::sleep(A_WHILE);
    other.does("close");
    thread::sleep(A_WHILE);
    recorder.stop();
    let recording = kept(&recorder, End::Stopped);
    let seen = seen(&recording.screen(), &[recording.recorded.scale]);
    let worst = seen.iter().map(|it| it.other_app).fold(0.0, f32::max);
    let after = between(&seen, opened, u64::MAX);
    println!(
        "{} pictures, {} of them since it opened, {worst} of 100 pixels in its color at most, {:?} at most between two, {} left out, {:?}",
        seen.len(),
        after.len(),
        longest(&seen),
        recorder.state().left_out,
        recorder.state().notes
    );
    assert_eq!(worst, 0.0);
    assert!(after.len() > 100);
    assert!(longest(&seen) < Duration::from_secs(4));
}
