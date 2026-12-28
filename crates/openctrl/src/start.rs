//! What the words after `openctrl` mean.

use openctrl_ui::{HideBy, Options};

pub const HELP: &str = "\
Use: openctrl [--events] [--hide-by keep|close]
     openctrl --permissions [--watch]";

#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    App(Options),
    Permissions { watch: bool },
}

impl Start {
    pub fn read(mut words: impl Iterator<Item = String>) -> Result<Start, String> {
        let mut options = Options {
            hide_by: HideBy::Keep,
            events: false,
        };
        let (mut permissions, mut watch) = (false, false);
        while let Some(word) = words.next() {
            match word.as_str() {
                "--events" => options.events = true,
                "--hide-by" => {
                    options.hide_by = match words.next().as_deref() {
                        Some("keep") => HideBy::Keep,
                        Some("close") => HideBy::Close,
                        _ => return Err("Use --hide-by keep or close.".into()),
                    }
                }
                "--permissions" => permissions = true,
                "--watch" => watch = true,
                _ => return Err(format!("Unknown: {word}")),
            }
        }
        Ok(if permissions {
            Start::Permissions { watch }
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
    fn without_words_the_app_starts_and_keeps_its_window() {
        let options = Options {
            hide_by: HideBy::Keep,
            events: false,
        };
        assert_eq!(read(""), Ok(Start::App(options)));
    }

    #[test]
    fn tests_can_ask_for_events_and_the_other_way_to_hide() {
        let options = Options {
            hide_by: HideBy::Close,
            events: true,
        };
        assert_eq!(read("--events --hide-by close"), Ok(Start::App(options)));
    }

    #[test]
    fn permissions_can_be_shown_once_or_watched() {
        let once = Start::Permissions { watch: false };
        assert_eq!(read("--permissions"), Ok(once));
        let watched = Start::Permissions { watch: true };
        assert_eq!(read("--permissions --watch"), Ok(watched));
    }

    #[test]
    fn a_typing_mistake_is_named_and_nothing_starts() {
        assert_eq!(read("--evnts"), Err("Unknown: --evnts".into()));
        assert_eq!(
            read("--hide-by"),
            Err("Use --hide-by keep or close.".into())
        );
        assert_eq!(
            read("--hide-by never"),
            Err("Use --hide-by keep or close.".into())
        );
    }
}
