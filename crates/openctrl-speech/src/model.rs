//! What can be loaded, and where from.

use crate::language::{LANGUAGES, Language};
use crate::small::SMALL;

/// Where the large models are published now. The only place that changes when openctrl has its own copy.
const MODELS: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models";

/// One file to load, and what is taken out of it.
#[derive(Debug)]
pub struct Package {
    /// The address without the name of the archive.
    pub(crate) from: &'static str,
    pub(crate) archive: &'static str,
    /// Exactly as many bytes as have to be loaded.
    pub(crate) size: u64,
    pub(crate) sha256: &'static str,
    pub(crate) packed: Packed,
    /// Everything else in the archive stays there.
    pub(crate) files: &'static [&'static str],
    /// How much space the files need, a little more than exactly.
    pub(crate) unpacked: u64,
    /// Files of our own that belong next to them.
    pub(crate) texts: &'static [(&'static str, &'static str)],
}

/// How the files are in the archive.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Packed {
    /// In this folder of a ".tar.bz2".
    Folder(&'static str),
    /// A ".gz" is one file and nothing else.
    Alone,
}

/// Which engine a model is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// In every build. The model is one file, and it needs [`DETECTOR`](crate::small::DETECTOR).
    Small,
    /// Behind the feature "engine", and more than ten times as large to load.
    Large,
}

/// What recognizes speech.
#[derive(Debug)]
pub struct Model {
    /// For the name of its folder and for the helper.
    pub id: &'static str,
    pub name: &'static str,
    /// What the person should see before loading it: the maker and the license.
    pub license: &'static str,
    pub kind: Kind,
    pub(crate) package: Package,
    /// By code.
    pub(crate) languages: &'static [&'static str],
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
pub static LARGE: [Model; 2] = [
    Model {
        id: "english-1",
        name: "Nemotron Speech Streaming 0.6B",
        license: "Licensed by NVIDIA Corporation under the NVIDIA Open Model License",
        kind: Kind::Large,
        package: Package {
            from: MODELS,
            archive: "sherpa-onnx-nemotron-speech-streaming-en-0.6b-560ms-int8-2026-04-25.tar.bz2",
            size: 463_945_051,
            sha256: "78e2b79fcf7271553a74402a76b771b09ea40117a39566a79f52235b23db6358",
            packed: Packed::Folder(
                "sherpa-onnx-nemotron-speech-streaming-en-0.6b-560ms-int8-2026-04-25",
            ),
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
        languages: &["en-US", "en-IN", "en-GB"],
    },
    Model {
        id: "languages-1",
        name: "Nemotron 3.5 ASR Streaming 0.6B",
        license: "From NVIDIA Corporation, under the OpenMDW License Agreement 1.1",
        kind: Kind::Large,
        package: Package {
            from: MODELS,
            archive: "sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11.tar.bz2",
            size: 475_271_763,
            sha256: "c6bf5e0df765f9d5b43bc9e0536d4b4b3e7d40bdf5ecf13e45f134c51c05ae3a",
            packed: Packed::Folder(
                "sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11",
            ),
            files: FILES,
            // The maker lists 682 MB. More room, because nobody has unpacked this archive with this code yet.
            unpacked: 750_000_000,
            texts: &[("LICENSE", include_str!("../licenses/openmdw-1.1.txt"))],
        },
        languages: &[
            "en-US", "en-IN", "en-GB", "ar-AR", "bg-BG", "zh-CN", "hr-HR", "cs-CZ", "da-DK",
            "nl-NL", "et-EE", "fi-FI", "fr-FR", "fr-CA", "de-DE", "hi-IN", "hu-HU", "it-IT",
            "ja-JP", "ko-KR", "nb-NO", "pl-PL", "pt-BR", "pt-PT", "ro-RO", "ru-RU", "sk-SK",
            "es-ES", "es-US", "sv-SE", "tr-TR", "uk-UA", "vi-VN",
        ],
    },
];

/// Everything that can be loaded, the small ones first.
pub fn all() -> impl Iterator<Item = &'static Model> {
    SMALL.iter().chain(&LARGE)
}

/// In the order in which one of those that are here is chosen. Whoever loaded a large one wants to use it.
pub fn wanted_first() -> impl Iterator<Item = &'static Model> {
    LARGE.iter().chain(&SMALL)
}

