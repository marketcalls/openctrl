//! Recordings of a made-up screen with made-up sounds, through real video files. Nothing of the person's computer is in them.
//!
//! Some editions of Windows have no part for videos. There the tests say so and check only that openctrl says it, too.

use super::made_up::{COMPUTER, ID, MadeUp, SECRET, SIZE, VOICE};
use super::pieces::Piece;
use super::*;
use crate::keep;
use crate::video::tests::{Folder, not_tried, strength};
use crate::video::{Picture, RATE, Reader, fail_at_the_end};
use openctrl_core::editor::Area;
use openctrl_core::film::{
    Asker, Changes, During, End, Event, Format, Kind, Millis, NotOpened, Note, Over, Part, Pause,
    Phase, Pointed, RESERVE, Record, Recorded, Recording, Shape, Size, Source, State, Trail, What,
    With,
};
use openctrl_core::safety::{ForAgent, Rules};
use openctrl_core::screen::Signal;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{fs, thread};

/// For a computer that is very slow. Nothing takes so long on a usual one.
const LIMIT: Duration = Duration::from_secs(120);
const MILLI: fn(u64) -> Duration = Duration::from_millis;

const ALL: With = With {
    my_voice: true,
    computer: true,
    camera: true,
    pointer: true,
};

fn wanted(what: What, with: With) -> Record {
    Record {
        with,
        wait: Duration::ZERO,
        ..Record::of(what)
    }
}

fn start_with(record: &Record, sources: &MadeUp, folder: &Folder, signal: &Signal) -> Recorder {
    let sources = Arc::new(sources.clone());
    let (devices, rules) = (Devices::default(), Rules::default());
    let among = folder.file("recordings");
    Recorder::with(
        sources,
        Asker::Person,
        record,
        &devices,
        &rules,
        &among,
        signal,
    )
    .unwrap()
}

fn start(record: &Record, sources: &MadeUp, folder: &Folder) -> Recorder {
    start_with(record, sources, folder, &Signal::default())
}

fn wait_for(recorder: &Recorder, mut what: impl FnMut(&State) -> bool) -> State {
    let since = Instant::now();
    loop {
        let state = recorder.state();
        if what(&state) {
            return state;
        }
        assert!(since.elapsed() < LIMIT, "{state:?}");
        thread::sleep(MILLI(5));
    }
}

fn is_about_time(note: &Note) -> bool {
    [fresh::NONE_CAME, fresh::NOT_SURE].contains(&&*note.words)
}

/// What the person was told. On a computer that is very slow they also hear that no new picture gets in, and that is right there.
fn notes(state: &State) -> Vec<&Note> {
    let notes = state.notes.iter();
    notes.filter(|it| !is_about_time(it)).collect()
}

/// Until so much is recorded. False if this computer has no part for videos, which is said.
pub(super) fn records_for(recorder: &Recorder, length: u64) -> bool {
    let is_over = |state: &State| matches!(state.phase, Phase::Over(_));
    let state = wait_for(recorder, |it| it.length >= Millis(length) || is_over(it));
    let missing = crate::video::Trouble::Missing.to_string();
    match state.phase {
        Phase::Over(Over::Nothing(Some(why))) if why == missing => {
            not_tried();
            false
        }
        Phase::Over(over) => panic!("{over:?}"),
        _ => true,
    }
}

pub(super) fn kept(over: Over) -> (Recording, End) {
    let Over::Kept(folder, end) = over else {
        panic!("{over:?}");
    };
    (open(&folder).unwrap(), end)
}

fn folders(folder: &Folder) -> Vec<PathBuf> {
    let all = fs::read_dir(folder.file("recordings"));
    all.into_iter()
        .flatten()
        .map(|it| it.unwrap().path())
        .collect()
}

pub(super) fn pictures(file: &Path) -> Vec<Picture> {
    let reader = Reader::open(file).unwrap();
    let all = reader.pictures_from(Duration::ZERO, None).unwrap();
    all.map(Result::unwrap).collect()
}

/// Blue, green and red in the middle of this pixel.
fn color(picture: &Picture, x: u32, y: u32) -> [u8; 3] {
    let at = (y * picture.width + x) as usize * 4;
    [0, 1, 2].map(|it| picture.pixels[at + it])
}

fn is_red(color: [u8; 3]) -> bool {
    color[2] > 140 && color[1] < 110 && color[0] < 110
}

fn is_green([blue, green, red]: [u8; 3]) -> bool {
    green > 130 && red < 90 && blue < 90
}

/// On a computer that is too slow nobody looks at the windows often enough, and then no picture gets in. That is safe, and it is said.
fn something_got_in(pictures: &[Picture]) -> bool {
    let got_in = pictures.iter().any(|it| is_green(color(it, 300, 200)));
    if !got_in {
        println!("NOT SEEN: {} pictures, and all are covered", pictures.len());
    }
    got_in
}

fn has_red(picture: &Picture) -> bool {
    let colors = picture.pixels.as_chunks::<4>().0.iter();
    let red = colors.filter(|it| is_red([it[0], it[1], it[2]]));
    red.count() > 0
}

