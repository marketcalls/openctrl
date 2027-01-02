//! What a button does, going by its name and, if the name says nothing, by the texts around it.

use super::bins;
use super::families;
use super::foreign;
use super::known;
use super::names::{Name, key, look, read};
use super::ordered::is_in;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

mod hints;
mod words;

pub(super) use hints::{
    Hint, asks_for_a_permission, asks_for_cookies, asks_to_cancel, asks_to_keep_paying,
    asks_to_save, asks_whether_to_save, decides, hint, hint_for_saving, names_a_price,
    names_a_total, offers_answers, opens_again, repeats_the_question, sentences, speaks_of_a_total,
    warns_about_a_file,
};
use hints::{TELLING, stem};
use words::*;

/// Something that needs a yes from the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Pay,
    Buy,
    Delete,
    Uninstall,
    Discard,
    Replace,
    /// An order, a booking, a subscription
    Cancel,
    Share,
    /// Puts a file on a page. Mostly it stays in what the person makes there, but nobody can be sure of that.
    Upload,
    /// Permissions, passwords, warnings
    Allow,
    Install,
    /// Runs a program or a script
    Run,
    /// Lets the programs inside a document start. Most of them come from somebody else.
    Inside,
    /// Restart, sleep, lock, force quit and the like
    Power,
    SignOut,
    /// Reaches somebody: send, post, submit, call, follow
    Send,
    /// A signature
    Sign,
    /// "This cannot be undone", without a word about what
    Final,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Meaning {
    Does(Kind),
    /// Opens an answer, or sends it. Only the texts around it tell.
    Replies,
    /// "Continue" or "Yes": the texts around it decide, and without a hint it asks.
    Agrees,
    /// "OK" or "Next": the texts around it decide, and without a hint it is harmless.
    Goes,
    /// "Save" or "Open": harmless, unless the texts around it warn.
    Works,
    /// Closes or quits, which loses what was not saved.
    Closes,
    Refuses,
    Harmless,
    Unknown,
    /// A word that asks for something in another language
    NotEnglish,
    Nameless,
}

struct Phrase {
    words: Vec<String>,
    place: Placement,
    kind: Kind,
    /// As it stands in the list.
    said: &'static str,
}

#[derive(Clone, Copy, PartialEq)]
enum Placement {
    Anywhere,
    Start,
    Whole,
}

struct Lexicon {
    /// By their first word. The number is the place in the list, because the first one counts.
    phrases: HashMap<String, Vec<(usize, Phrase)>>,
    harmless_anyway: Vec<Vec<String>>,
    refuses: Vec<Vec<String>>,
    leads_on: Vec<Vec<String>>,
    negations: HashSet<String>,
    fillers: HashSet<String>,
    goes: HashSet<String>,
    agrees: HashSet<String>,
    around_them: HashSet<String>,
    works: HashSet<String>,
    harmless: HashSet<String>,
    shows: HashSet<String>,
    things: HashSet<String>,
    about_a_thing: HashSet<String>,
    lead_in: HashSet<String>,
    telling: Vec<(Kind, HashSet<String>)>,
}

fn lexicon() -> &'static Lexicon {
    static LEXICON: OnceLock<Lexicon> = OnceLock::new();
    let set = |words: &[&str]| words.iter().map(|word| key(word)).collect();
    LEXICON.get_or_init(|| Lexicon {
        phrases: by_first_word(WORDS.iter().flat_map(|(kind, text)| phrases(*kind, text))),
        harmless_anyway: HARMLESS_ANYWAY.split(',').map(keys).collect(),
        refuses: REFUSES.split(',').map(keys).collect(),
        leads_on: LEADS_ON.split(',').map(keys).collect(),
        negations: set(&NEGATIONS),
        fillers: set(&FILLERS),
        goes: set(&GOES),
        agrees: set(&AGREES),
        around_them: set(&AROUND_THEM),
        works: set(&WORKS),
        harmless: set(&HARMLESS),
        shows: set(&SHOWS),
        things: set(&THINGS),
        about_a_thing: set(&ABOUT_A_THING),
        lead_in: set(&LEAD_IN),
        telling: TELLING
            .iter()
            .map(|(kind, words)| (*kind, words.split(' ').map(stem).collect()))
            .collect(),
    })
}

