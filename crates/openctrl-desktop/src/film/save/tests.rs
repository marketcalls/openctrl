//! Made-up recordings that are cut, saved and read again.
//!
//! Some editions of Windows have no part for videos. There the tests say so.

mod borders;

use super::super::page::Page;
use super::super::sample::{COMPUTER, RATE, SIZE, Sample, VOICE};
use super::super::{Preview, Strip, picture_at};
use super::all::Savings;
use super::*;
use crate::video::tests::{Folder, number, strength, time_of};
use crate::video::{self, Picture, Reader};
use openctrl_core::editor::Area;
use openctrl_core::film::{
    Button, CameraForm, CameraSize, Event, Loudness, Millis, Part, Pointed, Shape, Tracks,
    TrailFile, Unclear, frames,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

/// For a computer that is very slow. Nothing takes so long on a usual one.
const LIMIT: Duration = Duration::from_secs(300);
const ONE: Duration = Duration::from_nanos(33_333_333);

fn job(recording: &Recording, changes: &Changes, folder: &Folder) -> Job {
    Job {
        recording: recording.clone(),
        changes: changes.clone(),
        format: Format::Mp4,
        size: Size::Usual,
        name: "My video".into(),
        place: Where::Path(folder.file("")),
        replaces: false,
    }
}

fn wait(saving: &Saving) -> Result<Saved, Trouble> {
    let since = Instant::now();
    loop {
        if let Some(result) = saving.result() {
            assert_eq!(saving.wait(), result);
            return result;
        }
        assert!(since.elapsed() < LIMIT, "{}", saving.progress());
        thread::sleep(Duration::from_millis(2));
    }
}

fn saved(job: Job) -> Saved {
    let saving = Saving::start(job).unwrap();
    let saved = wait(&saving).unwrap();
    assert_eq!(saving.progress(), 1.0);
    saved
}

fn cut(recording: &Recording, parts: &[(u64, u64)]) -> Changes {
    let mut changes = Changes::first(&recording.recorded);
    for (from, to) in parts {
        changes.cut_out(Part::between(Millis(*from), Millis(*to)));
    }
    changes
}

fn pictures(file: &Path) -> Vec<Picture> {
    let reader = Reader::open(file).unwrap();
    let all = reader.pictures_from(Duration::ZERO, None).unwrap();
    all.map(Result::unwrap).collect()
}

/// Everything that one hears, from the beginning.
fn sound(file: &Path) -> Vec<f32> {
    let reader = Reader::open(file).unwrap();
    assert_eq!(reader.about().sounds, [2], "both are one track now");
    let mut all = Vec::new();
    for piece in reader.sound_from(0, Duration::ZERO).unwrap() {
        let piece = piece.unwrap();
        let place = frames(piece.time) as usize * 2;
        assert!(place.abs_diff(all.len()) <= 8, "a gap at {:?}", piece.time);
        all.extend(piece.samples);
    }
    all
}

fn part(sound: &[f32], from: u64, to: u64) -> &[f32] {
    &sound[from as usize * 96..to as usize * 96]
}

/// All files in the folder except for the recordings.
fn files(folder: &Folder) -> Vec<PathBuf> {
    let all = fs::read_dir(folder.file("")).unwrap();
    let all = all.map(|it| it.unwrap().path());
    all.filter(|it| it.is_file()).collect()
}

#[test]
fn what_was_cut_out_is_not_in_the_file_and_everything_else_is() {
    let folder = Folder::new();
    let Some(recording) = Sample::default().record(&folder) else {
        return;
    };
    let mut changes = cut(&recording, &[(1_000, 2_510), (4_005, 4_200)]);
    (changes.start, changes.end) = (Millis(200), Some(Millis(5_700)));
    changes.voice = Loudness {
        percent: 50,
        ..Loudness::default()
    };
    let cuts = changes.cuts(&recording.recorded);
    let guess = about_how_large(&job(&recording, &changes, &folder)).unwrap();
    let saved = saved(job(&recording, &changes, &folder));
    let bytes = fs::metadata(&saved.file).unwrap().len();
    println!("{bytes} bytes, and {guess} were guessed");
    // An even tone needs much less room than a voice.
    assert!(guess >= bytes / 2 && guess < bytes + 24_000 * 5);
    assert_eq!(saved.file, folder.file("My video.mp4"));
    assert!(saved.told.contains("My video"), "{}", saved.told);

    let about = Reader::open(&saved.file).unwrap().about().clone();
    assert!(about.length.abs_diff(cuts.length()) <= ONE, "{about:?}");
    assert_eq!((about.width, about.height), SIZE);
    let pictures = pictures(&saved.file);
    for picture in &pictures {
        let at = cuts.in_file(picture.time + Duration::from_micros(100));
        let index = number(picture, SIZE);
        // Saved times have steps of a fraction of a thousandth of a second.
        let is_right = time_of(index) <= at + Duration::from_millis(1)
            && at < time_of(index + 1) + Duration::from_millis(1);
        assert!(is_right, "{picture:?} shows {index} instead of {at:?}");
    }
    // None is missing: those at the borders of the cuts are seen for a shorter time.
    let parts = cuts.parts().iter();
    let wanted: u32 = parts
        .map(|part| {
            let first = (part.from * u64::from(RATE)) / 48_000;
            (part.to * u64::from(RATE)).div_ceil(48_000) as u32 - first as u32
        })
        .sum();
    assert_eq!(pictures.len() as u32, wanted);

    let sound = sound(&saved.file);
    let length = cuts.length().as_millis() as u64;
    assert!((sound.len() as u64 / 96).abs_diff(length) < 30);
    for (from, to) in [(50, 750), (850, 2_200), (2_400, length - 50)] {
        let part = part(&sound, from, to);
        let (voice, computer) = (strength(part, 2, VOICE), strength(part, 2, COMPUTER));
        assert!((voice - 0.25).abs() < 0.03, "{voice}");
        assert!((computer - 0.5).abs() < 0.03, "{computer}");
    }
    let bytes = fs::read(&saved.file).unwrap();
    let place = |name: &[u8]| bytes.windows(4).position(|it| it == name).unwrap();
    assert!(
        place(b"moov") < place(b"mdat"),
        "a browser can begin at once"
    );
}

/// Cuts a recording at many odd places and looks at each beat in the file: it has to be heard when it is its turn, with the picture
/// of that second.
fn beats_keep_their_pictures(seconds: u32, each: u32) {
    let folder = Folder::new();
    let sample = Sample {
        seconds,
        each,
        beats: true,
        ..Sample::default()
    };
    let Some(recording) = sample.record(&folder) else {
        return;
    };
    // Somewhere in the silence of every third second, up to somewhere in that of a later one
    let parts = (0..u64::from(seconds) / 7).map(|it| {
        let from = it * 7_000 + 1_300 + it * 37 % 400;
        (from, from + 1_000 + it * 53 % 211)
    });
    let changes = cut(&recording, &parts.collect::<Vec<_>>());
    let cuts = changes.cuts(&recording.recorded);
    let since = Instant::now();
    let saved = saved(job(&recording, &changes, &folder));
    println!("{seconds} s saved in {:?}", since.elapsed());

    let reader = Reader::open(&saved.file).unwrap();
    assert!(reader.about().length.abs_diff(cuts.length()) <= ONE);
    let mut pictures = reader.pictures_from(Duration::ZERO, None).unwrap();
    let (mut now, mut next) = (None, pictures.next());
    let mut heard = Beats::default();
    let (mut worst, mut count) = (Duration::ZERO, 0);
    for piece in reader.sound_from(0, Duration::ZERO).unwrap() {
        for beat in heard.in_piece(&piece.unwrap()) {
            let at = cuts.in_file(beat);
            let second = Duration::from_secs((at.as_secs_f64() + 0.5) as u64);
            worst = worst.max(at.abs_diff(second));
            while let Some(Ok(picture)) = next.take_if(|it| {
                let time = it.as_ref().unwrap().time;
                time <= beat + ONE
            }) {
                now = Some(picture);
                next = pictures.next();
            }
            let shown = number(now.as_ref().unwrap(), SIZE);
            let right = second.as_secs() as u32 * RATE;
            // There are only so many numbers.
            let off = (shown + 1_024 - right % 1_024) % 1_024;
            assert!(off <= 1, "{beat:?}: {shown} instead of {right}");
            count += 1;
        }
    }
    println!("{count} beats, at worst {worst:?} off");
    assert!(worst < ONE);
    let whole = (0..u64::from(seconds)).map(Duration::from_secs);
    let kept = whole.filter(|it| cuts.in_file(cuts.seen_at(*it)).abs_diff(*it) < ONE);
    assert_eq!(count, kept.count());
}

/// When a sound begins after a silence.
#[derive(Default)]
struct Beats {
    silent: u32,
    was_heard: bool,
}

impl Beats {
    fn in_piece(&mut self, sound: &video::Sound) -> Vec<Duration> {
        let mut all = Vec::new();
        for (index, both) in sound.samples.as_chunks::<2>().0.iter().enumerate() {
            if both[0].abs() < 0.1 {
                self.silent += 1;
                continue;
            }
            // Less than a quarter of a second is a part of the tone.
            if !self.was_heard || self.silent > 12_000 {
                all.push(sound.time + openctrl_core::film::time(index as u64));
            }
            (self.silent, self.was_heard) = (0, true);
        }
        all
    }
}

#[test]
fn many_cuts_part_no_sound_from_its_picture() {
    beats_keep_their_pictures(60, 1);
}

#[test]
#[ignore = "takes some minutes without optimizing"]
fn after_an_hour_sound_and_picture_are_still_together() {
    beats_keep_their_pictures(3_600, 30);
}

#[test]
fn a_still_screen_keeps_its_time_and_silent_tracks_are_not_there() {
    let folder = Folder::new();
    let sample = Sample {
        each: 60,
        ..Sample::default()
    };
    let Some(recording) = sample.record(&folder) else {
        return;
    };
    let mut changes = cut(&recording, &[(2_500, 3_500)]);
    (changes.voice.is_on, changes.computer.is_on) = (false, false);
    let saved = saved(job(&recording, &changes, &folder));
    let about = Reader::open(&saved.file).unwrap().about().clone();
    assert!(about.sounds.is_empty());
    assert!(about.length.abs_diff(Duration::from_secs(5)) <= ONE);
    let all = pictures(&saved.file);
    assert!(all.len() < 12, "only new ones and one in each second");
    for picture in &all {
        let seconds = picture.time.as_secs_f64() + 1e-3;
        let right = match seconds {
            ..2.0 => 0,
            ..3.0 => 60,
            _ => 120,
        };
        assert_eq!(number(picture, SIZE), right, "{seconds}");
    }
}

#[test]
fn what_is_hidden_is_black_exactly_for_its_time() {
    let folder = Folder::new();
    let sample = Sample {
        each: 20,
        tracks: Tracks::default(),
        seconds: 3,
        ..Sample::default()
    };
    let Some(recording) = sample.record(&folder) else {
        return;
    };
    let mut changes = cut(&recording, &[(500, 700)]);
    changes.hide(
        Area {
            x: 200.0,
            y: 150.0,
            width: 50.0,
            height: 50.0,
        },
        Part::between(Millis(1_010), Millis(1_250)),
    );
    let saved = saved(job(&recording, &changes, &folder));
    let reader = Reader::open(&saved.file).unwrap();
    for (at, is_hidden) in [(805, false), (812, true), (1_045, true), (1_055, false)] {
        let picture = reader.picture_at(Duration::from_millis(at)).unwrap();
        let pixel = picture.pixels[(175 * 320 + 225) * 4 + 1];
        assert_eq!(pixel < 30, is_hidden, "{at} is {pixel}");
    }
}

/// A newer openctrl may have hidden something in a way that nobody here knows. The video can be watched, and nothing is made of it.
#[test]
fn what_may_hide_something_unknown_is_opened_and_not_saved() {
    let folder = Folder::new();
    let sample = Sample {
        seconds: 1,
        ..Sample::default()
    };
    let Some(recording) = sample.record(&folder) else {
        return;
    };
    let mut changes = cut(&recording, &[]);
    changes.unknown.insert("silent".into(), 7.into());
    recording
        .keep_changes(&changes, &Default::default())
        .unwrap();
    let changes = recording.changes().unwrap();
    let before = files(&folder);
    for format in [Format::Mp4, Format::Gif] {
        let job = Job {
            format,
            ..job(&recording, &changes, &folder)
        };
        let why = about_how_large(&job).unwrap_err();
        assert_eq!(why, Trouble::Unclear(Unclear));
        let why = wait(&Saving::start(job).unwrap()).unwrap_err();
        assert!(why.to_string().contains("newer openctrl"), "{why}");
    }
    assert_eq!(files(&folder), before);
    let why = picture_at(&recording, &changes, Millis(500)).unwrap_err();
    assert_eq!(why, Trouble::Unclear(Unclear));
    let strip = Strip::start(&recording).unwrap();
    let since = Instant::now();
    let small = loop {
        if let Some(picture) = strip.picture(0, &changes) {
            break picture;
        }
        assert!(since.elapsed() < LIMIT);
        thread::sleep(Duration::from_millis(5));
    };
    let mut pixels = small.pixels.as_chunks::<4>().0.iter();
    assert!(pixels.all(|it| it[..3] == [0; 3]));
    strip.close();
    let mut preview = Preview::open_silently(&recording, &changes).unwrap();
    let whole = in_window(&mut preview, Millis(500));
    assert_eq!((whole.width, whole.height), SIZE);
}

#[test]
fn it_becomes_smaller_but_never_larger() {
    let folder = Folder::new();
    let sample = Sample {
        seconds: 1,
        size: (642, 360),
        ..Sample::default()
    };
    let Some(recording) = sample.record(&folder) else {
        return;
    };
    for (size, width, height) in [
        (Size::Usual, 642, 360),
        (Size::Within(1_920, 1_080), 642, 360),
        (Size::Within(1_280, 181), 324, 182),
        (Size::Percent(50), 322, 180),
        (Size::Percent(400), 642, 360),
    ] {
        let job = Job {
            size,
            name: format!("{size:?}"),
            ..job(&recording, &cut(&recording, &[]), &folder)
        };
        let saved = saved(job);
        let about = Reader::open(&saved.file).unwrap().about().clone();
        assert_eq!((about.width, about.height), (width, height), "{size:?}");
        let last = pictures(&saved.file).pop().unwrap();
        assert_eq!(number(&last, (642, 360)), RATE - 1);
    }
}

#[test]
fn stopping_leaves_nothing() {
    let folder = Folder::new();
    let sample = Sample {
        seconds: 20,
        ..Sample::default()
    };
    let Some(recording) = sample.record(&folder) else {
        return;
    };
    for part in [0.0, 0.2] {
        let saving = Saving::start(job(&recording, &cut(&recording, &[]), &folder)).unwrap();
        let since = Instant::now();
        while saving.progress() < part && saving.result().is_none() {
            assert!(since.elapsed() < LIMIT);
            thread::yield_now();
        }
        saving.stop();
        assert_eq!(wait(&saving), Err(Trouble::Stopped));
        assert!(files(&folder).is_empty());
    }
}

/// Long enough that nobody is done before somebody stops it.
fn long(folder: &Folder) -> Option<(Recording, Changes)> {
    let sample = Sample {
        seconds: 20,
        ..Sample::default()
    };
    let recording = sample.record(folder)?;
    let changes = cut(&recording, &[]);
    Some((recording, changes))
}

fn until_it_writes(saving: &Saving) {
    let since = Instant::now();
    while saving.progress() == 0.0 && saving.result().is_none() {
        assert!(since.elapsed() < LIMIT);
        thread::yield_now();
    }
}

/// The person has closed the window and then quits openctrl, or an update starts it anew.
#[test]
fn quitting_leaves_no_half_file_and_the_next_start_says_so() {
    let folder = Folder::new();
    let Some((recording, changes)) = long(&folder) else {
        return;
    };
    let all: Arc<Savings> = Arc::default();
    let saving = all.start(job(&recording, &changes, &folder)).unwrap();
    until_it_writes(&saving);
    let recordings = folder.file("recordings");
    all.end(Path::new("the recordings of somebody else"), LIMIT);
    assert_ne!(saving.result(), Some(Err(Trouble::Stopped)));
    all.end(&recordings, LIMIT);
    let result = saving.result().expect("it waits until the thread is done");
    let told = unfinished(&recordings);
    println!("{result:?} at {}, then {told:?}", saving.progress());
    match result {
        Ok(saved) => assert!(files(&folder) == [saved.file] && told.is_empty()),
        Err(_) => {
            assert!(files(&folder).is_empty());
            assert_eq!(told.len(), 1);
            assert_eq!(
                (&*told[0].name, &*told[0].recording),
                ("My video", recording.folder())
            );
        }
    }
    assert!(unfinished(&recordings).is_empty(), "it is said once");
}

/// Nobody could tell openctrl before.
#[test]
fn the_next_start_takes_away_what_a_crash_left() {
    let folder = Folder::new();
    let recording = Recording::create(&folder.file("recordings"), Default::default()).unwrap();
    let half = keep::beside(&Where::Path(folder.file(""))).unwrap();
    fs::write(half.path(), "half a video").unwrap();
    let mine = folder.file("letter.part");
    fs::write(&mine, "mine").unwrap();
    for file in [half.path(), &mine] {
        recording.begin_file(file, "My video").unwrap().stays();
    }
    assert_eq!(unfinished(&folder.file("recordings")).len(), 2);
    assert_eq!(files(&folder), [mine], "nobody else's file is touched");
}

/// A saving begins to read the files anew after each cut, so it would end in the middle, and nobody could say why.
#[test]
fn a_video_that_is_being_saved_is_not_deleted() {
    let folder = Folder::new();
    let Some((recording, changes)) = long(&folder) else {
        return;
    };
    let all: Arc<Savings> = Arc::default();
    let saving = all.start(job(&recording, &changes, &folder)).unwrap();
    let is_saved = all.has(recording.folder(), LIMIT);
    assert!(is_saved || saving.result().is_some());
    assert!(!all.has(Path::new("another one"), LIMIT));
    saving.stop();
    assert!(!all.has(recording.folder(), LIMIT), "it waits for the end");
    assert!(saving.result().is_some());

    let saving = all.start(job(&recording, &changes, &folder)).unwrap();
    until_it_writes(&saving);
    saving.stop();
    all.end(&folder.file("recordings"), LIMIT);
    let told = unfinished(&folder.file("recordings"));
    assert!(told.is_empty(), "the person did not want it");
}

#[test]
fn a_mistake_in_the_code_is_told_as_well() {
    let shared = Arc::new(Shared::default());
    let ends = Ends(shared.clone());
    let work = move || {
        let _ends = ends;
        panic!("meant to happen");
    };
    assert!(thread::spawn(work).join().is_err());
    let result = Saving { shared }.result();
    assert_eq!(result, Some(Err(Trouble::Failed(NOT_SAVED.into()))));
}

#[test]
fn a_name_that_is_taken_is_kept_unless_the_person_says_otherwise() {
    let folder = Folder::new();
    let sample = Sample {
        seconds: 1,
        ..Sample::default()
    };
    let Some(recording) = sample.record(&folder) else {
        return;
    };
    let there = folder.file("My video.mp4");
    fs::write(&there, "of somebody").unwrap();
    let job = job(&recording, &cut(&recording, &[]), &folder);
    let other = saved(job.clone());
    assert_ne!(other.file, there);
    assert_eq!(fs::read(&there).unwrap(), b"of somebody");
    let same = saved(Job {
        replaces: true,
        ..job.clone()
    });
    assert_eq!(same.file, there);
    assert!(Reader::open(&there).is_ok());
    // Two at once do not get into each other's way.
    let both = [job.clone(), job.clone()].map(|it| Saving::start(it).unwrap());
    let both = both.map(|it| wait(&it).unwrap().file);
    assert_ne!(both[0], both[1]);
    assert_eq!(files(&folder).len(), 4);

    let nowhere = Job {
        place: Where::Path(folder.file("missing")),
        ..job.clone()
    };
    let Err(Trouble::Failed(why)) = wait(&Saving::start(nowhere).unwrap()) else {
        panic!("it cannot be saved there");
    };
    assert!(why.contains("not there any more"), "{why}");
    let nothing = Job {
        changes: cut(&recording, &[(0, 1_000)]),
        ..job
    };
    let nothing = wait(&Saving::start(nothing).unwrap());
    assert_eq!(nothing, Err(Trouble::Failed(NOTHING_LEFT.into())));
}

#[test]
fn a_gif_shows_the_same_with_fewer_pictures() {
    let folder = Folder::new();
    let sample = Sample {
        seconds: 4,
        size: (1_280, 320),
        ..Sample::default()
    };
    let Some(recording) = sample.record(&folder) else {
        return;
    };
    let changes = cut(&recording, &[(1_000, 2_000)]);
    let cuts = changes.cuts(&recording.recorded);
    for (size, width) in [(Size::Usual, 1_000), (Size::Within(1_280, 999), 1_280)] {
        let job = Job {
            format: Format::Gif,
            size,
            ..job(&recording, &changes, &folder)
        };
        let guess = about_how_large(&job).unwrap();
        let saved = saved(job);
        assert!(saved.file.extension().is_some_and(|it| it == "gif"));
        let bytes = fs::metadata(&saved.file).unwrap().len();
        println!("{bytes} bytes, and {guess} were guessed");
        assert!((bytes / 2..=bytes * 2).contains(&guess), "{bytes}, {guess}");
        let all = play(&saved.file);
        assert!((40..=46).contains(&all.len()), "{} pictures", all.len());
        for (time, picture) in &all {
            assert_eq!(picture.width, width);
            let right = time_of(number(picture, (1_280, 320)));
            let at = cuts.in_file(*time);
            assert!(
                right.abs_diff(at) < ONE + Duration::from_millis(6),
                "{at:?}"
            );
        }
    }
    // Recordings of sound have black pictures, and nobody wants those.
    let mut silent = recording.clone();
    silent.recorded.kind = openctrl_core::film::Kind::Sound;
    let job = Job {
        format: Format::Gif,
        ..job(&silent, &changes, &folder)
    };
    let why = about_how_large(&job).unwrap_err().to_string();
    assert!(why.contains("only sound"), "{why}");
    let refused = wait(&Saving::start(job).unwrap());
    assert_eq!(refused.unwrap_err().to_string(), why);
}

/// With the camera, the pointer and a click, and something hidden. The screen and the camera change once in a second.
fn with_everything(folder: &Folder) -> Option<(Recording, Changes)> {
    let sample = Sample {
        each: RATE,
        tracks: Tracks {
            camera: true,
            pointer: true,
            ..Sample::default().tracks
        },
        ..Sample::default()
    };
    let mut recording = sample.record(folder)?;
    recording.recorded.scale = 2.0; // so the pointer is large enough to be noticed
    let mut trail = TrailFile::create(&recording.pointer()).unwrap();
    let arrow = Pointed::Moved(Shape::Arrow);
    for (at, x, y, what) in [
        (0, 60.0, 180.0, arrow),
        (2_200, 60.0, 180.0, Pointed::Pressed(Button::Left)),
        (2_600, 60.0, 180.0, Pointed::Released(Button::Left)),
        (3_100, 200.0, 120.0, arrow),
    ] {
        let at = Millis(at);
        trail.add(&Event { at, x, y, what }).unwrap();
    }
    trail.to_disk().unwrap();
    let mut changes = cut(&recording, &[(3_500, 4_200)]);
    changes.camera.size = CameraSize::Big;
    changes.camera.form = CameraForm::Box;
    // Over the pointer and over a part of the camera
    changes.hide(
        Area {
            x: 178.0,
            y: 98.0,
            width: 76.0,
            height: 92.0,
        },
        Part::between(Millis(3_200), Millis(4_700)),
    );
    Some((recording, changes))
}

/// How far two pictures are apart in the field of 20 by 15 where they differ the most, from 0 to 255. They can have different sizes,
/// and a field is so large that the small faults of a saved video do not count.
fn apart(one: &Picture, other: &Picture) -> u32 {
    let fields = |picture: &Picture| -> Vec<u32> {
        let (wide, high) = (picture.width / 20, picture.height / 15);
        let mut sums = vec![0; 20 * 15 * 3];
        for (index, pixel) in picture.pixels.as_chunks::<4>().0.iter().enumerate() {
            let (x, y) = (index as u32 % picture.width, index as u32 / picture.width);
            let field = (y / high * 20 + x / wide) as usize * 3;
            for (sum, color) in sums[field..].iter_mut().zip(&pixel[..3]) {
                *sum += u32::from(*color);
            }
        }
        sums.iter().map(|it| it / (wide * high)).collect()
    };
    let (one, other) = (fields(one), fields(other));
    let all = one.iter().zip(&other);
    all.map(|(one, other)| one.abs_diff(*other)).max().unwrap()
}

/// What the window shows at this moment of the recording.
fn in_window(preview: &mut Preview, at: Millis) -> Picture {
    preview.go_to(at);
    let since = Instant::now();
    loop {
        if let Some(picture) = preview.picture().filter(|_| !preview.is_rough()) {
            return picture;
        }
        assert!(since.elapsed() < LIMIT, "{:?}", preview.trouble());
        thread::sleep(Duration::from_millis(3));
    }
}

/// What the person sees while they cut is what they give to others, whatever they make of it.
#[test]
fn the_window_and_every_file_show_the_same_picture() {
    /// Every system writes videos a little differently.
    const MOST: u32 = 30;
    /// Of the recording. Before the click, in it, after it, something hidden, the same behind the cut, and nothing hidden any more.
    const MOMENTS: [u64; 6] = [1_500, 2_300, 2_650, 3_400, 4_500, 5_500];
    let folder = Folder::new();
    let Some((recording, changes)) = with_everything(&folder) else {
        return;
    };
    let whole = |changes: &Changes, at: Millis| picture_at(&recording, changes, at).unwrap();
    // Each of them can be seen, or the rest of this test would prove nothing.
    let without = |at: u64, leave_out: fn(&mut Changes)| {
        let mut less = changes.clone();
        leave_out(&mut less);
        apart(&whole(&less, Millis(at)), &whole(&changes, Millis(at)))
    };
    let seen = [
        without(2_300, |it| it.camera.is_on = false),
        without(2_300, |it| it.pointer = false),
        without(3_400, |it| it.hidden.clear()),
    ];
    println!("Without the camera, the pointer or what is hidden it is {seen:?} off");
    assert!(seen.iter().all(|it| *it > 2 * MOST));

    let cuts = changes.cuts(&recording.recorded);
    for (width, height) in [SIZE, (160, 120)] {
        let save = |format| {
            let job = Job {
                format,
                size: Size::Within(width, height),
                ..job(&recording, &changes, &folder)
            };
            saved(job).file
        };
        let gif = play(&save(Format::Gif)).into_iter().map(|it| it.1);
        let files = [
            ("MP4", pictures(&save(Format::Mp4))),
            ("GIF", gif.collect()),
        ];
        let mut preview = Preview::open_silently(&recording, &changes).unwrap();
        preview.fit_into(width, height);
        for (file, all) in files {
            let mut worst = 0;
            for at in MOMENTS {
                let seen = cuts.seen_at(Duration::from_millis(at));
                let picture = all.iter().rfind(|it| it.time <= seen).unwrap();
                // A ring fades all the time, so each picture is compared at its own moment.
                let own = cuts.in_file(picture.time + Duration::from_micros(500));
                let window = in_window(&mut preview, own.into());
                let sizes = [picture, &window].map(|it| (it.width, it.height));
                assert_eq!(sizes, [(width, height); 2]);
                worst = worst.max(apart(picture, &window));
                if (width, height) == SIZE {
                    worst = worst.max(apart(&whole(&changes, own.into()), &window));
                }
            }
            println!("{file} with {width} x {height}: at most {worst} of 255 off");
            assert!(worst <= MOST, "{file}");
        }
    }
}

/// What an app shows, with the times at which each picture begins.
pub(in crate::film) fn play(file: &Path) -> Vec<(Duration, Picture)> {
    let mut options = ::gif::DecodeOptions::new();
    options.set_color_output(::gif::ColorOutput::RGBA);
    let mut reader = options.read_info(fs::File::open(file).unwrap()).unwrap();
    let (width, height) = (u32::from(reader.width()), u32::from(reader.height()));
    let mut time = Duration::ZERO;
    let mut screen = vec![0; (width * height * 4) as usize];
    let mut all = Vec::new();
    while let Some(frame) = reader.read_next_frame().unwrap() {
        for (index, pixel) in frame.buffer.as_chunks::<4>().0.iter().enumerate() {
            let x = usize::from(frame.left) + index % usize::from(frame.width);
            let y = usize::from(frame.top) + index / usize::from(frame.width);
            if pixel[3] == 255 {
                let at = (y * width as usize + x) * 4;
                screen[at..at + 4].copy_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
            }
        }
        let pixels = screen.clone();
        let picture = Picture {
            time,
            width,
            height,
            pixels,
        };
        all.push((time, picture));
        time += Duration::from_millis(10) * frame.delay.into();
    }
    all
}

/// Ten seconds of a page that scrolls for a second and stands still for a second. Set `OPENCTRL_LOOK` to a folder to keep the files.
#[test]
#[ignore = "measures, and proves nothing"]
fn how_large_and_how_fast() {
    let folder = Folder::new();
    let Some(recording) = Page::new().record(10, &folder) else {
        return;
    };
    let changes = cut(&recording, &[]);
    for (format, size) in [
        (Format::Mp4, Size::Usual),
        (Format::Mp4, Size::Within(1_280, 720)),
        (Format::Gif, Size::Usual),
        (Format::Gif, Size::Within(640, 640)),
    ] {
        let job = Job {
            format,
            size,
            ..job(&recording, &changes, &folder)
        };
        let since = Instant::now();
        let guess = about_how_large(&job).unwrap();
        let guessed = since.elapsed();
        let since = Instant::now();
        let saved = saved(job);
        let bytes = fs::metadata(&saved.file).unwrap().len();
        println!(
            "{format:?} {size:?}: {bytes} bytes in {:?}, {guess} guessed in {guessed:?}",
            since.elapsed()
        );
        if let Some(keep) = std::env::var_os("OPENCTRL_LOOK") {
            let name = saved.file.file_name().unwrap();
            fs::copy(&saved.file, Path::new(&keep).join(name)).unwrap();
        }
    }
}

/// Something changes in all 30 pictures of a second, and each has to be made smaller and gets the camera and the pointer.
#[test]
#[ignore = "measures, and proves nothing"]
fn how_fast_with_the_camera() {
    let folder = Folder::new();
    let sample = Sample {
        seconds: 20,
        size: (2_880, 1_800),
        tracks: Tracks {
            camera: true,
            pointer: true,
            ..Sample::default().tracks
        },
        ..Sample::default()
    };
    let Some(recording) = sample.record(&folder) else {
        return;
    };
    let changes = cut(&recording, &[]);
    for size in [Size::Usual, Size::Within(1_920, 1_080)] {
        let job = Job {
            size,
            ..job(&recording, &changes, &folder)
        };
        let since = Instant::now();
        saved(job);
        println!("{size:?}: {:?} for 20 s", since.elapsed());
    }
}
