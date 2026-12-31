//! Keys by their meaning, and what they mean to an app.

use openctrl_core::action::Keys;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// Which character each key gives, without and with Shift.
    keys: Vec<(char, u16, bool)>,
    /// And while Command is held. Some keyboards have a sign only there, for the shortcuts that need it.
    with_command: Vec<(char, u16)>,
}

/// The shortcut of a menu item, as macOS tells it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shortcut {
    pub character: String,
    pub code: Option<u16>,
    /// 1 Shift, 2 Option, 4 Control, 8 *no* Command.
    pub held: u32,
}

/// One input while typing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    /// A line break. Many apps send the message then.
    Return,
    Tab,
}

impl Layout {
    pub fn new(keys: impl IntoIterator<Item = (char, u16, bool)>) -> Layout {
        Layout {
            keys: keys.into_iter().collect(),
            with_command: Vec::new(),
        }
    }

    pub fn with_command(mut self, keys: impl IntoIterator<Item = (char, u16)>) -> Layout {
        self.with_command = keys.into_iter().collect();
        self
    }

    /// The key for this character, and whether it needs Shift. Shortcuts work by the Latin letters also where the keyboard has
    /// others. A keyboard with Latin letters has a sign that is missing here only with Option, and another key at its place.
    fn find(&self, character: char) -> Option<(u16, bool)> {
        let small = character.to_lowercase().next().unwrap_or(character);
        let on = |keys: &[(char, u16, bool)]| {
            let key = keys.iter().find(|key| key.0 == small);
            key.map(|key| (key.1, key.2))
        };
        let has_latin = || self.keys.iter().any(|key| key.0.is_ascii_alphabetic());
        on(&self.keys)
            .or_else(|| on(&LATIN).filter(|_| small.is_ascii_alphanumeric() || !has_latin()))
    }
}

/// Where the keys are on an American keyboard.
const LATIN: [(char, u16, bool); 94] = [
    ('a', 0, false),
    ('s', 1, false),
    ('d', 2, false),
    ('f', 3, false),
    ('h', 4, false),
    ('g', 5, false),
    ('z', 6, false),
    ('x', 7, false),
    ('c', 8, false),
    ('v', 9, false),
    ('b', 11, false),
    ('q', 12, false),
    ('w', 13, false),
    ('e', 14, false),
    ('r', 15, false),
    ('y', 16, false),
    ('t', 17, false),
    ('1', 18, false),
    ('2', 19, false),
    ('3', 20, false),
    ('4', 21, false),
    ('6', 22, false),
    ('5', 23, false),
    ('=', 24, false),
    ('9', 25, false),
    ('7', 26, false),
    ('-', 27, false),
    ('8', 28, false),
    ('0', 29, false),
    (']', 30, false),
    ('o', 31, false),
    ('u', 32, false),
    ('[', 33, false),
    ('i', 34, false),
    ('p', 35, false),
    ('l', 37, false),
    ('j', 38, false),
    ('\'', 39, false),
    ('k', 40, false),
    (';', 41, false),
    ('\\', 42, false),
    (',', 43, false),
    ('/', 44, false),
    ('n', 45, false),
    ('m', 46, false),
    ('.', 47, false),
    ('`', 50, false),
    ('A', 0, true),
    ('S', 1, true),
    ('D', 2, true),
    ('F', 3, true),
    ('H', 4, true),
    ('G', 5, true),
    ('Z', 6, true),
    ('X', 7, true),
    ('C', 8, true),
    ('V', 9, true),
    ('B', 11, true),
    ('Q', 12, true),
    ('W', 13, true),
    ('E', 14, true),
    ('R', 15, true),
    ('Y', 16, true),
    ('T', 17, true),
    ('!', 18, true),
    ('@', 19, true),
    ('#', 20, true),
    ('$', 21, true),
    ('^', 22, true),
    ('%', 23, true),
    ('+', 24, true),
    ('(', 25, true),
    ('&', 26, true),
    ('_', 27, true),
    ('*', 28, true),
    (')', 29, true),
    ('}', 30, true),
    ('O', 31, true),
    ('U', 32, true),
    ('{', 33, true),
    ('I', 34, true),
    ('P', 35, true),
    ('L', 37, true),
    ('J', 38, true),
    ('"', 39, true),
    ('K', 40, true),
    (':', 41, true),
    ('|', 42, true),
    ('<', 43, true),
    ('?', 44, true),
    ('N', 45, true),
    ('M', 46, true),
    ('>', 47, true),
    ('~', 50, true),
];