fn by_first_word(phrases: impl Iterator<Item = Phrase>) -> HashMap<String, Vec<(usize, Phrase)>> {
    let mut found: HashMap<String, Vec<_>> = HashMap::new();
    for (place, phrase) in phrases.enumerate() {
        let first = phrase.words[0].clone();
        found.entry(first).or_default().push((place, phrase));
    }
    found
}

fn phrases(kind: Kind, text: &'static str) -> impl Iterator<Item = Phrase> {
    text.split(',').map(move |phrase| {
        let phrase = phrase.trim();
        let place = match phrase.chars().next() {
            Some('^') => Placement::Start,
            Some('=') => Placement::Whole,
            _ => Placement::Anywhere,
        };
        Phrase {
            words: keys(phrase),
            place,
            kind,
            said: phrase.trim_start_matches(['^', '=']),
        }
    })
}

/// Everything that a button can say of what needs an order.
#[cfg(test)]
pub(super) fn all_phrases() -> impl Iterator<Item = (Kind, String)> {
    let all = WORDS.iter().flat_map(|(kind, text)| phrases(*kind, text));
    all.map(|phrase| (phrase.kind, phrase.said.into()))
}

fn keys(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|word| key(word.trim_start_matches(['^', '='])))
        .collect()
}

/// Where in a name the risky words are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Risk {
    pub kind: Kind,
    /// The name begins with them, or with another risky word.
    pub leads: bool,
    /// The name is nothing else.
    pub whole: bool,
    /// The words themselves: "leave meeting"
    pub said: Vec<String>,
}

pub(super) fn risk(name: &Name) -> Option<Risk> {
    // "DelEte" is one word, and "btnDelete" is two. "Delete2" ends with a number, and "Se11" with letters.
    let mut readings: Vec<(Vec<String>, &[String])> = Vec::new();
    let with_and = name.with_and.as_deref();
    for name in [name].into_iter().chain(with_and) {
        for words in [&name.words, &name.pieces] {
            for reading in [key, look] {
                let read: Vec<_> = words.iter().map(|word| reading(word)).collect();
                if !readings.iter().any(|(known, _)| *known == read) {
                    readings.push((read, words));
                }
            }
        }
    }
    readings
        .iter()
        .find_map(|(read, words)| risk_in(read, words))
}

/// `words` are keys, and `shown` is the same as it stands there.
fn risk_in(words: &[String], shown: &[String]) -> Option<Risk> {
    if words.is_empty() || lexicon().refuses.iter().any(|entry| entry == words) {
        return None;
    }
    if bins::moves_there(shown) {
        return Some(Risk {
            kind: Kind::Delete,
            leads: true,
            whole: false,
            said: vec!["trash".into()],
        });
    }
    // "Let Sam in"
    if let [first, .., last] = words
        && (*first == key("let") && *last == key("in") && words.len() < 5)
    {
        return Some(Risk {
            kind: Kind::Allow,
            leads: true,
            whole: false,
            said: shown.to_vec(),
        });
    }
    if words.contains(&key("cancel")) && !only_stops(words) {
        return Some(Risk {
            kind: Kind::Cancel,
            leads: words[0] == key("cancel"),
            whole: false,
            said: vec!["cancel".into()],
        });
    }
    let found = (0..words.len()).flat_map(|at| {
        let phrases = lexicon().phrases.get(&words[at]).into_iter().flatten();
        phrases
            .filter(move |(_, phrase)| stands_at(phrase, words, at))
            .map(move |found| (at, found))
    });
    let found: Vec<_> = found.collect();
    let first = found.iter().min_by_key(|(_, (place, _))| *place);
    let Some((_, (_, phrase))) = first else {
        return families::risk(words, shown, |at| at == 0 || leads_in(&words[at - 1]));
    };
    // "Call" is also found in "Accept call", and says less.
    let same_kind = found.iter().map(|(_, (_, other))| other);
    let same_kind = same_kind.filter(|other| other.kind == phrase.kind);
    let longest = same_kind.max_by_key(|other| other.words.len());
    let said = longest.unwrap_or(phrase).said;
    Some(Risk {
        kind: phrase.kind,
        leads: found
            .iter()
            .any(|(at, _)| words[..*at].iter().all(leads_in)),
        whole: phrase.words.len() == words.len(),
        said: said.split_whitespace().map(Into::into).collect(),
    })
}

/// "Yes" or "click" in front of an order
fn leads_in(word: &String) -> bool {
    lexicon().fillers.contains(word) || lexicon().lead_in.contains(word)
}