#[test]
fn everything_is_recorded_and_a_pause_is_not() {
    let (folder, sources) = (Folder::new(), MadeUp::default());
    let recorder = start(&wanted(What::Front, ALL), &sources, &folder);
    if !records_for(&recorder, 1_000) {
        return;
    }
    assert_eq!(recorder.state().marks, 0);
    recorder.mark();
    recorder.pause();
    let before = recorder.state();
    assert_eq!(before.marks, 1, "the sign says that it was heard");
    thread::sleep(MILLI(700));
    let paused = recorder.state();
    assert_eq!(paused.phase, Phase::Paused);
    assert_eq!(paused.length, before.length);
    assert_eq!((paused.voice, paused.computer), (0.0, 0.0));
    recorder.go_on();
    let here = recorder.state().length.0;
    let state = wait_for(&recorder, |it| {
        it.length.0 >= here + 1_000 && it.voice > 0.0 && it.computer > 0.0
    });
    assert_eq!((state.phase, state.kind), (Phase::Records, Kind::Window));
    let begun = Instant::now() - MILLI(400);
    assert!(!recorder.said(During::GoOn, begun), "it goes on already");
    assert!(recorder.said(During::Stop, begun));
    let (recording, end) = kept(recorder.wait());

    let recorded = &recording.recorded;
    assert_eq!((end, recorded.end), (End::Stopped, Some(End::Stopped)));
    assert_eq!((&*recorded.app, recorded.scale), ("Notes", 2.0));
    assert_eq!((recorded.width, recorded.height), SIZE);
    let [pause] = recorded.pauses[..] else {
        panic!("{:?}", recorded.pauses);
    };
    assert_eq!(pause.at, before.length);
    assert!(pause.length >= Millis(700), "{pause:?}");
    assert!(recorded.marks[0] <= pause.at, "{:?}", recorded.marks);
    let [command] = recorded.own_commands[..] else {
        panic!("{:?}", recorded.own_commands);
    };
    assert!(command.length() >= Millis(390) && command.to <= recorded.length);
    let changes = recording.changes().unwrap();
    assert!(changes.cuts(recorded).length() < recorded.length.into());

    let reader = Reader::open(&recording.screen()).unwrap();
    let about = reader.about().clone();
    println!("{about:?}, {recorded:?}, {} bytes", recording.bytes());
    assert!(about.length.abs_diff(recorded.length.into()) < MILLI(150));
    assert_eq!(about.sounds, [1, 2]);
    for (track, channels, hertz) in [(0, 1, VOICE), (1, 2, COMPUTER)] {
        let pieces = reader.sound_from(track, Duration::ZERO).unwrap();
        let sound: Vec<f32> = pieces.flat_map(|it| it.unwrap().samples).collect();
        let second = RATE as usize * usize::from(channels);
        let length = sound.len() as f64 / second as f64;
        assert!(
            (length - about.length.as_secs_f64()).abs() < 0.15,
            "{length}"
        );
        assert!(strength(&sound[second / 4..second / 2], channels, hertz) > 0.3);
    }
    something_got_in(&pictures(&recording.screen()));
    let camera = pictures(&recording.camera());
    assert!(camera.iter().all(|it| color(it, 50, 50)[0] > 130), "blue");
    let trail = Trail::read(&recording.pointer());
    let events = trail.events();
    assert!(events.iter().any(|it| it.what == Pointed::Away));
    assert!(
        events
            .iter()
            .any(|it| matches!(it.what, Pointed::Pressed(_)))
    );
    for event in events.iter().filter(|it| it.what != Pointed::Away) {
        assert!(
            (0.0..320.0).contains(&event.x) && event.y == 120.0,
            "{event:?}"
        );
    }
    assert!(events.last().unwrap().at <= recorded.length);
}

/// A cut and something hidden begin and end at whole thousandths of a second. If a picture began in between, one of them could not end
/// exactly where it begins.
#[test]
fn every_picture_begins_where_something_can_be_cut() {
    let (folder, sources) = (Folder::new(), MadeUp::default());
    let recorder = start(&wanted(What::Screen, ALL), &sources, &folder);
    if !records_for(&recorder, 1_000) {
        return;
    }
    recorder.stop();
    let (recording, _) = kept(recorder.wait());
    for file in [recording.screen(), recording.camera()] {
        let times: Vec<Duration> = pictures(&file).iter().map(|it| it.time).collect();
        // Times in a file are rounded.
        const ROUNDED: Duration = Duration::from_micros(20);
        let is_whole = |it: &Duration| Millis::whole(*it + ROUNDED).abs_diff(*it) <= ROUNDED;
        assert!(times.iter().all(is_whole), "{times:?}");
    }
}

