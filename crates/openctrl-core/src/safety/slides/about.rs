//! What the words of the person say about slides beyond a plain order, for the moment when openctrl has read a text of somebody else:
//! whether they may mean a new presentation in words that no grammar knows, and whether they speak of one that is there already.

use super::super::Told;
use super::super::ordered::{About, Request, Verbs};
use super::{Said, Slides, heard, with_plain_names};
use crate::indian;
use crate::spoken::plain_words;

const SLIDES: [&str; 11] = [
    "slide",
    "slides",
    "presentation",
    "presentations",
    "ppt",
    "ppts",
    "pptx",
    "slideshow",
    "slideshows",
    "deck",
    "decks",
];

/// "Make a Lampmaker about tea": something is to be made, and nobody has to know what.
const MAKES: Verbs = Verbs {
    all: "make, create, build, prepare, generate, design, produce, draft, compose, develop, put together, come up with",
    on_buttons: "",
    weak: "",
    about: About::Anything,
    can_wait: false,
};

impl Told {
    /// Whether they want something made, whatever it is.
    pub(crate) fn wants_something_made(&self) -> bool {
        let own = self.words.iter().any(|words| {
            parts(words).any(|part| {
                part.iter().any(|it| indian::slides::speaks_of_making(it))
                    && !indian::slides::only_tells(&part)
            })
        });
        own || self.request().orders(&MAKES)
    }

    /// Whether they may order a new one in words that [`Told::slides`] does not know: they name slides, they speak of making, and
    /// nothing says that they only tell of it, forbid it or ask somebody else. What could come of a mistake is a new file, and nobody
    /// else has it.
    pub(crate) fn may_mean_slides(&self, apps: &[String]) -> bool {
        self.about_slides(apps).iter().any(|words| {
            let request = Request::of(words);
            let mut says = (request.says_of_slides()).chain(indian::slides::says_of_slides(words));
            let is_held_back = says.any(|it| matches!(it, Said::Told | Said::Not));
            !is_held_back && parts(words).any(|part| may_order_some(&part))
        })
    }

    /// Whether they speak of a presentation that is there: "the presentation", "slide 3", "इस प्रेजेंटेशन को".
    pub(crate) fn means_slides_that_are_there(&self, apps: &[String]) -> bool {
        self.about_slides(apps).iter().any(|words| {
            Request::of(words).speaks_of_slides_there()
                || indian::slides::speaks_of_slides_there(words)
        })
    }

    /// Whether they say what is to become different about slides, or what is wrong with them.
    pub(crate) fn wants_slides_different(&self, apps: &[String]) -> bool {
        self.slides(apps) == Slides::Changes
            || self.changes_something()
            || self.about_slides(apps).iter().any(|words| {
                indian::slides::changes_it(words)
                    || parts(words).any(|part| says_what_is_wrong(&part))
            })
    }

    /// Whether they say what it is called, or at least one word of it that says something.
    pub(crate) fn says_the_name(&self, name: &str) -> bool {
        const SHORTEST: usize = 3;
        let says_something = |word: &String| {
            word.chars().count() >= SHORTEST && !SLIDES.contains(&word.as_str()) && word != "the"
        };
        let name: Vec<_> = plain_words(name)
            .into_iter()
            .filter(says_something)
            .collect();
        let all = [&self.words, &self.english].into_iter().flatten();
        let mut said = all.flat_map(|words| plain_words(words));
        said.any(|word| name.contains(&word))
    }

    /// Their words and the translation, with "presentation" for the name of an app and for what was heard wrong.
    fn about_slides(&self, apps: &[String]) -> Vec<String> {
        let all = [&self.words, &self.english].into_iter().flatten();
        all.map(|words| heard::as_meant(&with_plain_names(words, apps)).into_owned())
            .collect()
    }
}

/// What stands between two stops, in plain words.
pub(super) fn parts(words: &str) -> impl Iterator<Item = Vec<String>> {
    const STOPS: [char; 9] = [',', '.', '!', '?', ';', ':', '।', '۔', '\n'];
    words.split(STOPS).map(plain_words)
}

pub(super) fn is_slides(word: &str) -> bool {
    SLIDES.contains(&word) || indian::slides::is_slides(word)
}

/// "How about making a presentation on tea", "एक प्रेजेंटेशन बनाओगे क्या"
fn may_order_some(part: &[String]) -> bool {
    const MAKING: [&str; 7] = [
        "making",
        "creating",
        "preparing",
        "generating",
        "building",
        "designing",
        "drafting",
    ];
    /// It is only told, somebody else is to do it, or it is not to be done.
    const HOLDS_BACK: [&str; 33] = [
        "am", "im", "is", "are", "was", "were", "be", "been", "he", "she", "they", "has", "have",
        "had", "must", "needs", "learn", "learning", "stop", "tell", "ask", "remind", "say",
        "says", "said", "dont", "not", "never", "no", "without", "who", "when", "why",
    ];
    let has = |list: &[&str]| part.iter().any(|word| list.contains(&word.as_str()));
    let speaks_of_making =
        has(&MAKING) || part.iter().any(|it| indian::slides::speaks_of_making(it));
    part.iter().any(|word| is_slides(word))
        && speaks_of_making
        && !has(&HOLDS_BACK)
        && !indian::slides::only_tells(part)
}

