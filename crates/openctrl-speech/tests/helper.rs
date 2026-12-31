//! The app and its helper as two real processes, with an engine that only counts.
#![allow(
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test ends when something is missing"
)]

use openctrl_speech::{
    HELPER, Heard, Installed, Kind, Language, Limits, Lost, Model, Recording, Speech, Store, models,
};
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

const PROGRAM: &str = env!("CARGO_BIN_EXE_fake-speech-helper");
/// What the fake engine takes as an order when a sound starts with it.
const CRASH: i16 = 1001;
const HANG: i16 = 1002;
const NONSENSE: i16 = 1003;
const THINKS: i16 = 1004;
const ENDS: i16 = 1005;
/// Long enough for a computer that does many other things.
const PATIENCE: Duration = Duration::from_secs(30);
const LIMITS: Limits = Limits {
    idle: Duration::from_secs(2),
    loading: PATIENCE,
    answer: PATIENCE,
};

const FILES: [&str; 5] = [
    "encoder.int8.onnx",
    "decoder.int8.onnx",
    "joiner.int8.onnx",
    "tokens.txt",
    "README.md",
];

/// The SHA-256 of the archive that a loaded model says it is from.
fn archive_of(model: &Model) -> &'static str {
    match model.id {
        "english-1" => "78e2b79fcf7271553a74402a76b771b09ea40117a39566a79f52235b23db6358",
        _ => "c6bf5e0df765f9d5b43bc9e0536d4b4b3e7d40bdf5ecf13e45f134c51c05ae3a",
    }
}

/// The folder, the file and the archive of the model that comes with the app, and of its detector.
const SMALL: [(&str, &str, &str); 2] = [
    (
        "small-en-es-it-pt",
        "en-es-it-pt.tzf",
        "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20",
    ),
    (
        "detector",
        "silero_vad.onnx",
        "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
    ),
];

struct Place {
    folder: tempfile::TempDir,
}

impl Place {
    /// Files that look like loaded models, in a folder with a name that is no English word.
    fn new() -> Place {
        let folder = { tempfile::Builder::new() }.prefix("Größe हिंदी ").tempdir();
        let place = Place {
            folder: folder.unwrap(),
        };
        for model in models().filter(|model| model.kind == Kind::Large) {
            let folder = place.of(model);
            fs::create_dir(&folder).unwrap();
            let mut record = format!("{}\n", archive_of(model));
            for file in FILES {
                fs::write(folder.join(file), "12345").unwrap();
                record += &format!("5 {file}\n");
            }
            fs::write(folder.join("openctrl.txt"), record).unwrap();
        }
        place
    }

    /// The same for a small model, with what it needs besides itself.
    fn put_small(&self) {
        for (name, file, archive) in SMALL {
            let folder = self.folder.path().join(name);
            fs::create_dir(&folder).unwrap();
            fs::write(folder.join(file), "12345").unwrap();
            fs::write(
                folder.join("openctrl.txt"),
                format!("{archive}\n5 {file}\n"),
            )
            .unwrap();
        }
    }

    fn of(&self, model: &Model) -> PathBuf {
        self.folder.path().join(model.id)
    }

    fn installed(&self, id: &str) -> Installed {
        let store = Store::new(self.folder.path());
        store.installed(Model::from_id(id).unwrap()).unwrap()
    }

    /// All helpers that ever ran for the English model.
    fn helpers(&self) -> Vec<PathBuf> {
        let files = fs::read_dir(self.of(english())).unwrap();
        let files = files.map(|file| file.unwrap().path());
        let alive = |path: &PathBuf| path.to_string_lossy().contains("alive-");
        files.filter(alive).collect()
    }
}

fn english() -> &'static Model {
    Model::from_id("english-1").unwrap()
}

fn runs(helper: &Path) -> bool {
    File::open(helper).unwrap().try_lock_shared().is_err()
}

fn wait_until_gone(helper: &Path) {
    let begin = Instant::now();
    while runs(helper) {
        assert!(begin.elapsed() < PATIENCE, "the helper still runs");
        std::thread::sleep(Duration::from_millis(5));
    }
}

