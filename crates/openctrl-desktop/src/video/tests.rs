//! Videos that are really written and read again. No window, no sound, and nothing of the person's computer is in them.
//!
//! Every picture shows its own number in black and white fields, so that a wrong one is noticed. Some editions of Windows have no
//! part for videos. There the tests say so and check only that openctrl says it, too. Where the checks run there has to be one, see
//! [`not_tried`].

pub(crate) use super::tone::tone;
use super::writer::tests::has_to_write;
use super::*;
use std::f64::consts::TAU;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::{env, fs, process, thread};

const RATE_OF_PICTURES: u32 = 30;
const ONE: Duration = Duration::from_nanos(33_333_333);
const FIELD: u32 = 32;
pub(super) const SIZE: (u32, u32) = (320, 240);

/// A folder that vanishes again.
pub(crate) struct Folder(PathBuf);

impl Folder {
    pub(crate) fn new() -> Folder {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("openctrl video {} {count}", process::id());
        let folder = env::temp_dir().join(name);
        fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }

    pub(crate) fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Says that this computer has no part for videos. Where the checks run that is an error, or all of them would be green without a
/// single video.
pub(crate) fn not_tried() {
    let why = Trouble::Missing;
    let is_needed = env::var_os("OPENCTRL_TESTS_NEED_VIDEO").is_some();
    assert!(!is_needed, "no video was tried: {why}");
    println!("NOT TRIED: {why}");
}

/// Nothing if this computer has no part for videos, which is said.
pub(crate) fn writer(file: &Path, format: &Format) -> Option<Writer> {
    match Writer::new(file, format) {
        Ok(writer) => Some(writer),
        Err(Trouble::Missing) => {
            not_tried();
            None
        }
        Err(trouble) => panic!("{trouble}"),
    }
}

pub(crate) fn format((width, height): (u32, u32), sounds: &[u16], pace: Pace) -> Format {
    Format {
        width,
        height,
        rate: RATE_OF_PICTURES,
        sounds: sounds.to_vec(),
        pace,
    }
}

pub(crate) fn time_of(index: u32) -> Duration {
    Duration::from_secs(1) * index / RATE_OF_PICTURES
}

/// Gray, with ten fields that say the number in zeros and ones.
pub(crate) fn numbered(index: u32, (width, height): (u32, u32)) -> Picture {
    let mut pixels = vec![128; (width * height * 4) as usize];
    for bit in 0..10 {
        let color = if index >> bit & 1 == 1 { 255 } else { 0 };
        let (left, top) = (bit % 5 * FIELD, bit / 5 * FIELD);
        for y in top..(top + FIELD).min(height) {
            let start = (y * width + left) as usize * 4;
            pixels[start..start + FIELD as usize * 4].fill(color);
        }
    }
    Picture {
        time: time_of(index),
        width,
        height,
        pixels,
    }
}

fn gray(picture: &Picture, x: u32, y: u32) -> u8 {
    picture.pixels[(y * picture.width + x) as usize * 4 + 1]
}

/// The number that is seen in a picture, also if it is smaller than it was.
pub(crate) fn number(picture: &Picture, (width, _): (u32, u32)) -> u32 {
    let smaller = f64::from(picture.width) / f64::from(width);
    let place = |at: u32| (f64::from(at * FIELD + FIELD / 2) * smaller) as u32;
    let bit = |bit: u32| u32::from(gray(picture, place(bit % 5), place(bit / 5)) > 128) << bit;
    (0..10).map(bit).sum()
}

/// How much of this tone is in the sound, from 0 to about 0.5.
pub(crate) fn strength(samples: &[f32], channels: u16, hertz: f64) -> f64 {
    let one: Vec<f32> = samples.iter().step_by(channels.into()).copied().collect();
    let part = |wave: fn(f64) -> f64| {
        let at = |index: usize| wave(index as f64 * hertz / f64::from(RATE) * TAU);
        let sum: f64 = one
            .iter()
            .enumerate()
            .map(|(index, it)| f64::from(*it) * at(index))
            .sum();
        sum * 2.0 / one.len().max(1) as f64
    };
    part(f64::sin).hypot(part(f64::cos))
}

/// Everything from here on, at its own place. What lies before is cut off.
fn sound(reader: &Reader, track: usize, from: Duration) -> Vec<f32> {
    let channels = usize::from(reader.about().sounds[track]);
    let first = (from.as_secs_f64() * f64::from(RATE)).round() as i64;
    let mut all: Vec<f32> = Vec::new();
    for piece in reader.sound_from(track, from).unwrap() {
        let piece = piece.unwrap();
        let place = (piece.time.as_secs_f64() * f64::from(RATE)).round() as i64 - first;
        let skipped = usize::try_from(-place).unwrap_or_default() * channels;
        let place = usize::try_from(place).unwrap_or_default() * channels;
        assert!(
            place.abs_diff(all.len()) <= 4 * channels,
            "a gap of {}",
            place.abs_diff(all.len())
        );
        all.extend(piece.samples.iter().skip(skipped));
    }
    all
}

/// `seconds` of numbers, with a tone of 440 Hz on one channel and one of 1,000 Hz on two. Says how many pictures were left out, or
/// nothing if there is no part for videos.
pub(super) fn write(file: &Path, pace: Pace, seconds: u32) -> Option<u32> {
    let writer = writer(file, &format(SIZE, &[1, 2], pace))?;
    for index in 0..seconds * RATE_OF_PICTURES {
        let time = time_of(index);
        let length = time_of(index + 1) - time;
        writer.picture(numbered(index, SIZE)).unwrap();
        writer.sound(0, &tone(440.0, 1, time, length)).unwrap();
        writer.sound(1, &tone(1_000.0, 2, time, length)).unwrap();
        if pace == Pace::Live {
            thread::sleep(Duration::from_millis(5)); // six times as fast as it happens
        }
    }
    let left_out = writer.left_out() as u32;
    writer.finish(Duration::ZERO).unwrap();
    Some(left_out)
}

#[test]
fn a_video_comes_back_as_it_was_written() {
    let folder = Folder::new();
    for (pace, name) in [
        (Pace::Patient, "saved.mp4"),
        // A person can say any name.
        (Pace::Live, "My 1st video, größer #2 100%.mp4"),
    ] {
        let file = folder.file(name);
        let Some(left_out) = write(&file, pace, 4) else {
            return;
        };
        // A busy computer may leave some out of a recording, but never of a video that is saved.
        assert!(left_out == 0 || pace == Pace::Live);
        let reader = Reader::open(&file).unwrap();
        let about = reader.about().clone();
        println!(
            "{pace:?}: {about:?}, {} bytes",
            fs::metadata(&file).unwrap().len()
        );
        assert_eq!((about.width, about.height), SIZE);
        assert!(
            about.length.abs_diff(Duration::from_secs(4)) <= ONE,
            "{about:?}"
        );
        assert!((about.rate - 30.0).abs() < 1.0 || left_out > 0, "{about:?}");
        assert_eq!(about.sounds, [1, 2]);
        let pictures = reader.pictures_from(Duration::ZERO, None).unwrap();
        let pictures: Vec<_> = pictures.map(Result::unwrap).collect();
        for picture in &pictures {
            let right = time_of(number(picture, SIZE));
            assert!(picture.time.abs_diff(right) < ONE / 2, "{picture:?}");
        }
        assert!(pictures.is_sorted_by(|one, next| one.time < next.time));
        assert_eq!(pictures.len() as u32 + left_out, 120);
        for (track, hertz, other) in [(0, 440.0, 1_000.0), (1, 1_000.0, 440.0)] {
            let channels = about.sounds[track];
            let sound = sound(&reader, track, Duration::ZERO);
            let seconds = sound.len() as f64 / f64::from(channels) / f64::from(RATE);
            assert!((seconds - 4.0).abs() < 0.05, "{seconds} s");
            let middle = &sound[sound.len() / 4..sound.len() / 4 * 3];
            assert!(strength(middle, channels, hertz) > 0.4);
            assert!(strength(middle, channels, other) < 0.02);
        }
    }
}

#[test]
fn every_moment_has_its_picture() {
    let folder = Folder::new();
    let file = folder.file("moments.mp4");
    if write(&file, Pace::Patient, 4).is_none() {
        return;
    }
    let reader = Reader::open(&file).unwrap();
    for index in [0, 1, 29, 61, 75, 118, 119] {
        for part in [0, 1, 2] {
            let time = time_of(index) + ONE * part / 3 + Duration::from_micros(50);
            let picture = reader.picture_at(time).unwrap();
            assert_eq!(number(&picture, SIZE), index, "{time:?}");
        }
        let mut pictures = reader
            .pictures_from(time_of(index) + ONE / 2, Some((160, 500)))
            .unwrap();
        let first = pictures.next().unwrap().unwrap();
        assert_eq!((first.width, first.height), (160, 120));
        assert_eq!(number(&first, SIZE), index);
        let second = pictures.next().map(|it| number(&it.unwrap(), SIZE));
        assert_eq!(second, (index < 119).then_some(index + 1));
    }
    for late in [
        Duration::from_secs(4),
        Duration::from_secs(5_000),
        Duration::MAX,
    ] {
        assert_eq!(number(&reader.picture_at(late).unwrap(), SIZE), 119);
    }
    for seconds in 0..=4 {
        let near = Duration::from_secs(seconds);
        let small = reader.small_picture(near, 100, 60).unwrap();
        assert_eq!((small.width, small.height), (80, 60));
        let seen = time_of(number(&small, SIZE));
        assert!(
            seen.abs_diff(near) <= Duration::from_millis(2_100),
            "{seen:?} for {near:?}"
        );
        assert!(seen.abs_diff(small.time) < ONE, "{seen:?} {small:?}");
    }
}

/// A flash and a tone at the same moment, with silence before them that nobody sent.
#[test]
fn sound_and_picture_stay_together() {
    let folder = Folder::new();
    for (pace, name) in [(Pace::Live, "live.mp4"), (Pace::Patient, "saved.mp4")] {
        let file = folder.file(name);
        // Small, so that a slow computer leaves out none.
        let (width, height) = (64, 64);
        let Some(writer) = writer(&file, &format((width, height), &[2], pace)) else {
            return;
        };
        let flash = |index: u32| index % 60 >= 45;
        for index in 0..180 {
            let color = if flash(index) { 255 } else { 0 };
            let picture = Picture {
                time: time_of(index),
                width,
                height,
                pixels: vec![color; (width * height * 4) as usize],
            };
            writer.picture(picture).unwrap();
            if flash(index) {
                let (from, to) = (time_of(index), time_of(index + 1));
                writer.sound(0, &tone(1_000.0, 2, from, to - from)).unwrap();
            }
            thread::sleep(Duration::from_millis(10));
        }
        // If it was too slow nevertheless, a flash can only be seen later.
        let late = writer.left_out() as f64 / 30.0;
        writer.finish(Duration::ZERO).unwrap();
        let reader = Reader::open(&file).unwrap();
        let pictures: Vec<_> = reader
            .pictures_from(Duration::ZERO, None)
            .unwrap()
            .collect();
        let pictures: Vec<Picture> = pictures.into_iter().map(Result::unwrap).collect();
        let sound = sound(&reader, 0, Duration::ZERO);
        for from in [45, 105, 165] {
            let seen = pictures
                .iter()
                .find(|it| it.time + ONE >= time_of(from) && gray(it, 9, 9) > 200);
            let seen = seen.unwrap().time.as_secs_f64();
            // The encoder lets a faint sound begin a little early.
            let start = (time_of(from).as_secs_f64() - 0.5) * f64::from(RATE);
            let loud = sound
                .iter()
                .skip(start as usize * 2)
                .position(|it| it.abs() > 0.2);
            let heard = (start + loud.unwrap() as f64 / 2.0) / f64::from(RATE);
            println!("{pace:?}: seen at {seen:.3}, heard at {heard:.3}, {late:.3} s left out");
            let wanted = time_of(from).as_secs_f64();
            assert!((heard - wanted).abs() < 0.03, "heard at {heard}");
            assert!(seen > wanted - 0.02 && seen < wanted + 0.02 + late);
        }
    }
}

#[test]
fn sound_can_begin_anywhere() {
    let folder = Folder::new();
    let file = folder.file("anywhere.mp4");
    let Some(writer) = writer(&file, &format(SIZE, &[1], Pace::Patient)) else {
        return;
    };
    // Every second has a tone of its own.
    for index in 0..120 {
        writer.picture(numbered(index, SIZE)).unwrap();
        let hertz = f64::from(500 * (index / 30 + 1));
        let (from, to) = (time_of(index), time_of(index + 1));
        writer.sound(0, &tone(hertz, 1, from, to - from)).unwrap();
    }
    writer.finish(Duration::ZERO).unwrap();
    let reader = Reader::open(&file).unwrap();
    for second in 0..4_u32 {
        let from = Duration::from_millis(u64::from(second) * 1_000 + 100);
        let sound = sound(&reader, 0, from);
        let left = sound.len() as f64 / f64::from(RATE);
        assert!((left - (4.0 - from.as_secs_f64())).abs() < 0.03, "{left}");
        let hertz = f64::from(500 * (second + 1));
        assert!(strength(&sound[..38_400], 1, hertz) > 0.4, "from {from:?}");
    }
    assert!(
        reader.sound_from(1, Duration::ZERO).is_err(),
        "no such track"
    );
    let after = reader
        .sound_from(0, Duration::from_secs(9))
        .map(Iterator::count);
    assert!(matches!(after, Ok(0) | Err(_)), "{after:?}");
}

/// An area of 201 x 133 points on displays with 1, 1.25, 1.5 and 2 pixels a point, and the smallest one.
#[test]
fn every_size_of_an_area_can_be_recorded() {
    let folder = Folder::new();
    for (width, height) in [
        (201, 133),
        (251, 166),
        (302, 200),
        (402, 266),
        (1, 1),
        (64, 64),
    ] {
        let file = folder.file(&format!("{width}.mp4"));
        let Some(writer) = writer(&file, &format((width, height), &[], Pace::Live)) else {
            return;
        };
        let mut picture = numbered(0, (width.max(160), height.max(64)));
        (picture.width, picture.height) = (width, height);
        picture.pixels = vec![200; (width * height * 4) as usize];
        writer.picture(picture).unwrap();
        writer.finish(Duration::from_secs(1)).unwrap();
        let reader = Reader::open(&file).unwrap();
        let about = reader.about();
        assert_eq!((about.width, about.height), fitting(width, height));
        let seen = reader.picture_at(Duration::from_millis(500)).unwrap();
        // The last column and the last row belong to the area, too.
        let corner = gray(&seen, width - 1, height - 1);
        assert!(corner.abs_diff(200) < 12, "{width}x{height}: {corner}");
    }
}

#[test]
fn the_largest_video_can_be_written() {
    let folder = Folder::new();
    let file = folder.file("large.mp4");
    let size = fitting(5_120, 2_880);
    let Some(writer) = writer(&file, &format(size, &[], Pace::Patient)) else {
        return;
    };
    for index in 0..3 {
        writer.picture(numbered(index, size)).unwrap();
    }
    writer.finish(Duration::ZERO).unwrap();
    let reader = Reader::open(&file).unwrap();
    let last = reader.picture_at(Duration::MAX).unwrap();
    assert_eq!(((last.width, last.height), number(&last, size)), (size, 2));
}

#[test]
fn colors_stay_what_they_are() {
    let folder = Folder::new();
    let file = folder.file("colors.mp4");
    let Some(writer) = writer(&file, &format(SIZE, &[], Pace::Patient)) else {
        return;
    };
    // Blue, green, red: those of the marks, and the ends of the scale
    let colors: [[u8; 3]; 8] = [
        [0x2c, 0x36, 0xe0],
        [0x0a, 0xa3, 0xf0],
        [0x5a, 0x8a, 0x17],
        [0xd9, 0x63, 0x25],
        [0x26, 0x11, 0x1f],
        [0xff, 0xff, 0xff],
        [0x00, 0x00, 0x00],
        [0x80, 0x80, 0x80],
    ];
    let mut picture = numbered(0, SIZE);
    for (index, pixel) in picture.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        pixel[..3].copy_from_slice(&colors[index % SIZE.0 as usize / 40]);
    }
    writer.picture(picture).unwrap();
    writer.finish(Duration::from_secs(1)).unwrap();
    let reader = Reader::open(&file).unwrap();
    let exact = reader.picture_at(Duration::ZERO).unwrap();
    let small = reader.small_picture(Duration::ZERO, 320, 240).unwrap();
    for (index, color) in colors.iter().enumerate() {
        let place = (100 * SIZE.0 as usize + index * 40 + 20) * 4;
        for (picture, limit) in [(&exact, 8), (&small, 12)] {
            let seen = &picture.pixels[place..place + 3];
            let off = color.iter().zip(seen).map(|(a, b)| a.abs_diff(*b)).max();
            assert!(off < Some(limit), "{color:?} became {seen:?}");
        }
    }
}

