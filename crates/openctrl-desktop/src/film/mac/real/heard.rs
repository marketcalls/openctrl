//! Whether one hears a sound when one sees what makes it. The test app beeps every five seconds and shows a white square as long as
//! the beep lasts.

use super::stage::{Seen, Stage, seen};
use super::{begins, kept, records, with};
use crate::film::Recorder;
use crate::video::tests::Folder;
use crate::video::{About, Reader};
use openctrl_core::film::{End, RATE, What};
use openctrl_core::safety::Rules;
use std::path::Path;
use std::thread;
use std::time::Duration;

/// A beep has a twentieth of the full loudness.
const LOUD: f32 = 0.02;
/// Much longer than a beep has silence within it, and much shorter than the time between two.
const SILENCE: Duration = Duration::from_millis(500);

/// When each beep in the only sound of this file begins.
pub fn beeps(file: &Path) -> Vec<Duration> {
    let reader = Reader::open(file).unwrap();
    let About { sounds, .. } = reader.about();
    let [channels] = sounds[..] else {
        panic!("{sounds:?}");
    };
    let (mut all, mut last) = (Vec::new(), None::<Duration>);
    for piece in reader.sound_from(0, Duration::ZERO).unwrap() {
        let piece = piece.unwrap();
        let samples = piece.samples.chunks(channels.into()).enumerate();
        for (index, _) in samples.filter(|(_, it)| it[0].abs() > LOUD) {
            let at = piece.time + Duration::from_secs_f64(index as f64 / f64::from(RATE));
            if last.is_none_or(|it| at > it + SILENCE) {
                all.push(at);
            }
            last = Some(at);
        }
    }
    all
}

/// When the square becomes white in each case.
pub fn flashes(seen: &[Seen]) -> Vec<Duration> {
    let pairs = seen.iter().zip(&seen[1..]);
    let begins = pairs.filter(|(before, now)| now.flashes && !before.flashes);
    begins.map(|(_, now)| now.at).collect()
}

/// Records for so long.
pub fn goes_on_until(recorder: &Recorder, length: u64) {
    while recorder.state().length.0 < length {
        assert!(recorder.state().is_running(), "{:?}", recorder.state());
        thread::sleep(Duration::from_millis(5));
    }
}

/// The picture and the sound come on different ways, and each has a clock of its own.
#[test]
#[ignore = "records a window of the test app for two minutes, with quiet beeps"]
fn sound_and_picture_stay_together_for_two_minutes() {
    let folder = Folder::new();
    let stage = Stage::open(&["--beeps"]);
    let what = What::Window(stage.window().number.into());
    let recorder = records(what, with(true, false), Rules::default(), &folder);
    begins(&recorder);
    goes_on_until(&recorder, 120_000);
    recorder.stop();
    let recording = kept(&recorder, End::Stopped);
    println!("{:?}", recorder.state().notes);
    let flashes = flashes(&seen(&recording.screen(), &[recording.recorded.scale]));
    let beeps = beeps(&recording.screen());
    println!("{} flashes and {} beeps", flashes.len(), beeps.len());
    assert!(beeps.len() >= 23);
    assert_eq!(flashes.len(), beeps.len());
    let pairs = flashes.iter().zip(&beeps);
    let later: Vec<i64> = pairs
        .map(|(seen, heard)| heard.as_millis() as i64 - seen.as_millis() as i64)
        .collect();
    println!("one hears it so many thousandths of a second after one sees it: {later:?}");
    assert!(later.iter().all(|it| it.abs() < 120), "{later:?}");
}