struct Said {
    recording: Recording,
    heard: Receiver<Heard>,
}

fn listen(speech: &Speech, place: &Place, code: &str) -> Said {
    let model = match code {
        "en-US" => "english-1",
        _ => "languages-1",
    };
    let (tell, heard) = channel();
    let language = Language::read(code).unwrap();
    let recording = speech.listen(&place.installed(model), language, &[], move |what| {
        let _ = tell.send(what);
    });
    Said { recording, heard }
}

impl Said {
    fn sound(&self, samples: &[i16]) {
        let samples: Vec<f32> = samples
            .iter()
            .map(|one| f32::from(*one) / 32_768.0)
            .collect();
        self.recording.hear(&samples);
    }

    /// The last that is ever said about this recording, and everything before it.
    fn end(&self) -> (Heard, Vec<Heard>) {
        let mut before = Vec::new();
        loop {
            match self.heard.recv_timeout(PATIENCE).expect("no end came") {
                last @ (Heard::Final(_) | Heard::Lost(_)) => {
                    // Nothing comes after it, because the way for it is closed.
                    let more = self.heard.recv_timeout(PATIENCE);
                    assert_eq!(more, Err(RecvTimeoutError::Disconnected));
                    return (last, before);
                }
                other => before.push(other),
            }
        }
    }

    fn text(&self) -> String {
        self.recording.finish();
        match self.end().0 {
            Heard::Final(text) => text,
            other => panic!("{other:?}"),
        }
    }
}

fn expected(code: &str, samples: &[i16]) -> String {
    let mut hash = DefaultHasher::new();
    samples.iter().for_each(|sample| hash.write_i16(*sample));
    format!("{code} {} {}", samples.len(), hash.finish())
}

#[test]
fn every_sample_arrives_on_the_other_side_as_it_was() {
    let place = Place::new();
    let speech = Speech::with(PROGRAM, LIMITS);
    let said = listen(&speech, &place, "en-US");
    // Every value there is except silence, so also those that Windows changes in a text.
    let samples: Vec<i16> = (i16::MIN..=i16::MAX)
        .filter(|sample| *sample != 0)
        .collect();
    said.sound(&samples);
    assert_eq!(said.text(), expected("en-US", &samples));
}

#[test]
fn the_names_of_apps_get_to_the_model() {
    let place = Place::new();
    let speech = Speech::with(PROGRAM, LIMITS);
    let (tell, heard) = channel();
    let names = ["Photo Studio".to_string(), "रसोई".to_string()];
    let english = Language::read("en-US").unwrap();
    let recording = speech.listen(
        &place.installed("english-1"),
        english,
        &names,
        move |what| {
            let _ = tell.send(what);
        },
    );
    let said = Said { recording, heard };
    said.sound(&[7]);
    assert!(said.text().starts_with("en-US Photo Studio रसोई 1 "));
}

#[test]
fn a_pause_is_told_before_the_words_of_the_same_sound() {
    let place = Place::new();
    let speech = Speech::with(PROGRAM, LIMITS);
    let said = listen(&speech, &place, "en-US");
    said.sound(&[7]);
    said.sound(&[THINKS]);
    said.sound(&[8]);
    said.sound(&[ENDS]);
    said.recording.finish();
    let (last, before) = said.end();
    assert!(matches!(last, Heard::Final(_)), "{last:?}");
    let kinds = before.iter().map(|what| match what {
        Heard::Ready => "ready",
        Heard::Pause { finished: true } => "ends",
        Heard::Pause { finished: false } => "thinks",
        Heard::SoFar(_) => "words",
        _ => "something else",
    });
    let expected = [
        "ready", "words", "thinks", "words", "words", "ends", "words",
    ];
    assert_eq!(kinds.collect::<Vec<_>>(), expected);
}

