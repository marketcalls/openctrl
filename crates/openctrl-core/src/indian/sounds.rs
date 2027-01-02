//! The name of an app in the letters of India: speech to text writes "डेकमेकर" or "டெக்மேக்கர்" for "Deckmaker". Nobody can keep a list
//! of them, because people install what they want. So both are compared by how they sound, with the differences left out that these
//! languages do not write, such as the one between "p" and "b" in Tamil.

/// In so many consonants, two words are hardly ever alike by chance. In fewer, the vowels have to fit as well.
const ENOUGH: usize = 5;
/// Fewer are in too many words.
const FEWEST: usize = 3;
/// An ending can follow, as in "டெக்மேக்கர்ல".
const LONGEST_ENDING: usize = 2;

/// What is said between two consonants, as far as both ways of writing tell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Vowel {
    /// Nothing, or one that is not written
    #[default]
    None,
    A,
    /// As in "see" and "may"
    Front,
    /// As in "go" and "food"
    Back,
}

/// A consonant, and the vowel in front of it.
type Sound = (Vowel, char);

/// Whether this word, in one of these languages, is the name of the app. `name` is in Latin letters.
pub(crate) fn says(word: &str, name: &str) -> bool {
    let (name, word) = (of_latin(name), of_indian(word));
    let (name, word) = match (name, word) {
        (Some(name), Some(word)) if name.len() >= FEWEST && word.len() >= name.len() => {
            (name, word)
        }
        _ => return false,
    };
    let (word, ending) = word.split_at(name.len());
    let both = || name.iter().zip(word);
    let sounds_alike = both().all(|(name, word)| name.1 == word.1);
    let has_its_vowels = || both().all(|(name, word)| fits(name.0, word.0));
    match name.len() >= ENOUGH {
        true => sounds_alike && ending.len() <= LONGEST_ENDING,
        false => sounds_alike && ending.is_empty() && has_its_vowels(),
    }
}

/// The same for a word on the screen, where there are only a few to choose from: "सेव" is "Save", and "OK" is "ओके". One of the two
/// stands in Latin letters.
pub fn sounds_like(said: &str, written: &str) -> bool {
    let latin = |word: &str| of_latin(word).filter(|it| !it.is_empty());
    let (name, word) = match (latin(written), latin(said)) {
        (Some(name), None) => (name, of_indian(said)),
        (None, Some(name)) => (name, of_indian(written)),
        _ => return false,
    };
    let Some(word) = word.filter(|word| word.len() == name.len()) else {
        return false;
    };
    // The vowel that a word begins with is always written.
    let begins_with_one = name[0].0 != Vowel::None;
    let begin_alike = begins_with_one == (word[0].0 != Vowel::None);
    // Of a single consonant there are too many, unless a vowel stands before it.
    let says_enough = name.len() > 1 || begins_with_one;
    let mut both = name.iter().zip(&word);
    begin_alike
        && says_enough
        && both.all(|(name, word)| name.1 == word.1 && may_be_one(name.0, word.0))
}

/// "Price" is written with an "a" in Hindi, and short vowels are not written at all. Only "see" and "so" differ for sure.
fn may_be_one(name: Vowel, word: Vowel) -> bool {
    !matches!(
        (name, word),
        (Vowel::None | Vowel::A | Vowel::Front, Vowel::Back) | (Vowel::Back, Vowel::Front)
    )
}

/// English writes an "a" for many vowels, and a short one is often left out on the other side.
fn fits(name: Vowel, word: Vowel) -> bool {
    match name {
        Vowel::None | Vowel::A => word != Vowel::Back,
        Vowel::Front => word == Vowel::Front,
        Vowel::Back => matches!(word, Vowel::Back | Vowel::A),
    }
}

/// Puts the sounds of a word together, one after the other.
#[derive(Default)]
struct Sounds {
    all: Vec<Sound>,
    vowel: Vowel,
}

impl Sounds {
    fn vowel(&mut self, vowel: Vowel) {
        // The first one counts: "ai" and "oi".
        if self.vowel == Vowel::None {
            self.vowel = vowel;
        }
    }

