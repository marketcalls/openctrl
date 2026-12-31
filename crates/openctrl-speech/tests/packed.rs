//! What the app brings along to understand speech, in a real helper. Nothing here runs by itself, because the files are not in
//! the repository:
//!
//!     cargo run -p openctrl-speech --example packed-files -- target/tools/speech
//!     cargo test -p openctrl-speech --test packed -- --ignored --nocapture
//!
//! `OPENCTRL_PACKED_SPEECH` names another folder with them, such as the one in a finished app. `OPENCTRL_SPEECH_CLIPS` is a
//! folder with recordings and a "list.tsv" that has the file, the language and the sentence in each line. Prints how many of
//! the English ones came out right, how long it took and how much memory the helper had.
#![allow(
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test ends when something is missing"
)]

mod sounds;

use openctrl_speech::{Heard, Installed, Language, Speech, Store};
use sounds::{
    AS_SPOKEN, AT_ONCE, recognize, samples, speech,
    understands_a_clip_and_is_silent_when_nobody_speaks,
};
use std::path::{Path, PathBuf};
use std::process::{Command, id};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

/// At the same time, each with a helper of its own.
const LISTENERS: usize = 4;

fn packed() -> Installed {
    let usual = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tools/speech");
    let folder = env::var_os("OPENCTRL_PACKED_SPEECH").map_or(usual, PathBuf::from);
    let store = Store::new(folder.join("nothing")).with_packed(&folder);
    let ready = store.ready_for(Language::read("en-IN").unwrap());
    ready.unwrap_or_else(|| panic!("nothing in {}, see the top of this file", folder.display()))
}

#[test]
#[ignore = "needs the files that the app brings along"]
fn the_packed_model_understands_a_clip_and_is_silent_when_nobody_speaks() {
    let folder = { tempfile::Builder::new() }
        .prefix("Größe हिंदी ")
        .tempdir()
        .unwrap();
    let clip = folder.path().join("clip.wav");
    understands_a_clip_and_is_silent_when_nobody_speaks(&packed(), &clip);
}

/// One sentence and what became of it.
struct Clip {
    sound: Vec<f32>,
    sentence: String,
}

struct Result {
    sentence: String,
    text: String,
    /// From the start of a new helper until it listened, for the first clip.
    ready: Option<Duration>,
    /// From the end of the sound to the text.
    took: Duration,
    /// Of the helper, in kilobytes.
    memory: Option<u64>,
}

#[test]
#[ignore = "needs the files that the app brings along, and recordings"]
fn the_packed_model_understands_commands() {
    let folder = env::var_os("OPENCTRL_SPEECH_CLIPS").expect("the folder with the recordings");
    let folder = PathBuf::from(folder);
    let list = fs::read_to_string(folder.join("list.tsv")).unwrap();
    let clips = list.lines().filter_map(|line| {
        let [file, "en", sentence] = line.split('\t').collect::<Vec<_>>()[..] else {
            return None;
        };
        Some(Clip {
            sound: samples(&folder.join(file)),
            sentence: sentence.into(),
        })
    });
    let clips: Vec<Clip> = clips.collect();
    let model = packed();
    let share = clips.len().div_ceil(LISTENERS).max(1);
    let mut results: Vec<Result> = thread::scope(|scope| {
        let listeners = clips
            .chunks(share)
            .map(|clips| scope.spawn(|| listen(&model, clips)));
        let listeners: Vec<_> = listeners.collect();
        let results = listeners.into_iter().flat_map(|it| it.join().unwrap());
        results.collect()
    });
    assert_eq!(results.len(), clips.len());
    let right = |result: &&Result| plain(&result.text) == plain(&result.sentence);
    for wrong in results.iter().filter(|result| !right(result)) {
        println!("said: {}\nread: {}", wrong.sentence, wrong.text);
    }
    let (count, of) = (results.iter().filter(right).count(), results.len());
    println!("{count} of {of} right");
    let ready: Vec<_> = results.iter().filter_map(|result| result.ready).collect();
    println!("from the start of a helper until it listens: {ready:.0?}");
    let memory = results.iter().filter_map(|result| result.memory).max();
    println!(
        "most memory of one helper: {} MB",
        memory.unwrap_or(0) / 1000
    );
    results.sort_by_key(|result| result.took);
    let (middle, longest) = (results[of / 2].took, results[of - 1].took);
    println!("from the end of the sound to the text: {middle:.0?}, at most {longest:.0?}");
    assert!(count * 10 >= of * 8, "too few");
}

fn listen(model: &Installed, clips: &[Clip]) -> Vec<Result> {
    let speech: Speech = speech();
    let english = Language::read("en-IN").unwrap();
    let begin = Instant::now();
    recognize(&speech, model, english, &[], AT_ONCE);
    let mut ready = Some(begin.elapsed());
    let results = clips.iter().map(|clip| {
        let (all, took) = recognize(&speech, model, english, &clip.sound, AS_SPOKEN);
        let text = match all.last() {
            Some(Heard::Final(text)) => text.clone(),
            other => panic!("{other:?}"),
        };
        Result {
            sentence: clip.sentence.clone(),
            text,
            ready: ready.take(),
            took,
            memory: memory(),
        }
    });
    results.collect()
}

/// Of the largest helper of this test. Nothing on a system that says it in another way.
fn memory() -> Option<u64> {
    let list = Command::new("ps")
        .args(["-axo", "ppid=,rss="])
        .output()
        .ok()?;
    let list = String::from_utf8(list.stdout).ok()?;
    let ours = list.lines().filter_map(|line| {
        let (parent, size) = line.trim().split_once(char::is_whitespace)?;
        (parent == id().to_string()).then(|| size.trim().parse().ok())?
    });
    ours.max()
}

/// Only the words, because nobody says a comma or a capital letter.
fn plain(text: &str) -> Vec<String> {
    let text = text.to_lowercase().replace('\'', "");
    let words = text.split(|letter: char| !letter.is_alphanumeric());
    words
        .filter(|word| !word.is_empty())
        .map(String::from)
        .collect()
}
