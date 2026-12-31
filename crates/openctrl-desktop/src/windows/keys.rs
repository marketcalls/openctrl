//! Keys by their meaning, and what they mean to an app.

use openctrl_core::action::Keys;

/// One input while typing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    /// A line break. Many apps send the message then.
    Return,
    Tab,
}

pub const TAB: u16 = 0x09;
pub const RETURN: u16 = 0x0d;
pub const ESCAPE: u16 = 0x1b;
pub const DELETE: u16 = 0x2e;

/// Names, and the numbers that Windows has for them.
const NAMED: [(&str, u16); 28] = [
    ("return", RETURN),
    ("tab", TAB),
    ("space", 0x20),
    ("escape", ESCAPE),
    ("backspace", 0x08),
    ("delete", DELETE),
    ("up", 0x26),
    ("down", 0x28),
    ("left", 0x25),
    ("right", 0x27),
    ("home", 0x24),
    ("end", 0x23),
    ("page up", 0x21),
    ("page down", 0x22),
    // Those of the block of numbers. Every keyboard knows them, also one without that block.
    ("plus", 0x6b),
    ("minus", 0x6d),
    ("f1", 0x70),
    ("f2", 0x71),
    ("f3", 0x72),
    ("f4", 0x73),
    ("f5", 0x74),
    ("f6", 0x75),
    ("f7", 0x76),
    ("f8", 0x77),
    ("f9", 0x78),
    ("f10", 0x79),
    ("f11", 0x7a),
    ("f12", 0x7b),
];

/// Characters that stand for a key with a name.
const SIGNS: [(char, &str); 6] = [
    ('\r', "return"),
    ('\n', "return"),
    ('\t', "tab"),
    (' ', "space"),
    ('\u{1b}', "escape"),
    ('\u{8}', "backspace"),
];

/// What Windows does not take from a program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlyByHand {
    /// There is another way to lock the computer.
    Lock,
    Nothing,
}

pub fn only_by_hand(keys: &Keys) -> Option<OnlyByHand> {
    let held = (keys.main, keys.alt, keys.shift, keys.other);
    match (held, keys.key.to_lowercase().as_str()) {
        ((false, false, false, true), "l") => Some(OnlyByHand::Lock),
        ((true, true, false, false), "delete") => Some(OnlyByHand::Nothing),
        _ => None,
    }
}

fn named(name: &str) -> Option<u16> {
    NAMED.iter().find(|it| it.0 == name).map(|it| it.1)
}

/// The number of the key and whether it needs Shift. `layout` says that for a character on the keyboard that the person uses.
/// Nothing if this keyboard does not have it.
pub fn code(key: &str, layout: impl Fn(char) -> Option<(u16, bool)>) -> Option<(u16, bool)> {
    let mut characters = key.chars();
    let only = characters.next().filter(|_| characters.next().is_none());
    let sign = only.and_then(|it| SIGNS.iter().find(|sign| sign.0 == it));
    let name = sign.map_or_else(|| key.to_lowercase(), |it| it.1.into());
    if let Some(code) = named(&name) {
        return Some((code, false));
    }
    let character = only?.to_lowercase().next()?;
    // Letters and digits have the same numbers on every keyboard, also where others are painted on them.
    let latin = || {
        character
            .is_ascii_alphanumeric()
            .then(|| (character.to_ascii_uppercase() as u16, false))
    };
    // A keyboard with Latin letters has a sign that is missing here only with more keys, and another one at its place.
    let has_latin = || ('a'..='z').any(|it| layout(it).is_some());
    let american = || american(character).filter(|_| !has_latin());
    layout(character).or_else(latin).or_else(american)
}

/// Where a sign is on an American keyboard, and whether it needs Shift. Keyboards without Latin letters have their keys at the
/// same places.
fn american(sign: char) -> Option<(u16, bool)> {
    const SIGNS: [(u16, char, char); 11] = [
        (0xba, ';', ':'),
        (0xbb, '=', '+'),
        (0xbc, ',', '<'),
        (0xbd, '-', '_'),
        (0xbe, '.', '>'),
        (0xbf, '/', '?'),
        (0xc0, '`', '~'),
        (0xdb, '[', '{'),
        (0xdc, '\\', '|'),
        (0xdd, ']', '}'),
        (0xde, '\'', '"'),
    ];
    const OVER_DIGITS: &str = ")!@#$%^&*(";
    let beside = SIGNS.iter().find(|it| it.1 == sign || it.2 == sign);
    let over = || {
        let digit = OVER_DIGITS.find(sign)?;
        Some((u16::from(b'0') + digit as u16, true))
    };
    beside.map(|it| (it.0, it.2 == sign)).or_else(over)
}

