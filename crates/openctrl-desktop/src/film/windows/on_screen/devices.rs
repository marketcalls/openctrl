//! What else is recorded beside the screen, and what ends a recording.

use super::colored::{Other, tone};
use super::*;
use crate::film::May;
use crate::film::windows::ending::Watch;
use crate::film::windows::{cameras, sound};
use crate::microphone::prepare;
use crate::video::Sound;
use crate::video::tests::strength;
use openctrl_core::film::{Button, Pointed, RATE};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

/// The sound of the computer for some seconds, as one.
fn heard(pieces: &Pieces) -> Vec<f32> {
    let end = Instant::now() + A_WHILE;
    let mut all: Vec<Sound> = Vec::new();
    while let Some(piece) = pieces.next(end.saturating_duration_since(Instant::now())) {
        match piece {
            Piece::Computer(sound) => all.push(sound),
            Piece::Note(_, words) | Piece::Lost(_, words) => println!("NOTE: {words}"),
            _ => {}
        }
    }
    let length =
        |it: &Sound| Duration::from_secs_f64(it.samples.len() as f64 / 2.0 / f64::from(RATE));
    let gaps = all.windows(2).map(|it| {
        let end = it[0].time + length(&it[0]);
        it[1].time.abs_diff(end)
    });
    println!(
        "{} pieces, at most {:?} from one to the next",
        all.len(),
        gaps.max()
    );
    all.into_iter().flat_map(|it| it.samples).collect()
}

fn has_speaker() -> bool {
    prepare();
    let speaker = sound::speaker();
    if let Err(why) = &speaker {
        println!("NOT TRIED: no loudspeaker, {}", why.message());
    }
    speaker.is_ok()
}

/// The other process was started by this one, and Windows counts it to this one. It must not get lost because of that.
#[test]
#[ignore = "plays a quiet tone"]
fn what_another_app_plays_is_recorded() {
    if !has_speaker() {
        return;
    }
    let pieces = Pieces::new(Clock::start());
    let _open = System::new()
        .computer(&pieces, Box::new(Rules::default))
        .unwrap();
    let Some(_other) = Other::with_a_tone() else {
        println!("NOT TRIED: the other process cannot play");
        return;
    };
    // It looks some times a second who plays.
    thread::sleep(Duration::from_secs(2));
    while pieces.next(Duration::ZERO).is_some() {}
    let samples = heard(&pieces);
    let (its, other) = (strength(&samples, 2, 440.0), strength(&samples, 2, 1_000.0));
    println!("440 hertz: {its}, 1000 hertz: {other}");
    assert!(its > 10.0 * other, "it is not in the video");
}

/// Only Windows 11 can leave it out, and the documentation says so to the person. So here it is only said what came.
#[test]
#[ignore = "plays a quiet tone"]
fn what_openctrl_plays_is_left_out_if_windows_can_do_that() {
    if !has_speaker() {
        return;
    }
    let Some(_tone) = tone(1_000.0) else {
        println!("NOT TRIED: the speaker takes nothing");
        return;
    };
    prepare();
    let can = sound::Stream::without(std::process::id());
    println!(
        "Windows can leave openctrl out: {:?}",
        can.as_ref().map(|it| it.rate()).ok()
    );
    let pieces = Pieces::new(Clock::start());
    let _open = System::new()
        .computer(&pieces, Box::new(Rules::default))
        .unwrap();
    let samples = heard(&pieces);
    let own = strength(&samples, 2, 1_000.0);
    println!("openctrl's own tone: {own}, of 0.05 that were played");
    assert!(can.is_err() || own < 0.005, "openctrl hears itself");
}

/// Only Windows 11 can leave it out. On Windows 10 the person is told, which stands in the output.
#[test]
#[ignore = "plays a quiet tone"]
fn what_a_hidden_app_plays_is_left_out_if_windows_can_do_that() {
    if !has_speaker() {
        return;
    }
    let Some(other) = Other::with_a_tone() else {
        println!("NOT TRIED: the other process cannot play");
        return;
    };
    prepare();
    let can = sound::Stream::without(std::process::id());
    let hidden = vec![system::Programs::default().running(other.id()).id];
    println!("{hidden:?} is hidden");
    let rules = move || Rules {
        hidden: hidden.clone(),
        agent: None,
    };
    let pieces = Pieces::new(Clock::start());
    let _open = System::new().computer(&pieces, Box::new(rules)).unwrap();
    let its = strength(&heard(&pieces), 2, 440.0);
    println!("its tone: {its}");
    assert!(can.is_err() || its < 0.005, "one hears the hidden app");
}

