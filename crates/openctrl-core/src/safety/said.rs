//! What the person already said. Only what is completely clear counts, everything else is asked.

use super::Told;
use super::judge::says;
use super::names::{key, read};
use super::places::{is_same, is_site};
use super::refused::{Parts, REFUSALS};
use crate::address::Address;

/// With one of these in the request, a name in it may stand for the opposite.
const DOUBTS: [&str; 22] = [
    "not", "dont", "never", "without", "except", "unless", "until", "if", "when", "after",
    "before", "once", "later", "tomorrow", "instead", "cancel", "draft", "avoid", "wont", "cant",
    "first", "maybe",
];

pub(super) fn doubtful(text: &str) -> bool {
    let words = read(text).words;
    words.iter().any(|word| DOUBTS.contains(&word.as_str()))
}

/// What a person wants on an area that an app paints itself. No list of controls says what is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Canvas {
    /// The words on it belong to the drawing.
    Drawing,
    /// The words on it can be buttons.
    Game,
}

impl Canvas {
    /// What this asks for: "draw a cat without a tail" and "play a game of chess", but not "do not draw".
    pub(crate) fn wanted_in(text: &str) -> Option<Canvas> {
        const DRAWS: [&str; 8] = [
            "draw",
            "drawing",
            "sketch",
            "paint",
            "doodle",
            "scribble",
            "diagram",
            "flowchart",
        ];
        /// Only after "play": "delete the game" is something else.
        const GAMES: [&str; 14] = [
            "game",
            "games",
            "chess",
            "checkers",
            "draughts",
            "sudoku",
            "solitaire",
            "minesweeper",
            "tac",
            "puzzle",
            "crossword",
            "cards",
            "ludo",
            "carrom",
        ];
        /// So many words before it can turn it around: "I do not want you to draw".
        const NEAR: usize = 5;
        let words = read(text).words;
        let is_one_of = |list: &[&str], word: &String| list.contains(&word.as_str());
        let is_meant = |at: usize| {
            let before = &words[at.saturating_sub(NEAR)..at];
            !before.iter().any(|word| is_one_of(&REFUSALS, word))
        };
        let plays = |at: usize| {
            let after = &words[at + 1..words.len().min(at + 1 + NEAR)];
            words[at] == "play" && after.iter().any(|word| is_one_of(&GAMES, word))
        };
        let mut all = 0..words.len();
        if all.clone().any(|at| plays(at) && is_meant(at)) {
            return Some(Canvas::Game);
        }
        all.any(|at| is_one_of(&DRAWS, &words[at]) && is_meant(at))
            .then_some(Canvas::Drawing)
    }
}

impl Told {
    /// Whether the person wants a drawing or a game, by this command or one directly before it.
    pub(crate) fn canvas(&self) -> Option<Canvas> {
        let wanted = |text: &Option<String>| text.as_deref().and_then(Canvas::wanted_in);
        let said = wanted(&self.words);
        let meant = || self.words.as_ref().and_then(|_| wanted(&self.english));
        said.or_else(meant).or(self.canvas)
    }

    /// Whether the request may mean the opposite of the names in it.
    pub(super) fn doubts(&self) -> bool {
        self.words.as_deref().is_some_and(doubtful) || self.doubts_in_english()
    }

    /// Whether the person said yes to opening this place or to typing there.
    pub(super) fn agreed(&self, place: &str) -> bool {
        let mut sites = self.agreed_sites.iter();
        sites.any(|site| is_same(site, place))
    }

    /// Whether something in the request turns its meaning around.
    fn refuses(&self) -> bool {
        let mut texts = [&self.words, &self.english].into_iter().flatten();
        texts.any(|text| !Parts::of(text).refuse_nothing())
    }

    /// Whether the request holds this and does not say to stay away from it. "First open it, then look" and "check there if it
    /// rains" still want it. "Never open it" does not, and neither does a translation that says so.
    pub(super) fn wants(&self, is_in: impl Fn(&str) -> bool) -> bool {
        let wants = |text: &String| Parts::of(text).want(&is_in);
        let agrees = |english: &String| {
            let parts = Parts::of(english);
            parts.refuse_nothing() || parts.want(&is_in)
        };
        self.words.as_ref().is_some_and(wants) && self.english.as_ref().is_none_or(agrees)
    }

