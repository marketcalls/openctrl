//! In what the texts of one presentation are written: scripts, languages and from which side. The app needs it for the right font, for
//! its spelling check, and for reading aloud.

use crate::fonts::{ARIAL, Font, Fonts, font};
use crate::script::{LATIN, LINE_OF_APP, Script, Slot};
use std::collections::HashMap;

/// Of a whole presentation. A language shows only in many words, and the theme of the file has room for one font of each kind.
pub struct Writing {
    /// Most of it is read from the right, so the slides are turned around.
    pub is_from_the_right: bool,
    /// Most of it stands higher, see [`Script::stands_higher`].
    pub stands_higher: bool,
    /// How high a line of the script is that is there most, see [`Font::line`].
    pub line: f32,
    /// The font of the theme for complex scripts.
    pub complex_font: &'static str,
    /// The same for Chinese, Japanese and Korean. Nothing if there is none of them.
    pub east_font: Option<&'static str>,
    fonts: Fonts,
    latin: &'static str,
    east: &'static East,
    /// For scripts that several languages share.
    others: HashMap<&'static str, &'static str>,
}

/// A part of a text with one font and one language.
#[derive(Debug, PartialEq)]
pub struct Run<'t> {
    pub text: &'t str,
    pub language: &'static str,
    /// Only if it is another one than in the theme.
    pub font: Option<(Slot, &'static str)>,
}

struct East {
    language: &'static str,
    /// See [`Script::fonts`].
    fonts: &'static [Font],
}

static JAPANESE: East = East {
    language: "ja-JP",
    fonts: &[font("Yu Gothic", 1.5), font("Hiragino Sans", 1.5)],
};
static KOREAN: East = East {
    language: "ko-KR",
    fonts: &[
        font("Malgun Gothic", 1.5),
        font("Apple SD Gothic Neo", 1.24),
    ],
};
static SIMPLIFIED: East = East {
    language: "zh-CN",
    fonts: &[font("Microsoft YaHei", 1.5), font("Hiragino Sans GB", 1.5)],
};
static TRADITIONAL: East = East {
    language: "zh-TW",
    fonts: &[
        font("Microsoft JhengHei", 1.5),
        font("Heiti TC", LINE_OF_APP),
    ],
};

/// Signs that are written in only one of the two ways, and that nearly every text has.
const ONLY_SIMPLIFIED: &str = "们这个来时国会说对学为发后样现经还进过动种与关问无开长东车门";
const ONLY_TRADITIONAL: &str = "們這個來時國會說對學為發後樣現經還進過動種與關問無開長東車門";

/// Words that nearly every text in a language has. The first one is taken when none of them is clearly more frequent.
const COMMON: [(&str, &[&str]); 12] = [
    (
        "en-US",
        &[
            "the", "and", "of", "to", "in", "is", "for", "are", "with", "from", "that", "it",
        ],
    ),
    (
        "de-DE",
        &[
            "der", "die", "das", "und", "ist", "nicht", "mit", "für", "von", "ein", "eine", "auf",
        ],
    ),
    (
        "fr-FR",
        &[
            "le", "la", "les", "et", "des", "du", "est", "pour", "dans", "une", "avec", "sur",
        ],
    ),
    (
        "es-ES",
        &[
            "el", "la", "los", "las", "y", "del", "es", "para", "con", "una", "por", "en",
        ],
    ),
    (
        "pt-BR",
        &[
            "o", "os", "as", "e", "do", "da", "para", "com", "uma", "não", "em", "dos",
        ],
    ),
    (
        "it-IT",
        &[
            "il", "la", "di", "e", "che", "per", "con", "una", "della", "sono", "non", "gli",
        ],
    ),
    (
        "nl-NL",
        &[
            "de", "het", "een", "en", "van", "is", "niet", "met", "voor", "zijn", "op", "dat",
        ],
    ),
    (
        "sv-SE",
        &[
            "och", "att", "det", "är", "som", "en", "på", "för", "med", "av", "inte", "till",
        ],
    ),
    (
        "pl-PL",
        &[
            "i", "w", "na", "jest", "z", "nie", "się", "do", "dla", "to", "są", "przez",
        ],
    ),
    (
        "tr-TR",
        &[
            "ve", "bir", "için", "ile", "bu", "da", "çok", "olarak", "daha", "her", "gibi", "en",
        ],
    ),
    (
        "id-ID",
        &[
            "yang", "dan", "di", "untuk", "dengan", "dari", "adalah", "ini", "pada", "tidak", "ke",
            "itu",
        ],
    ),
    (
        "vi-VN",
        &[
            "và", "của", "là", "các", "trong", "có", "không", "cho", "được", "một", "những", "với",
        ],
    ),
];