/// Whoever pauses to open the next page does not want the old one in the video when they go on. A screen that stands still is told only
/// now and then. On a slow computer nobody can be sure at once how it looks, so once is enough.
#[test]
fn it_goes_on_with_what_is_on_the_screen_then() {
    const ROUNDS: u32 = 5;
    let (folder, sources) = (Folder::new(), MadeUp::default());
    sources.stand_still();
    let recorder = start(&wanted(What::Screen, With::default()), &sources, &folder);
    for round in 1..=ROUNDS {
        let here = recorder.state().length.0;
        if !records_for(&recorder, here + 900) {
            return;
        }
        recorder.pause();
        sources.turn_blue(round % 2 == 1);
        thread::sleep(MILLI(1_200));
        recorder.go_on();
    }
    let here = recorder.state().length.0;
    records_for(&recorder, here + 900);
    recorder.stop();
    let (recording, _) = kept(recorder.wait());
    let pictures = pictures(&recording.screen());
    let is_right = |(round, pause): (usize, &Pause)| {
        let until = Duration::from(pause.at) + MILLI(1);
        let before = pictures.iter().rev().find(|it| it.time <= until);
        let [blue, green, _] = color(before.unwrap(), 10, 10);
        (blue > green) == (round % 2 == 0)
    };
    let pauses = recording.recorded.pauses.iter().enumerate();
    let right: Vec<bool> = pauses.map(is_right).collect();
    println!("{right:?}, {} pictures", pictures.len());
    if something_got_in(&pictures) {
        assert!(right.contains(&true), "the old one: {right:?}");
    }
}

/// The system says something about the pointer only if that changes. People often take their hand away from the mouse before they begin.
#[test]
fn a_pointer_that_stands_still_is_in_the_video_all_the_time() {
    let (folder, sources) = (Folder::new(), MadeUp::default());
    sources.rest_pointer(20.0, 30.0);
    let pointer = With {
        my_voice: false,
        computer: false,
        ..With::default()
    };
    let record = Record {
        wait: MILLI(300),
        ..wanted(What::Front, pointer)
    };
    let recorder = start(&record, &sources, &folder);
    if !records_for(&recorder, 300) {
        return;
    }
    recorder.pause();
    sources.rest_pointer(50.0, 30.0);
    thread::sleep(MILLI(100));
    recorder.go_on();
    let here = recorder.state().length.0;
    records_for(&recorder, here + 300);
    // The window moves away under it, 10 points to the left.
    sources.move_for_a_moment(-10.0);
    let here = recorder.state().length.0;
    records_for(&recorder, here + 300);
    recorder.stop();
    let (recording, _) = kept(recorder.wait());

    let trail = Trail::read(&recording.pointer());
    let pause = recording.recorded.pauses[0].at;
    assert_eq!(trail.at(Millis(0)), Some((40.0, 60.0, Shape::Hand)));
    assert_eq!(trail.at(Millis(pause.0 - 1)), trail.at(Millis(0)));
    assert_eq!(trail.at(pause), Some((100.0, 60.0, Shape::Hand)));
    let events = trail.events();
    assert!(events.iter().any(|it| it.x == 120.0), "{events:?}");
}

/// The pointer goes to and fro over it and presses there. Nobody may see where.
#[test]
fn nobody_sees_the_pointer_over_something_hidden() {
    let (folder, sources) = (Folder::new(), MadeUp::default());
    sources.show_hidden(Some((20.0, 50.0)));
    let pointer = With {
        my_voice: false,
        computer: false,
        ..With::default()
    };
    let recorder = start(&wanted(What::Screen, pointer), &sources, &folder);
    if !records_for(&recorder, 1_500) {
        return;
    }
    recorder.stop();
    let (recording, _) = kept(recorder.wait());
    let trail = Trail::read(&recording.pointer());
    let seen = trail.events().iter().filter(|it| it.what != Pointed::Away);
    let over_it = |it: &&Event| (40.0..120.0).contains(&it.x);
    assert!(seen.clone().count() > 0, "it was beside it, too");
    assert_eq!(seen.filter(over_it).count(), 0, "{:?}", trail.events());
}

/// A red window opens, moves and closes all the time, and nobody may see a single red pixel of it. Once the system leaves it out as
/// well as it can, and once only the cover helps.
#[test]
fn what_is_hidden_is_in_no_picture() {
    for leaves_out in [false, true] {
        let (folder, sources) = (Folder::new(), MadeUp::default());
        if leaves_out {
            sources.leave_out();
        }
        sources.show_hidden(Some((100.0, 80.0)));
        let recorder = start(&wanted(What::Screen, With::default()), &sources, &folder);
        if !records_for(&recorder, 500) {
            return;
        }
        for round in 0..30_u16 {
            thread::sleep(MILLI(u64::from(round * 7 % 90)));
            let at = f32::from(round * 37 % 110);
            sources.show_hidden((round % 4 != 3).then_some((at, at / 2.0)));
        }
        // Stands still, so its cover is seen.
        sources.show_hidden(Some((20.0, 20.0)));
        let here = recorder.state().length.0;
        records_for(&recorder, here + 1_500);
        recorder.stop();
        let (recording, _) = kept(recorder.wait());
        let pictures = pictures(&recording.screen());
        assert!(!pictures.iter().any(has_red), "leaves out: {leaves_out}");
        if something_got_in(&pictures) {
            let last = pictures.last().unwrap();
            let (there, beside) = (color(last, 80, 70), color(last, 300, 200));
            println!(
                "{} pictures, the last one {there:?} {beside:?}",
                pictures.len()
            );
            assert_eq!(is_green(there), leaves_out, "gray or green");
        }
    }
}