/// Only the person knows how long a screen stood on which nothing happened.
#[test]
fn a_still_screen_is_as_long_as_the_recording() {
    let folder = Folder::new();
    let file = folder.file("still.mp4");
    let Some(writer) = writer(&file, &format(SIZE, &[], Pace::Live)) else {
        return;
    };
    writer.picture(numbered(7, SIZE)).unwrap();
    writer.finish(Duration::from_secs(20)).unwrap();
    let reader = Reader::open(&file).unwrap();
    let length = reader.about().length;
    assert!(
        length.abs_diff(Duration::from_secs(20)) <= ONE,
        "{length:?}"
    );
    let last = reader.picture_at(Duration::from_secs(19)).unwrap();
    assert_eq!(number(&last, SIZE), 7);
}

/// Pictures come much faster than any computer writes them.
#[test]
fn a_slow_computer_loses_pictures_but_no_sound() {
    let folder = Folder::new();
    let file = folder.file("slow.mp4");
    let size = (1_920, 1_080);
    let Some(writer) = writer(&file, &format(size, &[2], Pace::Live)) else {
        return;
    };
    let picture = numbered(0, size);
    for index in 0..300 {
        let (from, to) = (time_of(index), time_of(index + 1));
        let time = from;
        writer
            .picture(Picture {
                time,
                ..picture.clone()
            })
            .unwrap();
        writer.sound(0, &tone(440.0, 2, from, to - from)).unwrap();
    }
    let left_out = writer.left_out();
    writer.finish(Duration::ZERO).unwrap();
    let reader = Reader::open(&file).unwrap();
    let pictures = reader
        .pictures_from(Duration::ZERO, Some((64, 64)))
        .unwrap();
    let count = pictures.filter(Result::is_ok).count() as u64;
    println!("{left_out} of 300 pictures were left out");
    // The system may keep one more for the end.
    assert!((300..=301).contains(&(count + left_out)), "{count}");
    let sound = sound(&reader, 0, Duration::ZERO);
    let seconds = sound.len() as f64 / 2.0 / f64::from(RATE);
    assert!((seconds - 10.0).abs() < 0.05, "{seconds} s");
    for piece in sound.chunks(9_600).skip(1).take(97) {
        assert!(strength(piece, 2, 440.0) > 0.4, "a hole in the sound");
    }
}

