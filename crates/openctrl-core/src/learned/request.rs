//! The words of a request: whether they mean the same on every day, and what they name.

use crate::address::Address;

/// The order that a request begins with. Other requests ask something, or are in a language whose words nobody checked.
const ORDERS: &str = "\
    activate add append archive attach book call choose clear click close collapse connect convert copy create crop \
    deactivate delete deselect disable disconnect double download drag duplicate edit email empty enable enter erase \
    expand export fill filter format forward go hide import insert install join launch leave lock log mail make mark merge \
    message minimize move mute name open order pause pick play post press print put quit remove rename replace reply \
    reserve rotate save schedule search select send set share show sign sort start stop submit switch tell text toggle \
    turn type uncheck unmute upload write";

/// With one of these, the right answer can be another one tomorrow, in another window or after another request.
const CHANGING: [&str; 5] = [
    // What it points at
    "this that these those it its them they their he him his she her hers here there one ones same such other others another \
     else selected selection highlighted marked visible active front focused cursor pointer clipboard copied paste pasted \
     opened",
    // When
    "now today tonight tomorrow yesterday current currently recent recently newest latest oldest earlier later earliest ago \
     soon day week weekend month year morning afternoon evening night hour hours minute minutes upcoming incoming pending \
     overdue missed unread available monday tuesday wednesday thursday friday saturday sunday mon tue tues wed thu thur \
     thurs fri sat sun",
    // Which of several
    "first second third last next previous top bottom any anything some something all every each everything everyone \
     everybody both either or few several many most least rest remaining random whichever whatever whoever best worst right \
     cheapest cheaper biggest bigger largest larger smallest smaller longest longer shortest shorter highest higher lowest \
     lower nearest closest fastest more less",
    // What was said or done before
    "again also too instead continue resume repeat retry undo redo back still answer answers result results sum total \
     difference",
    // What it depends on, and questions inside an order
    "if unless until when whenever while once after before whether depending maybe perhaps what which who whom whose where \
     why how find look",
];

/// They only say what to press, and that can also turn off what is on.
const PRESSES: &str = "press click tap push hit toggle flip invert change";

const STATES: &str = "\
    off enable disable activate deactivate mute unmute check uncheck tick untick select deselect choose pick set show hide \
    use";

/// "on" can also be a place, except after one of these.
const TURNS: &str = "turn switch put";

pub(super) struct Request {
    sites: Vec<String>,
    /// In small letters, with one kind of spaces and quotation marks.
    text: String,
    /// As they stand between two spaces.
    words: Vec<String>,
    /// Everything between two signs that are no letters: "draft-notes.txt" is three of them.
    pieces: Vec<String>,
}

impl Request {
    pub fn new(words: &str) -> Request {
        let words = without_polite_words(words);
        let text = plain(words);
        let pieces = text.split(|c: char| !c.is_alphanumeric());
        Request {
            sites: words.split_whitespace().filter_map(site).collect(),
            words: words_of(&text).map(Into::into).collect(),
            pieces: pieces
                .filter(|piece| !piece.is_empty())
                .map(Into::into)
                .collect(),
            text,
        }
    }

    /// An order that means the same every day and in every window. When in doubt it does not.
    pub fn is_fixed(&self) -> bool {
        let mut pieces = self.pieces.iter().map(String::as_str);
        let first = pieces.next();
        let asks_for_an_answer = matches!(pieces.next(), Some("me" | "us"));
        let changes = |piece: &String| CHANGING.iter().any(|list| is_in(list, piece));
        first.is_some_and(|first| is_in(ORDERS, first))
            && !asks_for_an_answer
            && !self.text.contains('?')
            && !self.pieces.iter().any(changes)
            && !self.is_about_something_new()
    }

    /// "The new message" is another one every day. "A new message" is one that openctrl shall make.
    fn is_about_something_new(&self) -> bool {
        let mut pairs = self.pieces.windows(2);
        pairs.any(|pair| pair[1] == "new" && ["the", "my", "all"].contains(&pair[0].as_str()))
    }

    /// Whether this text stands in it, from its first letter to its last.
    pub fn names(&self, text: &str) -> bool {
        let text = plain(text);
        let text = text.trim();
        let begins = |before: &str| {
            let last = before.chars().next_back();
            last.is_none_or(|c| c == ' ' || "\"'([{".contains(c))
        };
        let ends = |after: &str| {
            let mark = after.trim_start_matches(['.', ',', ';', ':', '!']);
            let next = mark.chars().next();
            next.is_none_or(|c| c == ' ' || "\"')]}".contains(c))
        };
        let mut places = self.text.match_indices(text);
        !text.is_empty()
            && places.any(|(at, _)| begins(&self.text[..at]) && ends(&self.text[at + text.len()..]))
    }