impl Model {
    /// The one for whoever has chosen nothing: a small one, where there is one that knows the language.
    pub fn best_for(language: &Language) -> &'static Model {
        let mut known = all().filter(|model| model.knows(language));
        known.next().unwrap_or(&LARGE[1])
    }

    /// The large one beside a small one, for whoever wants to try whether it understands them better.
    pub fn larger_for(language: &Language) -> Option<&'static Model> {
        let small = Model::best_for(language).kind == Kind::Small;
        let mut large = LARGE.iter().filter(|model| model.knows(language));
        large.next().filter(|_| small)
    }

    pub fn from_id(id: &str) -> Option<&'static Model> {
        all().find(|model| model.id == id)
    }

    /// Where it is loaded from, without the name of the file.
    pub fn address(&self) -> &'static str {
        self.package.from
    }

    /// In bytes, for the button that loads it.
    pub fn size(&self) -> u64 {
        self.package.size
    }

    pub fn languages(&self) -> impl Iterator<Item = &'static Language> {
        LANGUAGES.iter().filter(|language| self.knows(language))
    }

    pub fn knows(&self, language: &Language) -> bool {
        self.languages.contains(&language.code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn language(code: &str) -> &'static Language {
        Language::read(code).unwrap()
    }

    #[test]
    fn whoever_has_chosen_nothing_gets_a_small_one() {
        let id = |code| Model::best_for(language(code)).id;
        for code in ["en-US", "en-IN", "en-GB", "es-ES"] {
            assert_eq!(id(code), "small-en-es-it-pt");
        }
        assert_eq!(id("hi-IN"), "small-hi-mr-ur");
        assert_eq!(id("ta-IN"), "small-ta-te-kn-ml");
        assert_eq!(id("bn-IN"), "small-bn");
        assert_eq!(id("as-IN"), "small-gu-bn-pa-si-or-as");
        assert_eq!(id("de-DE"), "small-fr-de");
        // No small one that we know the hash of knows these.
        assert_eq!(id("pl-PL"), "languages-1");
        assert_eq!(id("zh-CN"), "languages-1");
    }

    #[test]
    fn a_large_one_is_offered_only_beside_a_small_one() {
        let id = |code| Model::larger_for(language(code)).map(|model| model.id);
        assert_eq!(id("en-IN"), Some("english-1"));
        assert_eq!(id("hi-IN"), Some("languages-1"));
        assert_eq!(id("ta-IN"), None, "no large one knows it");
        assert_eq!(id("pl-PL"), None, "it is the only one already");
    }

    #[test]
    fn every_language_has_a_model_and_every_model_only_languages_that_we_know() {
        for language in &LANGUAGES {
            assert!(all().any(|model| model.knows(language)), "{language:?}");
        }
        for model in all() {
            assert_eq!(
                model.languages().count(),
                model.languages.len(),
                "{}",
                model.id
            );
        }
    }

    #[test]
    fn one_file_for_several_languages_is_loaded_only_once() {
        for codes in [
            &["hi-IN", "mr-IN", "ur-IN"][..],
            &["ta-IN", "te-IN", "kn-IN", "ml-IN"],
        ] {
            let ids = codes.iter().map(|code| Model::best_for(language(code)).id);
            assert_eq!(ids.collect::<HashSet<_>>().len(), 1, "{codes:?}");
        }
    }

    #[test]
    fn no_two_models_share_a_folder_or_a_file() {
        let ids: HashSet<_> = all().map(|model| model.id).collect();
        let hashes: HashSet<_> = all().map(|model| model.package.sha256).collect();
        assert_eq!((ids.len(), hashes.len()), (all().count(), all().count()));
        assert!(hashes.iter().all(|hash| hash.len() == 64));
    }

    #[test]
    fn whoever_has_only_the_model_for_many_languages_can_speak_english_too() {
        assert!(LARGE.iter().all(|model| model.knows(language("en-US"))));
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
        for model in &SMALL {
            let text = text(model, "LICENSE");
            for part in [
                "Apache License\n",
                "Copyright (c) 2020-present Silero Team",
                "https://huggingface.co/datasets/espnet/yodas3",
                "https://creativecommons.org/licenses/by/3.0/",
            ] {
                assert!(text.contains(part), "{}: {part}", model.id);
            }
        }
    }
}
