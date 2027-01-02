//! Hundreds of cuts in one video, read from a real file. Each of them opens the file again at another place, so here it is compared
//! with what has to be heard there, and measured.

use super::sample::{COMPUTER, Sample, VOICE};
use super::{Job, Saving};
use crate::keep::Where;
use crate::video::tests::{Folder, strength};
use crate::video::{Cuts, Feed, File, Reader, Reel};
use openctrl_core::film::{Changes, Format, Millis, Part, Recording, Size, frames};
use std::thread;
use std::time::{Duration, Instant};

/// For a computer that is very slow.
const LIMIT: Duration = Duration::from_secs(300);
/// In one thousandth of a second.
const MILLI: u64 = 48;
/// A cut gets quiet and loud again within four thousandths of a second each.
const QUIET: u64 = 4 * MILLI;

fn open(recording: &Recording) -> File {
    File {
        reader: Reader::open(&recording.screen()).unwrap(),
        at_most: None,
    }
}

/// Each track as one hears it, only the left side, and how long each piece of it took with its length.
fn heard(film: &File, cuts: &Cuts) -> (Vec<Vec<f32>>, Vec<(u64, Duration)>) {
    let mut feed = Feed::new(film, cuts.clone(), 0).unwrap();
    let mut all = vec![Vec::new(); film.reader.about().sounds.len()];
    let mut took = Vec::new();
    loop {
        let since = Instant::now();
        let block = feed.next(film).unwrap();
        if block.length == 0 {
            return (all, took);
        }
        took.push((block.length, since.elapsed()));
        for (all, mut track) in all.iter_mut().zip(block.tracks) {
            track.resize(block.length as usize * 2, 0.0);
            all.extend(track.as_chunks::<2>().0.iter().map(|it| it[0]));
        }
    }
}

/// The longest time in which one hears nothing, in samples. A cut itself is quiet for a few thousandths of a second.
fn longest_silence(sound: &[f32]) -> u64 {
    let pieces = sound.chunks(MILLI as usize);
    let (mut longest, mut now) = (0, 0);
    for piece in pieces {
        let power = piece.iter().map(|it| it * it).sum::<f32>() / piece.len() as f32;
        now = if power.sqrt() < 0.1 { now + MILLI } else { 0 };
        longest = longest.max(now);
    }
    longest
}

fn changes_with(recording: &Recording, parts: impl Iterator<Item = (u64, u64)>) -> Changes {
    let mut changes = Changes::first(&recording.recorded);
    for (from, to) in parts {
        changes.cut_out(Part::between(Millis(from), Millis(to)));
    }
    changes
}

fn save(recording: &Recording, changes: &Changes, folder: &Folder) -> Reader {
    let job = Job {
        recording: recording.clone(),
        changes: changes.clone(),
        format: Format::Mp4,
        size: Size::Usual,
        name: "Many cuts".into(),
        place: Where::Path(folder.file("")),
        replaces: true,
    };
    let saving = Saving::start(job).unwrap();
    let since = Instant::now();
    let saved = loop {
        if let Some(result) = saving.result() {
            break result.unwrap();
        }
        assert!(since.elapsed() < LIMIT, "{}", saving.progress());
        thread::sleep(Duration::from_millis(2));
    };
    Reader::open(&saved.file).unwrap()
}

/// The left side of everything in a saved file.
fn sound_of(reader: &Reader) -> Vec<f32> {
    let pieces = reader.sound_from(0, Duration::ZERO).unwrap();
    let pieces = pieces.flat_map(|it| it.unwrap().samples);
    pieces.step_by(2).collect()
}

