//! Which script a letter belongs to, and what the file needs to know about it.

/// A run of text has a place for a font of each kind, and the app takes the one that belongs to its letters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Latin,
    EastAsian,
    /// Scripts whose letters change beside others, or that are read from the right.
    Complex,
}

#[derive(Debug)]
pub struct Script {
    /// What it is called in the list of fonts of a file.
    pub tag: &'static str,
    /// The codes of its letters, from the first to the last one.
    letters: &'static [(u32, u32)],
    pub slot: Slot,
    /// Nothing if the fonts of the look have its letters. Otherwise one that comes with Windows. Where it is missing, such as on a
    /// Mac, the system takes one of its own.
    pub font: Option<&'static str>,
    /// The language in which it is written most. [`Writing`](crate::writing::Writing) looks closer at some.
    pub language: &'static str,
    /// How high a line of its font is where nobody asks for more, as a share of the size. The file says the height of a line as a
    /// share of this.
    pub line: f32,
}

/// The app makes a line of most fonts 1.2 times as high as its letters, whatever the font itself says. Measured were 1.199 to 1.213.
/// This one is a little more, so that no text is higher than its box.
pub const LINE_OF_APP: f32 = 1.21;
/// Of the fonts that Windows uses for its own windows, and of their brothers for other scripts.
const USUAL: f32 = 1.33;

const ARIAL: Option<&str> = Some("Arial");
const INDIAN: Option<&str> = Some("Nirmala UI");
const MAINLAND: Option<&str> = Some("Leelawadee UI");
const AFRICAN: Option<&str> = Some("Ebrima");

const fn script(
    tag: &'static str,
    letters: &'static [(u32, u32)],
    slot: Slot,
    font: Option<&'static str>,
    language: &'static str,
    line: f32,
) -> Script {
    Script {
        tag,
        letters,
        slot,
        font,
        language,
        line,
    }
}

const fn indian(
    tag: &'static str,
    letters: &'static [(u32, u32)],
    language: &'static str,
) -> Script {
    script(tag, letters, Slot::Complex, INDIAN, language, USUAL)
}

/// Every letter that is in none of the others.
pub static LATIN: Script = script("Latn", &[], Slot::Latin, None, "en-US", LINE_OF_APP);

/// Chinese, Japanese and Korean signs and the marks between them. Which language it is shows only the whole text.
pub static EAST: Script = script(
    "Hani",
    &[
        (0x1100, 0x11FF),
        (0x2E80, 0x303F),
        (0x3040, 0x31FF),
        (0x3200, 0x4DBF),
        (0x4E00, 0x9FFF),
        (0xA960, 0xA97F),
        (0xAC00, 0xD7FF),
        (0xF900, 0xFAFF),
        (0xFE30, 0xFE4F),
        (0xFF00, 0xFFEF),
        (0x1_B000, 0x1_B16F),
        (0x2_0000, 0x3_FFFD),
    ],
    Slot::EastAsian,
    None,
    "zh-CN",
    1.5,
);

