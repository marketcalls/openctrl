//! A helper with an engine that only counts, and that breaks on request.
#![allow(clippy::unwrap_used, reason = "a test ends when something is missing")]

use openctrl_speech::{Engine, Hearing, Language, serve};
use std::fs::File;
use std::hash::{DefaultHasher, Hasher};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;
use std::{env, process, thread};

/// As the first sample of a sound.
const CRASH: i16 = 1001;
const HANG: i16 = 1002;
const NONSENSE: i16 = 1003;
const THINKS: i16 = 1004;
const ENDS: i16 = 1005;

struct Fake;

struct Sound {
    language: String,
    count: usize,
    hash: DefaultHasher,
    finished: Option<bool>,
}

impl Engine for Fake {
    fn start(&self, language: &Language, names: &[String]) -> Box<dyn Hearing + '_> {
        Box::new(Sound {
            language: [&[language.code.to_string()], names].concat().join(" "),
            count: 0,
            hash: DefaultHasher::new(),
            finished: None,
        })
    }
}

impl Hearing for Sound {
    fn hear(&mut self, samples: &[f32]) -> Option<String> {
        let samples: Vec<i16> = samples.iter().map(|one| (one * 32_768.0) as i16).collect();
        match samples.first() {
            Some(&CRASH) => process::abort(),
            Some(&HANG) => thread::sleep(Duration::from_secs(600)),
            Some(&NONSENSE) => {
                let _ = std::io::stdout().write_all(b"warning: something is odd\n");
                let _ = std::io::stdout().flush();
            }
            Some(&THINKS) => self.finished = Some(false),
            Some(&ENDS) => self.finished = Some(true),
            _ => {}
        }
        // The quiet around the recording is not of interest here.
        for sample in samples.into_iter().filter(|sample| *sample != 0) {
            self.count += 1;
            self.hash.write_i16(sample);
        }
        let hash = self.hash.clone().finish();
        let words = [&self.language, &self.count.to_string(), &hash.to_string()];
        Some(words.map(String::as_str).join(" "))
    }

    fn finished(&mut self) -> Option<bool> {
        self.finished.take()
    }

    fn finish(self: Box<Self>) -> Option<String> {
        let mut last = self;
        last.hear(&[])
    }
}

fn main() {
    let folder = PathBuf::from(env::args_os().nth(2).expect("the folder of the model"));
    // Locked as long as this process lives, however it ends.
    let alive = File::create(folder.join(format!("alive-{}", process::id()))).unwrap();
    alive.lock().unwrap();
    let more = env::args().skip(3).map(|file| file + "\n");
    std::fs::write(folder.join("arguments"), more.collect::<String>()).unwrap();
    serve(move || {
        if folder.join("never").exists() {
            thread::sleep(Duration::from_secs(600));
        }
        while folder.join("wait").exists() {
            thread::sleep(Duration::from_millis(5));
        }
        (!folder.join("broken").exists()).then(|| Box::new(Fake) as Box<dyn Engine>)
    });
}