/// Names, positions, and the characters that stand for them in a menu.
const NAMED: [(&str, u16, char); 27] = [
    ("return", 36, '\r'),
    ("tab", 48, '\t'),
    ("space", 49, ' '),
    ("escape", 53, '\u{1b}'),
    ("backspace", 51, '\u{8}'),
    ("delete", 117, '\u{f728}'),
    ("up", 126, '\u{f700}'),
    ("down", 125, '\u{f701}'),
    ("left", 123, '\u{f702}'),
    ("right", 124, '\u{f703}'),
    ("home", 115, '\u{f729}'),
    ("end", 119, '\u{f72b}'),
    ("page up", 116, '\u{f72c}'),
    ("page down", 121, '\u{f72d}'),
    ("f1", 122, '\u{f704}'),
    ("f2", 120, '\u{f705}'),
    ("f3", 99, '\u{f706}'),
    ("f4", 118, '\u{f707}'),
    ("f5", 96, '\u{f708}'),
    ("f6", 97, '\u{f709}'),
    ("f7", 98, '\u{f70a}'),
    ("f8", 100, '\u{f70b}'),
    ("f9", 101, '\u{f70c}'),
    ("f10", 109, '\u{f70d}'),
    ("f11", 103, '\u{f70e}'),
    ("f12", 111, '\u{f70f}'),
    // The other character for the same key.
    ("delete", 117, '\u{7f}'),
];

/// The position of the key and whether it needs Shift. Nothing if this keyboard does not have it.
pub fn code(key: &str, layout: &Layout) -> Option<(u16, bool)> {
    let name = key.to_lowercase();
    if let Some((_, code, _)) = NAMED.iter().find(|named| named.0 == name) {
        return Some((*code, false));
    }
    let mut characters = key.chars();
    let character = characters.next().filter(|_| characters.next().is_none())?;
    let named = NAMED.iter().find(|named| named.2 == character);
    named
        .map(|(_, code, _)| (*code, false))
        .or_else(|| layout.find(character))
}

/// The same for a shortcut. Without Command or Control the key would write what stands on it.
pub fn position(keys: &Keys, layout: &Layout) -> Option<(u16, bool)> {
    let in_a_shortcut = keys.main || keys.other;
    code(&keys.key, layout)
        .or_else(|| only_with_command(&keys.key, layout).filter(|_| in_a_shortcut))
}

fn only_with_command(key: &str, layout: &Layout) -> Option<(u16, bool)> {
    let mut keys = layout.with_command.iter();
    let (_, code) = keys.find(|it| key.chars().eq([it.0]))?;
    Some((*code, false))
}

/// Whether pressing these keys is pressing this shortcut.
pub fn is_shortcut(keys: &Keys, shortcut: &Shortcut, layout: &Layout) -> bool {
    let meant = match shortcut.code {
        Some(code) => Some((code, false)),
        None => code(&shortcut.character, layout)
            .or_else(|| only_with_command(&shortcut.character, layout)),
    };
    let (Some(pressed), Some(meant)) = (position(keys, layout), meant) else {
        return false;
    };
    let held = |bit: u32| shortcut.held & bit != 0;
    pressed.0 == meant.0
        && (keys.shift || pressed.1) == (held(1) || meant.1)
        && keys.alt == held(2)
        && keys.other == held(4)
        && keys.main != held(8)
}

/// Whether an app could have a menu item for it. Letters and Return alone never are.
pub fn may_be_a_shortcut(keys: &Keys) -> bool {
    let mut key = keys.key.chars();
    let function_key = key.next().is_some_and(|it| it.eq_ignore_ascii_case(&'f'));
    keys.main || keys.other || keys.alt || function_key && key.next().is_some()
}

/// What goes out as one event each. macOS takes at most 20 units at once.
pub fn pieces(text: &str) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut before = None;
    for character in text.chars() {
        match character {
            '\n' if before == Some('\r') => {}
            '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}' => {
                pieces.push(Piece::Return);
            }
            '\t' => pieces.push(Piece::Tab),
            it if is_a_command(it) => {}
            it => match pieces.last_mut() {
                Some(Piece::Text(text)) if units(text) + it.len_utf16() <= MOST_UNITS => {
                    text.push(it);
                }
                _ => pieces.push(Piece::Text(it.into())),
            },
        }
        before = Some(character);
    }
    pieces
}

/// The same text in one piece.
pub fn plain(text: &str) -> String {
    let pieces = pieces(text).into_iter().map(|piece| match piece {
        Piece::Text(text) => text,
        Piece::Return => "\n".into(),
        Piece::Tab => "\t".into(),
    });
    pieces.collect()
}