#[test]
fn what_is_no_video_is_refused() {
    let folder = Folder::new();
    let text = folder.file("text.mp4");
    fs::write(&text, "This is no video. ".repeat(1_000)).unwrap();
    let empty = folder.file("empty.mp4");
    fs::write(&empty, "").unwrap();
    for file in [
        text.clone(),
        empty,
        folder.file("nothing.mp4"),
        folder.0.clone(),
    ] {
        let trouble = Reader::open(&file).err();
        assert!(
            matches!(trouble, Some(Trouble::Unreadable | Trouble::Missing)),
            "{trouble:?}"
        );
    }
    let usual = format(SIZE, &[], Pace::Live);
    assert_eq!(Writer::new(&text, &usual).err(), Some(Trouble::Exists));
    let nowhere = folder.file("no folder/a.mp4");
    assert!(Writer::new(&nowhere, &usual).is_err());
    let many = format(SIZE, &[1, 1, 1], Pace::Live);
    assert!(Writer::new(&folder.file("a.mp4"), &many).is_err());
}

#[test]
fn a_recording_without_a_picture_leaves_no_file() {
    let folder = Folder::new();
    let file = folder.file("nothing.mp4");
    let Some(writer) = writer(&file, &format(SIZE, &[1], Pace::Live)) else {
        return;
    };
    writer
        .sound(0, &tone(440.0, 1, Duration::ZERO, ONE))
        .unwrap();
    assert_eq!(writer.finish(Duration::from_secs(1)), Err(Trouble::Empty));
    assert!(!file.exists());
}