pub static SCRIPTS: [Script; 31] = [
    script(
        "Grek",
        &[(0x0370, 0x03FF), (0x1F00, 0x1FFF)],
        Slot::Latin,
        None,
        "el-GR",
        LINE_OF_APP,
    ),
    script(
        "Cyrl",
        &[(0x0400, 0x052F), (0x1C80, 0x1C8F), (0xA640, 0xA69F)],
        Slot::Latin,
        None,
        "ru-RU",
        LINE_OF_APP,
    ),
    script(
        "Hebr",
        &[(0x0590, 0x05FF), (0xFB1D, 0xFB4F)],
        Slot::Complex,
        ARIAL,
        "he-IL",
        LINE_OF_APP,
    ),
    script(
        "Arab",
        &[
            (0x0600, 0x06FF),
            (0x0750, 0x077F),
            (0x0870, 0x08FF),
            (0xFB50, 0xFDFF),
            (0xFE70, 0xFEFC),
        ],
        Slot::Complex,
        ARIAL,
        "ar-SA",
        LINE_OF_APP,
    ),
    indian("Deva", &[(0x0900, 0x097F), (0xA8E0, 0xA8FF)], "hi-IN"),
    indian("Beng", &[(0x0980, 0x09FF)], "bn-IN"),
    indian("Guru", &[(0x0A00, 0x0A7F)], "pa-IN"),
    indian("Gujr", &[(0x0A80, 0x0AFF)], "gu-IN"),
    indian("Orya", &[(0x0B00, 0x0B7F)], "or-IN"),
    indian("Taml", &[(0x0B80, 0x0BFF)], "ta-IN"),
    indian("Telu", &[(0x0C00, 0x0C7F)], "te-IN"),
    indian("Knda", &[(0x0C80, 0x0CFF)], "kn-IN"),
    indian("Mlym", &[(0x0D00, 0x0D7F)], "ml-IN"),
    indian("Sinh", &[(0x0D80, 0x0DFF)], "si-LK"),
    indian("Olck", &[(0x1C50, 0x1C7F)], "sat-Olck-IN"),
    indian("Mtei", &[(0xAAE0, 0xAAFF), (0xABC0, 0xABFF)], "mni-Mtei-IN"),
    script(
        "Thai",
        &[(0x0E00, 0x0E7F)],
        Slot::Complex,
        Some("Tahoma"),
        "th-TH",
        LINE_OF_APP,
    ),
    script(
        "Laoo",
        &[(0x0E80, 0x0EFF)],
        Slot::Complex,
        MAINLAND,
        "lo-LA",
        USUAL,
    ),
    script(
        "Khmr",
        &[(0x1780, 0x17FF), (0x19E0, 0x19FF)],
        Slot::Complex,
        MAINLAND,
        "km-KH",
        USUAL,
    ),
    script(
        "Mymr",
        &[(0x1000, 0x109F), (0xA9E0, 0xA9FF), (0xAA60, 0xAA7F)],
        Slot::Complex,
        Some("Myanmar Text"),
        "my-MM",
        1.9,
    ),
    script(
        "Tibt",
        &[(0x0F00, 0x0FFF)],
        Slot::Complex,
        Some("Microsoft Himalaya"),
        "bo-CN",
        1.0,
    ),
    script(
        "Mong",
        &[(0x1800, 0x18AF)],
        Slot::Complex,
        Some("Mongolian Baiti"),
        "mn-Mong-CN",
        1.1,
    ),
    script(
        "Syrc",
        &[(0x0700, 0x074F), (0x0860, 0x086F)],
        Slot::Complex,
        Some("Segoe UI Historic"),
        "syr-SY",
        USUAL,
    ),
    script(
        "Thaa",
        &[(0x0780, 0x07BF)],
        Slot::Complex,
        Some("MV Boli"),
        "dv-MV",
        1.6,
    ),
    script(
        "Nkoo",
        &[(0x07C0, 0x07FF)],
        Slot::Complex,
        AFRICAN,
        "nqo-GN",
        USUAL,
    ),
    script(
        "Ethi",
        &[(0x1200, 0x139F), (0x2D80, 0x2DDF), (0xAB00, 0xAB2F)],
        Slot::Latin,
        AFRICAN,
        "am-ET",
        USUAL,
    ),
    script(
        "Tfng",
        &[(0x2D30, 0x2D7F)],
        Slot::Latin,
        AFRICAN,
        "tzm-Tfng-MA",
        USUAL,
    ),
    script(
        "Armn",
        &[(0x0530, 0x058F), (0xFB13, 0xFB17)],
        Slot::Latin,
        Some("Sylfaen"),
        "hy-AM",
        1.32,
    ),
    script(
        "Geor",
        &[(0x10A0, 0x10FF), (0x1C90, 0x1CBF), (0x2D00, 0x2D2F)],
        Slot::Latin,
        Some("Sylfaen"),
        "ka-GE",
        1.32,
    ),
    script(
        "Cher",
        &[(0x13A0, 0x13FF), (0xAB70, 0xABBF)],
        Slot::Latin,
        Some("Gadugi"),
        "chr-Cher-US",
        USUAL,
    ),
    script(
        "Cans",
        &[(0x1400, 0x167F)],
        Slot::Latin,
        Some("Gadugi"),
        "iu-Cans-CA",
        USUAL,
    ),
];

impl Script {
    /// Nothing for what belongs to no script, such as digits, blanks and most marks. It goes along with the letters beside it.
    pub fn of(letter: char) -> Option<&'static Script> {
        if letter.is_ascii() {
            return letter.is_ascii_alphabetic().then_some(&LATIN);
        }
        // They end a sentence in all Indian scripts, and stand with the letters of the first one.
        if matches!(letter, '\u{964}' | '\u{965}') {
            return None;
        }
        let code = letter as u32;
        let has = |it: &&Script| {
            let mut ranges = it.letters.iter();
            ranges.any(|(first, last)| (*first..=*last).contains(&code))
        };
        let found = SCRIPTS.iter().chain([&EAST]).find(has);
        found.or_else(|| letter.is_alphabetic().then_some(&LATIN))
    }

    pub fn is(&self, tag: &str) -> bool {
        self.tag == tag
    }

    /// Its letters fill more of their line than the ones that the look is drawn with.
    pub fn stands_higher(&self) -> bool {
        !(self.is("Latn") || self.is("Grek") || self.is("Cyrl"))
    }

    pub fn is_from_the_right(&self) -> bool {
        matches!(self.tag, "Hebr" | "Arab" | "Syrc" | "Thaa" | "Nkoo")
    }

    /// There are no blanks between its words, so a line can end between any two of them.
    pub fn has_no_blanks(&self) -> bool {
        matches!(
            self.tag,
            "Hani" | "Thai" | "Laoo" | "Khmr" | "Mymr" | "Tibt"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_finds_its_script() {
        for (letters, tag) in [
            ("aZéß", "Latn"),
            ("αΩ", "Grek"),
            ("жЇ", "Cyrl"),
            ("अीः", "Deva"),
            ("தௌ", "Taml"),
            ("سپ", "Arab"),
            ("שּׁ", "Hebr"),
            ("水あア한、」", "Hani"),
            ("กี", "Thai"),
        ] {
            for letter in letters.chars() {
                let found = Script::of(letter).map(|it| it.tag);
                assert_eq!(found, Some(tag), "{letter:?}");
            }
        }
        for nobody in "12 .,!?()–—“”₹%।\u{200d}".chars() {
            assert!(Script::of(nobody).is_none(), "{nobody:?}");
        }
    }

    #[test]
    fn no_letter_belongs_to_two_scripts() {
        let all = SCRIPTS.iter().chain([&EAST]);
        let mut ranges: Vec<_> = all.flat_map(|it| it.letters).collect();
        ranges.sort();
        for two in ranges.windows(2) {
            assert!(two[0].0 <= two[0].1 && two[0].1 < two[1].0, "{two:x?}");
        }
    }
}