/// Words that Hindi, Tamil and their neighbours have everywhere, as many people type them in Latin letters. Some look like one of the
/// words above. No spelling check knows them in these letters.
const INDIAN: &[&str] = &[
    "ka", "ke", "ki", "ko", "se", "mein", "aur", "hai", "hain", "na", "do", "to", "har", "par",
    "kya", "en", "oru", "namma",
];

impl Writing {
    pub fn of(texts: &[&str], fonts: Fonts) -> Writing {
        let mut counts: HashMap<&'static str, (usize, &'static Script)> = HashMap::new();
        for script in texts
            .iter()
            .flat_map(|it| it.chars())
            .filter_map(Script::of)
        {
            counts.entry(script.tag).or_insert((0, script)).0 += 1;
        }
        let count = |fits: &dyn Fn(&Script) -> bool| -> usize {
            let found = counts.values().filter(|(_, script)| fits(script));
            found.map(|(count, _)| count).sum()
        };
        let most_are = |fits: &dyn Fn(&Script) -> bool| 2 * count(fits) > count(&|_| true);
        // With as many letters of two scripts, the name decides, so that the same slides always give the same file.
        let most = |fits: &dyn Fn(&Script) -> bool| {
            let found = counts.values().filter(|(_, script)| fits(script));
            let most = found.max_by_key(|(count, script)| (*count, script.tag));
            most.map_or(&LATIN, |(_, script)| *script)
        };
        let east = east(texts);
        let of_complex = most(&|it| it.slot == Slot::Complex).fonts;
        let complex_font = fonts.pick(of_complex).unwrap_or(&ARIAL[0]).name;
        let has_east = counts.contains_key("Hani");
        let mut writing = Writing {
            is_from_the_right: most_are(&Script::is_from_the_right),
            stands_higher: most_are(&Script::stands_higher),
            line: LINE_OF_APP,
            complex_font,
            east_font: fonts
                .pick(east.fonts)
                .filter(|_| has_east)
                .map(|it| it.name),
            fonts,
            latin: latin(texts),
            east,
            others: others(texts),
        };
        writing.line = writing.line_of(most(&|_| true));
        writing
    }

    /// Nothing if the fonts of the look have its letters.
    pub fn font_of(&self, script: &Script) -> Option<&'static Font> {
        self.fonts.pick(match script.slot {
            Slot::EastAsian => self.east.fonts,
            _ => script.fonts,
        })
    }

    fn line_of(&self, script: &Script) -> f32 {
        self.font_of(script).map_or(LINE_OF_APP, |it| it.line)
    }

    /// How high a line of this text is where nobody asks for more, as a share of its size. The font of another script also writes the
    /// blanks and marks beside its letters, so the highest one counts.
    pub fn line_of_font(&self, text: &str) -> f32 {
        let scripts = text.chars().filter_map(Script::of);
        scripts
            .map(|it| self.line_of(it))
            .fold(LINE_OF_APP, f32::max)
    }

    /// Nothing of the text is left out, and what belongs to no script goes along with the letters before it.
    pub fn runs<'t>(&self, text: &'t str) -> Vec<Run<'t>> {
        let mut runs: Vec<Run> = Vec::new();
        let mut script = text.chars().find_map(Script::of).unwrap_or(&LATIN);
        let mut begin = 0;
        for (at, letter) in text.char_indices() {
            let Some(next) = Script::of(letter).filter(|it| it.tag != script.tag) else {
                continue;
            };
            if at > begin {
                runs.push(self.run(&text[begin..at], script));
            }
            (script, begin) = (next, at);
        }
        if begin < text.len() {
            runs.push(self.run(&text[begin..], script));
        }
        runs
    }

    fn run<'t>(&self, text: &'t str, script: &'static Script) -> Run<'t> {
        let of_theme = match script.slot {
            Slot::Latin => None,
            Slot::EastAsian => self.east_font,
            Slot::Complex => Some(self.complex_font),
        };
        let language = match script.slot {
            Slot::EastAsian => self.east.language,
            _ if script.tag == LATIN.tag => self.latin,
            _ => self.others.get(script.tag).unwrap_or(&script.language),
        };
        let font = self.font_of(script).map(|it| it.name);
        Run {
            text,
            language,
            font: font
                .filter(|it| of_theme != Some(it))
                .map(|it| (script.slot, it)),
        }
    }

    /// For a text without a word, such as a number, it is the side of the whole presentation.
    pub fn is_text_from_the_right(&self, text: &str) -> bool {
        let (mut right, mut all) = (0, 0);
        for script in text.chars().filter_map(Script::of) {
            all += 1;
            right += usize::from(script.is_from_the_right());
        }
        if all == 0 {
            self.is_from_the_right
        } else {
            2 * right > all
        }
    }

    /// For what has no letters that could tell, such as the number of a slide.
    pub fn language(&self) -> &'static str {
        self.latin
    }
}

