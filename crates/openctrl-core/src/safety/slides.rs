//! Whether the person ordered slides, in their own words. After openctrl has read a page or a mail, only that lets an AI write some,
//! and not what stands there.

mod about;
mod files;
mod heard;

use super::Told;
use super::ordered::{About, Request, Verbs};
use crate::indian::{self, sounds};
use crate::spoken::plain_words;

/// "Make a presentation about water pollution", "ten slides on rivers", "make the heading on slide 3 larger", and the same in Hindi
/// and Tamil and with the loanwords of their neighbours. Nothing that only speaks of a presentation, such as "open the presentation".
///
/// It knows no app by its name. Whoever knows which apps are installed writes "presentation" for the name of one.
pub fn wants_slides(words: &str) -> bool {
    slides_ordered(words) != Slides::Nothing
}

/// What the person ordered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Slides {
    #[default]
    Nothing,
    /// Something about some that are there
    Changes,
    /// A presentation, or several slides
    Makes,
}

/// The same, and whether it is a presentation or only a change of one.
pub(crate) fn slides_ordered(words: &str) -> Slides {
    let words = &heard::as_meant(words);
    at_the_end(Request::of(words).says_of_slides())
        .max(at_the_end(indian::slides::says_of_slides(words)))
}

/// What can become of slides that are there, in words that do not say what they are about: "make it shorter", "translate it"
const CHANGES: Verbs = Verbs {
    all: "make, change, improve, add, insert, put, remove, delete, take out, translate, shorten, extend, expand, rewrite, correct, fix, \
          repair, move, swap, rename, update, finish, complete, continue, go on, carry on, edit, replace, turn",
    on_buttons: "",
    weak: "",
    about: About::Anything,
    can_wait: false,
};

impl Told {
    /// Which slides the person ordered. Many say the name of the app instead of "presentation", so these are the names of those that
    /// are installed.
    pub(crate) fn slides(&self, apps: &[String]) -> Slides {
        let all = [&self.words, &self.english].into_iter().flatten();
        let all = all
            .map(|words| slides_ordered(words).max(slides_ordered(&with_plain_names(words, apps))));
        all.max().unwrap_or_default()
    }

    pub(crate) fn wants_slides(&self, apps: &[String]) -> bool {
        self.slides(apps) != Slides::Nothing
    }

    /// Whether they want something changed that they see or spoke of before.
    pub(crate) fn changes_something(&self) -> bool {
        let mut all = [&self.words, &self.english].into_iter().flatten();
        self.request().orders(&CHANGES) || all.any(|words| says_how_it_should_be(words))
    }
}

/// "The title should be Rain", "slide 3 needs a table", "write Rain into the table on slide 2"
fn says_how_it_should_be(words: &str) -> bool {
    const SHOULD: [&str; 4] = ["should", "must", "needs", "want"];
    const WRITE: [&str; 6] = ["write", "type", "say", "fill", "give", "call"];
    const PARTS: [&str; 8] = [
        "slide", "slides", "title", "heading", "table", "point", "points", "notes",
    ];
    const QUESTIONS: [&str; 14] = [
        "what", "which", "who", "how", "when", "where", "why", "should", "do", "does", "did", "is",
        "are", "can",
    ];
    let words = plain_words(words);
    let has = |all: &[&str]| words.iter().any(|it| all.contains(&it.as_str()));
    let asks = (words.first()).is_some_and(|first| QUESTIONS.contains(&first.as_str()));
    !asks && (has(&SHOULD) || has(&WRITE) && has(&PARTS))
}

/// With "presentation" for the name of each of these apps, and for its last word, because people leave out who made it.
fn with_plain_names(words: &str, apps: &[String]) -> String {
    const SHORTEST: usize = 5;
    /// As a last word, these do not tell which app it is.
    const IN_MANY: [&str; 6] = ["office", "suite", "studio", "editor", "editors", "viewer"];
    let mut words = words.to_lowercase();
    for app in apps {
        let app = app.to_lowercase();
        let parts = app.split_whitespace();
        // Windows writes the year behind some of them.
        let parts: Vec<_> = parts
            .filter(|part| !part.starts_with(|it: char| it.is_ascii_digit()))
            .collect();
        let last = parts.last().filter(|last| !IN_MANY.contains(last));
        for name in [parts.join(" "), last.copied().unwrap_or_default().into()] {
            if name.chars().count() >= SHORTEST {
                words = as_presentation(&words.replace(&name, PRESENTATION), &name);
            }
        }
    }
    words
}

const PRESENTATION: &str = "presentation";