    /// Whether every word of this text stands in it or is known in another way.
    pub fn has_words(&self, text: &str, known: impl Fn(&str) -> bool) -> bool {
        let text = plain(text);
        let mut words = words_of(&text).peekable();
        let has = |word: &str| self.words.iter().any(|own| own == word);
        words.peek().is_some() && words.all(|word| has(word) || known(word))
    }

    /// Whether it holds this address to its end. Anything more may have come from the screen.
    pub fn names_address(&self, address: &Address) -> bool {
        self.sites.contains(&without_www(address))
    }

    /// Whether it says how something shall be, and not only what to press.
    pub fn names_a_state(&self) -> bool {
        let has = |list: &str| self.pieces.iter().any(|piece| is_in(list, piece));
        !has(PRESSES) && (has(STATES) || (has("on") && has(TURNS)))
    }
}

/// "Can you open notes.txt?" is the order to open it. Nothing that leans on something before, such as "then" or "again".
fn without_polite_words(words: &str) -> &str {
    const ASKS: [&str; 4] = ["can you", "could you", "would you", "will you"];
    const OTHERS: [&str; 15] = [
        "please",
        "kindly",
        "hey",
        "hi",
        "hello",
        "ok",
        "okay",
        "i want to",
        "i want you to",
        "i need to",
        "i need you to",
        "i would like to",
        "i would like you to",
        "i'd like to",
        "i'd like you to",
    ];
    let mut rest = words.trim();
    let mut asks = false;
    loop {
        if let Some(after) = ASKS.iter().find_map(|it| behind(rest, it)) {
            (rest, asks) = (after, true);
        } else if let Some(after) = OTHERS.iter().find_map(|it| behind(rest, it)) {
            rest = after;
        } else {
            break;
        }
    }
    rest.strip_suffix('?').filter(|_| asks).unwrap_or(rest)
}

/// What follows these words, if the text begins with them.
fn behind<'t>(text: &'t str, beginning: &str) -> Option<&'t str> {
    beginning.split(' ').try_fold(text, |rest, wanted| {
        let (word, rest) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let word = plain(word);
        let is_it = word.trim_end_matches([',', '.', '!']) == wanted;
        is_it.then_some(rest.trim_start())
    })
}

pub(super) fn is_in(list: &str, word: &str) -> bool {
    list.split(' ').any(|one| one == word)
}

/// The words of a text that went through `plain`. The marks around a word do not belong to it.
pub(super) fn words_of(plain: &str) -> impl Iterator<Item = &str> {
    let words = plain.split(' ').map(|word| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        word.strip_suffix("'s").unwrap_or(word)
    });
    words.filter(|word| !word.is_empty())
}

pub(super) fn plain(text: &str) -> String {
    let same = |c| match c {
        '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{ab}' | '\u{bb}' => '"',
        '\u{2018}' | '\u{2019}' | '\u{201a}' => '\'',
        c if c.is_whitespace() => ' ',
        c => c,
    };
    text.chars().map(same).collect::<String>().to_lowercase()
}

fn site(word: &str) -> Option<String> {
    let word = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '/');
    Some(without_www(&Address::read(word)?.ok()?))
}