/// "Slide 3 is too long", "more pictures please", "the colors are ugly"
fn says_what_is_wrong(part: &[String]) -> bool {
    const WRONG: [&str; 28] = [
        "too", "more", "less", "fewer", "only", "better", "nicer", "wrong", "mistake", "mistakes",
        "typo", "typos", "error", "errors", "ugly", "boring", "missing", "longer", "shorter",
        "bigger", "larger", "smaller", "brighter", "darker", "simpler", "bad", "strange", "empty",
    ];
    const OF_SLIDES: [&str; 23] = [
        "title", "titles", "heading", "headings", "text", "texts", "table", "tables", "point",
        "points", "picture", "pictures", "image", "images", "photo", "photos", "color", "colors",
        "colour", "colours", "font", "design", "layout",
    ];
    /// Somebody gets it or hears it, so it is no wish about the slides.
    const FOR_OTHERS: [&str; 8] = [
        "tell", "answer", "reply", "send", "write", "mail", "message", "ask",
    ];
    let has = |list: &[&str]| part.iter().any(|word| list.contains(&word.as_str()));
    let is_about_slides = has(&OF_SLIDES) || part.iter().any(|word| is_slides(word));
    is_about_slides && has(&WRONG) && !has(&FOR_OTHERS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(words: &str) -> Told {
        Told {
            words: Some(words.into()),
            ..Told::default()
        }
    }

    #[track_caller]
    fn check(is: impl Fn(&Told) -> bool, expected: bool, all: &[&str]) {
        let wrong: Vec<_> = (all.iter())
            .filter(|words| is(&told(words)) != expected)
            .collect();
        assert!(wrong.is_empty(), "not {expected}: {wrong:#?}");
    }

    #[test]
    fn whoever_speaks_of_making_slides_may_mean_an_order() {
        let is = |told: &Told| told.may_mean_slides(&[]);
        check(
            is,
            true,
            &[
                "how about making a presentation on water",
                "पानी पर एक प्रेजेंटेशन बनाओगे क्या",
                "தண்ணீர் பத்தி ஒரு பிரசன்டேஷன் பண்றியா",
                "నీటి గురించి ప్రెజెంటేషన్ చేసి పెట్టు",
            ],
        );
        check(
            is,
            false,
            &[
                "read me the mail about the presentation",
                "I have to make a presentation tomorrow. Read me this mail.",
                "I am making a presentation, read me this mail",
                "Sam is making a presentation",
                "don't make a presentation",
                "tell Sam to start making the presentation",
                "what does Sam say about the presentation?",
                "send the presentation to Sam",
                "प्रेजेंटेशन मत बनाओ",
                "मुझे कल एक प्रेजेंटेशन बनानी है। चाय वाला पेज पढ़ो",
                "राम ने प्रेजेंटेशन बनाई है, मेल पढ़ो",
                "राम को बोलो कि प्रेजेंटेशन बनाए",
                "பிரசன்டேஷன் எப்படி பண்ணுறது",
                "make a cake",
            ],
        );
    }

    #[test]
    fn what_is_there_is_told_from_what_is_new() {
        let is = |told: &Told| told.means_slides_that_are_there(&[]);
        check(
            is,
            true,
            &[
                "make the presentation in Hindi",
                "make the title on slide 3 larger",
                "shorten this presentation",
                "प्रेजेंटेशन को हिंदी में बनाओ",
                "presentation ah tamil la pannu",
                "இந்த பிரசன்டேஷனை தமிழ்ல பண்ணு",
            ],
        );
        check(
            is,
            false,
            &[
                "make a presentation from this mail",
                "presentation about water",
                "ten slides on rivers",
                "पानी पर एक प्रेजेंटेशन बनाओ",
                "இந்த மெயில்ல இருந்து ஒரு பிரசன்டேஷன் பண்ணு",
            ],
        );
    }

    #[test]
    fn a_complaint_is_a_wish_as_well() {
        let is = |told: &Told| told.wants_slides_different(&[]);
        check(
            is,
            true,
            &[
                "slide 3 is too long",
                "the text on slide 3 is too small",
                "only five slides please",
                "more pictures please",
                "the colors are ugly",
                "it has a mistake on slide two",
                "make it shorter",
                "इसे तमिल में कर दो",
                "इसे छोटा करो",
                "एक स्लाइड और जोड़ दो",
                "दूसरी स्लाइड में ये फोटो लगा दो",
                "isko tamil mein kar do",
                "இதை தமிழ்ல மாத்து",
                "இதை சின்னதாக்கு",
                "கிணறு பத்தி ஒரு ஸ்லைடு சேரு",
                "प्रेजेंटेशन को हिंदी में बनाओ",
                "presentation ah tamil la pannu",
                "இதை ஒரு பக்கமா மாத்து",
            ],
        );
        check(
            is,
            false,
            &[
                "इसे बंद कर दो",
                "இதை ஓபன் பண்ணு",
                "इसे राम को भेजो",
                "read me the mail from Sam",
                "answer Sam that I am coming",
                "tell Sam that slide 3 is too long",
                "मेल पढ़ो",
                "ரவிக்கு மெயில் அனுப்பு",
            ],
        );
    }

    #[test]
    fn one_word_of_the_name_is_enough() {
        for (words, name, says_it) in [
            ("make the one about water shorter", "Water pollution", true),
            ("make Budget shorter", "Budget", true),
            ("make the presentation shorter", "Presentation", false),
            ("make the presentation shorter", "The tea", false),
        ] {
            assert_eq!(told(words).says_the_name(name), says_it, "{words}");
        }
    }
}