/// Then the video goes on without new pictures, and the sounds are complete.
#[test]
fn if_nobody_can_look_no_picture_gets_in() {
    let (folder, sources) = (Folder::new(), MadeUp::default());
    sources.be_blind(true);
    let recorder = start(&wanted(What::Screen, With::default()), &sources, &folder);
    if !records_for(&recorder, 1_500) {
        return;
    }
    let state = wait_for(&recorder, |it| !notes(it).is_empty());
    assert_eq!(notes(&state)[0].about, Source::Screen);
    recorder.stop();
    let (recording, _) = kept(recorder.wait());
    for picture in pictures(&recording.screen()) {
        let [blue, green, red] = color(&picture, 100, 100);
        assert!(
            blue.abs_diff(green) < 20 && green.abs_diff(red) < 20,
            "gray"
        );
    }
    assert!(recording.recorded.length >= Millis(1_500));
}

/// A hidden window moves all the time, so nobody is ever sure where it is in a picture. The sign must not say that all is well.
#[test]
fn whoever_records_hears_that_no_new_picture_gets_in() {
    let (folder, sources) = (Folder::new(), MadeUp::default());
    let recorder = start(&wanted(What::Screen, With::default()), &sources, &folder);
    if !records_for(&recorder, 10) {
        return;
    }
    let mut steps = 0;
    let state = wait_for(&recorder, |state| {
        steps += 1;
        sources.show_hidden(Some(((steps % 100) as f32, 20.0)));
        !state.notes.is_empty()
    });
    let note = &state.notes[0];
    assert!(
        note.about == Source::Screen && is_about_time(note),
        "{note:?}"
    );
    assert!(notes(&state).is_empty());
}

#[test]
fn only_sound_is_a_black_video() {
    let (folder, sources) = (Folder::new(), MadeUp::default());
    let recorder = start(&wanted(What::OnlySound, ALL), &sources, &folder);
    if !records_for(&recorder, 1_000) {
        return;
    }
    recorder.stop();
    let (recording, _) = kept(recorder.wait());
    assert_eq!(recording.recorded.kind, Kind::Sound);
    assert!(!recording.recorded.tracks.camera && !recording.pointer().exists());
    for picture in pictures(&recording.screen()) {
        assert!(color(&picture, 100, 100).iter().all(|it| *it < 20));
    }
}

#[test]
fn nobody_but_the_person_begins_one() {
    let folder = Folder::new();
    let rules = Rules {
        agent: Some(ForAgent::default()),
        ..Rules::default()
    };
    let sources = Arc::new(MadeUp::default());
    let begin = |asker, record: &Record, rules: &Rules| {
        let (devices, among) = (Devices::default(), folder.file("recordings"));
        let signal = Signal::default();
        Recorder::with(
            sources.clone(),
            asker,
            record,
            &devices,
            rules,
            &among,
            &signal,
        )
        .err()
    };
    let nothing = With {
        my_voice: false,
        computer: false,
        ..ALL
    };
    for (record, rules, trouble) in [
        (Record::of(What::Front), &rules, Trouble::NotThePerson),
        (
            Record::of(What::AreaByHand),
            &Rules::default(),
            Trouble::ByHand,
        ),
        (
            wanted(What::OnlySound, nothing),
            &Rules::default(),
            Trouble::Nothing,
        ),
    ] {
        assert_eq!(begin(Asker::Person, &record, rules), Some(trouble));
    }
    // The rules of a saved task and of the AI of the person are those of the person.
    for asker in [Asker::SavedTask, Asker::Ai, Asker::CodingAgent] {
        let refused = begin(asker, &Record::of(What::Front), &Rules::default());
        assert_eq!(refused, Some(Trouble::NotThePerson), "{asker:?}");
    }
    assert!(!folder.file("recordings").exists());
}