/// In the middle of a long one, of which most waits for the encoder.
#[test]
fn a_video_that_nobody_wants_any_more_is_gone_at_once() {
    let folder = Folder::new();
    let file = folder.file("unwanted.mp4");
    for count in [0, 1, 40] {
        let Some(writer) = writer(&file, &format((1_920, 1_080), &[2], Pace::Patient)) else {
            return;
        };
        for index in 0..count {
            let (from, to) = (time_of(index), time_of(index + 1));
            writer.sound(0, &tone(440.0, 2, from, to - from)).unwrap();
            writer.picture(numbered(index, (1_920, 1_080))).unwrap();
        }
        writer.throw_away();
        assert!(!file.exists(), "after {count} pictures");
    }
}

const KILLED: &str = "OPENCTRL_TEST_VIDEO";

/// Only for the next test, which starts it in a process of its own.
#[test]
#[ignore = "another test starts it and ends it in the middle"]
fn writes_until_it_is_killed() {
    let Some(file) = env::var_os(KILLED) else {
        return;
    };
    let Some(writer) = writer(Path::new(&file), &format(SIZE, &[1, 2], Pace::Live)) else {
        return;
    };
    for index in 0..20 * RATE_OF_PICTURES {
        let (from, to) = (time_of(index), time_of(index + 1));
        writer.picture(numbered(index, SIZE)).unwrap();
        writer.sound(0, &tone(440.0, 1, from, to - from)).unwrap();
        writer.sound(1, &tone(440.0, 2, from, to - from)).unwrap();
        thread::sleep(Duration::from_millis(4));
    }
    // This came much faster than in a recording, so on a busy computer much of it still waits for the encoder.
    let (since, waits) = (
        std::time::Instant::now(),
        super::writer::tests::tells(&writer),
    );
    let is_old = env::var_os("TRY_OLD").is_some();
    while !is_old && has_to_write(&writer) {
        thread::sleep(Duration::from_millis(5));
    }
    {
        use std::io::Write;
        let took = since.elapsed();
        let _ = writeln!(
            std::io::stderr(),
            "ASK crash {}: old {is_old}, {took:?} until nothing waited any more, before that {waits}",
            std::process::id()
        );
    }
    // Renamed when it is complete, so that nobody reads half of a number.
    let [half, done] = ["half", "done"].map(|it| Path::new(&file).with_extension(it));
    fs::write(&half, writer.left_out().to_string()).unwrap();
    fs::rename(half, done).unwrap();
    for _ in 0..30 {
        use std::io::Write;
        let _ = writeln!(
            std::io::stderr(),
            "ASK after {}: {:?} {}, file {:?}",
            std::process::id(),
            since.elapsed(),
            super::writer::tests::tells(&writer),
            fs::metadata(&file).map(|it| it.len())
        );
        if !has_to_write(&writer) {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    thread::sleep(Duration::from_secs(60));
}

#[test]
fn a_crash_leaves_what_was_recorded() {
    let folder = Folder::new();
    let file = folder.file("crash.mp4");
    let Some(probe) = writer(&folder.file("probe.mp4"), &format(SIZE, &[], Pace::Live)) else {
        return;
    };
    drop(probe);
    let mut child = Command::new(env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "video::tests::writes_until_it_is_killed",
        ])
        .env(KILLED, &file)
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let done = file.with_extension("done");
    let end = std::time::Instant::now() + Duration::from_secs(100);
    while !done.exists() && std::time::Instant::now() < end {
        thread::sleep(Duration::from_millis(50));
    }
    // What the system itself still has on its way into the file gets a moment.
    thread::sleep(Duration::from_secs(1));
    child.kill().unwrap();
    child.wait().unwrap();
    let left_out = fs::read_to_string(&done).expect("it did not get done");
    let left_out: usize = left_out.parse().unwrap();
    let reader = Reader::open(&file).unwrap();
    println!(
        "ASK ended {}: {left_out} left out, {:?} of 20 s are left",
        child.id(),
        reader.about().length
    );
    if reader.about().length < Duration::from_millis(18_000) {
        tell_short(&file);
    }
    assert!(reader.about().length > Duration::from_secs(15));
    let pictures = reader.pictures_from(Duration::ZERO, None).unwrap();
    let pictures: Vec<_> = pictures.take_while(Result::is_ok).collect();
    assert!(pictures.len() + left_out > 450, "{}", pictures.len());
    assert!(sound(&reader, 0, Duration::ZERO).len() > 15 * RATE as usize);
}

/// Only for trying. Keeps all cores busy until it is dropped, also if the test fails.
pub(crate) struct Busy(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Busy {
    pub(crate) fn new(times: usize) -> Busy {
        use std::sync::atomic::{AtomicBool, Ordering};
        let is_over = std::sync::Arc::new(AtomicBool::new(false));
        let cores = thread::available_parallelism().map_or(4, usize::from);
        for _ in 0..cores * times {
            let is_over = is_over.clone();
            thread::spawn(move || {
                let mut it = 1_u64;
                while !is_over.load(Ordering::Relaxed) {
                    it = std::hint::black_box(it.wrapping_mul(6_364_136_223_846_793_005) + 1);
                }
            });
        }
        Busy(is_over)
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Only for trying. What is in a file that seems to be shorter than it should be, and whether it always seems so.
fn tell_short(file: &Path) {
    let all = fs::read(file).unwrap();
    let mut words = format!("ASK short: {} bytes", all.len());
    let number = |at: usize| u32::from_be_bytes(all[at..at + 4].try_into().unwrap()) as usize;
    let mut at = 0;
    while at + 8 <= all.len() {
        let size = number(at);
        let name = String::from_utf8_lossy(&all[at + 4..at + 8]).into_owned();
        words += &format!(" | {at} {name} {size}");
        if name == "moof" {
            for place in at..(at + size).min(all.len()) - 20 {
                match &all[place..place + 4] {
                    b"tfdt" => {
                        words += &format!(" t{}", number(place + 8) << 32 | number(place + 12));
                    }
                    b"trun" => words += &format!(" n{}", number(place + 8)),
                    _ => {}
                }
            }
        }
        at += size.max(8);
    }
    println!("{words}");
    let length = |file: &Path| Reader::open(file).map(|it| it.about().length);
    let again: Vec<_> = (0..12)
        .map(|_| {
            thread::sleep(Duration::from_millis(30));
            length(file)
        })
        .collect();
    println!("ASK short: again {again:?}");
    let copy = file.with_extension("copy.mp4");
    fs::copy(file, &copy).unwrap();
    println!("ASK short: a copy {:?}", length(&copy));
    let reader = Reader::open(file).unwrap();
    for from in [0, 10, 15] {
        let pictures = reader.pictures_from(Duration::from_secs(from), None);
        let times: Vec<_> = pictures.unwrap().map(|it| it.map(|it| it.time)).collect();
        println!(
            "ASK short: from {from} s {} pictures, the last {:?}",
            times.len(),
            times.last()
        );
    }
}

/// Only for trying. Moves a piece to many places around the end of a block, and says at which of them Windows loses the rest.
#[test]
#[ignore = "only for trying"]
fn ask_where_a_piece_may_lie() {
    const BLOCK: usize = 512 * 1_024;
    let folder = Folder::new();
    let file = folder.file("crash.mp4");
    let it = writer(&file, &format(SIZE, &[1, 2], Pace::Patient)).unwrap();
    for index in 0..8 * RATE_OF_PICTURES {
        let (from, to) = (time_of(index), time_of(index + 1));
        it.picture(numbered(index, SIZE)).unwrap();
        it.sound(0, &tone(440.0, 1, from, to - from)).unwrap();
        it.sound(1, &tone(440.0, 2, from, to - from)).unwrap();
    }
    thread::sleep(Duration::from_secs(3));
    let all = fs::read(&file).unwrap();
    let (mut moofs, mut at) = (Vec::new(), 0);
    while at + 8 <= all.len() {
        let size = u32::from_be_bytes(all[at..at + 4].try_into().unwrap()) as usize;
        if &all[at + 4..at + 8] == b"moof" {
            moofs.push((at, size));
        }
        at += size;
    }
    let (third, head) = moofs[2];
    println!("ASK place: {} bytes, pieces {moofs:?}", all.len());
    let moved = folder.file("moved.mp4");
    let free = |into: &mut Vec<u8>, until: usize| {
        let size = until - into.len();
        into.extend((size as u32).to_be_bytes());
        into.extend(b"free");
        into.resize(until, 0);
    };
    // Where the head begins, and where something empty before it begins if it is not the one that fills everything.
    let length = |begins: usize, between: Option<usize>| {
        let mut bytes = all[..third].to_vec();
        if let Some(between) = between {
            free(&mut bytes, between);
        }
        free(&mut bytes, begins);
        bytes.extend(&all[third..]);
        fs::write(&moved, bytes).unwrap();
        Reader::open(&moved).map(|it| it.about().length.as_millis())
    };
    println!("ASK RESULT place: far away {:?}", length(BLOCK / 2, None));
    for block in [1, 2, 3, 4, 7, 16] {
        let end = block * BLOCK;
        let near = [0, 1, 4, 7, 8, 9, 16, 100, 1_000];
        let past = [-1, 0, 1, 4, 7, 8, 9, 16, 100];
        let past = past.map(|it| (head as i64 + it) as usize);
        let told = |left: &usize| (*left, length(end - left, None).unwrap_or(0));
        let near: Vec<_> = near.iter().chain(&past).map(told).collect();
        println!(
            "ASK RESULT place: block {block}, head of {head} bytes begins before its end {near:?}"
        );
        let told = |left: usize| (left, length(end + 2_000, Some(end - left)).unwrap_or(0));
        let empty: Vec<_> = (0..10).map(told).collect();
        println!("ASK RESULT place: block {block}, only the name of an empty one {empty:?}");
    }
}

/// Only for trying. One file that a crash has left, read again and again by several at once.
#[test]
#[ignore = "only for trying"]
fn ask_how_long_a_file_seems() {
    let folder = Folder::new();
    let file = folder.file("crash.mp4");
    let it = writer(&file, &format(SIZE, &[1, 2], Pace::Patient)).unwrap();
    for index in 0..20 * RATE_OF_PICTURES {
        let (from, to) = (time_of(index), time_of(index + 1));
        it.picture(numbered(index, SIZE)).unwrap();
        it.sound(0, &tone(440.0, 1, from, to - from)).unwrap();
        it.sound(1, &tone(440.0, 2, from, to - from)).unwrap();
    }
    while has_to_write(&it) {
        thread::sleep(Duration::from_millis(5));
    }
    thread::sleep(Duration::from_secs(1));
    let left = folder.file("left.mp4");
    fs::write(&left, fs::read(&file).unwrap()).unwrap();
    for times in [0, 2] {
        let _busy = Busy::new(times);
        let all = std::sync::Mutex::new(std::collections::BTreeMap::<u128, u32>::new());
        thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..150 {
                        let length = Reader::open(&left).map(|it| it.about().length.as_millis());
                        *all.lock().unwrap().entry(length.unwrap_or(0)).or_default() += 1;
                    }
                });
            }
        });
        println!(
            "ASK RESULT lengths, busy {times}: {:?}",
            all.lock().unwrap()
        );
    }
    tell_short(&left);
}

/// Only for trying. Several at once, which is enough to keep the computer busy.
#[test]
#[ignore = "only for trying"]
fn ask_what_waits_on_a_busy_computer() {
    let began = std::time::Instant::now();
    thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| {
                while began.elapsed() < Duration::from_secs(600) {
                    let one = std::panic::catch_unwind(a_crash_leaves_what_was_recorded);
                    println!("ASK RESULT crash: {}", one.is_ok());
                }
            });
        }
    });
}