/// Whether there is a letter in it that fills more of its line.
pub fn stands_higher(text: &str) -> bool {
    let mut scripts = text.chars().filter_map(Script::of);
    scripts.any(Script::stands_higher)
}

/// The language of the words in Latin letters. In doubt it is the first one, because a wrong one marks nearly every word as misspelled.
fn latin(texts: &[&str]) -> &'static str {
    /// So many words of a text have at least one among them that its language has everywhere.
    const MOST_WITHOUT: usize = 12;
    let is_latin = |word: &&str| {
        let mut scripts = word.chars().filter_map(Script::of);
        scripts.next().is_some_and(|it| it.tag == LATIN.tag)
    };
    let words = texts
        .iter()
        .flat_map(|it| it.split(|letter: char| !letter.is_alphabetic()));
    let words: Vec<String> = words.filter(is_latin).map(str::to_lowercase).collect();
    let is_in = |common: &[&str], word: &String| common.contains(&word.as_str());
    let count = |common: &[&str]| words.iter().filter(|it| is_in(common, it)).count();
    let (usual, usual_words) = COMMON[0];
    // The first one of several with as many.
    let most = COMMON.iter().rev().max_by_key(|(_, common)| count(common));
    let (language, common) = most.copied().unwrap_or(COMMON[0]);
    let many = count(common);
    // The same word twice can be one of another language that looks like it.
    let different = common
        .iter()
        .filter(|it| words.iter().any(|word| word == *it));
    let is_clear = many >= count(usual_words) + 2
        && many > count(INDIAN)
        && different.count() >= 2
        && many * MOST_WITHOUT >= words.len();
    if is_clear { language } else { usual }
}

fn east(texts: &[&str]) -> &'static East {
    let count = |fits: &dyn Fn(char) -> bool| -> usize {
        let letters = texts.iter().flat_map(|it| it.chars());
        letters.filter(|letter| fits(*letter)).count()
    };
    let korean = count(
        &|it| matches!(it, '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{AC00}'..='\u{D7A3}'),
    );
    let japanese = count(&|it| matches!(it, '\u{3041}'..='\u{30FF}' | '\u{FF66}'..='\u{FF9F}'));
    if korean > japanese {
        return &KOREAN;
    }
    if japanese > 0 {
        return &JAPANESE;
    }
    let simplified = count(&|it| is_only_in(it, ONLY_SIMPLIFIED, ONLY_TRADITIONAL));
    let traditional = count(&|it| is_only_in(it, ONLY_TRADITIONAL, ONLY_SIMPLIFIED));
    if traditional > simplified {
        &TRADITIONAL
    } else {
        &SIMPLIFIED
    }
}