/// The same for a shortcut. With Control, a digit is the key with its number, whatever else has to be held to write it.
pub fn code_of(keys: &Keys, layout: impl Fn(char) -> Option<(u16, bool)>) -> Option<(u16, bool)> {
    let is_plain = keys.main && !keys.shift && !keys.alt;
    match keys.key.as_bytes() {
        [digit @ b'0'..=b'9'] if is_plain => Some((u16::from(*digit), false)),
        _ => code(&keys.key, layout),
    }
}

/// Keys that also exist on the block of numbers. Without a mark, Windows would take them for those.
pub fn is_extended(code: u16) -> bool {
    matches!(code, 0x21..=0x28 | DELETE | 0x2d | 0x5b | 0x5c)
}

/// The keys in a text such as `Ctrl+Shift+S`, as apps write it beside a menu item.
pub fn shortcut(text: &str) -> Option<Keys> {
    let mut keys = Keys::default();
    let mut rest = text.trim();
    // The last plus can be the key itself, as in `Ctrl++`.
    while let Some((held, after)) = rest.split_once('+').filter(|it| !it.1.is_empty()) {
        match held.trim().to_lowercase().as_str() {
            "ctrl" | "control" | "strg" => keys.main = true,
            "shift" | "umschalt" | "maj" => keys.shift = true,
            "alt" => keys.alt = true,
            "win" | "windows" => keys.other = true,
            _ => return None,
        }
        rest = after.trim();
    }
    let name = rest.to_lowercase();
    keys.key = match name.as_str() {
        "enter" | "eingabe" => "return".into(),
        "del" | "entf" => "delete".into(),
        "esc" => "escape".into(),
        "bksp" | "back" | "rück" => "backspace".into(),
        "pgup" | "pageup" => "page up".into(),
        "pgdn" | "pagedown" => "page down".into(),
        "spacebar" => "space".into(),
        "leftarrow" | "rightarrow" | "uparrow" | "downarrow" => name.replace("arrow", ""),
        _ if named(&name).is_some() || name.chars().count() == 1 => name,
        _ => return None,
    };
    Some(keys)
}

/// Whether pressing these keys is pressing this shortcut.
pub fn is_shortcut(
    pressed: &Keys,
    shortcut: &Keys,
    layout: impl Fn(char) -> Option<(u16, bool)>,
) -> bool {
    let (Some(a), Some(b)) = (code_of(pressed, &layout), code_of(shortcut, &layout)) else {
        return false;
    };
    a.0 == b.0
        && (pressed.shift || a.1) == (shortcut.shift || b.1)
        && pressed.main == shortcut.main
        && pressed.alt == shortcut.alt
        && pressed.other == shortcut.other
}

/// Whether an app could have a menu item for it. Letters and Return alone never are. In a field, Delete only takes a letter
/// away.
pub fn may_be_a_shortcut(keys: &Keys, in_field: bool) -> bool {
    let code = named(&keys.key.to_lowercase());
    let function_key = code.is_some_and(|it| (0x70..=0x7b).contains(&it));
    keys.main || keys.other || keys.alt || function_key || code == Some(DELETE) && !in_field
}

/// So long that a person who takes over at that moment loses no more than a few words.
const MOST_UNITS: usize = 20;

/// The same text in one piece.
pub fn plain(text: &str) -> String {
    let pieces = pieces(text).into_iter().map(|piece| match piece {
        Piece::Text(text) => text,
        Piece::Return => "\n".into(),
        Piece::Tab => "\t".into(),
    });
    pieces.collect()
}