    fn doubts_in_english(&self) -> bool {
        self.english.as_deref().is_some_and(doubtful)
    }

    /// "Call Sam". In a list below "Call", the button "Sam" already does it.
    pub(super) fn reaches_somebody(&self) -> bool {
        const REACHES: &str = "send call message ring phone dial share invite mail email text write reply forward post pay \
                               transfer give add remove delete tell ask";
        let mut texts = [&self.words, &self.english].into_iter().flatten();
        texts.any(|text| {
            let words = read(text).words;
            words
                .iter()
                .any(|word| REACHES.split_whitespace().any(|it| it == word))
        })
    }

    /// Whether the request names this app or control, and not as something to stay away from.
    pub(super) fn names(&self, thing: &str) -> bool {
        let keys = |text: &str| -> Vec<_> { read(text).words.iter().map(|w| key(w)).collect() };
        let thing = keys(thing);
        !thing.is_empty()
            && self.wants(|text| keys(text).windows(thing.len()).any(|part| part == thing))
    }

    /// Whether the request says to write into what was in front when it came: "in this text", "fill in this form". On a page only
    /// the clearest ways of saying it count, because a page can pass on every letter at once.
    pub(super) fn writes_into(&self, place: &str, page: bool) -> bool {
        const VERBS: [&str; 11] = [
            "write", "type", "fill", "put", "add", "enter", "insert", "paste", "replace",
            "complete", "change",
        ];
        const INTO: [&str; 5] = [
            "into this",
            "fill in this",
            "fill out this",
            "fill this",
            "complete this",
        ];
        const IN: [&str; 6] = [
            "in this",
            "to this",
            "of this",
            "in the open",
            "into the open",
            "to the open",
        ];
        const THINGS: [&str; 14] = [
            "text",
            "document",
            "doc",
            "file",
            "note",
            "letter",
            "form",
            "table",
            "sheet",
            "spreadsheet",
            "draft",
            "field",
            "list",
            "slide",
        ];
        let words = self.words.as_deref().unwrap_or_default();
        let words = read(words).words;
        let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
        let points = |to: &str| {
            THINGS
                .iter()
                .any(|thing| says(&words, &[&format!("{to} {thing}")]))
        };
        let more = if page { &[][..] } else { &IN[..] };
        self.began_in.as_deref() == Some(place)
            && has(&VERBS)
            && !self.refuses()
            && INTO.iter().chain(more).any(|to| points(to))
    }

    pub(super) fn names_site(&self, host: &str) -> bool {
        self.wants(|text| {
            let mut sites = text.split_whitespace().filter_map(|word| {
                let word = word.trim_matches(|c: char| c.is_ascii_punctuation() && c != '/');
                Address::read(word)?.ok()
            });
            sites.any(|site| is_site(host, site.host()))
        })
    }

    /// Whether the person wrote exactly this somewhere in the request.
    pub(super) fn has_words(&self, text: &str) -> bool {
        let text = plain(text);
        let Some(words) = self.words.as_deref().map(plain) else {
            return false;
        };
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        words.match_indices(&text).any(|(at, _)| {
            edge(words[..at].chars().next_back()) && edge(words[at + text.len()..].chars().next())
        })
    }

    /// Whether the request says to send just this text to just this one. `strings` is everything that the message window shows.
    pub(super) fn sends(&self, strings: &[String], title: &str) -> bool {
        let Some(words) = &self.words else {
            return false;
        };
        let strings: Vec<_> = strings
            .iter()
            .map(|text| plain(text))
            .filter(|text| !text.is_empty())
            .collect();
        !self.doubts_in_english()
            && errands(words).iter().any(|errand| {
                let is_recipient = |text: &str| {
                    let text = text.trim_start_matches("To:").trim();
                    text.eq_ignore_ascii_case(&errand.to)
                };
                let known = |text: &String| {
                    *text == errand.text || is_recipient(text) || is_furniture(text)
                };
                strings.contains(&errand.text)
                    && (is_recipient(title) || strings.iter().any(|text| is_recipient(text)))
                    && strings.iter().all(known)
            })
    }
}