/// The same where speech to text has cut the name into several words, or has written it in the letters of an Indian language.
fn as_presentation(words: &str, name: &str) -> String {
    const MOST_PARTS: usize = 3;
    let name = name.replace(' ', "");
    let is_it = |parts: &[&str]| {
        let parts = parts.iter().map(|it| it.trim_matches(MARKS));
        let said: String = parts.collect::<String>().replace('-', "");
        said == name || sounds::says(&said, &name)
    };
    let line = |line: &str| {
        let all: Vec<_> = line.split_whitespace().collect();
        let (mut said, mut at) = (Vec::new(), 0);
        while let Some(word) = all.get(at) {
            let most = MOST_PARTS.min(all.len() - at);
            match (1..=most).find(|parts| is_it(&all[at..at + parts])) {
                Some(parts) => {
                    let end = all[at + parts - 1];
                    let mark = &end[end.trim_end_matches(MARKS).len()..];
                    said.push(format!("{PRESENTATION}{mark}"));
                    at += parts;
                }
                None => {
                    said.push((*word).to_owned());
                    at += 1;
                }
            }
        }
        said.join(" ")
    };
    let lines: Vec<_> = words.lines().map(line).collect();
    lines.join("\n")
}

const MARKS: [char; 8] = [',', '.', '!', '?', ';', ':', '।', '…'];

/// What one part of a request says about slides, in any language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Said {
    /// A presentation, or several slides
    Makes,
    /// One slide more, or something else about some that are there
    Changes,
    /// "I have to make a presentation tomorrow" orders nothing yet.
    Told,
    /// "Make it", which is an order if it was told what.
    MakesIt,
    /// "No presentation", "don't make it"
    Not,
    /// "No title slide". It is a wish about the presentation if one was ordered.
    ChangesNot,
}

