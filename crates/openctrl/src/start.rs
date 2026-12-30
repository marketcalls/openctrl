//! What the words after `openctrl` mean.

use crate::update::{AGAIN, Before, FAILED, FAULT, LISTENS, WORKED};
use openctrl_ui::Options;
use openctrl_update::UPDATED;
use std::path::PathBuf;

pub const HELP: &str = "\
Use: openctrl [--events]
     openctrl --permissions [--watch]
     openctrl --version
     openctrl --help";

#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    App(Options),
    /// By the old version, which waits for signs in this folder.
    Updated(Options, Before, PathBuf),
    /// By itself, after a new version did not run.
    UpdateFailed(Options, Before),
    /// By itself, after a fault, or because the person has allowed something that counts only after a new start.
    Again(Options, Before),
    Permissions {
        watch: bool,
    },
    /// Only an answer in the terminal.
    Tell(String),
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
        let (mut updated, mut before) = (None, Before::default());
        #[cfg(feature = "benchmark")]
        let (mut benchmark, mut forget) = (false, false);
        let mut words = words;
        while let Some(word) = words.next() {
            match word.as_str() {
                "--events" => options.events = true,
                "--permissions" => permissions = true,
                "--watch" => watch = true,
                "--help" | "-h" => return Ok(Start::Tell(HELP.into())),
                "--version" | "-V" => {
                    return Ok(Start::Tell(format!(
                        "openctrl {}",
                        env!("CARGO_PKG_VERSION")
                    )));
                }
                UPDATED => {
                    let folder = words.next();
                    updated = Some(folder.ok_or_else(|| format!("{UPDATED} needs a folder"))?);
                }
                FAILED => before.failed = true,
                AGAIN => before.again = true,
                FAULT => before.fault = true,
                LISTENS => before.listened = true,
                WORKED => before.worked = true,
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
            Start::Updated(options, before, folder.into())
        } else if before.failed {
            Start::UpdateFailed(options, before)
        } else if before.again || before.fault {
            Start::Again(options, before)
        } else if before.listened || before.worked {
            return Err(format!(
                "{LISTENS} and {WORKED} are only for a start by openctrl itself"
            ));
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

    /// Whoever asks for help has done nothing wrong, also beside other words.
    #[test]
    fn help_and_the_version_are_no_mistakes() {
        for words in ["--help", "-h", "--events --help", "--help --permissions"] {
            assert_eq!(read(words), Ok(Start::Tell(HELP.into())), "{words}");
        }
        for words in ["--version", "-V"] {
            let version = format!("openctrl {}", env!("CARGO_PKG_VERSION"));
            assert_eq!(read(words), Ok(Start::Tell(version)), "{words}");
        }
        assert!(HELP.contains("--help") && HELP.contains("--version"));
    }

    #[test]
    fn a_new_version_knows_who_started_it() {
        let options = || Options { events: false };
        for (more, listened) in [("", false), (" --listens", true)] {
            let folder = PathBuf::from("/Applications/.openctrl-update");
            let before = |failed| Before {
                failed,
                listened,
                ..Before::default()
            };
            assert_eq!(
                read(&format!("--updated /Applications/.openctrl-update{more}")),
                Ok(Start::Updated(options(), before(false), folder))
            );
            assert_eq!(
                read(&format!("--update-failed{more}")),
                Ok(Start::UpdateFailed(options(), before(true)))
            );
        }
        assert!(read("--updated").is_err());
        assert!(read("--listens").is_err(), "nobody was heard before");
    }

    /// The one that starts it still runs then, so this must not only show the bar of that one and end.
    #[test]
    fn openctrl_can_open_itself_again() {
        for (words, listened) in [("--again", false), ("--again --listens", true)] {
            let options = Options { events: false };
            let before = Before {
                listened,
                again: true,
                ..Before::default()
            };
            assert_eq!(read(words), Ok(Start::Again(options, before)));
        }
    }

    /// The one that had the fault may not have ended yet.
    #[test]
    fn after_a_fault_openctrl_starts_beside_the_one_that_ends() {
        let options = Options { events: false };
        let before = Before {
            listened: true,
            fault: true,
            ..Before::default()
        };
        assert_eq!(
            read("--after-fault --listens"),
            Ok(Start::Again(options, before))
        );
        let before = Before {
            worked: true,
            fault: true,
            ..Before::default()
        };
        let options = Options { events: false };
        assert_eq!(
            read("--after-fault --worked"),
            Ok(Start::Again(options, before))
        );
        assert!(read("--worked").is_err());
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