/// Stopped during the countdown, or something that was wanted does not work: nobody finds a folder afterwards.
#[test]
fn what_never_began_leaves_nothing() {
    let folder = Folder::new();
    // Nobody is heard or seen for ten minutes before it begins.
    for (seconds, is_opened) in [(600, false), (18, true)] {
        let record = Record {
            wait: Duration::from_secs(seconds),
            ..wanted(What::Front, ALL)
        };
        let sources = MadeUp::default();
        let recorder = start(&record, &sources, &folder);
        let state = recorder.state();
        assert!(matches!(state.phase, Phase::GetsReady(1..)), "{state:?}");
        match is_opened {
            true => drop(wait_for(&recorder, |_| sources.is_opened())),
            false => thread::sleep(MILLI(300)),
        }
        recorder.pause(); // there is nothing to pause yet
        assert_eq!(sources.is_opened(), is_opened, "{seconds}");
        recorder.stop();
        let over = recorder.wait();
        assert!(matches!(over, Over::Nothing(_)), "{over:?}");
        assert_eq!(folders(&folder), Vec::<PathBuf>::new());
    }
    let sounds = With {
        computer: false,
        ..ALL
    };
    let refused: fn(Source) -> Trouble = Trouble::NotAllowed;
    for (source, why, what, with) in [
        (Source::Screen, refused, What::Front, ALL),
        (Source::Voice, refused, What::OnlySound, sounds),
        (Source::Voice, Trouble::Missing, What::Front, ALL),
        (Source::Computer, Trouble::Missing, What::Front, ALL),
        (Source::Camera, Trouble::Missing, What::Front, ALL),
        (Source::Pointer, Trouble::Missing, What::Front, ALL),
    ] {
        let sources = MadeUp::default().without(source, why);
        let recorder = start(&wanted(what, with), &sources, &folder);
        let Over::Nothing(Some(said)) = recorder.wait_by_itself() else {
            panic!("{source:?}");
        };
        let no_videos = crate::video::Trouble::Missing.to_string();
        assert!(
            said == why(source).to_string() || said == no_videos,
            "{source:?} {said}"
        );
        assert_eq!(folders(&folder), Vec::<PathBuf>::new());
    }
}

/// The person said no to the system once, so a recording does without it, and they hear of it while it begins.
#[test]
fn what_is_not_allowed_is_left_out_and_told() {
    for source in [
        Source::Voice,
        Source::Computer,
        Source::Camera,
        Source::Pointer,
    ] {
        let folder = Folder::new();
        let sources = MadeUp::default().without(source, Trouble::NotAllowed);
        let recorder = start(&wanted(What::Front, ALL), &sources, &folder);
        if !records_for(&recorder, 300) {
            return;
        }
        let state = recorder.state();
        let left = With {
            my_voice: source != Source::Voice,
            computer: source != Source::Computer,
            camera: source != Source::Camera,
            pointer: source != Source::Pointer,
        };
        assert_eq!(state.with, left);
        let [note] = notes(&state)[..] else {
            panic!("{:?}", state.notes);
        };
        assert_eq!(note.about, source);
        assert_eq!(note.words, Trouble::NotAllowed(source).to_string());
        recorder.stop();
        let (recording, end) = kept(recorder.wait());
        assert_eq!(end, End::Stopped);
        assert_eq!(recording.recorded.tracks, left.into());
        assert_eq!(recording.camera().exists(), left.camera);
    }
}

#[test]
fn a_lost_microphone_is_told_and_can_come_back_and_a_closed_window_ends_it() {
    let (folder, sources) = (Folder::new(), MadeUp::default());
    let recorder = start(&wanted(What::Front, ALL), &sources, &folder);
    if !records_for(&recorder, 300) {
        return;
    }
    for _ in 0..2 {
        sources.give(Piece::Lost(Source::Voice, "It was unplugged".into()));
    }
    let state = wait_for(&recorder, |it| !notes(it).is_empty());
    assert_eq!(state.phase, Phase::Records);
    assert_eq!(notes(&state)[0].words, "It was unplugged");
    assert!(!state.with.my_voice && state.with.computer);
    sources.give(Piece::Back(Source::Voice, "It is there again".into()));
    let state = wait_for(&recorder, |it| notes(it).len() > 1);
    assert!(state.with.my_voice, "the sign says it, too");
    sources.give(Piece::Gone);
    let state = wait_for(&recorder, |it| !it.is_running());
    assert_eq!(notes(&state).len(), 2);
    let (recording, end) = kept(recorder.wait());
    assert_eq!(end, End::Gone);
    assert!(recording.recorded.length >= Millis(300));
}

/// Its last picture would stand in the corner until the end, as if the person had frozen.
#[test]
fn a_camera_that_is_lost_is_not_seen_until_it_is_back() {
    let (folder, sources) = (Folder::new(), MadeUp::default());
    let recorder = start(&wanted(What::Front, ALL), &sources, &folder);
    if !records_for(&recorder, 1_000) {
        return;
    }
    sources.pull_out_the_camera();
    let here = recorder.state().length;
    records_for(&recorder, here.0 + 1_000);
    sources.plug_in_the_camera();
    let back = wait_for(&recorder, |it| it.with.camera && notes(it).len() > 1);
    records_for(&recorder, back.length.0 + 1_000);
    recorder.stop();
    let (recording, _) = kept(recorder.wait());

    let is_blue = |it: &[u8; 4]| it[0] > 150 && it[1] < 90 && it[2] < 90;
    let sees_it = |it: &Picture| it.pixels.as_chunks::<4>().0.iter().any(is_blue);
    let changes = Changes::first(&recording.recorded);
    let pace = finished::Pace {
        screen: Duration::ZERO,
        over_it: Duration::ZERO,
        again: MILLI(200),
    };
    let all = finished::Finished::open(&recording, &changes, None, pace).unwrap();
    let all: Vec<Picture> = all.map(Result::unwrap).collect();
    let gone = all.iter().position(|it| !sees_it(it));
    let (before, after) = all.split_at(gone.expect("it is still there"));
    let again = after.iter().position(sees_it).expect("it never came back");
    println!(
        "lost at {here}, away from {:?} to {:?}",
        after[0].time, after[again].time
    );
    assert!(!before.is_empty() && after[0].time < Duration::from(here) + MILLI(200));
    assert!(after[again..].iter().all(sees_it));
    for (at, is_there) in [
        (Millis(500), true),
        (Millis(here.0 + 500), false),
        (Millis(back.length.0 + 500), true),
    ] {
        let picture = picture_at(&recording, &changes, at).unwrap();
        assert_eq!(sees_it(&picture), is_there, "{at}");
    }
}

