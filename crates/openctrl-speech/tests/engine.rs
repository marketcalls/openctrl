//! The real engine with the real English model, in a real helper. Nothing here runs by itself, because the model is 463 MB:
//!
//!     export OPENCTRL_SPEECH_FOLDER=FOLDER
//!     cargo test -p openctrl-speech --features engine --test engine -- --ignored --nocapture
//!
//! The model is loaded into FOLDER if it is not there. The voice of the system reads a sentence into a file, so nothing is
//! heard. Prints how long it took, and none of the texts are from a person.
#![cfg(feature = "engine")]

use openctrl_speech::{
    Cancel, Heard, Installed, Language, Limits, MODELS_ADDRESS, Model, SAMPLES_A_SECOND, Speech,
    Store,
};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use std::{env, fs};

const SENTENCE: &str =
    "Please remind me to water the plants tomorrow morning, and call my sister in the evening.";
const PATIENCE: Duration = Duration::from_secs(120);
/// How long to wait after each 0.1 s of sound.
const AT_ONCE: Duration = Duration::ZERO;
const AS_SPOKEN: Duration = Duration::from_millis(100);

fn folder() -> PathBuf {
    let folder = env::var_os("OPENCTRL_SPEECH_FOLDER");
    folder
        .expect("OPENCTRL_SPEECH_FOLDER says where the model is")
        .into()
}

fn english() -> Installed {
    let store = Store::new(folder(), MODELS_ADDRESS);
    let model = Model::from_id("english-1").unwrap();
    store.load(model, &Cancel::default(), &mut |_| {}).unwrap()
}

fn speech() -> Speech {
    Speech::with(env!("CARGO_BIN_EXE_try-speech-helper"), Limits::default())
}

/// Lets the system read the sentence into a file.
fn read_aloud(file: &Path) {
    let status = if cfg!(target_os = "macos") {
        Command::new("say")
            .args(["--data-format=LEI16@16000", "-o"])
            .arg(file)
            .arg(SENTENCE)
            .status()
    } else {
        let script = "Add-Type -AssemblyName System.Speech; \
             $voice = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
             $format = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, 'Sixteen', 'Mono'); \
             $voice.SetOutputToWaveFile($env:CLIP, $format); \
             $voice.Speak($env:SENTENCE); \
             $voice.Dispose()";
        let mut shell = Command::new("powershell");
        shell.args(["-NoProfile", "-NonInteractive", "-Command", script]);
        shell.env("CLIP", file).env("SENTENCE", SENTENCE).status()
    };
    assert!(status.unwrap().success());
}

/// The samples of a file with one channel of 16 bits.
fn samples(file: &Path) -> Vec<f32> {
    let bytes = fs::read(file).unwrap();
    let number = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let mut at = 12;
    while &bytes[at..at + 4] != b"data" {
        if &bytes[at..at + 4] == b"fmt " {
            assert_eq!(bytes[at + 10..at + 12], [1, 0], "one channel");
            assert_eq!(number(at + 12), SAMPLES_A_SECOND);
            assert_eq!(bytes[at + 22..at + 24], [16, 0], "bits");
        }
        at += 8 + number(at + 4).next_multiple_of(2);
    }
    let sound = &bytes[at + 8..][..number(at + 4)];
    let sound = sound
        .as_chunks()
        .0
        .iter()
        .map(|two| i16::from_le_bytes(*two));
    sound.map(|sample| f32::from(sample) / 32_768.0).collect()
}

fn words(text: &str) -> Vec<String> {
    let letters = |word: &str| {
        word.chars()
            .filter(|letter| letter.is_alphanumeric())
            .collect()
    };
    text.to_lowercase().split(' ').map(letters).collect()
}