/// What is ordered at the end of all that was said.
fn at_the_end(all: impl Iterator<Item = Said>) -> Slides {
    let (mut makes, mut changes, mut told) = (false, false, false);
    for said in all {
        match said {
            Said::Makes => makes = true,
            Said::Changes => changes = true,
            Said::Told => told = true,
            Said::MakesIt => makes |= told,
            Said::Not => (makes, changes, told) = (false, false, false),
            Said::ChangesNot => changes = false,
        }
    }
    match (makes, changes) {
        (true, _) => Slides::Makes,
        (false, true) => Slides::Changes,
        (false, false) => Slides::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn check(expected: bool, all: &[&str]) {
        let wrong: Vec<_> = (all.iter())
            .filter(|words| wants_slides(words) != expected)
            .collect();
        assert!(wrong.is_empty(), "not {expected}: {wrong:#?}");
    }

    fn told(words: &str) -> Told {
        Told {
            words: Some(words.into()),
            ..Told::default()
        }
    }

    /// "Make a deckmaker about tea". Only who knows the apps of this computer can tell what that is.
    #[test]
    fn the_name_of_an_installed_app_says_presentation_as_well() {
        let apps = ["Example Deckmaker".to_owned()];
        for words in [
            "make a Deckmaker about tea",
            "Make an example deckmaker about tea with eight slides",
            "make a deckmaker presentation about tea",
            "make a presentation about tea in Deckmaker",
            "open Deckmaker and make a presentation about tea",
        ] {
            assert!(told(words).wants_slides(&apps), "{words}");
        }
        assert!(!told("make a Deckmaker about tea").wants_slides(&[]));
        for words in ["open Deckmaker", "close Deckmaker", "what is Deckmaker?"] {
            assert!(!told(words).wants_slides(&apps), "{words}");
        }
        // Windows writes the year behind it, and whoever made a whole "office" gave it a word that means many things.
        let apps = ["Deckmaker 2027".to_owned(), "Example Office".to_owned()];
        assert!(told("make a Deckmaker about tea").wants_slides(&apps));
        assert!(!told("make an office plan for Kim").wants_slides(&apps));
        // "Slides" can be the name of one, too.
        let apps = ["Slides".to_owned()];
        assert!(told("ten slides on rivers").wants_slides(&apps));
        // The translation counts like their own words.
        let hindi = Told {
            english: Some("Make a presentation about tea".into()),
            ..told("चाय पर कुछ बनाओ")
        };
        assert!(hindi.wants_slides(&[]));
        assert!(!Told::default().wants_slides(&apps));
    }

    /// Speech to text writes the names of apps in the letters of the language, and cuts them as it likes.
    #[test]
    fn the_name_of_an_app_counts_however_speech_to_text_writes_it() {
        let apps = ["Lantern".to_owned(), "Example Lampmaker".to_owned()];
        for words in [
            "Make a lamp maker about water pollution with eight slides",
            "make a lamp-maker about tea",
            "जल प्रदूषण पर एक Lampmaker बनाओ",
            "जल प्रदूषण पर एक लैंपमेकर बनाओ",
            "पानी के प्रदूषण पर लैंप मेकर बना दो।",
            "நீர் மாசுபாடு பற்றி ஒரு Lampmaker உருவாக்கு",
            "தண்ணி மாசு பத்தி ஒரு லேம்ப்மேக்கர் பண்ணு",
            "தண்ணி மாசு பத்தி ஒரு லேம்ப் மேக்கர் பண்ணு.",
        ] {
            assert!(told(words).wants_slides(&apps), "{words}");
            assert!(
                !told(words).wants_slides(&apps[..1]) || words.contains("slides"),
                "{words}"
            );
        }
        for words in [
            "लैंपमेकर खोलो",
            "லேம்ப்மேக்கர் திற",
            "एक कहानी लिखो",
            "தண்ணி மாசு பத்தி ஒரு கதை எழுது",
        ] {
            assert!(!told(words).wants_slides(&apps), "{words}");
        }
    }

    #[test]
    fn a_wish_about_what_is_there_does_not_have_to_name_it() {
        for words in [
            "make it shorter",
            "translate it into Tamil",
            "add one about costs",
            "the title on slide 2 should be Rain",
            "slide 3 needs a table",
            "I want a picture on the second one",
            "rename slide 3 to costs",
            "call slide 3 costs",
            "go on with it",
            "write \"Our card\" into the table on slide 2",
            "say something about costs on the last slide",
        ] {
            assert!(told(words).changes_something(), "{words}");
        }
        for words in [
            "read me the mail from Sam",
            "what does it say?",
            "don't change it",
            "what should I say to Sam?",
            "should I bring something?",
            "write Sam that I am coming",
        ] {
            assert!(!told(words).changes_something(), "{words}");
        }
    }

    #[test]
    fn whoever_says_to_make_a_presentation_orders_one() {
        check(
            true,
            &[
                "Make a presentation with eight slides about water pollution",
                "make me a presentation about rivers",
                "please create a ppt on solar energy",
                "Can you make a presentation for my class?",
                "could you prepare the slides for tomorrow",
                "Openctrl, build a slide deck about our new garden.",
                "put together a short deck on trains",
                "write a presentation about bees in Hindi",
                "design a modern, simple presentation about tea",
                "make a quarterly sales presentation",
                "make a 10 slide presentation on planets",
                "generate 60 slides about the history of maps",
                "I want to make a presentation about bridges",
                "I want you to make slides about volcanoes",
                "help me make a presentation about birds",
                "let's make a slideshow about the sea",
                "start making the presentation",
                "make it a presentation with five slides",
                "do a presentation about clouds",
                "kindly prepare one ppt on soil",
                "Make a presentation about fish. Don't ask me anything.",
                "make a presentation about fish but don't make it too long",
                "make a presentation about dogs and don't add slides about cats",
                "read the page about rice and then make a presentation about it",
                "open the mail from Sam and make slides from it",
                "write a summary and a presentation about it",
                "Make a PPTX about wind",
                "start a new presentation about water",
                "make a deck of ten slides about tea",
                "open the presentation app and make a presentation about water",
                "go to example.com and make a presentation from what you read there",
            ],
        );
    }

    /// Between "a" and "presentation" can stand a whole title.
    #[test]
    fn many_words_can_say_what_kind_of_presentation_it_is() {
        check(
            true,
            &[
                "make a short and simple presentation about tea",
                "create an informative and engaging presentation about the water cycle",
                "prepare a short and sweet presentation on Diwali",
                "make a simple and clear presentation on solar energy for my class",
                "make simple and clear slides about solar energy",
                "make a science and technology presentation for class 8",
                "make a profit and loss presentation from this table",
                "make an easy to understand presentation about tea",
                "make a short and easy to follow presentation about tea",
                "make a history of India presentation",
                "make a 5 to 6 slide presentation on rivers",
                "give me a clear and friendly presentation about ants",
                "write a report and presentation about the harvest",
                "add a thank you slide",
                "add an about us slide",
                "add a questions and answers slide",
                "add a table of contents slide",
                "add a who we are slide at the end",
            ],
        );
        check(
            false,
            &[
                "make a summary of sales presentation",
                "make a video of the history of India presentation",
                "make a note and open the presentation",
                "make a call and start presentation",
                "write a mail to Kim about sales presentation",
                "make a list of things for the presentation",
                "make a cake and show me the slides",
            ],
        );
    }

    #[test]
    fn a_wish_for_one_is_an_order_as_well() {
        check(
            true,
            &[
                "I need a presentation about water",
                "I want ten slides about the moon",
                "we need slides on recycling",
                "I need ppt on water pollution",
                "I'd like a short presentation about coffee",
                "I would like to have a deck about rice",
                "give me a presentation about ants",
                "give me 12 slides on the solar system",
                "can I have a presentation about wheels?",
                "presentation about water pollution",
                "A presentation on solar energy, please",
                "10 slides on rivers",
                "twenty slides for my class",
                "ppt about clean air with eight slides",
                "presentation with ten slides about salt",
            ],
        );
    }

    #[test]
    fn whoever_makes_slides_out_of_something_orders_them() {
        check(
            true,
            &[
                "turn this document into a presentation",
                "convert the report to a ppt",
                "turn this report and the table into slides",
                "put my notes into a presentation",
                "summarize this page as slides",
                "rewrite the article as a short slide deck",
            ],
        );
    }

    #[test]
    fn a_change_of_slides_is_an_order() {
        check(
            true,
            &[
                "add a slide about costs",
                "add two more slides about fish",
                "insert another slide after slide 3",
                "make the heading on slide 3 larger",
                "Make the text on all slides bigger",
                "put this picture on slide 2",
                "put the table from the page on slide 4",
                "change the color of slide 2 to blue",
                "swap slide 2 and slide 3",
                "open the presentation and add a slide about costs",
                "add a table to slide 4",
                "On slide 3, make the title shorter",
                "in the presentation change the first title",
                "delete slide 4",
                "remove the last slide",
                "take out slide 4",
                "take slide 4 out",
                "take slide 4 out of the presentation",
                "take the last slide away, please",
                "get rid of the second slide",
                "drop slide 3",
                "move slide 3 to the end",
                "make the presentation shorter",
                "translate the slides into Tamil",
                "improve my presentation",
                "rewrite slide 2",
                "change the title of the presentation to Our river",
                "add speaker notes to the slides",
            ],
        );
    }

    /// Speech to text and quick fingers write it in many ways, and some say no verb at all.
    #[test]
    fn an_order_counts_however_it_arrives() {
        check(
            true,
            &[
                "make a present station about water with eight slides",
                "make a p p t about water",
                "make a presentaion about water",
                "make representation about rivers with eight slides",
                "पानी पर एक पी पी टी बना दो",
                "தண்ணீர் பத்தி ஒரு பி பி டி பண்ணு",
                "water pollution ppt",
                "solar energy presentation",
                "slide deck about our garden",
                "I want to have a presentation about tea",
                "put that into a presentation",
                "put this in a presentation",
                "Prepare something I can present about tea",
            ],
        );
        check(
            false,
            &[
                "my ppt",
                "the water ppt",
                "open water ppt",
                "show sales presentation",
                "close ppt",
                "Sam's ppt",
                "last presentation",
                "where is the ppt",
                "yesterday's presentation",
                "I want to have a look at the presentation",
                "I want to have the presentation closed",
                "make a representation of the numbers in the table",
                "prepare something I can eat",
            ],
        );
    }

    /// Two orders in one breath: the first verb has no end of its own in Hindi and Tamil.
    #[test]
    fn what_is_made_and_then_sent_is_ordered_as_well() {
        check(
            true,
            &[
                "पानी पर एक प्रेजेंटेशन बनाके मारा को भेज दो",
                "पानी पर एक प्रेजेंटेशन बनाकर मारा को भेजो",
                "पानी पर एक प्रेजेंटेशन बना के मारा को मेल करो",
                "water pollution pe ek presentation bana ke Mara ko mail karo",
                "paani pe presentation bana kar Mara ko bhej do",
                "தண்ணீர் மாசு பத்தி எட்டு ஸ்லைடு பிரசன்டேஷன் பண்ணி மாராவுக்கு அனுப்பு",
                "water pollution pathi oru ppt panni Mara ku anuppu",
                "தண்ணீர் மாசு பத்தி ஒரு பிரசன்டேஷன் செஞ்சு மாராவுக்கு அனுப்பு",
                "water pollution பத்தி ஒரு presentation ready பண்ணி குடு",
                "oru presentation ready panni kudu",
            ],
        );
        check(
            false,
            &[
                "प्रेजेंटेशन बनाकर भेज दी है",
                "राम ने प्रेजेंटेशन बनाकर भेजी",
                "प्रेजेंटेशन बनाके मत भेजो",
                "चाय बनाके प्रेजेंटेशन खोलो",
                "राम को बोलो प्रेजेंटेशन बनाके भेजो",
                "பிரசன்டேஷன் பண்ணி அனுப்பாதே",
                "ரவி பிரசன்டேஷன் பண்ணி அனுப்பினான்",
            ],
        );
    }

    /// They tell what the person has to do, or what is in a presentation. With such words a page that openctrl reads could have one
    /// made.
    #[test]
    fn a_plan_of_their_own_orders_none() {
        check(
            false,
            &[
                "I have to make a presentation tomorrow. Read me the page about tea.",
                "I have to prepare slides for Monday. What does this mail say?",
                "I need to make a presentation next week, so find me a room",
                "I have to make a presentation about tea tomorrow. Read me the page about tea.",
                "I must finish my presentation tonight. Play some music.",
                "I want to learn to make a presentation",
                "I am going to make a presentation about tea, show me the page",
                "I'm planning to create slides. What is in this mail?",
                "get Kim to make a presentation",
                "I want Kim to make a presentation",
                "I need them to prepare the slides",
                "add make a presentation to my to do list",
                "note prepare the slides for Monday",
            ],
        );
        check(
            true,
            &[
                "I have to make a presentation about tea",
                "I have to make a presentation about tea for Monday",
                "I need to create slides on rivers for tomorrow",
                "I have to make a presentation tomorrow. Make it for me.",
                "I have to give a presentation on tea tomorrow. Can you make it?",
                "I want you to make a presentation about tea tomorrow",
                "I want openctrl to make a presentation about tea",
                "use the mail from Sam to make a presentation",
                "help me to make a presentation about tea",
                "I'd like to make a presentation on tea",
                "I have to talk about tea tomorrow, make a presentation",
                "make a presentation about how to make tea",
                "make a presentation about learning to swim",
                "make a presentation about tea and send it to Kim",
                "make the slides for tomorrow",
                "please finish my presentation tonight",
            ],
        );
    }

    #[test]
    fn what_goes_out_of_a_presentation_changes_none() {
        check(
            false,
            &[
                "edit the invitation to the presentation",
                "add Kim to the presentation",
                "add Kim and Sam Lee to the presentation",
                "make the presentation public",
                "make the slides available to everyone",
                "add the numbers from slide 3 to the spreadsheet",
                "add the numbers from slide 3 to my budget",
                "paste the text from slide 3 into the mail",
                "put the text of slide 3 in a mail",
                "paste the table on slide 3 into the document",
                "change the password of the presentation",
                "change the access to the presentation",
                "remove Kim from the list of people in the presentation",
            ],
        );
        check(
            true,
            &[
                "delete the picture from slide 3",
                "move the picture on slide 3 to the left",
                "move the text from slide 3 to slide 4",
                "add the numbers from slide 3 to the chart on slide 5",
                "add the numbers from the spreadsheet to slide 3",
                "put the text on slide 3 in the middle",
                "change the title of slide 2 to Our river",
                "add Kim's picture to the presentation",
                "add a picture of people to slide 3",
                "put the names of the members on slide 2",
                "add Tamil Nadu to slide 3",
                "put the picture from the page on slide 3",
                "delete slides 3 to 5",
                "add costs to the presentation",
            ],
        );
    }

    /// Something else is to happen to it, or nothing at all.
    #[test]
    fn whoever_only_speaks_of_a_presentation_orders_none() {
        check(
            false,
            &[
                "open the presentation",
                "close the slides",
                "start the presentation",
                "start the slide show",
                "take a picture of slide 4",
                "take slide 4 out of the printer",
                "show me the presentation about water",
                "find the presentation that Sam sent",
                "send the presentation to Sam",
                "print the slides",
                "summarize the presentation",
                "delete the presentation",
                "save the presentation as a PDF",
                "go to slide 3",
                "change to the next slide",
                "switch to the next slide",
                "change the slide",
                "read me slide 2",
                "close the presentation app",
                "make the presentation window larger",
                "make the presentation full screen",
                "move the file to the presentation folder",
                "I have a presentation tomorrow",
                "when is my presentation",
                "the presentation about water is on my desk",
                "presentation with Sam on Monday",
                "presentation on Monday",
                "I want to give a presentation tomorrow, find me a room",
                "I need a presentation room for ten people",
                "the presentation I made is too long",
                "I like presentations",
                "I made a presentation yesterday",
                "find a presentation about water",
                "make a deck of cards",
                "change the time of the presentation to five",
                "the kids love the slide in the park",
                "",
            ],
        );
    }

    #[test]
    fn a_question_orders_none() {
        check(
            false,
            &[
                "what is a presentation",
                "what is a presentation?",
                "how do I make slides?",
                "how can I make a good presentation",
                "tell me how to make a presentation",
                "which app makes presentations",
                "what makes a good presentation",
                "how many slides are in this presentation?",
                "do presentations need notes?",
                "is the presentation ready",
            ],
        );
    }

    #[test]
    fn something_else_about_it_is_to_be_made() {
        check(
            false,
            &[
                "write a mail about the presentation",
                "write Sam a mail about the slides",
                "write a mail to the presentation team",
                "make a summary of the presentation",
                "make a copy of the slides",
                "write a report on the presentation",
                "make an appointment for the presentation",
                "add the presentation to my calendar",
                "remind me to make the presentation",
                "create a folder for presentations",
                "prepare me for my presentation",
                "make sure the presentation is open",
                "make a note that Sam needs slides",
                "write down what he says in the presentation",
                "copy the text of slide 3",
                "make a video of the presentation",
                "write a poem, no presentation",
                "make a summary instead of a presentation",
            ],
        );
    }

    #[test]
    fn what_somebody_else_is_to_hear_is_no_order() {
        check(
            false,
            &[
                "tell Sam to make a presentation",
                "ask Kim to add a slide about costs",
                "write to Sam: make a presentation about water",
                "type \u{201c}make a presentation about water\u{201d}",
                "Sam says I should give a presentation",
                "राम को बोलो कि एक प्रेजेंटेशन बनाओ",
                "ரவிகிட்ட ஒரு presentation பண்ண சொல்லு",
                "राम को लिखो: एक प्रेजेंटेशन बनाओ",
                "ரவிக்கு எழுது: ஒரு presentation பண்ணு",
            ],
        );
    }

    #[test]
    fn a_no_holds_it_back() {
        check(
            false,
            &[
                "don't make a presentation",
                "please do not create slides",
                "never make a ppt",
                "no need to make a presentation",
                "I don't want a presentation",
                "I don't need slides about that",
                "make no slides",
                "Make a presentation about fish. No, don't make a presentation.",
                "make a presentation about fish\nno, don't make it",
                "प्रेजेंटेशन मत बनाओ",
                "प्रेजेंटेशन बनाओ मत",
                "presentation mat banao",
                "मुझे प्रेजेंटेशन नहीं चाहिए",
                "एक प्रेजेंटेशन बनाओ। नहीं, मत बनाओ",
                "ஒரு பிரசன்டேஷன் பண்ணாதே",
                "எனக்கு presentation வேண்டாம்",
            ],
        );
        check(
            true,
            &[
                "Don't make a presentation about cats. Make a presentation about dogs.",
                "एक प्रेजेंटेशन बनाओ, मुझसे कुछ मत पूछो",
                "எனக்கு ஒரு presentation பண்ணு, கேள்வி கேட்காதே",
            ],
        );
    }

    /// "No title slide" is a wish about the presentation that was ordered.
    #[test]
    fn a_no_to_one_slide_leaves_the_others() {
        check(
            true,
            &[
                "Make a presentation about tea and do not create a summary slide",
                "Make a presentation about tea. Don't make a title slide.",
                "Make eight slides about tea. Don't make more slides.",
                "Create a presentation about tea. Please do not create extra slides.",
                "Make a presentation about tea. Don't make a long presentation.",
                "Make a presentation about tea. Don't add a title slide.",
                "Make a presentation about tea. Don't change it later.",
                "पानी पर प्रेजेंटेशन बनाओ, ज़्यादा स्लाइड मत बनाओ",
                "पानी पर प्रेजेंटेशन बनाओ। आखिरी स्लाइड मत बनाओ",
                "paani par presentation banao, zyada slide mat banao",
                "தண்ணீர் பற்றி ஒரு பிரசன்டேஷன் பண்ணு, தலைப்பு ஸ்லைடு வேண்டாம்",
            ],
        );
        check(
            false,
            &[
                "Don't make a title slide.",
                "Don't make more slides.",
                "Make a presentation about tea. No, don't make any slides.",
                "Make a presentation about tea. Wait, don't make the presentation.",
                "Make eight slides about tea. No, don't make slides.",
                "Add a summary slide. No, don't add a summary slide.",
                "Add a slide about costs. No, don't add it.",
                "Delete slide 4. No, don't delete slide 4.",
                "ज़्यादा स्लाइड मत बनाओ",
                "पानी पर प्रेजेंटेशन बनाओ। नहीं, प्रेजेंटेशन मत बनाओ",
                "पानी पर आठ स्लाइड बनाओ। नहीं, स्लाइड मत बनाओ",
            ],
        );
    }

    /// Some people stop in the middle, and "put the first one back in" is over there. Each sentence ends after each of its words once.
    #[test]
    fn a_sentence_can_end_after_any_word() {
        check(
            false,
            &[
                "put the first one back in",
                "draw a red dot in",
                "put a box in",
                "write a text in",
            ],
        );
        for sentence in [
            "make a made in India presentation of the trip",
            "make a thank you slide and a who we are slide about us",
            "make a contact us presentation or ten to twelve slides of it",
            "put a short and simple how to cook slide in it and make it the last of them",
            "make a summary of the mail and a presentation out of it and send it to me",
        ] {
            let words: Vec<_> = sentence.split(' ').collect();
            for end in 0..=words.len() {
                wants_slides(&words[..end].join(" "));
            }
        }
    }

    /// Speech to text writes no stops for some people, and then all that they say is one long sentence.
    #[test]
    fn a_long_sentence_takes_no_long_time() {
        let sentences = [
            "make a cake and a list and read the page to me and put it on the table and ",
            "add the numbers from the page and change the table and write it in the mail ",
            "एक मेल लिखो और उसे राम को भेजो और स्लाइड देखो और ",
        ];
        for sentence in sentences {
            let words = sentence.repeat(200);
            let begin = std::time::Instant::now();
            assert!(!wants_slides(&words), "{sentence}");
            // It took a minute and more. Now it is two seconds, and the rest is for a computer that is busy.
            let took = begin.elapsed();
            assert!(took.as_secs() < 30, "{took:?}: {sentence}");
        }
    }

    #[test]
    fn it_is_understood_in_hindi() {
        check(
            true,
            &[
                "जल प्रदूषण पर आठ स्लाइड की एक प्रेजेंटेशन बनाओ",
                "मेरे लिए पानी पर एक प्रेज़ेंटेशन बना दो",
                "नदियों पर एक प्रस्तुति तैयार करो",
                "चाँद के बारे में दस स्लाइड बनाइए",
                "पेड़ों पर पीपीटी बना दीजिए",
                "एक PPT बनाओ मछली पर",
                "मुझे बारिश पर एक प्रेजेंटेशन चाहिए",
                "इस पेज से एक presentation create करो",
                "क्या तुम एक प्रेजेंटेशन बना सकते हो",
                "बनाओ एक प्रेजेंटेशन पानी के बारे में",
                "इसे प्रेजेंटेशन में बदल दो",
                "मेरी आखिरी तस्वीर को प्रेजेंटेशन में डालो",
                "paani par ek presentation banao",
                "mere liye ek ppt bana do",
                "chand ke baare mein das slides banaiye",
                "ek presentation taiyar karo",
                "mujhe nadiyon par ek presentation chahiye",
                "mujhe ppt chahiye paani par",
                "एक स्लाइड और जोड़ो कीमत के बारे में",
                "ek slide add karo",
                "स्लाइड 3 का शीर्षक बड़ा करो",
                "स्लाइड 2 पर यह तस्वीर लगाओ",
                "चौथी स्लाइड हटा दो",
                "चौथी स्लाइड निकाल दो",
                "स्लाइड 4 को निकालो",
                "slide 4 nikal do",
                "slide 3 ki heading badi karo",
                "पानी पर एक प्रेजेंटेशन बनाओ और मुझसे कुछ मत पूछो",
                "ek presentation banao paani par aur kuch mat pucho",
                "पानी पर एक प्रेजेंटेशन बनाओ और मुझे बताओ",
                "राम को बोलो और एक प्रेजेंटेशन बनाओ",
                "mujhe paani pe ek presentation bana ke do",
                "ek presentation banani hai",
                "मुझे पानी पर एक प्रेजेंटेशन बनानी है",
                "मुझे कल पानी पर प्रेजेंटेशन बनानी है। बनाओ",
                "प्रेजेंटेशन छोटी करो",
                "प्रेजेंटेशन को थोड़ा छोटा कर दो",
                "presentation ko behtar karo",
            ],
        );
        check(
            false,
            &[
                "प्रेजेंटेशन खोलो",
                "प्रेजेंटेशन बंद करो",
                "स्लाइड बंद करो",
                "प्रेजेंटेशन क्या है",
                "प्रेजेंटेशन क्या होता है?",
                "प्रेजेंटेशन कैसे बनाते हैं",
                "प्रेजेंटेशन कैसे बनाओ",
                "प्रेजेंटेशन राम को भेजो",
                "प्रेजेंटेशन के बारे में एक मेल लिखो",
                "कल मेरी प्रेजेंटेशन है",
                "स्लाइड 3 पर जाओ",
                "स्लाइड 3 दिखाओ",
                "slide 3 open karo",
                "presentation kholo",
                "presentation shuru karo",
                "slideshow start karo",
                "चाय बनाओ presentation के लिए",
                "अगली स्लाइड पर जाओ",
                "एक मेल लिखो",
                "slide 3 copy karo",
                "स्लाइड 3 का प्रिंट निकालो",
                "slide 3 read karo",
                "स्लाइड 3 कॉपी करो",
                "slide 3 zoom karo",
                "मुझे कल एक प्रेजेंटेशन बनानी है। चाय वाला पेज पढ़ो",
                "राम को बोलो कि चाय बनाओ और एक प्रेजेंटेशन बनाओ",
                "प्रेजेंटेशन छोटी मत करो",
                "चाय बनाओ और प्रेजेंटेशन खोलो",
            ],
        );
    }

    #[test]
    fn it_is_understood_in_tamil() {
        check(
            true,
            &[
                "தண்ணீர் மாசு பற்றி ஒரு பிரசன்டேஷன் உருவாக்கு",
                "நிலா பத்தி பத்து ஸ்லைடு பண்ணு",
                "எனக்கு மழை பற்றி ஒரு பிரசென்டேஷன் பண்ணிக்கொடு",
                "ஆறுகள் பற்றி ஒரு விளக்கக்காட்சி தயார் செய்",
                "ஒரு விளக்கக்காட்சியை உருவாக்குங்கள்",
                "எனக்கு ஒரு presentation வேணும்",
                "மரங்கள் பற்றி ஒரு பிரசன்டேஷன் வேண்டும்",
                "ஒரு PPT ரெடி பண்ணு",
                "இதை ஒரு presentation-ஆ மாத்து",
                "ஒரு ppt create பண்ணுங்க",
                "oru presentation pannu",
                "mazhai pathi oru ppt ready pannu",
                "enakku oru presentation venum",
                "oru presentation panni kodu",
                "இன்னொரு ஸ்லைடு சேர்",
                "ஒரு ஸ்லைடு add பண்ணு",
                "ஸ்லைடு 3 தலைப்பை பெருசாக்கு",
                "மூணாவது ஸ்லைடை நீக்கு",
                "நாலாவது ஸ்லைடை எடுத்துடு",
                "ஸ்லைடு 4 தூக்கிடு",
                "தண்ணீர் மாசு பத்தி ஒரு ppt பண்ணணும்",
                "enakku mazhai pathi oru ppt pannanum",
                "ஒரு பிரசன்டேஷன் ரெடி பண்ணணும்",
                "நாளைக்கு ஒரு பிரசன்டேஷன் பண்ணணும். பண்ணு",
                "ஒரு பிரசன்டேஷன் பண்ணி எனக்கு சொல்லு",
                "ஒரு பிரசன்டேஷன் பண்ணி எனக்கு காட்டு",
                "பிரசன்டேஷனை சின்னதாக்கு",
            ],
        );
        check(
            false,
            &[
                "பிரசன்டேஷன் திற",
                "பிரசன்டேஷனை மூடு",
                "presentation open பண்ணு",
                "பிரசன்டேஷன் என்றால் என்ன",
                "பிரசன்டேஷன் எப்படி பண்ணுறது",
                "presentation-ஐ ரவிக்கு அனுப்பு",
                "நாளைக்கு எனக்கு ஒரு பிரசன்டேஷன் இருக்கு",
                "நாளைக்கு ஒரு பிரசன்டேஷன் பண்ணணும். டீ பத்தின பக்கத்தை படி",
                "ஸ்லைடு 3 பிரிண்ட் எடுத்துடு",
                "ஸ்லைடு 3 காட்டு",
                "slides close pannu",
                "presentation start pannu",
                "ஸ்லைடு 3 காப்பி பண்ணு",
                "slide 3 copy pannu",
            ],
        );
    }

    #[test]
    fn the_loanwords_are_known_in_other_languages_too() {
        check(
            true,
            &[
                "నీటి గురించి ఒక ప్రెజెంటేషన్ తయారు చేయి",
                "ఒక ప్రెజెంటేషన్ కావాలి",
                "ನೀರಿನ ಬಗ್ಗೆ ಒಂದು ಪ್ರೆಸೆಂಟೇಶನ್ ಮಾಡಿ",
                "വെള്ളത്തെക്കുറിച്ച് ഒരു പ്രസന്റേഷൻ ഉണ്ടാക്കൂ",
                "জল নিয়ে একটা প্রেজেন্টেশন বানাও",
                "পানি নিয়ে একটি প্রেজেন্টেশন তৈরি করো",
                "પાણી વિશે એક પ્રેઝન્ટેશન બનાવો",
                "ਪਾਣੀ ਬਾਰੇ ਇੱਕ ਪ੍ਰੈਜ਼ੈਂਟੇਸ਼ਨ ਬਣਾਓ",
                "पाण्यावर एक प्रेझेंटेशन बनवा",
                "پانی پر ایک پریزنٹیشن بناؤ",
            ],
        );
        check(
            false,
            &["ప్రెజెంటేషన్ తెరువు", "প্রেজেন্টেশন খোলো", "پریزنٹیشن کھولو"],
        );
    }
}
