//! What can be loaded, and where from.

use crate::language::{LANGUAGES, Language};

/// Where the models are published now. The only place that changes when openctrl has its own copy.
pub const MODELS: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models";

/// One file to load, and what is taken out of it.
#[derive(Debug)]
pub struct Package {
    pub(crate) archive: &'static str,
    /// Exactly as many bytes as have to be loaded.
    pub(crate) size: u64,
    pub(crate) sha256: &'static str,
    /// The folder in the archive.
    pub(crate) inside: &'static str,
    /// Everything else in the archive stays there.
    pub(crate) files: &'static [&'static str],
    /// How much space the files need, a little more than exactly.
    pub(crate) unpacked: u64,
    /// Files of our own that belong next to them.
    pub(crate) texts: &'static [(&'static str, &'static str)],
}

/// What recognizes speech.
#[derive(Debug)]
pub struct Model {
    /// For the name of its folder and for the helper.
    pub id: &'static str,
    pub name: &'static str,
    /// What the person should see before loading it: the maker and the license.
    pub license: &'static str,
    pub(crate) package: Package,
    knows: fn(&Language) -> bool,
}

const FILES: &[&str] = &[
    "encoder.int8.onnx",
    "decoder.int8.onnx",
    "joiner.int8.onnx",
    "tokens.txt",
    // Says where the model comes from, and the license wants that kept.
    "README.md",
];

/// The best one for a language comes first.
pub static ALL: [Model; 2] = [
    Model {
        id: "english-1",
        name: "Nemotron Speech Streaming 0.6B",
        license: "Licensed by NVIDIA Corporation under the NVIDIA Open Model License",
        package: Package {
            archive: "sherpa-onnx-nemotron-speech-streaming-en-0.6b-560ms-int8-2026-04-25.tar.bz2",
            size: 463_945_051,
            sha256: "78e2b79fcf7271553a74402a76b771b09ea40117a39566a79f52235b23db6358",
            inside: "sherpa-onnx-nemotron-speech-streaming-en-0.6b-560ms-int8-2026-04-25",
            files: FILES,
            unpacked: 665_000_000,
            texts: &[
                ("LICENSE", include_str!("../licenses/nemotron-english.txt")),
                (
                    "Notice",
                    "Licensed by NVIDIA Corporation under the NVIDIA Open Model License\n",
                ),
            ],
        },
        knows: Language::is_english,
    },
    Model {
        id: "languages-1",
        name: "Nemotron 3.5 ASR Streaming 0.6B",
        license: "From NVIDIA Corporation, under the OpenMDW License Agreement 1.1",
        package: Package {
            archive: "sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11.tar.bz2",
            size: 475_271_763,
            sha256: "c6bf5e0df765f9d5b43bc9e0536d4b4b3e7d40bdf5ecf13e45f134c51c05ae3a",
            inside: "sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11",
            files: FILES,
            // The maker lists 682 MB. More room, because nobody has unpacked this archive with this code yet.
            unpacked: 750_000_000,
            texts: &[("LICENSE", include_str!("../licenses/openmdw-1.1.txt"))],
        },
        knows: |_| true,
    },
];

impl Model {
    /// The one that makes the fewest mistakes in this language.
    pub fn best_for(language: &Language) -> &'static Model {
        let mut known = ALL.iter().filter(|model| model.knows(language));
        known.next().unwrap_or(&ALL[1])
    }

    pub fn from_id(id: &str) -> Option<&'static Model> {
        ALL.iter().find(|model| model.id == id)
    }

    /// In bytes, for the button that loads it.
    pub fn size(&self) -> u64 {
        self.package.size
    }

    pub fn languages(&self) -> impl Iterator<Item = &'static Language> {
        let knows = self.knows;
        LANGUAGES.iter().filter(move |language| knows(language))
    }

    pub fn knows(&self, language: &Language) -> bool {
        (self.knows)(language)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_and_other_languages_get_the_model_that_was_measured_best() {
        let id = |code| Model::best_for(Language::read(code).unwrap()).id;
        assert_eq!(id("en-IN"), "english-1");
        assert_eq!(id("en-GB"), "english-1");
        assert_eq!(id("hi-IN"), "languages-1");
        assert_eq!(id("de-DE"), "languages-1");
    }

    #[test]
    fn whoever_has_only_the_model_for_many_languages_can_speak_english_too() {
        let english = Language::read("en-US").unwrap();
        assert!(ALL.iter().all(|model| model.knows(english)));
        assert_eq!(ALL[1].languages().count(), LANGUAGES.len());
    }

    #[test]
    fn every_model_comes_with_the_license_that_it_asks_for() {
        let text = |model: &Model, name| {
            let texts = model.package.texts.iter();
            let mut found = texts.filter(|(known, _)| *known == name);
            found.next().map(|(_, text)| *text).unwrap_or_default()
        };
        let english = Model::from_id("english-1").unwrap();
        assert!(text(english, "LICENSE").starts_with("NVIDIA Open Model License Agreement"));
        let notice = "Licensed by NVIDIA Corporation under the NVIDIA Open Model License";
        assert_eq!(text(english, "Notice").trim(), notice);
        let languages = Model::from_id("languages-1").unwrap();
        assert!(text(languages, "LICENSE").starts_with("OpenMDW License Agreement, version 1.1"));
    }
}
