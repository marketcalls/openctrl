//! Sounds for the tests with a real engine, and what a real helper makes of them. No text here is from a person.
#![allow(
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test ends when something is missing"
)]
#![allow(dead_code)] // no test needs all of it

use openctrl_speech::{Heard, Installed, Language, Limits, SAMPLES_A_SECOND, Speech};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

pub const SENTENCE: &str =
    "Please remind me to water the plants tomorrow morning, and call my sister in the evening.";
const PATIENCE: Duration = Duration::from_secs(120);
/// How long to wait after each 0.1 s of sound.
pub const AT_ONCE: Duration = Duration::ZERO;
pub const AS_SPOKEN: Duration = Duration::from_millis(100);

pub fn speech() -> Speech {
    Speech::with(env!("CARGO_BIN_EXE_try-speech-helper"), Limits::default())
}

/// Lets the system read the sentence into a file.
pub fn read_aloud(file: &Path) {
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
pub fn samples(file: &Path) -> Vec<f32> {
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

pub fn words(text: &str) -> Vec<String> {
    let letters = |word: &str| {
        word.chars()
            .filter(|letter| letter.is_alphanumeric())
            .collect()
    };
    text.to_lowercase().split(' ').map(letters).collect()
}

/// Everything that was said about a sound, and the time from its end to the final text.
pub fn recognize(
    speech: &Speech,
    model: &Installed,
    language: &'static Language,
    sound: &[f32],
    piece: Duration,
) -> (Vec<Heard>, Duration) {
    let (tell, heard) = channel();
    let recording = speech.listen(model, language, &[], move |what| {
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

/// It understands the sentence of the system, and nothing where nobody speaks.
pub fn understands_a_clip_and_is_silent_when_nobody_speaks(model: &Installed, clip: &Path) {
    let english = Language::read("en-US").unwrap();
    read_aloud(clip);
    let sound = samples(clip);
    let speech = speech();
    let begin = Instant::now();
    recognize(&speech, model, english, &[], AT_ONCE);
    println!("loading the model: {:.2?}", begin.elapsed());
    for (how, piece) in [("at once", AT_ONCE), ("as it is spoken", AS_SPOKEN)] {
        let (all, took) = recognize(&speech, model, english, &sound, piece);
        let seconds = sound.len() as f32 / 16_000.0;
        println!("{seconds:.1} s of sound {how}, from its end to the text: {took:.2?}");
        let Some(Heard::Final(text)) = all.last() else {
            panic!("{:?}", all.last());
        };
        assert_eq!(words(text), words(SENTENCE), "{text}");
        let early = all.iter().filter(|heard| matches!(heard, Heard::SoFar(_)));
        let early = early.count();
        assert!(early > 3, "the words came only at the end: {early}");
    }
    for (name, sound) in quiet() {
        let (all, _) = recognize(&speech, model, english, &sound, AT_ONCE);
        assert_eq!(all, [Heard::Ready, Heard::Final(String::new())], "{name}");
    }
}

/// Eight seconds each without a voice.
pub fn quiet() -> Vec<(&'static str, Vec<f32>)> {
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