const MOST_UNITS: usize = 20;

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Apps would take these for Escape, Backspace, an arrow key and the like. As text they have no meaning.
fn is_a_command(character: char) -> bool {
    character.is_control() || matches!(character, '\u{f700}'..='\u{f8ff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(written: &str) -> Keys {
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

    /// Y and Z are the other way round, as in Germany.
    fn german() -> Layout {
        Layout::new([
            ('z', 16, false),
            ('y', 6, false),
            ('s', 1, false),
            ('7', 26, false),
            ('/', 26, true),
            ('ß', 27, false),
            ('?', 27, true),
        ])
    }

    fn item(character: &str, code: Option<u16>, held: u32) -> Shortcut {
        Shortcut {
            character: character.into(),
            code,
            held,
        }
    }

    #[test]
    fn a_letter_is_found_where_this_keyboard_has_it() {
        assert_eq!(code("z", &german()), Some((16, false)));
        assert_eq!(code("Z", &german()), Some((16, false)));
        assert_eq!(code("/", &german()), Some((26, true)));
        assert_eq!(code("return", &german()), Some((36, false)));
        assert_eq!(code("page down", &german()), Some((121, false)));
        assert_eq!(code("no such key", &german()), None);
    }

    #[test]
    fn a_keyboard_without_latin_letters_still_has_shortcuts() {
        let russian = Layout::new([('\u{44f}', 6, false), ('\u{447}', 7, false)]);
        assert_eq!(code("z", &russian), Some((6, false)));
        assert_eq!(code("\u{44f}", &russian), Some((6, false)));
        assert_eq!(code("[", &russian), Some((33, false)));
        // On this one the bracket needs Option, and its place is another letter.
        for sign in ["[", "]", "\u{44f}"] {
            assert_eq!(code(sign, &german()), None, "{sign}");
        }
        // A digit can be missing, too, and its place is the same everywhere.
        assert_eq!(code("5", &german()), Some((23, false)));
    }

    /// As in India: the key beside 1 gives a rupee sign, and what apps expect there only with Command.
    #[test]
    fn a_sign_that_a_key_gives_only_with_command_works_in_shortcuts_and_nowhere_else() {
        let keyboard = [('a', 0, false), ('\u{20b9}', 50, false), ('~', 50, true)];
        let indian = Layout::new(keyboard).with_command([('a', 0), ('`', 50)]);
        for shortcut in ["main+`", "other+`", "other+shift+`"] {
            assert_eq!(position(&keys(shortcut), &indian), Some((50, false)));
        }
        // They would write something else.
        for writes in ["`", "shift+`", "alt+`"] {
            assert_eq!(position(&keys(writes), &indian), None, "{writes}");
        }
        assert!(is_shortcut(&keys("main+`"), &item("`", None, 0), &indian));
        assert!(is_shortcut(
            &keys("main+\u{20b9}"),
            &item("`", None, 0),
            &indian
        ));
        assert!(!is_shortcut(&keys("main+`"), &item("`", None, 1), &indian));
    }

    #[test]
    fn a_shortcut_is_the_one_with_exactly_these_keys() {
        let layout = german();
        assert!(is_shortcut(&keys("main+s"), &item("S", None, 0), &layout));
        assert!(!is_shortcut(&keys("main+s"), &item("S", None, 1), &layout));
        assert!(is_shortcut(
            &keys("main+shift+s"),
            &item("S", None, 1),
            &layout
        ));
        assert!(!is_shortcut(&keys("s"), &item("S", None, 0), &layout));
        assert!(is_shortcut(&keys("other+s"), &item("S", None, 12), &layout));
        assert!(!is_shortcut(&keys("main+s"), &item("", None, 0), &layout));
    }

    #[test]
    fn deleting_with_a_shortcut_is_recognized() {
        let bin = item("\u{8}", Some(51), 0);
        assert!(is_shortcut(&keys("main+backspace"), &bin, &german()));
        assert!(!is_shortcut(&keys("main+delete"), &bin, &german()));
        // Some apps only give the character.
        let bin = item("\u{8}", None, 0);
        assert!(is_shortcut(&keys("main+backspace"), &bin, &german()));
    }

    #[test]
    fn the_same_keys_are_the_same_shortcut_however_they_are_written() {
        // On this keyboard a question mark is Shift and the key beside zero.
        let help = item("?", None, 0);
        assert!(is_shortcut(&keys("main+?"), &help, &german()));
        assert!(is_shortcut(&keys("main+shift+ß"), &help, &german()));
        assert!(!is_shortcut(&keys("main+ß"), &help, &german()));
    }

    #[test]
    fn plain_typing_is_no_shortcut() {
        for plain in ["a", "shift+a", "return", "space", "tab", "down"] {
            assert!(!may_be_a_shortcut(&keys(plain)), "{plain}");
        }
        for shortcut in ["main+a", "other+a", "alt+return", "f5", "main+backspace"] {
            assert!(may_be_a_shortcut(&keys(shortcut)), "{shortcut}");
        }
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
            assert!(part.encode_utf16().count() <= 20, "{part}");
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
        // Would be Escape, Backspace and the left arrow.
        assert_eq!(pieces("a\u{1b}b\u{8}\u{f702}c"), [text("abc")]);
        // They end a line too, in some apps and on web pages.
        assert_eq!(pieces("a\u{2028}b\u{b}c").len(), 5);
    }
}