    fn consonant(&mut self, sound: char) {
        let vowel = std::mem::take(&mut self.vowel);
        // A double one is only longer.
        if vowel != Vowel::None || self.all.last().is_none_or(|last| last.1 != sound) {
            self.all.push((vowel, sound));
        }
    }
}

/// Nothing if it has other signs than letters.
fn of_latin(name: &str) -> Option<Vec<Sound>> {
    let letters: Vec<_> = name.chars().map(|it| it.to_ascii_lowercase()).collect();
    let mut sounds = Sounds::default();
    for (at, letter) in letters.iter().enumerate() {
        let next = letters.get(at + 1).copied().unwrap_or(' ');
        match letter {
            'a' => sounds.vowel(Vowel::A),
            'e' | 'i' | 'y' => sounds.vowel(Vowel::Front),
            'o' | 'u' => sounds.vowel(Vowel::Back),
            'h' => {} // "ph" and "th" are one sound, and nobody hears it in "graph"
            'c' if next == 'h' || "eiy".contains(next) => sounds.consonant('s'),
            'c' | 'g' | 'k' | 'q' => sounds.consonant('k'),
            'x' => {
                sounds.consonant('k');
                sounds.consonant('s');
            }
            'b' | 'f' | 'p' => sounds.consonant('p'),
            'd' | 't' => sounds.consonant('t'),
            'j' | 's' | 'z' => sounds.consonant('s'),
            'm' | 'n' => sounds.consonant('n'),
            // In "download" and "new" it is the end of a vowel.
            'w' if !"aeiouyh".contains(next) => sounds.vowel(Vowel::Back),
            'v' | 'w' => sounds.consonant('v'),
            'l' | 'r' => sounds.consonant(*letter),
            _ => return None,
        }
    }
    Some(sounds.all)
}

