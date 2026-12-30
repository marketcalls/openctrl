//! The engine behind the feature "engine". It prints about its work, so only a helper may load it, whose output nobody sees.

use super::{Engine, Hearing};
use crate::SAMPLES_A_SECOND;
use crate::language::Language;
use sherpa_onnx::{
    OnlineModelConfig, OnlineRecognizer, OnlineRecognizerConfig, OnlineStream,
    OnlineTransducerModelConfig,
};
use std::path::Path;
use std::thread::available_parallelism;

/// More did not make it faster when it was measured.
const MOST_THREADS: usize = 4;

struct Sherpa(OnlineRecognizer);

struct Sound<'a> {
    recognizer: &'a OnlineRecognizer,
    stream: OnlineStream,
    words: String,
}

/// Nothing if the files are no model, or if there is too little memory.
pub fn load(folder: &Path) -> Option<Box<dyn Engine>> {
    let file = |name| folder.join(name).to_str().map(String::from);
    let threads = available_parallelism().map_or(1, |count| count.get().min(MOST_THREADS));
    let config = OnlineRecognizerConfig {
        model_config: OnlineModelConfig {
            transducer: OnlineTransducerModelConfig {
                encoder: Some(file("encoder.int8.onnx")?),
                decoder: Some(file("decoder.int8.onnx")?),
                joiner: Some(file("joiner.int8.onnx")?),
            },
            tokens: Some(file("tokens.txt")?),
            num_threads: threads as i32,
            ..OnlineModelConfig::default()
        },
        ..OnlineRecognizerConfig::default()
    };
    let recognizer = OnlineRecognizer::create(&config)?;
    Some(Box::new(Sherpa(recognizer)))
}

impl Engine for Sherpa {
    fn start(&self, language: &Language, _: &[String]) -> Box<dyn Hearing + '_> {
        let stream = self.0.create_stream();
        // The English model ignores it. The other one makes more mistakes when it has to guess, and its makers name no English
        // of India.
        let code = match language.code {
            "en-IN" => "en-US",
            code => code,
        };
        stream.set_option("language", code);
        Box::new(Sound {
            recognizer: &self.0,
            stream,
            words: String::new(),
        })
    }
}

impl Sound<'_> {
    /// It works in steps of about half a second, so most of the time there is nothing to do yet.
    fn work(&mut self) -> Option<()> {
        let mut changed = false;
        while self.recognizer.is_ready(&self.stream) {
            self.recognizer.decode(&self.stream);
            changed = true;
        }
        if changed {
            self.words = self.recognizer.get_result(&self.stream)?.text;
        }
        Some(())
    }
}

impl Hearing for Sound<'_> {
    fn hear(&mut self, samples: &[f32]) -> Option<String> {
        self.stream
            .accept_waveform(SAMPLES_A_SECOND as i32, samples);
        self.work()?;
        Some(self.words.clone())
    }

    fn finish(mut self: Box<Self>) -> Option<String> {
        self.stream.input_finished();
        self.work()?;
        Some(self.words)
    }
}