#[test]
fn the_words_come_while_the_person_speaks() {
    let place = Place::new();
    let speech = Speech::with(PROGRAM, LIMITS);
    let said = listen(&speech, &place, "hi-IN");
    assert_eq!(said.heard.recv_timeout(PATIENCE), Ok(Heard::Ready));
    said.sound(&[5, 6]);
    let words = Heard::SoFar(expected("hi-IN", &[5, 6]));
    assert_eq!(said.heard.recv_timeout(PATIENCE), Ok(words));
    // The same words are not told again.
    said.sound(&[0, 0]);
    said.sound(&[7]);
    let words = Heard::SoFar(expected("hi-IN", &[5, 6, 7]));
    assert_eq!(said.heard.recv_timeout(PATIENCE), Ok(words));
    assert_eq!(said.text(), expected("hi-IN", &[5, 6, 7]));
}

#[test]
fn what_was_said_while_the_model_loads_is_not_lost() {
    let place = Place::new();
    let wait = place.of(english()).join("wait");
    fs::write(&wait, "").unwrap();
    let speech = Speech::with(PROGRAM, LIMITS);
    let said = listen(&speech, &place, "en-US");
    let samples = vec![9; 100_000];
    said.sound(&samples);
    said.recording.finish();
    let nothing = said.heard.recv_timeout(Duration::from_millis(100));
    assert_eq!(nothing, Err(RecvTimeoutError::Timeout));
    fs::remove_file(&wait).unwrap();
    let (last, before) = said.end();
    assert_eq!(before.first(), Some(&Heard::Ready));
    // The person already let go of the key, and still sees the words come.
    let first = Heard::SoFar(expected("en-US", &samples[..8000]));
    assert_eq!(before.get(1), Some(&first));
    assert_eq!(last, Heard::Final(expected("en-US", &samples)));
}

#[test]
fn silence_is_an_empty_text() {
    let place = Place::new();
    let speech = Speech::with(PROGRAM, LIMITS);
    let said = listen(&speech, &place, "en-US");
    said.sound(&[0; 40_000]);
    said.recording.finish();
    let nothing = (Heard::Final(String::new()), vec![Heard::Ready]);
    assert_eq!(said.end(), nothing);
}

#[test]
fn the_helper_is_used_again_and_ends_when_nobody_speaks_any_more() {
    let place = Place::new();
    let speech = Speech::with(PROGRAM, LIMITS);
    for _ in 0..3 {
        let said = listen(&speech, &place, "en-US");
        said.sound(&[3]);
        assert_eq!(said.text(), expected("en-US", &[3]));
    }
    let helpers = place.helpers();
    assert_eq!(helpers.len(), 1);
    assert!(runs(&helpers[0]));
    wait_until_gone(&helpers[0]);
    let said = listen(&speech, &place, "en-US");
    said.sound(&[4]);
    assert_eq!(said.text(), expected("en-US", &[4]));
    assert_eq!(place.helpers().len(), 2);
}

#[test]
fn the_helper_stays_while_somebody_speaks_slowly() {
    let place = Place::new();
    let limits = Limits {
        idle: Duration::from_millis(100),
        ..LIMITS
    };
    let speech = Speech::with(PROGRAM, limits);
    let said = listen(&speech, &place, "en-US");
    assert_eq!(said.heard.recv_timeout(PATIENCE), Ok(Heard::Ready));
    std::thread::sleep(limits.idle * 5);
    said.sound(&[3]);
    assert_eq!(said.text(), expected("en-US", &[3]));
    assert_eq!(place.helpers().len(), 1);
}

#[test]
fn a_crash_loses_one_recording_and_nothing_else() {
    let place = Place::new();
    let speech = Speech::with(PROGRAM, LIMITS);
    let said = listen(&speech, &place, "en-US");
    said.sound(&[5]);
    said.sound(&[CRASH]);
    let (last, before) = said.end();
    assert_eq!(last, Heard::Lost(Lost::Crashed));
    // What was heard until then stays.
    assert!(before.contains(&Heard::SoFar(expected("en-US", &[5]))));
    said.sound(&[6]);
    said.recording.finish();
    let next = listen(&speech, &place, "en-US");
    next.sound(&[7]);
    assert_eq!(next.text(), expected("en-US", &[7]));
}