/// The nine scripts from Devanagari to Malayalam have the same letters at the same places of their blocks. Nothing if it has other signs.
fn of_indian(word: &str) -> Option<Vec<Sound>> {
    const FIRST: u32 = 0x900;
    const BLOCK: u32 = 0x80;
    /// It joins two consonants, so there is no vowel between them.
    const JOINS: u32 = 0x4d;
    const JOINERS: [char; 2] = ['\u{200c}', '\u{200d}'];
    let mut sounds = Sounds::default();
    let places = word.chars().filter(|it| !JOINERS.contains(it)).map(|it| {
        let is_one = ('\u{900}'..='\u{d7f}').contains(&it);
        is_one.then(|| (u32::from(it) - FIRST) % BLOCK)
    });
    let places: Vec<_> = places.collect::<Option<_>>()?;
    let before = |at: usize, back: usize| at.checked_sub(back).map(|at| places[at]);
    for (at, &place) in places.iter().enumerate() {
        let is_joined = before(at, 1) == Some(JOINS);
        match place {
            0x05 | 0x06 | 0x3e => sounds.vowel(Vowel::A),
            0x07 | 0x08 | 0x0e..=0x10 | 0x3f | 0x40 | 0x45..=0x48 => sounds.vowel(Vowel::Front),
            0x09 | 0x0a | 0x11..=0x14 | 0x41 | 0x42 | 0x49..=0x4c => sounds.vowel(Vowel::Back),
            0x15..=0x18 | 0x58..=0x5a | 0x7f => sounds.consonant('k'),
            0x1a..=0x1d | 0x36..=0x38 | 0x5b => sounds.consonant('s'),
            0x01 | 0x02 | 0x19 | 0x1e | 0x23 | 0x28 | 0x29 | 0x2e | 0x70 | 0x7a | 0x7b => {
                sounds.consonant('n');
            }
            0x1f..=0x22 | 0x24..=0x27 | 0x5c | 0x5d => sounds.consonant('t'),
            0x2a..=0x2d | 0x5e => sounds.consonant('p'),
            // Malayalam writes a "t" behind an "n" with it.
            0x31 if is_joined && before(at, 2) == Some(0x28) => sounds.consonant('t'),
            0x30 | 0x31 | 0x7c => sounds.consonant('r'),
            0x32..=0x34 | 0x7d | 0x7e => sounds.consonant('l'),
            // "प्वाइंट" is "point".
            // And "டவுன்லோட்" is "download".
            0x35 if at > 0 && places.get(at + 1) == Some(&0x41) => {}
            0x35 if !is_joined => sounds.consonant('v'),
            // Bengali has no "v" and writes "oya" for it.
            0x2f | 0x5f if before(at, 1) == Some(0x13) => {
                sounds.vowel = Vowel::None;
                sounds.consonant('v');
            }
            // A "y" and an "h" between vowels are hardly heard, and the rest only says how something is joined.
            0x03 | 0x2f | 0x35 | 0x39 | 0x3c | JOINS | 0x5f | 0x71 => {}
            _ => return None,
        }
    }
    Some(sounds.all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_known_in_every_script() {
        for (name, all) in [
            (
                "Deckmaker",
                "डेकमेकर डेक्मेकर டெக்மேக்கர் டெக்மேகர் டெக்மேக்கர்ல డెక్‌మేకర్ డెక్మేకర్ ಡೆಕ್‌ಮೇಕರ್ ഡെക്ക്മേക്കർ ഡെക്മേക്കര് ডেকমেকার ডেকমেকারে ડેકમેકર ਡੈੱਕਮੇਕਰ",
            ),
            (
                "Towerpoint",
                "टावरपॉइंट टॉवरपॉइन्ट टावरप्वाइंट टावरपॉईंट டவர்பாயிண்ட் டவர்பாயின்ட் டவர்பாயிண்ட்ல టవర్‌పాయింట్ ಟವರ್‌ಪಾಯಿಂಟ್ ടവർപോയിന്റ് টাওয়ারপয়েন্ট ટાવરપોઈન્ટ ਟਾਵਰਪੁਆਇੰਟ",
            ),
            ("Minote", "मिनोट मीनोट மிநோட் మినోట్"),
            ("Empress", "एम्प्रेस एंप्रेस எம்ப்ரெஸ் ఎంప్రెస్"),
        ] {
            for word in all.split_whitespace() {
                assert!(says(word, name), "{word}: {:?}", of_indian(word));
            }
        }
    }

    #[test]
    fn a_short_word_on_the_screen_is_known_in_other_letters() {
        for (written, all) in [
            ("Save", "सेव சேவ்"),
            ("OK", "ओके ஓகே"),
            ("Open", "ओपन ஓபன்"),
            ("Price", "प्राइस பிரைஸ்"),
            ("Send", "सेंड செண்ட்"),
            ("Submit", "सबमिट சப்மிட்"),
            ("Search", "सर्च"),
            ("Download", "डाउनलोड டவுன்லோட்"),
        ] {
            for said in all.split_whitespace() {
                assert!(
                    sounds_like(said, written),
                    "{said}: {:?}, {:?}",
                    of_indian(said),
                    of_latin(written)
                );
                assert!(sounds_like(written, said), "{said}");
            }
            for said in ["एक", "पानी", "एरो", "बटन", "मारा", "வட்டம்", "", "Save"]
            {
                assert!(!sounds_like(said, written), "{said}, {written}");
            }
        }
    }

    #[test]
    fn other_words_are_none() {
        let words = "प्रेजेंटेशन बनाओ स्लाइड पानी प्रदूषण मनट मानेट कन्नड़ मिनट टावर டவர் ஒரு பத்தி தண்ணி மாசுபாடு உருவாக்கு ஸ்லைடு";
        for name in [
            "Deckmaker",
            "Towerpoint",
            "Minote",
            "Empress",
            "Deck",
            "Office",
        ] {
            for word in words.split_whitespace() {
                assert!(!says(word, name), "{word}, {name}");
            }
            // In Latin letters, somebody else compares them.
            assert!(!says(name, name));
            assert!(!says("", name));
        }
        assert!(!says("डेकमेकर", ""));
        assert!(!says("डेकमेकर", "डेकमेकर"));
        assert!(!says("365", "365"));
    }
}