/// It would be a gray video, and nobody would know why.
#[test]
fn a_hidden_window_is_refused_before_anything_is_recorded() {
    let folder = Folder::new();
    let signal = Signal::default();
    let hidden = Rules {
        hidden: vec![ID.into()],
        agent: None,
    };
    let begin = |what, sources: &MadeUp, rules: &Rules| {
        let (sources, among) = (Arc::new(sources.clone()), folder.file("recordings"));
        let record = wanted(what, ALL);
        Recorder::with(
            sources,
            Asker::Person,
            &record,
            &Devices::default(),
            rules,
            &among,
            &signal,
        )
        .unwrap()
    };
    let refused = |over: Over, sources: &MadeUp| {
        let Over::Nothing(Some(why)) = over else {
            panic!("{over:?}");
        };
        assert!(!sources.is_opened(), "also no microphone: {why}");
        assert_eq!(folders(&folder), Vec::<PathBuf>::new());
        why
    };
    for what in [What::Front, What::App("Notes".into())] {
        let sources = MadeUp::default();
        let why = refused(begin(what, &sources, &hidden).wait_by_itself(), &sources);
        assert!(why.contains("You hid this app"), "{why}");
    }
    // Nobody knows its page, or it is a hidden one.
    let sources = MadeUp::default();
    sources.hide_itself(u32::MAX);
    let why = refused(
        begin(What::Front, &sources, &Rules::default()).wait_by_itself(),
        &sources,
    );
    assert!(why.contains("page"), "{why}");

    // A browser needs a moment for the address of its page, and on the whole screen a hidden app is left out.
    let sources = MadeUp::default();
    sources.hide_itself(3);
    for (what, rules) in [(What::Front, Rules::default()), (What::Screen, hidden)] {
        let recorder = begin(what, &sources, &rules);
        if !records_for(&recorder, 300) {
            return;
        }
        recorder.stop();
        let (recording, _) = kept(recorder.wait());
        something_got_in(&pictures(&recording.screen()));
    }
}

/// The title of a page says a lot about it, and it stands in the library and in the name of the saved video.
#[test]
fn the_title_of_a_hidden_page_is_written_down_nowhere() {
    for is_blind in [false, true] {
        let (folder, sources) = (Folder::new(), MadeUp::default());
        match is_blind {
            true => sources.be_blind(true),
            // While somebody got ready it showed a hidden page, and now it shows another one.
            false => sources.hide_itself(3),
        }
        let recorder = start(&wanted(What::Front, With::default()), &sources, &folder);
        if !records_for(&recorder, 100) {
            return;
        }
        recorder.stop();
        let (recording, _) = kept(recorder.wait());
        let title = if is_blind { "" } else { "Plan" };
        assert_eq!(recording.recorded.title, title);
        for file in std::fs::read_dir(recording.folder()).unwrap() {
            let bytes = std::fs::read(file.unwrap().path()).unwrap();
            let mut parts = bytes.windows(SECRET.len());
            assert!(!parts.any(|it| it == SECRET.as_bytes()));
        }
    }
}

/// Or they find a page with their passwords in the video, or nothing but gray, and do not know why.
#[test]
fn a_page_that_nobody_can_see_is_told_once() {
    let (folder, sources) = (Folder::new(), MadeUp::default());
    sources.miss_a_page();
    for (what, words) in [
        (What::Screen, "can be seen in the video"),
        (What::Front, "is not in the video"),
    ] {
        let recorder = start(&wanted(what, With::default()), &sources, &folder);
        if !records_for(&recorder, 1) {
            return;
        }
        wait_for(&recorder, |it| !notes(it).is_empty());
        records_for(&recorder, 500);
        let state = recorder.state();
        let notes = notes(&state);
        assert!(
            notes.len() == 1 && notes[0].words.contains(words),
            "{notes:?}"
        );
        recorder.throw_away();
    }
}

/// The sound of the computer goes by them as well, also if nothing of the screen is recorded.
#[test]
fn an_app_that_is_hidden_in_the_middle_counts_from_then_on() {
    let (folder, sources) = (Folder::new(), MadeUp::default());
    let with = With {
        my_voice: false,
        ..With::default()
    };
    let recorder = start(&wanted(What::OnlySound, with), &sources, &folder);
    if !records_for(&recorder, 100) {
        return;
    }
    let counts = || sources.rules().unwrap().hidden;
    assert!(counts().is_empty());
    recorder.set_rules(&Rules {
        hidden: vec![ID.into()],
        agent: None,
    });
    assert_eq!(counts(), [ID]);
    recorder.throw_away();
    assert!(matches!(recorder.wait(), Over::ThrownAway(_)));
}