/// What stands in every message window and says nothing about this message.
pub(super) fn is_furniture(text: &str) -> bool {
    const FURNITURE: [&str; 20] = [
        "to",
        "cc",
        "bcc",
        "subject",
        "message",
        "send",
        "attach",
        "attach file",
        "attach files",
        "emoji",
        "gif",
        "sticker",
        "stickers",
        "new message",
        "type a message",
        "write a message",
        "cancel",
        "close",
        "format",
        "imessage",
    ];
    let words = read(text).words.join(" ");
    words.is_empty() && !text.chars().any(char::is_alphanumeric) && text.chars().count() < 3
        || FURNITURE.contains(&words.as_str())
}

/// The same text with one kind of quotation marks and spaces.
fn plain(text: &str) -> String {
    let same = |c| match c {
        '\u{201c}' | '\u{201d}' | '\u{201e}' => '"',
        '\u{2018}' | '\u{2019}' => '\'',
        c if c.is_whitespace() => ' ',
        c => c,
    };
    text.trim().chars().map(same).collect()
}

#[derive(Debug, PartialEq)]
struct Errand {
    to: String,
    text: String,
}

/// Every way to read a request as one text for one recipient. None if there is more in it, or any doubt.
fn errands(words: &str) -> Vec<Errand> {
    const VERBS: [&str; 5] = ["send", "text", "message", "tell", "write"];
    let words = plain(words);
    let mut found = Vec::new();
    let lower = words.to_ascii_lowercase();
    let start = VERBS.iter().filter_map(|verb| {
        let begins = lower.starts_with(verb) && lower[verb.len()..].starts_with(' ');
        begins.then_some(verb.len())
    });
    let polite = lower
        .strip_prefix("please ")
        .map(|rest| words.len() - rest.len());
    if let Some(at) = polite {
        return errands(&words[at..]);
    }
    let Some(rest) = start.min().map(|at| words[at..].trim()) else {
        return found;
    };
    let mut add = |to: &str, text: &str| {
        let to = recipient(to);
        if !to.is_empty() && !text.trim().is_empty() && !doubtful(&to) {
            found.push(Errand {
                to,
                text: text.trim().into(),
            });
        }
    };
    // send "See you at 5" to Sam
    let quotes: Vec<_> = rest.match_indices('"').map(|(at, _)| at).collect();
    if let [open, close] = quotes[..] {
        let around = format!("{} {}", &rest[..open], &rest[close + 1..]);
        add(&around, &rest[open + 1..close]);
        return found;
    }
    if !quotes.is_empty() {
        return found;
    }
    // message Sam: See you at 5
    if let Some((to, text)) = rest.split_once(": ") {
        add(to, text);
        return found;
    }
    // send a message to Sam saying See you at 5
    for (at, saying) in rest.match_indices(" saying ") {
        add(&rest[..at], &rest[at + saying.len()..]);
    }
    // send See you at 5 to Sam
    if let Some((text, to)) = rest.rsplit_once(" to ") {
        add(to, text);
    }
    // tell Sam I'm late, tell Sam Miller I'm late
    for (at, _) in rest.match_indices(' ').take(3) {
        add(&rest[..at], &rest[at..]);
    }
    found
}