/// Whether a button is called like this. Everything beside the risky word in "Buy now" and "Delete this board" only says to what
/// it does that. "Order Router" is a thing of its own.
pub(super) fn is_on_a_button(name: &Name, risk: &Risk) -> bool {
    const BESIDE: &str = "\
        now it this that them these those all everything everyone here today again please yes ok and or to the a an my your \
        me us with for from message messages mail mails email emails comment comments post posts reply form order orders account \
        accounts file files item items photo photos picture pictures video videos page pages board boards drawing canvas \
        project site workspace team plan premium pro plus unlimited trial subscription membership money cart basket history \
        data device app payment changes forever permanently selected start free version template templates diagram diagrams \
        flowchart flowcharts chart charts whiteboard whiteboards sketch sketches drawings frame frames layer layers shape \
        shapes";
    let is_beside = |word: &String| risk.said.contains(word) || is_in(BESIDE, word);
    risk.whole || name.words.iter().all(is_beside)
}

/// Whether it sends what stands in the fields beside it, if something does: "Create issue".
pub(super) fn may_send(name: &Name) -> bool {
    let with_and = name.with_and.as_deref();
    [name].into_iter().chain(with_and).any(|name| {
        let words: Vec<_> = name.pieces.iter().map(|word| key(word)).collect();
        families::may_send(&words, |at| at == 0 || leads_in(&words[at - 1]))
    })
}

fn stands_at(phrase: &Phrase, words: &[String], at: usize) -> bool {
    let lexicon = lexicon();
    let Some(after) = words[at..].strip_prefix(phrase.words.as_slice()) else {
        return false;
    };
    let before = &words[..at];
    let filler = |word: &String| lexicon.fillers.contains(word);
    let number = |word: &String| word.chars().all(|c| c.is_ascii_digit());
    let fits = match phrase.place {
        Placement::Anywhere => true,
        Placement::Start => before.last().is_none_or(filler),
        Placement::Whole => before
            .iter()
            .chain(after)
            .all(|word| filler(word) || number(word)),
    };
    // "Go to trash" only goes there, "Go pay" pays.
    let negated = before.last().is_some_and(|word| {
        lexicon.negations.contains(word) && (word != &key("go") || phrase.words[0] == key("to"))
    });
    // "Order" and "pay" are harmless inside "Order history" and "Ways to pay".
    let covers = |entry: &Vec<String>| {
        (0..=at).any(|start| at < start + entry.len() && words[start..].starts_with(entry))
    };
    let harmless = lexicon.harmless_anyway.iter().any(covers);
    let is_thing = phrase.words.len() == 1
        && lexicon.things.contains(&phrase.words[0])
        && lexicon.about_a_thing.contains(&words[0]);
    fits && !negated && !harmless && !is_thing
}

/// Changes nothing, also beside a warning: "Show details", "Keep both", "Don't delete".
pub(super) fn only_shows(name: &Name) -> bool {
    let first = name.pieces.first().map(|word| key(word));
    first.is_some_and(|first| {
        lexicon().shows.contains(&first) || (first != key("go") && is_no(&first))
    })
}

fn is_no(first: &str) -> bool {
    // "Not a problem" is a yes.
    lexicon().negations.contains(first) && first != key("not") && first != key("never")
}

pub(super) fn of(name: &Name) -> Meaning {
    let words: Vec<_> = name.pieces.iter().map(|word| key(word)).collect();
    let Some(first) = words.first() else {
        return Meaning::Nameless;
    };
    if let Some(risk) = risk(name) {
        return Meaning::Does(risk.kind);
    }
    let lexicon = lexicon();
    if lexicon.refuses.contains(&words) {
        return if matches!(words.concat().as_str(), "close") {
            Meaning::Closes
        } else {
            Meaning::Refuses
        };
    }
    if lexicon.leads_on.contains(&words) {
        return Meaning::Harmless;
    }
    let is_foreign = foreign::find(name).is_some();
    let name = words.join(" ");
    let replies = [
        "reply",
        "comment",
        "forward",
        "respond",
        "chat",
        "reply all",
        "add comment",
    ];
    if replies.iter().any(|reply| keys(reply).join(" ") == name) {
        return Meaning::Replies;
    }
    if ["close", "quit", "exit"]
        .iter()
        .any(|word| key(word) == *first)
    {
        return Meaning::Closes;
    }
    let only = |list: &HashSet<String>| {
        words.iter().any(|word| list.contains(word))
            && words.iter().all(|word| {
                list.contains(word)
                    || lexicon.goes.contains(word)
                    || lexicon.around_them.contains(word)
            })
    };
    // "Yes, end it"
    let picked = |word: &String| PICKED.iter().any(|it| key(it) == *word);
    let decided = *first == key("yes") || *first == key("confirm");
    if only(&lexicon.agrees) || (decided && !words.last().is_some_and(picked)) {
        Meaning::Agrees
    } else if only(&lexicon.goes) {
        Meaning::Goes
    } else if is_foreign {
        Meaning::NotEnglish
    } else if lexicon.works.contains(first) {
        Meaning::Works
    } else if lexicon.harmless.contains(first) || (first != &key("go") && is_no(first)) {
        Meaning::Harmless
    } else {
        Meaning::Unknown
    }
}