#[test]
#[ignore = "turns on the camera"]
fn the_camera_gives_pictures_with_the_right_times() {
    let (all, may) = (cameras(), crate::film::windows::may_use_the_camera());
    println!("{may:?} {all:?}");
    if all.is_empty() || matches!(may, May::No(_)) {
        println!("NOT TRIED: no camera, or the person does not allow it");
        return;
    }
    let pieces = Pieces::new(Clock::start());
    let begin = Instant::now();
    let eye = match System::new().camera(None, &pieces) {
        Ok(eye) => eye,
        Err(why) => {
            println!("NOT TRIED: {why}");
            return;
        }
    };
    println!("{} x {} after {:?}", eye.width, eye.height, begin.elapsed());
    let (mut times, mut late) = (Vec::new(), Duration::ZERO);
    while times.len() < 60 {
        match pieces.next(PATIENCE) {
            Some(Piece::Camera(picture)) => {
                assert_eq!((picture.width, picture.height), (eye.width, eye.height));
                late = late.max(pieces.clock().now().saturating_sub(picture.time));
                times.push(picture.time);
            }
            Some(Piece::Lost(_, why)) => panic!("{why}"),
            Some(_) => {}
            None => panic!("it stopped after {} pictures", times.len()),
        }
    }
    assert!(times.is_sorted(), "{times:?}");
    let length = times[times.len() - 1] - times[0];
    println!("60 pictures in {length:?}, and the oldest was from {late:?} ago");
}

/// What the pointer does, until this is so or nothing of it comes.
fn wait_for(pieces: &Pieces, mut is_it: impl FnMut((f32, f32), Pointed) -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while let Some(piece) = pieces.next(end.saturating_duration_since(Instant::now())) {
        if let Piece::Pointer { x, y, what, .. } = piece
            && is_it((x, y), what)
        {
            return true;
        }
    }
    false
}

#[test]
#[ignore = "moves the pointer"]
fn the_pointer_is_where_one_sees_it_on_every_display() {
    system::count_in_pixels();
    let (system, pieces) = (System::new(), Pieces::new(Clock::start()));
    system.subject(&What::Display(1)).unwrap();
    let _open = system.pointer(&pieces).unwrap();
    assert!(
        wait_for(&pieces, |_, _| true),
        "the first piece has to come at once"
    );
    let scale = system.between.scale();
    for area in system::monitors().iter().map(|it| it.area) {
        for (x, y) in [
            area.middle(),
            (area.left + 3, area.top + 5),
            (area.right - 4, area.bottom - 6),
        ] {
            // SAFETY: only moves the pointer.
            unsafe { SetCursorPos(x, y) }.unwrap();
            let mut now = Default::default();
            // SAFETY: a valid place for the answer.
            unsafe { GetCursorPos(&mut now) }.unwrap();
            let (wanted, mut is_away) = (scale.point((now.x, now.y)), false);
            println!("{x} {y}: Windows says {now:?}, that is {wanted:?}");
            let came = wait_for(&pieces, |place, what| {
                is_away |= what == Pointed::Away;
                place == wanted && matches!(what, Pointed::Moved(_))
            });
            if !came && is_away {
                println!("NOT TRIED: this computer shows no pointer");
                return;
            }
            assert!(came, "nothing came from {wanted:?}");
        }
    }
}

/// Windows leaves out a listener that was too slow to answer, and on a busy computer that happens. So it has some tries.
#[test]
#[ignore = "sends clicks, so only while nobody uses the computer"]
fn a_click_is_heard() {
    let mut bench = Bench::new();
    let (system, pieces) = (System::new(), Pieces::new(Clock::start()));
    system.subject(&What::Front).unwrap();
    let _open = system.pointer(&pieces).unwrap();
    assert!(
        wait_for(&pieces, |_, _| true),
        "the first piece has to come at once"
    );
    let was_heard = (0..5).any(|turn| {
        let clicked = bench.click_at_send();
        println!("{turn}: {clicked:?}");
        let pressed = Pointed::Pressed(Button::Left);
        wait_for(&pieces, |_, what| what == pressed)
            && wait_for(&pieces, |_, what| what == Pointed::Released(Button::Left))
    });
    assert!(was_heard, "no click was heard in five tries");
}

/// Press Windows and L while this runs, or close the lid. Without that it ends by itself.
#[test]
#[ignore = "somebody has to lock the computer"]
fn a_computer_that_is_locked_ends_the_recording() {
    let pieces = Pieces::new(Clock::start());
    let _watch = Watch::new(&pieces).unwrap();
    println!("lock the computer now");
    match pieces.next(Duration::from_secs(20)) {
        Some(Piece::Lost(_, words)) => println!("{words}"),
        Some(_) => panic!("something else came"),
        None => println!("NOT TRIED: nobody has locked the computer"),
    }
}

/// Everything that this computer has, except for the microphone. What is on the screen is in it, so it is thrown away at once.
#[test]
#[ignore = "records everything for some seconds and throws it away"]
fn everything_together_becomes_a_recording_that_can_be_opened() {
    let _bench = Bench::with("ticking");
    let folder = Folder::new();
    let with = With {
        camera: !cameras().is_empty(),
        computer: true,
        pointer: true,
        my_voice: false,
    };
    let record = Record {
        with,
        wait: Duration::ZERO,
        ..Record::of(What::Screen)
    };
    let (devices, among) = (Devices::default(), folder.file("recordings"));
    let (rules, signal) = (Rules::default(), Signal::default());
    let recorder =
        Recorder::start(Asker::Person, &record, &devices, &rules, &among, &signal).unwrap();
    if !records_for(&recorder, 5_000) {
        return;
    }
    recorder.stop();
    let state = recorder.state();
    println!("{:?} {:?}", state.with, state.notes);
    let (recording, end) = kept(recorder.wait());
    println!("{end:?} {:?}", recording.recorded);
    let all = pictures(&recording.screen());
    println!("{} pictures", all.len());
    assert!(!all.is_empty(), "the video is empty");
}