/// "a message to Sam" and "Sam a message saying" both mean Sam.
fn recipient(text: &str) -> String {
    const FILLERS: [&str; 10] = [
        "a", "the", "message", "text", "note", "to", "saying", "that", "says", "with",
    ];
    let mut words: Vec<_> = text.split_whitespace().collect();
    let filler = |word: &&str| FILLERS.contains(&word.to_ascii_lowercase().as_str());
    while words.first().is_some_and(filler) {
        words.remove(0);
    }
    while words.last().is_some_and(filler) {
        words.pop();
    }
    words.join(" ").trim_end_matches(['.', '!', ',']).into()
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

    fn sends(words: &str, shown: &[&str]) -> bool {
        let shown: Vec<_> = shown.iter().map(|&text| text.into()).collect();
        told(words).sends(&shown, "Chat")
    }

    #[test]
    fn a_clear_order_to_send_is_understood() {
        for words in [
            "send \"See you at 5\" to Sam",
            "Send \u{201c}See you at 5\u{201d} to Sam.",
            "please send Sam \"See you at 5\"",
            "message Sam: See you at 5",
            "send a message to Sam saying See you at 5",
            "send See you at 5 to Sam",
            "text Sam See you at 5",
        ] {
            assert!(
                sends(words, &["To:", "Sam", "See you at 5", "Send"]),
                "{words}"
            );
        }
        assert!(sends(
            "tell Sam Miller I'm late",
            &["Sam Miller", "I\u{2019}m late"]
        ));
        assert!(sends("tell Sam I'm not coming", &["Sam", "I'm not coming"]));
    }

    #[test]
    fn anything_else_in_the_message_window_asks() {
        let words = "send \"See you at 5\" to Sam";
        for shown in [
            &["Sam", "Kim", "See you at 5"][..],
            &["Sam", "See you at 5", "budget.pdf"],
            &["Sam", "See you at 5", "1 attachment"],
            &["Sam", "See you at 5", "On Monday Kim wrote:"],
            &["Sam", "see you at 5"],
            &["Sam", "See you at 5!"],
            &["Sam", "See you"],
            &["Sam"],
            &["See you at 5"],
            &["Sam Miller", "See you at 5"],
            &["Samuel", "See you at 5"],
            &[],
        ] {
            assert!(!sends(words, shown), "{shown:?}");
        }
    }

    #[test]
    fn a_part_of_the_words_is_not_the_message() {
        let shown = &["Sam", "I will come"];
        for words in [
            "tell Sam I will come if it does not rain",
            "tell Sam I will come and bring a cake",
            "tell Sam that nobody knows whether I will come",
            "do not tell Sam I will come",
            "never send \"I will come\" to Sam",
            "after lunch send \"I will come\" to Sam",
            "send \"I will come\" to Sam after lunch",
            "send \"I will come\" to Sam and Kim",
            "send \"I will come\" to everyone except Sam",
            "write a draft saying I will come to Sam",
            "what would Sam say to \"I will come\"?",
            "send \"no\" or \"I will come\" to Sam",
        ] {
            assert!(!sends(words, shown), "{words}");
        }
        assert!(!Told::default().sends(&["Sam".into(), "Hi".into()], "Sam"));
    }

    /// Nobody has checked the translation, and the person has not seen it.
    #[test]
    fn a_translation_can_only_take_a_permission_away() {
        let told = |words: &str, english: &str| Told {
            english: Some(english.into()),
            ..told(words)
        };
        assert!(told("Notes ல எழுது", "Write it into my notes").names("Notes"));
        assert!(!told("குறிப்புல எழுது", "Write it into my notes").names("Notes"));
        assert!(!told("Notes தொடாதே", "Don't touch my notes").names("Notes"));
        assert!(told("example.com போ", "Go to example.com").names_site("example.com"));
        assert!(!told("அங்க போ", "Go to example.com").names_site("example.com"));
        assert!(!told("example.com போகாதே", "Never go to example.com").names_site("example.com"));
        assert!(!told("அதை தேடு", "Look for red shoes").has_words("red shoes"));

        let shown = ["Sam".to_owned(), "I will come".to_owned()];
        let words = "tell Sam I will come";
        assert!(told(words, "Tell Sam I will come").sends(&shown, "Sam"));
        assert!(!told(words, "Do not tell Sam I will come").sends(&shown, "Sam"));
        assert!(!told("சாம் கிட்ட சொல்லு", words).sends(&shown, "Sam"));

        let writes = |words, english| {
            let mut told = told(words, english);
            told.began_in = Some("here".into());
            told.writes_into("here", true)
        };
        assert!(writes("fill in this form", "Fill in this form"));
        assert!(!writes("fill in this form", "Do not fill in this form"));
        assert!(!writes("இதை நிரப்பு", "Fill in this form"));
    }

    #[test]
    fn a_name_counts_only_if_the_person_wants_it() {
        assert!(told("write it into my notes").names("Notes"));
        assert!(!told("write it down").names("Notes"));
        assert!(!told("don't touch my notes").names("Notes"));
        assert!(!told("whatever").names(""));
        assert!(told("Look at example.com, please").names_site("www.example.com"));
        assert!(!told("Look at example.com").names_site("example.com.example.org"));
        assert!(!told("stay away, never open example.com").names_site("example.com"));
        assert!(told("look for red shoes").has_words("red shoes"));
        assert!(!told("look for red shoes").has_words("red shoe"));
    }
}