/// Everything that was said about a sound, and the time from its end to the final text.
fn recognize(
    speech: &Speech,
    model: &Installed,
    sound: &[f32],
    piece: Duration,
) -> (Vec<Heard>, Duration) {
    let (tell, heard) = channel();
    let language = Language::read("en-US").unwrap();
    let recording = speech.listen(model, language, move |what| {
        let _ = tell.send(what);
    });
    let mut all = vec![heard.recv_timeout(PATIENCE).unwrap()];
    for samples in sound.chunks(1600) {
        recording.hear(samples);
        std::thread::sleep(piece);
    }
    recording.finish();
    let end = Instant::now();
    while let Ok(what) = heard.recv_timeout(PATIENCE) {
        all.push(what);
    }
    (all, end.elapsed())
}

#[test]
#[ignore = "needs the model"]
fn the_real_engine_understands_a_clip_and_is_silent_when_nobody_speaks() {
    let model = english();
    let clip = folder().join("clip.wav");
    read_aloud(&clip);
    let sound = samples(&clip);
    let speech = speech();
    let begin = Instant::now();
    recognize(&speech, &model, &[], AT_ONCE);
    println!("loading the model: {:.2?}", begin.elapsed());
    for (how, piece) in [("at once", AT_ONCE), ("as it is spoken", AS_SPOKEN)] {
        let (all, took) = recognize(&speech, &model, &sound, piece);
        let seconds = sound.len() as f32 / 16_000.0;
        println!("{seconds:.1} s of sound {how}, from its end to the text: {took:.2?}");
        let Some(Heard::Final(text)) = all.last() else {
            panic!("{:?}", all.last());
        };
        assert_eq!(words(text), words(SENTENCE), "{text}");
        let early = all.iter().filter_map(|heard| match heard {
            Heard::SoFar(text) => Some(text),
            _ => None,
        });
        let early: Vec<&String> = early.collect();
        assert!(early.len() > 3, "the words came only at the end: {early:?}");
        // A person reads them while they come, so what is there stays.
        let stays = |two: &[&String]| two[1].starts_with(two[0].as_str());
        assert!(early.windows(2).all(stays), "{early:?}");
    }
    for (name, sound) in quiet() {
        let (all, _) = recognize(&speech, &model, &sound, AT_ONCE);
        assert_eq!(all, [Heard::Ready, Heard::Final(String::new())], "{name}");
    }
    loads_from_a_folder_with_a_name_in_another_script(&model);
}

/// Eight seconds each without a voice.
fn quiet() -> Vec<(&'static str, Vec<f32>)> {
    let sound =
        |sample: &mut dyn FnMut(usize) -> f32| (0..128_000).map(sample).collect::<Vec<f32>>();
    let mut number = 1_u32;
    let mut noise = move || {
        number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (number as f32 / u32::MAX as f32) * 2.0 - 1.0
    };
    let hum = |at: usize| (at as f32 * 50.0 * std::f32::consts::TAU / 16_000.0).sin() * 0.1;
    let mut low = 0.0;
    vec![
        ("nothing", Vec::new()),
        ("silence", sound(&mut |_| 0.0)),
        ("a quiet room", sound(&mut |_| noise() * 0.002)),
        ("loud noise", sound(&mut |_| noise() * 0.1)),
        ("a hum", sound(&mut |at| hum(at))),
        (
            "a fan",
            sound(&mut |_| {
                low = low * 0.95 + noise() * 0.05;
                low * 0.5
            }),
        ),
        (
            "a tap",
            sound(&mut |at| if at % 128_000 == 4_000 { 0.8 } else { 0.0 }),
        ),
    ]
}

/// On Windows the name of a person is often part of the path, with letters that no old program expects.
fn loads_from_a_folder_with_a_name_in_another_script(place: &Installed) {
    let parent = folder().join("Größe हिंदी 名前");
    fs::create_dir_all(&parent).unwrap();
    // Moved and not copied, because it is large.
    let other = parent.join("english-1");
    fs::rename(place.folder(), &other).unwrap();
    let store = Store::new(&parent, "");
    let model = store.installed(place.model());
    let result = model.map(|model| recognize(&speech(), &model, &[0.0; 1600], AT_ONCE).0);
    fs::rename(&other, place.folder()).unwrap();
    fs::remove_dir(&parent).unwrap();
    assert_eq!(result.unwrap(), [Heard::Ready, Heard::Final(String::new())]);
}