#[test]
fn a_helper_that_does_not_answer_is_killed() {
    let place = Place::new();
    let limits = Limits {
        answer: Duration::from_secs(3),
        ..LIMITS
    };
    let speech = Speech::with(PROGRAM, limits);
    let said = listen(&speech, &place, "en-US");
    said.sound(&[HANG]);
    // More than fits into the pipe, so writing alone would wait forever.
    said.sound(&[8; 500_000]);
    said.recording.finish();
    assert_eq!(said.end().0, Heard::Lost(Lost::NoAnswer));
    let helpers = place.helpers();
    assert_eq!(helpers.len(), 1);
    wait_until_gone(&helpers[0]);
    let next = listen(&speech, &place, "en-US");
    next.sound(&[7]);
    assert_eq!(next.text(), expected("en-US", &[7]));
}

#[test]
fn a_model_that_never_finishes_loading_is_given_up() {
    let place = Place::new();
    fs::write(place.of(english()).join("never"), "").unwrap();
    let limits = Limits {
        loading: Duration::from_secs(2),
        ..LIMITS
    };
    let speech = Speech::with(PROGRAM, limits);
    let said = listen(&speech, &place, "en-US");
    assert_eq!(said.end().0, Heard::Lost(Lost::NoAnswer));
    // A very slow computer may not even have started it.
    place
        .helpers()
        .iter()
        .for_each(|helper| wait_until_gone(helper));
}

#[test]
fn nonsense_from_the_helper_is_never_taken_for_words() {
    let place = Place::new();
    let speech = Speech::with(PROGRAM, LIMITS);
    let said = listen(&speech, &place, "en-US");
    said.sound(&[NONSENSE]);
    said.recording.finish();
    let (last, before) = said.end();
    assert_eq!(last, Heard::Lost(Lost::Crashed));
    assert_eq!(before, [Heard::Ready]);
}

#[test]
fn a_model_that_cannot_be_loaded_is_said_to_be_that() {
    let place = Place::new();
    fs::write(place.of(english()).join("broken"), "").unwrap();
    let speech = Speech::with(PROGRAM, LIMITS);
    let said = listen(&speech, &place, "en-US");
    assert_eq!(said.end(), (Heard::Lost(Lost::CannotLoad), vec![]));
    let speech = Speech::with(place.folder.path().join("no such program"), LIMITS);
    let said = listen(&speech, &place, "en-US");
    assert_eq!(said.end(), (Heard::Lost(Lost::CannotLoad), vec![]));
}

#[test]
fn the_helper_of_a_small_model_is_told_which_files_to_load() {
    let place = Place::new();
    place.put_small();
    let speech = Speech::with(PROGRAM, LIMITS);
    let (tell, heard) = channel();
    let language = Language::read("en-IN").unwrap();
    let model = place.installed("small-en-es-it-pt");
    let recording = speech.listen(&model, language, &[], move |what| {
        let _ = tell.send(what);
    });
    let said = Said { recording, heard };
    said.sound(&[3]);
    assert_eq!(said.text(), expected("en-IN", &[3]));
    let told = fs::read_to_string(model.folder().join("arguments")).unwrap();
    let files = SMALL.map(|(name, file, _)| place.folder.path().join(name).join(file));
    let files = files.map(|file| file.to_str().unwrap().to_string());
    assert_eq!(told.lines().collect::<Vec<_>>(), files);
}

/// This runs our own helper with the engine that is in every build.
#[test]
fn a_small_model_that_is_damaged_is_said_to_be_that() {
    let place = Place::new();
    place.put_small();
    let speech = Speech::with(env!("CARGO_BIN_EXE_try-speech-helper"), LIMITS);
    let (tell, heard) = channel();
    let language = Language::read("en-US").unwrap();
    let model = place.installed("small-en-es-it-pt");
    let recording = speech.listen(&model, language, &[], move |what| {
        let _ = tell.send(what);
    });
    let said = Said { recording, heard };
    assert_eq!(said.end(), (Heard::Lost(Lost::CannotLoad), vec![]));
}