fn without_www(address: &Address) -> String {
    address.as_str().replacen("://www.", "://", 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_order_that_names_everything_means_the_same_every_day() {
        for words in [
            "Rename draft-notes.txt to meeting-notes.txt",
            "please turn on Wi-Fi",
            "Delete the draft called Old offer",
            "send \"See you at 5\" to Sam",
            "Open example.org/drafts and press New",
            "Create a new note called plan",
        ] {
            assert!(Request::new(words).is_fixed(), "{words}");
        }
    }

    #[test]
    fn a_request_whose_meaning_can_change_never_qualifies() {
        for words in [
            "Answer the newest message",
            "Delete this file",
            "Delete it",
            "Send it to Sam",
            "open the last message",
            "Write today in the title",
            "Write Today's date in the title",
            "Move them to Receipts",
            "Open the first file",
            "Open the cheapest lamp",
            "Close all windows",
            "Open the unread message",
            "Open the new message from Sam",
            "Open my new message",
            "Reserve a table for Friday",
            "Write mon in the title",
            "Turn on the light if it is dark",
            "Delete the selected file",
            "Paste the text into Notes",
            "Do the same for Kim",
            "Open notes.txt again",
            "Also send hi to Kim",
            "Add 11 to the answer",
            "Subtract 5 from the result",
            "Send hi to Sam or Kim",
        ] {
            assert!(!Request::new(words).is_fixed(), "{words}");
        }
    }

    #[test]
    fn polite_words_change_nothing() {
        for words in [
            "Can you turn on the desk lamp?",
            "could you please open notes.txt?",
            "Hey, would you turn on Wi-Fi",
            "Okay, open my notes and press New",
            "Hello! Will you kindly open notes.txt?",
            "I want to open notes.txt",
            "I need you to turn on Wi-Fi.",
            "I'd like you to open notes.txt",
            "I\u{2019}d like to open notes.txt",
            "I would like to open notes.txt",
        ] {
            assert!(Request::new(words).is_fixed(), "{words}");
        }
        for words in [
            "Can I open notes.txt?",
            "Can you",
            "Could you open the last message?",
            "Okay",
            "Okay, open notes.txt?",
            "Can you open notes.txt? What is in it?",
            "Do you want to open notes.txt?",
            "Then open notes.txt",
            "Can you tell me the price of the lamp?",
        ] {
            assert!(!Request::new(words).is_fixed(), "{words}");
        }
        assert!(Request::new("Could you set the name to hall?").names("hall"));
        let address = Address::read("https://example.org/a?b=C").unwrap().unwrap();
        let words = "can you open https://example.org/a?b=C?";
        assert!(Request::new(words).names_address(&address));
    }

    #[test]
    fn a_question_is_no_order() {
        for words in [
            "What is on the list",
            "Tell me the price of the lamp",
            "Show me the price of the lamp",
            "Is the light on",
            "Find the phone number of Sam",
            "Open notes.txt?",
            "How big is notes.txt",
            "",
            "please",
        ] {
            assert!(!Request::new(words).is_fixed(), "{words}");
        }
    }

    /// Nobody checked the words that make such a request change its meaning.
    #[test]
    fn a_request_in_another_language_does_not_qualify() {
        for words in [
            "\u{d6}ffne die letzte Nachricht",
            "L\u{f6}sche das",
            "Abre el \u{fa}ltimo mensaje",
        ] {
            assert!(!Request::new(words).is_fixed(), "{words}");
        }
    }

    #[test]
    fn only_a_whole_text_counts_as_named() {
        let request = Request::new("Rename draft-notes.txt to \u{201c}Meeting Plan.txt\u{201d}.");
        for text in ["draft-notes.txt", "meeting plan.txt", " Meeting Plan.txt "] {
            assert!(request.names(text), "{text}");
        }
        for text in ["notes.txt", "draft-notes", "draft", "txt", "Plan", "", " "] {
            assert!(!request.names(text), "{text}");
        }
        assert!(Request::new("Type 1.50 for Sam's lunch").names("Sam"));
        for (words, text) in [
            ("Type 1.50", "50"),
            ("Type 1.50", "1"),
            ("Type 1.50", "150"),
            ("Reserve the 10:45", "45"),
            ("Reserve the 10:45", "10"),
        ] {
            assert!(!Request::new(words).names(text), "{text} in {words}");
        }
    }

    #[test]
    fn a_text_can_have_the_words_of_the_request_in_another_order() {
        let request = Request::new("Delete the draft called Old offer");
        let none = |_: &str| false;
        assert!(request.has_words("Old offer, draft", none));
        assert!(!request.has_words("Old offer 10:42", none));
        assert!(request.has_words("Old offer 10:42", |word| word == "10:42"));
        assert!(!request.has_words(" - ", none), "no word at all");
        let files = Request::new("Delete draft-notes.txt");
        assert!(!files.has_words("notes.txt", none));
    }

    #[test]
    fn an_address_has_to_be_named_to_its_end() {
        let names = |words: &str, address: &str| {
            let address = Address::read(address).unwrap().unwrap();
            Request::new(words).names_address(&address)
        };
        assert!(names("open example.org", "https://example.org/"));
        assert!(names("open example.org.", "https://www.example.org/"));
        assert!(names(
            "open https://example.org/a?b=C and press New",
            "https://example.org/a?b=C"
        ));
        assert!(!names("open example.org", "https://example.org/a"));
        assert!(!names(
            "open example.org/a?b=C",
            "https://example.org/a?b=c"
        ));
        assert!(!names("open example.org", "https://example.net/"));
        assert!(!names(
            "open the site of the museum",
            "https://example.org/"
        ));
    }

    #[test]
    fn only_some_orders_name_the_state_that_something_shall_have() {
        for words in [
            "turn on Wi-Fi",
            "Turn Wi-Fi off",
            "enable Bluetooth",
            "Uncheck Loud",
        ] {
            assert!(Request::new(words).names_a_state(), "{words}");
        }
        for words in [
            "toggle Wi-Fi",
            "press Light",
            "Press Light on the panel",
            "Click Mute in Chat, then turn on Wi-Fi",
        ] {
            assert!(!Request::new(words).names_a_state(), "{words}");
        }
    }
}
