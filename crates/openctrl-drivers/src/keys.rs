//! Reads keys the way the AI writes them, such as `main+shift+t`.

use openctrl_core::action::Keys;

const NAMES: [&str; 14] = [
    "return",
    "tab",
    "space",
    "escape",
    "backspace",
    "delete",
    "up",
    "down",
    "left",
    "right",
    "home",
    "end",
    "page up",
    "page down",
];

/// Nothing unless every word is known, because the wrong key can delete or send.
pub(crate) fn read(words: &str) -> Option<Keys> {
    let words = words.to_lowercase();
    let mut keys = Keys::default();
    let mut rest = words.as_str();
    while let Some((word, after)) = rest.split_once('+') {
        let held = match word {
            "main" => &mut keys.main,
            "shift" => &mut keys.shift,
            "alt" => &mut keys.alt,
            "other" => &mut keys.other,
            _ => break,
        };
        if std::mem::replace(held, true) {
            return None;
        }
        rest = after;
    }
    keys.key = is_key(rest).then(|| rest.into())?;
    Some(keys)
}

fn is_key(word: &str) -> bool {
    let mut letters = word.chars();
    let one = letters
        .next()
        .is_some_and(|c| !c.is_whitespace() && !c.is_control());
    let f_key = (1..=12).any(|number| word == format!("f{number}"));
    NAMES.contains(&word) || f_key || (one && letters.next().is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: &str) -> Keys {
        Keys {
            key: key.into(),
            ..Keys::default()
        }
    }

    #[test]
    fn keys_are_read_as_they_are_written() {
        let new_tab = Keys {
            main: true,
            shift: true,
            ..key("t")
        };
        assert_eq!(read("main+shift+t"), Some(new_tab));
        let all = Keys {
            alt: true,
            other: true,
            ..key("page up")
        };
        assert_eq!(read("alt+other+page up"), Some(all));
        for name in ["return", "f1", "f12", "a", "é", "5", "/"] {
            assert_eq!(read(name), Some(key(name)), "{name}");
        }
    }

    #[test]
    fn a_plus_can_be_the_key_itself() {
        assert_eq!(read("+"), Some(key("+")));
        let larger = Keys {
            main: true,
            ..key("+")
        };
        assert_eq!(read("main++"), Some(larger));
    }

    #[test]
    fn capital_letters_never_change_which_key_is_meant() {
        assert_eq!(read("Main+Return"), read("main+return"));
        let hidden_shift = Keys {
            main: true,
            ..key("q")
        };
        assert_eq!(read("main+Q"), Some(hidden_shift));
    }

    #[test]
    fn a_key_that_is_not_known_is_refused() {
        for wrong in [
            "",
            "+t",
            "main",
            "main+",
            "main+shift",
            "main+main+t",
            "command+t",
            "main+t+shift",
            "main+t+u",
            "enter now",
            "f13",
            "f0",
            "main + t",
            " ",
            "\n",
            "\u{7}",
        ] {
            assert_eq!(read(wrong), None, "{wrong:?}");
        }
    }
}