/// What is heard is compared with the recording read in one go, sample by sample. So it does not matter what an encoder does to a
/// sound, and only the cuts are judged.
#[test]
fn at_each_cut_one_hears_exactly_what_has_to_be_there() {
    let folder = Folder::new();
    let sample = Sample {
        seconds: 12,
        ..Sample::default()
    };
    let Some(recording) = sample.record(&folder) else {
        return;
    };
    let film = open(&recording);
    let length = Duration::from(recording.recorded.length);
    let (whole, _) = heard(&film, &Cuts::new(length, &[]));
    for (track, hertz) in whole.iter().zip([VOICE, COMPUTER]) {
        assert!(strength(track, 1, hertz) > 0.4);
    }

    // Nothing fits to the pieces in which sound is kept, and some of what is left is shorter than one of those.
    let parts = (0..50).map(|index| (index * 233 + 91, index * 233 + 131 + index * 3));
    let changes = changes_with(&recording, parts);
    let cuts = changes.cuts(&recording.recorded);
    assert_eq!(cuts.parts().len(), 51);
    let (all, _) = heard(&film, &cuts);
    let end = frames(length);
    let mut worst = (0.0, 0, 0);
    for (track, (sound, whole)) in all.iter().zip(&whole).enumerate() {
        assert_eq!(sound.len() as u64, cuts.frames());
        let mut sound = sound.iter();
        for (index, part) in cuts.parts().iter().enumerate() {
            for place in part.from..part.to {
                // Nothing was cut off at the beginning, and at the end the whole one gets quiet by itself.
                let after = if part.from == 0 {
                    QUIET
                } else {
                    place - part.from
                };
                let before = if part.to == end {
                    QUIET
                } else {
                    part.to - place - 1
                };
                let loud = after.min(before).min(QUIET) as f32 / QUIET as f32;
                let apart = (sound.next().unwrap() - whole[place as usize] * loud).abs();
                if apart > worst.0 {
                    worst = (apart, track, index);
                }
            }
        }
    }
    println!(
        "{} apart at most, in track {}, part {}",
        worst.0, worst.1, worst.2
    );
    // Both are half as loud as they can be. One sample too early or too late would be 0.07, which nobody hears.
    assert!(worst.0 < 0.08, "{worst:?}");

    let saved = sound_of(&save(&recording, &changes, &folder));
    let silence = longest_silence(&saved) / MILLI;
    println!("the saved file is quiet for {silence} ms at most");
    assert!(silence <= 12, "{silence} ms");
}

/// How much sound is still ready in the worst moment if the loudspeaker takes it at this speed, in thousandths of a second. The player
/// has 300 of them ready, and below zero one hears a gap.
fn least_left(took: &[(u64, Duration)], speed: f64) -> f64 {
    const READY: f64 = 300.0;
    let (mut left, mut least) = (READY, READY);
    for (length, took) in took {
        left -= took.as_secs_f64() * 1_000.0;
        least = least.min(left);
        left = READY.min(left + *length as f64 / MILLI as f64 / speed);
    }
    least
}

fn in_order(mut all: Vec<Duration>) -> String {
    all.sort();
    let at = |part: usize| all[(all.len() - 1) * part / 100];
    format!("{:.1?} usually, {:.1?} at most", at(50), at(100))
}

#[test]
#[ignore = "measures an hour, and proves nothing"]
fn an_hour_with_hundreds_of_cuts() {
    let folder = Folder::new();
    let sample = Sample {
        seconds: 3_600,
        each: 30,
        ..Sample::default()
    };
    let since = Instant::now();
    let Some(recording) = sample.record(&folder) else {
        return;
    };
    println!("recorded in {:.1?}", since.elapsed());
    for count in [0, 100, 200, 300] {
        let apart = 3_600_000 / count.max(1);
        let parts = (0..count).map(|index| (index * apart + 1_003, index * apart + 2_507));
        let changes = changes_with(&recording, parts);
        let cuts = changes.cuts(&recording.recorded);

        let film = open(&recording);
        let since = Instant::now();
        let (all, took) = heard(&film, &cuts);
        println!("\n{count} cuts: all sound in {:.1?}", since.elapsed());
        let silence = all.iter().map(|it| longest_silence(it) / MILLI).max();
        println!("  quiet for {} ms at most", silence.unwrap_or(0));
        // The piece that ends a part opens the next one.
        let (mut place, mut borders) = (0, cuts.parts().iter().map(|it| it.length()));
        let mut end = borders.next().unwrap_or(0);
        let mut opening = Vec::new();
        for (length, took) in &took {
            place += length;
            if place >= end {
                opening.push(*took);
                end += borders.next().unwrap_or(u64::MAX / 2);
            }
        }
        println!("  a cut in the sound takes {}", in_order(opening));
        for speed in [1.0, 2.0, 4.0] {
            let left = least_left(&took, speed);
            println!("  at speed {speed}, {left:.0} of 300 ms were ready at least");
        }

        let mut reel = Reel::new(cuts.clone(), 0);
        let mut took = Vec::new();
        loop {
            let since = Instant::now();
            if reel.next(&film).unwrap().is_none() {
                break;
            }
            took.push(since.elapsed());
        }
        println!("  a picture takes {}", in_order(took));

        let since = Instant::now();
        let saved = save(&recording, &changes, &folder);
        println!("  saved in {:.1?}", since.elapsed());
        let sound = sound_of(&saved);
        println!("  quiet for {} ms at most", longest_silence(&sound) / MILLI);
        let missing = frames(cuts.length()).abs_diff(sound.len() as u64) / MILLI;
        println!("  its sound is {missing} ms longer or shorter than it should be");
    }
}