fn is_only_in(letter: char, one: &str, other: &str) -> bool {
    one.contains(letter) && !other.contains(letter)
}

/// Languages that show themselves by a letter or a word that the usual one of their script does not have.
fn others(texts: &[&str]) -> HashMap<&'static str, &'static str> {
    let has = |letters: &str| {
        texts
            .iter()
            .any(|it| it.contains(|one| letters.contains(one)))
    };
    let says = |word: &str| {
        let mut words = texts.iter().flat_map(|it| it.split_whitespace());
        words.any(|it| it.trim_matches(['।', '.', ',']) == word)
    };
    let mut found = HashMap::new();
    if has("ٹڈڑںے") {
        found.insert("Arab", "ur-PK");
    } else if has("پچژگ") {
        found.insert("Arab", "fa-IR");
    }
    if says("आहे") || says("आणि") || says("आहेत") {
        found.insert("Deva", "mr-IN");
    }
    if has("ৰৱ") {
        found.insert("Beng", "as-IN");
    }
    if has("іїєґ") {
        found.insert("Cyrl", "uk-UA");
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(texts: &[&str]) -> Writing {
        Writing::of(texts, Fonts::only(&[]))
    }

    fn languages(text: &str) -> Vec<(&str, &str)> {
        let runs = written(&[text]).runs(text);
        // The runs borrow the text and not what made them.
        runs.iter().map(|run| (run.text, run.language)).collect()
    }

    #[test]
    fn every_script_gets_a_run_of_its_own() {
        assert_eq!(
            languages("மாசு (Pollution) 40% குறைந்தது."),
            [
                ("மாசு (", "ta-IN"),
                ("Pollution) 40% ", "en-US"),
                ("குறைந்தது.", "ta-IN")
            ]
        );
        assert_eq!(languages("2.5%"), [("2.5%", "en-US")]);
        assert_eq!(languages("3 नदियाँ।"), [("3 नदियाँ।", "hi-IN")]);
        assert_eq!(languages(""), []);
    }

    #[test]
    fn a_language_shows_in_its_words() {
        for (text, language) in [
            ("Clean water for the city and the village", "en-US"),
            ("Sauberes Wasser für die Stadt und das Dorf", "de-DE"),
            ("De l’eau propre pour la ville et les villages", "fr-FR"),
            ("Agua limpia para la ciudad y los pueblos", "es-ES"),
            ("Água limpa para a cidade e os rios não são lixo", "pt-BR"),
            ("Schoon water voor het dorp en de stad", "nl-NL"),
            // Too little to tell.
            ("Wasser", "en-US"),
            ("Pani ke pradushan", "en-US"),
            ("पानी साफ़ है", "hi-IN"),
            ("पाणी स्वच्छ आहे.", "mr-IN"),
            ("پانی صاف ہے", "ur-PK"),
            ("ماء نظيف", "ar-SA"),
            ("آب پاک برای چشمه", "fa-IR"),
            ("Чиста вода для міста", "uk-UA"),
            ("Чистая вода", "ru-RU"),
            ("水質汚染の原因", "ja-JP"),
            ("수질 오염의 원인", "ko-KR"),
            ("这个国家的水", "zh-CN"),
            ("這個國家的水", "zh-TW"),
            ("แหล่งน้ำ", "th-TH"),
        ] {
            let found = languages(text);
            assert_eq!(found[0].1, language, "{text}");
        }
    }

    /// A wrong language marks nearly every word as misspelled, and a voice that reads aloud speaks it in the wrong way.
    #[test]
    fn the_languages_of_india_in_latin_letters_are_taken_for_no_other_one() {
        for titles in [
            &[
                "Jal pradushan ke karan",
                "Kisan ke khet ka paani",
                "Nadi ke kinare",
                "Gaon ke log",
            ][..],
            &[
                "Paani do, to ped na sookhe",
                "Hum do log na rahe",
                "To kya karen",
                "Ek do teen",
            ],
            &["Uzhavar santhai en veedu", "Namma ooru en oor", "En kinaru"],
            &[
                "Mere gaon ki nadi",
                "Saaf paani sab ke liye",
                "Har ghar mein nal",
            ],
        ] {
            assert_eq!(written(titles).language(), "en-US", "{titles:?}");
        }
        // Others share some of these words, and stay what they are.
        for (titles, language) in [
            (
                &[
                    "Air bersih untuk desa",
                    "Dari sungai ke sumur",
                    "Sampah dan limbah",
                    "Apa yang kami lakukan ke depan",
                ][..],
                "id-ID",
            ),
            (
                &[
                    "Agua limpia en el pueblo",
                    "El río en verano",
                    "Qué hacemos en casa",
                ],
                "es-ES",
            ),
            (
                &[
                    "Mein Dorf und sein Wasser",
                    "Woher der Schmutz kommt",
                    "Was wir für die Brunnen tun",
                ],
                "de-DE",
            ),
            (
                &[
                    "De l’eau propre pour le village",
                    "Ce que fait la commune",
                    "Par où commencer",
                ],
                "fr-FR",
            ),
            (
                &[
                    "Czysta woda dla wsi",
                    "Co jest w rzece",
                    "Co robimy na wiosnę i w lecie",
                ],
                "pl-PL",
            ),
        ] {
            assert_eq!(written(titles).language(), language, "{titles:?}");
        }
        // One word of another language in many is a name or chance.
        let english = [
            "Wells tested twice",
            "Casa del Sol",
            "Clean rivers",
            "Water saved daily",
            "Village school results",
        ];
        assert_eq!(written(&english).language(), "en-US");
    }

    #[test]
    fn the_font_of_the_theme_is_not_named_again() {
        let text = "जल प्रदूषण تلوث";
        let writing = written(&[text]);
        assert_eq!(writing.complex_font, "Nirmala UI");
        assert_eq!(writing.east_font, None);
        let runs = writing.runs(text);
        assert_eq!(runs[0].font, None);
        assert_eq!(runs[1].font, Some((Slot::Complex, "Arial")));

        let japanese = written(&["水質"]);
        assert!(japanese.east_font.is_some() && japanese.stands_higher);
        assert_eq!(japanese.runs("水")[0].font, None);
    }

    /// On a Mac, for example. The app says that a font is missing otherwise, and its own one has other lines.
    #[test]
    fn a_text_is_written_in_a_font_that_is_here_with_the_lines_of_that_one() {
        let text = "जल நீர்";
        let here = Fonts::only(&["Kohinoor Devanagari", "Tamil Sangam MN"]);
        let writing = Writing::of(&[text], here);
        assert_eq!(writing.complex_font, "Tamil Sangam MN");
        let font = Some((Slot::Complex, "Kohinoor Devanagari"));
        assert_eq!(writing.runs(text)[0].font, font);
        let lines = |writing: &Writing| [writing.line, writing.line_of_font("जल")];
        let of_windows = written(&[text]);
        assert_eq!(of_windows.complex_font, "Nirmala UI");
        assert_eq!(lines(&of_windows), [1.33, 1.33]);
        assert!(lines(&writing).iter().all(|it| *it > 1.33));
        assert_eq!(writing.line_of_font("Water 12"), LINE_OF_APP);
    }

    #[test]
    fn it_is_read_from_the_side_of_most_letters() {
        let arabic = written(&["تلوث المياه", "مصادر التلوث", "pH"]);
        assert!(arabic.is_from_the_right && arabic.stands_higher);
        assert!(arabic.is_text_from_the_right("مياه نظيفة (water)"));
        assert!(arabic.is_text_from_the_right("2.5%"));
        assert!(!arabic.is_text_from_the_right("The word ماء means water"));
        let english = written(&["Water", "ماء"]);
        assert!(!english.is_from_the_right && !english.stands_higher);
        assert!(!english.is_text_from_the_right("12"));
        assert!(stands_higher("Water ماء") && !stands_higher("Вода 12"));
    }
}