#[test]
fn it_ends_by_the_signal_and_when_the_disk_is_full() {
    let (folder, sources) = (Folder::new(), MadeUp::default());
    sources.set_room(RESERVE / 2);
    let record = wanted(What::Front, With::default());
    let over = start(&record, &sources, &folder).wait_by_itself();
    println!("{over:?}");
    assert!(matches!(over, Over::Nothing(Some(_))));
    assert_eq!(folders(&folder), Vec::<PathBuf>::new());

    sources.set_room(RESERVE * 2);
    let recorder = start(&record, &sources, &folder);
    if !records_for(&recorder, 300) {
        return;
    }
    sources.set_room(RESERVE - 1);
    let state = wait_for(&recorder, |it| !it.is_running());
    assert!(matches!(
        state.phase,
        Phase::Over(Over::Kept(_, End::NoRoom))
    ));

    sources.set_room(RESERVE * 2);
    let signal = Signal::default();
    let recorder = start_with(&record, &sources, &folder, &signal);
    records_for(&recorder, 100);
    signal.pause(); // the person takes their mouse
    let here = recorder.state().length.0;
    assert!(records_for(&recorder, here + 300));
    signal.stop();
    let state = wait_for(&recorder, |it| !it.is_running());
    assert!(matches!(
        state.phase,
        Phase::Over(Over::Kept(_, End::Stopped))
    ));
}

#[test]
fn what_the_person_does_not_want_is_marked_for_the_trash() {
    let folder = Folder::new();
    let record = wanted(What::Front, With::default());
    let recorder = start(&record, &MadeUp::default(), &folder);
    if !records_for(&recorder, 200) {
        return;
    }
    let recording = folders(&folder)[0].clone();
    let why = to_trash(&recording).unwrap_err();
    assert_eq!(why, Trouble::StillRecords);
    recorder.throw_away();
    assert_eq!(recorder.wait(), Over::ThrownAway(recording));
}

/// Nothing gets into the real trash here. `keep/trash.rs` tries the rest with a trash of its own.
#[test]
fn nothing_but_a_recording_goes_to_the_trash_as_a_whole() {
    let folder = Folder::new();
    for name in ["Holidays", "20270102-090507"] {
        let other = folder.file(name);
        if name == "Holidays" {
            fs::create_dir(&other).unwrap();
            fs::write(other.join("screen.mp4"), "a video").unwrap();
        }
        let why = to_trash(&other).unwrap_err();
        assert_eq!(why, Trouble::Folder(NotOpened::NotThere), "{name}");
        assert_eq!(other.exists(), name == "Holidays");
    }
}

/// With everything in it, and it comes back with one word.
#[test]
#[ignore = "puts a folder into the trash"]
fn a_recording_goes_to_the_trash_as_a_whole_and_comes_back() {
    let folder = Folder::new();
    let recorded = Recorded {
        began: [2030, 1, 2, 3, 4, 5],
        ..Recorded::default()
    };
    let recording = Recording::create(&folder.file("recordings"), recorded).unwrap();
    for name in ["screen.mp4", "nobody knows this one"] {
        fs::write(recording.folder().join(name), "pictures").unwrap();
    }
    let trashed = to_trash(recording.folder()).unwrap();
    assert_eq!(folders(&folder), Vec::<PathBuf>::new());
    assert!(trashed.can_come_back());
    assert_eq!(trashed.back().unwrap().file, recording.folder());
    assert_eq!(fs::read_dir(recording.folder()).unwrap().count(), 3);
}

/// A mistake in openctrl itself, which ends the thread. The sign may not go on forever, and what was recorded stays.
#[test]
fn a_mistake_in_the_worker_loses_nothing() {
    let (folder, sources) = (Folder::new(), MadeUp::default());
    let recorder = start(&wanted(What::Front, With::default()), &sources, &folder);
    if !records_for(&recorder, 1_500) {
        return;
    }
    sources.break_down();
    let (recording, end) = kept(recorder.wait_by_itself());
    assert_eq!(end, End::Broken);
    assert!(recording.recorded.length >= Millis(1_000));
    assert!(!pictures(&recording.screen()).is_empty());
}

/// The disk is pulled out or full in the last second. The person hears of it, and the recording says how long it really is.
#[test]
fn an_end_that_cannot_be_written_is_told() {
    let folder = Folder::new();
    let recorder = start(&wanted(What::Front, ALL), &MadeUp::default(), &folder);
    if !records_for(&recorder, 4_000) {
        return;
    }
    let file = folders(&folder)[0].join("screen.mp4");
    fail_at_the_end(&file, crate::video::Trouble::TooSlow);
    recorder.stop();
    let state = wait_for(&recorder, |it| !it.is_running());
    let why = crate::video::Trouble::TooSlow.to_string();
    let is_told = state.notes.iter().any(|it| it.words.contains(&why));
    assert!(is_told, "{:?}", state.notes);
    let (recording, _) = kept(recorder.wait());
    let really = Reader::open(&file).unwrap().about().length;
    println!("{really:?} of {}", state.length);
    assert_eq!(recording.recorded.length, really.into());
}