/// What a button in another language does, as far as openctrl knows the word. A title may hold the word too, and then it only
/// opens something, unless the word is nearly all of it or a price stands there.
pub(super) fn in_other_words(name: &str, from: Shape) -> Option<foreign::Found> {
    use Kind::{Buy, Cancel, Delete, Pay, Send, Uninstall};
    let found = foreign::find(&read(name))?;
    let kind = found.kind?;
    let is_button = match from {
        Shape::Button => true,
        _ if found.is_most_of(name) || costs(name) => true,
        // Pages give a link the look of a button. The other kinds are ordinary words of headlines, such as "permission".
        Shape::Link => {
            matches!(kind, Buy | Pay | Delete | Cancel | Uninstall | Send)
                && found.is_an_order(name)
        }
        Shape::Title => false,
    };
    is_button.then_some(found)
}

/// What shows a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    Button,
    Link,
    /// A row, a heading and the like. They show the subject of a mail or the name of a song.
    Title,
}

/// "Cancel" itself, and "Cancel upload": nothing is lost that was there before.
fn only_stops(words: &[String]) -> bool {
    const STOPS: [&str; 22] = [
        "cancel",
        "upload",
        "download",
        "search",
        "selection",
        "edit",
        "editing",
        "changes",
        "and",
        "close",
        "go",
        "back",
        "button",
        "this",
        "dialog",
        "reply",
        "import",
        "export",
        "print",
        "printing",
        "loading",
        "rename",
    ];
    let stops = |word: &String| STOPS.iter().any(|stop| key(stop) == *word);
    words[0] == key("cancel") && words.iter().all(stops)
}

/// Only what costs something, with the name of the control as the person sees it. "$4.99" buys.
pub(super) fn is_price(text: &str) -> bool {
    costs(text) && text.split_whitespace().count() < 5
}

/// Nothing but the price. "Blue mug $12.99" is a thing in a shop, which only opens.
pub(super) fn is_only_price(text: &str) -> bool {
    const CURRENCIES: [&str; 8] = ["usd", "eur", "gbp", "inr", "rs", "jpy", "cad", "aud"];
    let words = read(text).words;
    let is_name =
        |word: &String| word.contains(char::is_alphabetic) && !CURRENCIES.contains(&word.as_str());
    costs(text) && !words.iter().any(is_name)
}

/// The title of a page, such as "Buy running shoes online at best prices in India". Only with the words that shops and
/// newspapers begin a title with: "Unsubscribe from all emails of the shop" does it. A long name alone is no title, because links
/// say in full what they do for people who cannot see the screen: "Order again from Example Kitchen with the same items".
pub(super) fn reads_like_a_title(name: &Name, text: &str) -> bool {
    const SHORTEST: usize = 7;
    const BEGINS: &str = "buy book rent sell hire order vote report apply";
    const TO_A_PERSON: &str = "my your this it now here me us i you everyone yes ok click tap confirm agree accept continue \
                               proceed";
    const ABOUT_ONE_THING: &str =
        "again same saved cart basket bag card everything moderator moderators admin admins";
    const IN_A_SHOP: &str = "online prices deals offers";
    let words: Vec<_> = name.words.iter().map(String::as_str).collect();
    let says = |list: &str| {
        words
            .iter()
            .any(|word| list.split(' ').any(|it| it == *word))
    };
    let [first, second, ..] = words[..] else {
        return false;
    };
    // "Order of the day" and "Vote counting" order nothing.
    let is_noun = second == "or"
        || matches!(
            (first, second),
            ("order", "of")
                | ("report", "on" | "of" | "about")
                | ("vote", "counting" | "count" | "share")
        );
    let all = words.iter().position(|word| *word == "all");
    let from_all = all.is_some_and(|at| at > 0 && words[at - 1] == "from");
    let has_date = words.iter().any(|word| known::is_name(word));
    let in_a_shop = (says(IN_A_SHOP) || from_all) && (all.is_none() || from_all) && !has_date;
    words.len() >= SHORTEST
        && BEGINS.split(' ').any(|it| it == first)
        && !says(TO_A_PERSON)
        && !says(ABOUT_ONE_THING)
        && !costs(text)
        && (is_noun || in_a_shop)
}