#[test]
fn a_model_is_not_asked_for_a_language_that_it_does_not_know() {
    let place = Place::new();
    let speech = Speech::with(PROGRAM, LIMITS);
    let (tell, heard) = channel();
    let hindi = Language::read("hi-IN").unwrap();
    let recording = speech.listen(&place.installed("english-1"), hindi, &[], move |what| {
        let _ = tell.send(what);
    });
    let said = Said { recording, heard };
    assert_eq!(said.end().0, Heard::Lost(Lost::CannotLoad));
    assert!(place.helpers().is_empty());
}

#[test]
fn a_cancelled_recording_says_nothing_more_and_does_not_end_the_helper() {
    let place = Place::new();
    let speech = Speech::with(PROGRAM, LIMITS);
    let said = listen(&speech, &place, "en-US");
    assert_eq!(said.heard.recv_timeout(PATIENCE), Ok(Heard::Ready));
    said.sound(&[5]);
    let Said { recording, heard } = said;
    drop(recording);
    let next = listen(&speech, &place, "en-US");
    next.sound(&[7]);
    assert_eq!(next.text(), expected("en-US", &[7]));
    let last = heard.iter().last();
    assert!(!matches!(last, Some(Heard::Final(_) | Heard::Lost(_))));
    assert_eq!(place.helpers().len(), 1);
}

#[test]
fn speaking_again_at_once_or_in_another_language_does_not_lose_the_words_before() {
    let place = Place::new();
    let speech = Speech::with(PROGRAM, LIMITS);
    let first = listen(&speech, &place, "en-US");
    first.sound(&[21; 50_000]);
    first.recording.finish();
    let second = listen(&speech, &place, "en-US");
    second.sound(&[22; 50_000]);
    second.recording.finish();
    let third = listen(&speech, &place, "hi-IN");
    third.sound(&[23; 50_000]);
    assert_eq!(third.text(), expected("hi-IN", &[23; 50_000]));
    assert_eq!(second.text(), expected("en-US", &[22; 50_000]));
    assert_eq!(first.text(), expected("en-US", &[21; 50_000]));
    // Only one model stays in the memory.
    wait_until_gone(&place.helpers()[0]);
}

#[test]
fn the_helper_ends_with_the_app_even_while_it_loads() {
    for (order, busy) in [("never", true), ("nothing", false)] {
        let place = Place::new();
        let folder = place.of(english());
        fs::write(folder.join(order), "").unwrap();
        let mut helper = Command::new(PROGRAM)
            .arg(HELPER)
            .arg(&folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        while place.helpers().is_empty() {
            std::thread::sleep(Duration::from_millis(5));
        }
        // Like the end of an app that was killed.
        drop(helper.stdin.take());
        let begin = Instant::now();
        while helper.try_wait().unwrap().is_none() {
            assert!(begin.elapsed() < PATIENCE, "it still runs, busy: {busy}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[test]
fn ending_the_app_part_ends_the_helper() {
    let place = Place::new();
    let limits = Limits {
        idle: PATIENCE * 10,
        ..LIMITS
    };
    let speech = Speech::with(PROGRAM, limits);
    let said = listen(&speech, &place, "en-US");
    said.sound(&[7]);
    assert_eq!(said.text(), expected("en-US", &[7]));
    let helpers = place.helpers();
    assert!(runs(&helpers[0]));
    drop(speech);
    wait_until_gone(&helpers[0]);
}

#[test]
fn a_word_never_gets_into_a_log_by_printing_what_was_heard() {
    let secret = "correct horse";
    for heard in [Heard::SoFar(secret.into()), Heard::Final(secret.into())] {
        let printed = format!("{heard:?} {heard:#?}");
        assert!(!printed.contains("horse"), "{printed}");
    }
}

#[test]
fn a_build_without_the_engine_says_that_it_cannot_load_a_model() {
    // With the engine, the files of this test are no model either.
    let place = Place::new();
    let speech = Speech::with(env!("CARGO_BIN_EXE_try-speech-helper"), LIMITS);
    let said = listen(&speech, &place, "en-US");
    assert_eq!(said.end(), (Heard::Lost(Lost::CannotLoad), vec![]));
}