/// What goes out as one input each.
pub fn pieces(text: &str) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut before = '\0';
    for character in text.chars() {
        match character {
            '\n' if before == '\r' => {}
            '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}' => {
                pieces.push(Piece::Return);
            }
            '\t' => pieces.push(Piece::Tab),
            // Apps would take these for Escape, Backspace and the like. As text they have no meaning.
            it if it.is_control() => {}
            it => match pieces.last_mut() {
                Some(Piece::Text(text)) if units(text) + it.len_utf16() <= MOST_UNITS => {
                    text.push(it);
                }
                _ => pieces.push(Piece::Text(it.into())),
            },
        }
        before = character;
    }
    pieces
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn keys(written: &str) -> Keys {
        let (held, key) = written.rsplit_once('+').unwrap_or(("", written));
        let holds = |name: &str| held.split('+').any(|it| it == name);
        Keys {
            key: key.into(),
            main: holds("main"),
            shift: holds("shift"),
            alt: holds("alt"),
            other: holds("other"),
        }
    }

    /// As input from a program they do nothing at all, and nobody would notice.
    #[test]
    fn the_keys_that_windows_takes_from_no_program_are_known() {
        for (written, expected) in [
            ("other+l", Some(OnlyByHand::Lock)),
            ("other+L", Some(OnlyByHand::Lock)),
            ("main+alt+delete", Some(OnlyByHand::Nothing)),
            ("main+l", None),
            ("l", None),
            ("other+shift+l", None),
            ("other+e", None),
            ("main+delete", None),
            ("main+alt+shift+delete", None),
        ] {
            assert_eq!(only_by_hand(&keys(written)), expected, "{written}");
        }
    }

    /// The slash is Shift and 7, as in Germany.
    fn german(character: char) -> Option<(u16, bool)> {
        match character {
            '/' => Some((0x37, true)),
            '7' => Some((0x37, false)),
            'ß' => Some((0xdb, false)),
            '?' => Some((0xdb, true)),
            '+' => Some((0xbb, false)),
            'a'..='z' => Some((character.to_ascii_uppercase() as u16, false)),
            _ => None,
        }
    }

    /// Letters that nobody can press with a Latin name.
    fn russian(character: char) -> Option<(u16, bool)> {
        (character == 'я').then_some((0x5a, false))
    }

    #[test]
    fn a_letter_is_found_where_this_keyboard_has_it() {
        assert_eq!(code("z", german), Some((0x5a, false)));
        assert_eq!(code("Z", german), Some((0x5a, false)));
        assert_eq!(code("/", german), Some((0x37, true)));
        assert_eq!(code("return", german), Some((RETURN, false)));
        assert_eq!(code("\n", german), Some((RETURN, false)));
        assert_eq!(code("Page Down", german), Some((0x22, false)));
        assert_eq!(code("no such key", german), None);
        assert_eq!(code("€", german), None);
        assert_eq!(code("", german), None);
    }

    /// Everywhere else, the sign on a key counts. In France, digits need Shift, and in Germany the equals sign is on the zero.
    #[test]
    fn digits_and_the_block_of_numbers_are_the_same_on_every_keyboard() {
        let french = |character: char| match character {
            '1' => Some((0x31, true)),
            '-' => Some((0x36, false)),
            _ => None,
        };
        assert_eq!(code_of(&keys("main+1"), french), Some((0x31, false)));
        assert_eq!(code_of(&keys("main+0"), french), Some((0x30, false)));
        for typed in ["1", "main+shift+1", "main+alt+1"] {
            assert_eq!(code_of(&keys(typed), french), Some((0x31, true)), "{typed}");
        }
        assert_eq!(code_of(&keys("main+-"), french), Some((0x36, false)));
        assert_eq!(code_of(&keys("main+plus"), french), Some((0x6b, false)));
        assert_eq!(code_of(&keys("main+minus"), french), Some((0x6d, false)));
        assert!(is_shortcut(
            &keys("main+1"),
            &shortcut("Ctrl+1").unwrap(),
            french
        ));
    }

    #[test]
    fn a_keyboard_without_latin_letters_still_has_shortcuts() {
        assert_eq!(code("z", russian), Some((0x5a, false)));
        assert_eq!(code("я", russian), Some((0x5a, false)));
    }

    /// Such as some for Hindi or Tamil. The keys lie where they do on an American keyboard, and only other signs are on them.
    #[test]
    fn a_keyboard_without_latin_letters_has_the_signs_of_an_american_one() {
        let hindi = |character: char| (character == 'क').then_some((0x4b, false));
        for (sign, wanted) in [
            (",", (0xbc, false)),
            ("/", (0xbf, false)),
            ("`", (0xc0, false)),
            ("?", (0xbf, true)),
            ("+", (0xbb, true)),
            ("!", (0x31, true)),
        ] {
            assert_eq!(code(sign, hindi), Some(wanted), "{sign}");
        }
        assert_eq!(code("€", hindi), None);
        // A keyboard with Latin letters has another sign at that place.
        assert_eq!(code("`", german), None);
    }

    #[test]
    fn the_text_beside_a_menu_item_is_understood() {
        assert_eq!(shortcut("Ctrl+S"), Some(keys("main+s")));
        assert_eq!(shortcut("Ctrl+Shift+S"), Some(keys("main+shift+s")));
        assert_eq!(shortcut("Strg + Umschalt + S"), Some(keys("main+shift+s")));
        assert_eq!(shortcut("Alt+F4"), Some(keys("alt+f4")));
        assert_eq!(shortcut("Del"), Some(keys("delete")));
        assert_eq!(shortcut("F5"), Some(keys("f5")));
        let plus = shortcut("Ctrl++").unwrap();
        assert!(plus.main && plus.key == "+");
        for nothing in ["", "Double click", "Ctrl+Something", "Hyper+S"] {
            assert_eq!(shortcut(nothing), None, "{nothing}");
        }
    }

    #[test]
    fn a_shortcut_is_the_one_with_exactly_these_keys() {
        let is = |pressed: &str, text: &str| {
            is_shortcut(&keys(pressed), &shortcut(text).unwrap(), german)
        };
        assert!(is("main+s", "Ctrl+S"));
        assert!(!is("main+s", "Ctrl+Shift+S"));
        assert!(!is("s", "Ctrl+S"));
        assert!(!is("main+alt+s", "Ctrl+S"));
        assert!(is("main+shift+s", "Ctrl+Shift+S"));
        // On this keyboard a question mark is Shift and the key beside zero.
        assert!(is("main+?", "Ctrl+?"));
        assert!(is("main+shift+ß", "Ctrl+?"));
        assert!(!is("main+ß", "Ctrl+?"));
    }

    #[test]
    fn plain_typing_is_no_shortcut() {
        for plain in ["a", "shift+a", "return", "space", "tab", "down"] {
            assert!(!may_be_a_shortcut(&keys(plain), false), "{plain}");
        }
        for shortcut in ["main+a", "other+a", "alt+return", "f5", "delete"] {
            assert!(may_be_a_shortcut(&keys(shortcut), false), "{shortcut}");
        }
        assert!(!may_be_a_shortcut(&keys("delete"), true));
        assert!(may_be_a_shortcut(&keys("shift+f10"), true));
    }

    #[test]
    fn every_character_goes_out_once_and_in_order() {
        let text =
            "Grüße 👋🏽 an alle, die das hier lesen. नमस्ते दुनिया! Viele Zeichen in einer Zeile.";
        let mut out = String::new();
        for piece in pieces(text) {
            let Piece::Text(part) = piece else {
                panic!("no line breaks here")
            };
            assert!(units(&part) <= MOST_UNITS, "{part}");
            out += &part;
        }
        assert_eq!(out, text);
    }

    #[test]
    fn line_breaks_and_tabs_are_keys_of_their_own() {
        let text = |it: &str| Piece::Text(it.into());
        assert_eq!(
            pieces("a\r\nb\n\nc\td\re"),
            [
                text("a"),
                Piece::Return,
                text("b"),
                Piece::Return,
                Piece::Return,
                text("c"),
                Piece::Tab,
                text("d"),
                Piece::Return,
                text("e")
            ]
        );
        assert_eq!(pieces(""), []);
        assert_eq!(pieces("a\u{1b}b\u{8}c"), [text("abc")]);
        // They end a line too, in some apps and on web pages.
        assert_eq!(pieces("a\u{2028}b\u{b}c").len(), 5);
    }
}