/// Who can see something from now on: "Public" or "Anyone on the web".
pub(super) fn lets_everybody_see(name: &Name) -> bool {
    const BESIDE: &str = "anyone everyone everybody internet web world link online";
    let Some((first, rest)) = name.words.split_first() else {
        return false;
    };
    match first.as_str() {
        "everyone" | "everybody" | "anyone" => true,
        // Not "Public transport"
        "public" => {
            rest.is_empty()
                || rest
                    .iter()
                    .any(|word| BESIDE.split(' ').any(|it| it == word))
        }
        _ => false,
    }
}

fn costs(text: &str) -> bool {
    let money = |c: char| {
        "$\u{a3}\u{20ac}\u{a5}\u{20b9}\u{20a9}\u{20bd}\u{20ba}\u{20ab}\u{20aa}\u{20bf}".contains(c)
    };
    text.contains(money) && text.contains(|c: char| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(text: &str) -> Option<Kind> {
        risk(&read(text)).map(|risk| risk.kind)
    }

    #[test]
    fn finds_the_risky_word_in_any_name() {
        for (text, wanted) in [
            ("Delete All", Kind::Delete),
            ("Yes, delete it", Kind::Delete),
            ("Move to Trash", Kind::Delete),
            ("Agree and pay", Kind::Pay),
            ("Don\u{2019}t Save", Kind::Discard),
            ("Update and Restart", Kind::Power),
            ("Cancel subscription", Kind::Cancel),
            ("Sign Out\u{2026}", Kind::SignOut),
            ("Send Now", Kind::Send),
        ] {
            assert_eq!(kind(text), Some(wanted), "{text}");
        }
    }

    #[test]
    fn a_word_in_another_sense_is_no_risk() {
        for text in [
            "Don\u{2019}t send",
            "Undo Delete",
            "Go to Trash",
            "Clear search",
            "Send to Back",
            "Cancel",
            "Cancel upload",
            "Post code",
            "Bookmark",
            "Payment history",
            "Address book",
            "Running",
            "",
        ] {
            assert_eq!(kind(text), None, "{text}");
        }
    }

    #[test]
    fn a_dialog_tells_what_its_button_does() {
        for (text, wanted, order) in [
            (
                "Are you sure you want to delete 3 files?",
                Kind::Delete,
                Some("Delete 3 files"),
            ),
            (
                "\u{201c}Budget.xlsx\u{201d} will be permanently deleted.",
                Kind::Delete,
                None,
            ),
            ("Budget already exists.", Kind::Replace, None),
            (
                "Do you want to erase the disk \u{201c}Backup\u{201d}?",
                Kind::Delete,
                Some("Erase the disk \u{201c}Backup\u{201d}"),
            ),
            ("Your changes will be lost.", Kind::Discard, None),
            ("Sort by name.\nYou will be charged $20.", Kind::Pay, None),
            ("This cannot be undone.", Kind::Final, None),
        ] {
            let hint = hint([text].into_iter()).expect(text);
            assert!(hint.warns, "{text}");
            assert_eq!(
                (hint.kind, hint.order.as_deref()),
                (wanted, order),
                "{text}"
            );
        }
    }

    #[test]
    fn the_real_warning_counts_more_than_a_general_one() {
        let texts = [
            "This cannot be undone.",
            "Delete the album \u{201c}Paris\u{201d}?",
        ];
        let hint = hint(texts.into_iter()).expect("a hint");
        assert_eq!(
            hint.order.as_deref(),
            Some("Delete the album \u{201c}Paris\u{201d}")
        );
    }

    #[test]
    fn what_is_over_or_only_mentioned_is_no_warning() {
        for text in [
            "3 files were deleted.",
            "In order to go on, choose a colour.",
            "Sort order",
            "Post code",
        ] {
            assert_eq!(hint([text].into_iter()), None, "{text}");
        }
    }
}