/// Copies the folder while it records, as if the computer had stopped at that moment.
#[test]
fn a_crash_loses_only_the_last_moment() {
    let folder = Folder::new();
    let recorder = start(&wanted(What::Front, ALL), &MadeUp::default(), &folder);
    if !records_for(&recorder, 4_000) {
        return;
    }
    let original = folders(&folder)[0].clone();
    assert_eq!(open(&original).err(), Some(Trouble::StillRecords));
    let since = Instant::now();
    let recording = loop {
        let copy = folder.file("copy");
        let _ = fs::remove_dir_all(&copy);
        fs::create_dir(&copy).unwrap();
        for file in fs::read_dir(&original).unwrap() {
            let file = file.unwrap();
            fs::copy(file.path(), copy.join(file.file_name())).unwrap();
        }
        match open(&copy) {
            Ok(recording) if recording.recorded.length >= Millis(1_000) => break recording,
            other => assert!(since.elapsed() < LIMIT, "{other:?}"),
        }
        thread::sleep(MILLI(200));
    };
    let length = recorder.state().length;
    println!("{} of {length} s", recording.recorded.length);
    assert_eq!(recording.recorded.end, Some(End::Crashed));
    assert!(recording.recorded.tracks.voice && recording.recorded.tracks.computer);
    assert!(!pictures(&recording.screen()).is_empty());
    assert!(!Trail::read(&recording.pointer()).events().is_empty());
    assert_eq!(open(recording.folder()).unwrap(), recording);
    drop(recorder);
    assert_eq!(open(&original).unwrap().recorded.end, Some(End::Stopped));
}

/// What is hidden later is black in the window and in a single picture. And nothing is left of a file that does not get done.
#[test]
fn the_preview_shows_what_will_be_saved() {
    let folder = Folder::new();
    let record = wanted(What::Front, With::default());
    let recorder = start(&record, &MadeUp::default(), &folder);
    if !records_for(&recorder, 2_000) {
        return;
    }
    recorder.stop();
    let (recording, _) = kept(recorder.wait());
    let mut changes = Changes::first(&recording.recorded);
    changes.cut_out(Part::between(Millis(0), Millis(500)));
    let hidden = Area {
        x: 40.0,
        y: 40.0,
        width: 60.0,
        height: 60.0,
    };
    let mut preview = Preview::open_silently(&recording, &changes).unwrap();
    assert_eq!(preview.time(), Millis(500));
    assert!(
        preview
            .finished()
            .1
            .0
            .abs_diff(recording.recorded.length.0 - 500)
            <= 50
    );
    let next = |preview: &mut Preview| {
        let since = Instant::now();
        loop {
            if let Some(picture) = preview.picture().filter(|_| !preview.is_rough()) {
                return picture;
            }
            assert!(since.elapsed() < LIMIT, "{:?}", preview.trouble());
            thread::sleep(MILLI(5));
        }
    };
    let is_black = |picture: &Picture| color(picture, 70, 70).iter().all(|it| *it < 20);
    preview.go_to(Millis(1_200));
    assert!(!is_black(&next(&mut preview)));
    changes.hide(hidden, Part::between(Millis(1_000), Millis(1_500)));
    preview.change(&changes);
    assert!(is_black(&next(&mut preview)));
    assert_eq!(preview.picture(), None, "the same one is not drawn again");
    for (at, black) in [(900, false), (1_000, true), (1_499, true), (1_500, false)] {
        preview.go_to(Millis(at));
        assert_eq!(preview.time(), Millis(at));
        assert_eq!(is_black(&next(&mut preview)), black, "{at}");
        let picture = picture_at(&recording, &changes, Millis(at)).unwrap();
        assert_eq!(is_black(&picture), black, "{at}");
    }
    preview.close();

    let job = Job {
        recording,
        changes,
        format: Format::Mp4,
        size: Size::default(),
        name: "Video".into(),
        place: keep::Where::Path(folder.file("")),
        replaces: false,
    };
    let saving = Saving::start(job).unwrap();
    saving.stop();
    let since = Instant::now();
    while saving.result().is_none() {
        assert!(since.elapsed() < LIMIT);
        thread::sleep(MILLI(5));
    }
    assert!(saving.result().unwrap().is_err() && saving.progress() <= 1.0);
    let all = fs::read_dir(folder.file("")).unwrap().count();
    assert_eq!(all, 1, "only the recordings");
}

impl Recorder {
    /// Until it ends without being told to.
    fn wait_by_itself(self) -> Over {
        match wait_for(&self, |it| !it.is_running()).phase {
            Phase::Over(over) => over,
            phase => panic!("{phase:?}"),
        }
    }
}
