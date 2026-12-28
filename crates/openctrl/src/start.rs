//! What the words after `openctrl` mean.

use crate::update::FAILED;
use openctrl_ui::Options;
use openctrl_update::UPDATED;
use std::path::PathBuf;

pub const HELP: &str = "\
Use: openctrl [--events]
     openctrl --permissions [--watch]";

#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    App(Options),
    /// By the old version, which waits for signs in this folder.
    Updated(Options, PathBuf),
    /// By itself, after a new version did not run.
    UpdateFailed(Options),
    Permissions {
        watch: bool,
    },
    /// By the benchmark, which answers the questions. Only a build for it can be started like this.
    #[cfg(feature = "benchmark")]
    Benchmark {
        options: Options,
        /// Its own saved tasks, never those of the person.
        forget: bool,
    },
}

impl Start {
    pub fn read(words: impl Iterator<Item = String>) -> Result<Start, String> {
        let mut options = Options { events: false };
        let (mut permissions, mut watch) = (false, false);
        let (mut updated, mut failed) = (None, false);
        #[cfg(feature = "benchmark")]
        let (mut benchmark, mut forget) = (false, false);
        let mut words = words;
        while let Some(word) = words.next() {
            match word.as_str() {
                "--events" => options.events = true,
                "--permissions" => permissions = true,
                "--watch" => watch = true,
                UPDATED => {
                    let folder = words.next();
                    updated = Some(folder.ok_or_else(|| format!("{UPDATED} needs a folder"))?);
                }
                FAILED => failed = true,
                #[cfg(feature = "benchmark")]
                "--benchmark" => benchmark = true,
                #[cfg(feature = "benchmark")]
                "--forget-tasks" => forget = true,
                _ => return Err(format!("Unknown: {word}")),
            }
        }
        #[cfg(feature = "benchmark")]
        if benchmark {
            let options = Options { events: true };
            return Ok(Start::Benchmark { options, forget });
        } else if forget {
            return Err("--forget-tasks is only for --benchmark".into());
        }
        Ok(if permissions {
            Start::Permissions { watch }
        } else if let Some(folder) = updated {
            Start::Updated(options, folder.into())
        } else if failed {
            Start::UpdateFailed(options)
        } else {
            Start::App(options)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(words: &str) -> Result<Start, String> {
        Start::read(words.split_whitespace().map(String::from))
    }

    #[test]
    fn without_words_the_app_starts() {
        let options = Options { events: false };
        assert_eq!(read(""), Ok(Start::App(options)));
    }

    #[test]
    fn tests_can_ask_for_events() {
        let options = Options { events: true };
        assert_eq!(read("--events"), Ok(Start::App(options)));
    }

    #[test]
    fn permissions_can_be_shown_once_or_watched() {
        let once = Start::Permissions { watch: false };
        assert_eq!(read("--permissions"), Ok(once));
        let watched = Start::Permissions { watch: true };
        assert_eq!(read("--permissions --watch"), Ok(watched));
    }

    #[test]
    fn a_new_version_knows_who_started_it() {
        let options = || Options { events: false };
        let folder = PathBuf::from("/Applications/.openctrl-update");
        let updated = read("--updated /Applications/.openctrl-update");
        assert_eq!(updated, Ok(Start::Updated(options(), folder)));
        assert!(read("--updated").is_err());
        assert_eq!(read("--update-failed"), Ok(Start::UpdateFailed(options())));
    }

    /// Or any program could say yes for the person.
    #[cfg(not(feature = "benchmark"))]
    #[test]
    fn nobody_but_the_person_can_answer_in_a_build_for_people() {
        for words in [
            "--benchmark",
            "--events --benchmark",
            "--benchmark --forget-tasks",
        ] {
            assert_eq!(read(words), Err("Unknown: --benchmark".into()));
        }
        let forget = read("--events --forget-tasks");
        assert_eq!(forget, Err("Unknown: --forget-tasks".into()));
    }

    #[cfg(feature = "benchmark")]
    #[test]
    fn a_build_for_the_benchmark_still_needs_the_word_for_it() {
        let options = || Options { events: true };
        for (words, forget) in [
            ("--events --benchmark", false),
            ("--benchmark", false),
            ("--events --benchmark --forget-tasks", true),
        ] {
            let options = options();
            assert_eq!(read(words), Ok(Start::Benchmark { options, forget }));
        }
        assert_eq!(read("--events"), Ok(Start::App(options())));
        assert!(read("--forget-tasks").is_err());
    }

    #[test]
    fn a_typing_mistake_is_named_and_nothing_starts() {
        assert_eq!(read("--evnts"), Err("Unknown: --evnts".into()));
    }
}
