//! What people say about their pictures, such as "the picture with the invoice from last week". Certain without an AI, and only if
//! all the words fit: "find pictures of cats" is for the web.

use super::{Kind, Search, When};
use crate::editor::Use;
use crate::spoken::words_with_places;
use crate::{answer, indian, local};

/// What to do with the pictures.
#[derive(Clone, Debug, PartialEq)]
pub struct Find {
    pub does: Does,
    /// It is only about the pictures if those are in front. Elsewhere, "delete it" means something else.
    pub only_here: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Does {
    /// These instead of those that are shown.
    Show(Search),
    /// Fewer of those that are shown: "only videos".
    Narrow(Search),
    Open(Which),
    /// Own words, to find it by.
    Add(Vec<String>, Which),
    TakeOff(Vec<String>, Which),
    Delete(Which),
    /// Copy, print or insert it, without opening it.
    Use(Use, Which),
    /// Where the system shows its file.
    ShowFile(Which),
    /// Nothing may be left behind what is hidden in it. Nobody can take that back.
    ForgetOriginal(Which),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Which {
    /// The one that is open or chosen.
    It,
    /// As they are numbered on the screen, from 1.
    Numbers(Vec<usize>),
    /// All that are shown.
    Shown,
    /// If there are several, the person says which one.
    Found(Search),
}

/// "Open my pictures" is nothing here, because that is the folder of the system.
pub fn read(text: &str) -> Option<Find> {
    if local::read(text).is_some() {
        return None;
    }
    if indian::slides::says_to_make_some(text) {
        return None; // "இதை ப்ரெசென்டேஷனில் சேர்" adds no word to a picture
    }
    let english = indian::album::in_english(text);
    let words = words(english.as_deref().unwrap_or(text));
    let words = without_manners(&words);
    if words.is_empty() {
        return None;
    }
    add(words)
        .or_else(|| take_off(words))
        .or_else(|| forget_original(words))
        .or_else(|| delete(words))
        .or_else(|| use_it(words))
        .or_else(|| show_file(words))
        .or_else(|| open(words))
        .or_else(|| show(words))
}

/// What is typed into the field for searching. Everything that says nothing else is a word to look for.
pub fn typed(text: &str) -> Search {
    let words = words(text);
    Phrase::read(&words, true).map_or_else(Search::default, |it| it.search)
}

/// A word as it is compared, and as it was said.
struct Word {
    plain: String,
    said: String,
}

fn words(text: &str) -> Vec<Word> {
    let mut all: Vec<Word> = Vec::new();
    let mut end = 0;
    for (place, plain) in words_with_places(text) {
        let between = &text[end..place.start];
        let is_listed = between.starts_with(',') && between.ends_with(char::is_whitespace);
        let counts = all.last().is_some_and(|it| is_number(&it.plain));
        // "1, 2 and 3" would be 12 and 3 without its sign. Whoever deletes those deletes the wrong ones.
        if is_listed && counts && (is_number(&plain) || ["the", "number"].contains(&&*plain)) {
            all.push(Word {
                plain: "and".into(),
                said: "and".into(),
            });
        }
        let said = text[place.clone()].into();
        all.push(Word { plain, said });
        end = place.end;
    }
    all
}

/// "2", "two" or "second".
fn is_number(word: &str) -> bool {
    answer::one_number(word).is_some() || ordinal(&[word]).is_some()
}

fn plain(words: &[Word]) -> Vec<&str> {
    words.iter().map(|word| word.plain.as_str()).collect()
}

/// Without "please", "can you" and the like.
fn without_manners(words: &[Word]) -> &[Word] {
    const BEFORE: [&[&str]; 9] = [
        &["please"],
        &["now"],
        &["ok"],
        &["okay"],
        &["can", "you"],
        &["could", "you"],
        &["would", "you"],
        &["i", "want", "to", "see"],
        &["let", "me", "see"],
    ];
    const BEHIND: [&[&str]; 4] = [&["please"], &["now"], &["for", "me"], &["thanks"]];
    let all = plain(words);
    let (mut from, mut to) = (0, all.len());
    while let Some(part) = BEFORE.iter().find(|it| all[from..to].starts_with(it)) {
        // What they want to see is what should be shown, and "let me see" says that again.
        from += part.len();
    }
    while let Some(part) = BEHIND.iter().find(|it| all[from..to].ends_with(it)) {
        to -= part.len();
    }
    &words[from..to]
}

/// "Add the word tax to it", "add the word tax", "tag number 2 with tax".
fn add(words: &[Word]) -> Option<Find> {
    let all = plain(words);
    let (own, which) = match *all.first()? {
        "add" => {
            let Some(to) = all.iter().rposition(|word| *word == "to") else {
                // Without its name it can be anything: "add milk".
                let is_named = all.iter().any(|word| NAMES.contains(word));
                let own = own_words(&words[1..]).filter(|_| is_named)?;
                return here(Does::Add(own, Which::It));
            };
            (own_words(&words[1..to])?, &words[to + 1..])
        }
        "give" => {
            let at = all.iter().position(|word| NAMES.contains(word))?;
            let end = at.checked_sub(usize::from(all[at - 1] == "the"))?;
            (own_words(&words[at..])?, &words[1..end])
        }
        "tag" | "label" => {
            let at = all.iter().position(|it| ["with", "as"].contains(it))?;
            (own_words(&words[at + 1..])?, &words[1..at])
        }
        _ => return None,
    };
    let (which, _) = self::which(which)?;
    // Elsewhere it can be added to anything.
    here(Does::Add(own, which))
}

/// "Take the word tax off number 2", "remove the word tax from it", "take the word tax off".
fn take_off(words: &[Word]) -> Option<Find> {
    let all = plain(words);
    let between = match *all.first()? {
        "remove" | "delete" => "from",
        "take" => "off",
        _ => return None,
    };
    let at = all.iter().rposition(|word| *word == between);
    let at = at.or((between == "from").then_some(all.len()))?;
    if !all[..at].iter().any(|word| NAMES.contains(word)) {
        return None;
    }
    let which = match words.get(at + 1..) {
        None | Some([]) => Which::It,
        Some(which) => self::which(which)?.0,
    };
    here(Does::TakeOff(own_words(&words[1..at])?, which))
}

fn here(does: Does) -> Option<Find> {
    let only_here = true;
    Some(Find { does, only_here })
}

/// What an own word is called.
const NAMES: [&str; 6] = ["word", "words", "tag", "tags", "label", "labels"];

/// "The word tax" is one, "the words tax and rent" are two, and "summer holiday" belongs together.
fn own_words(words: &[Word]) -> Option<Vec<String>> {
    let all = plain(words);
    let without_article = |from: usize| from + usize::from(all.get(from) == Some(&"the"));
    let from = without_article(0);
    let is_named = all.get(from).is_some_and(|it| NAMES.contains(it));
    let are_several = is_named && all[from].ends_with('s');
    let from = if is_named { from + 1 } else { from };
    // "Add an arrow to it" and "add this to my list" are about something else.
    const SOMETHING: [&str; 8] = ["a", "an", "this", "that", "it", "my", "the", "them"];
    if all
        .get(from)
        .is_none_or(|it| !is_named && SOMETHING.contains(it))
    {
        return None;
    }
    let parts = words[from..].split(|it| are_several && it.plain == "and");
    let parts = parts.filter(|part| !part.is_empty()).map(said);
    Some(parts.collect())
}

fn said(words: &[Word]) -> String {
    let words: Vec<_> = words.iter().map(|word| word.said.as_str()).collect();
    words.join(" ")
}

/// "Delete the second one", "throw it away", "put my last screenshot in the trash".
fn delete(words: &[Word]) -> Option<Find> {
    let all = plain(words);
    let which = match &all[..] {
        ["delete" | "remove" | "erase" | "trash", ..] => &words[1..],
        ["throw", "away", ..] => &words[2..],
        ["throw", .., "away"] => &words[1..words.len() - 1],
        [
            "put" | "move",
            ..,
            "in" | "into" | "to",
            "the",
            "trash" | "bin",
        ] => &words[1..words.len() - 3],
        _ => return None,
    };
    let (which, is_certain) = self::which(which)?;
    Some(Find {
        does: Does::Delete(which),
        only_here: !is_certain,
    })
}

/// "Forget the original", "delete the originals of numbers 2 and 3 for good". It is never what is meant by chance, because it cannot
/// be taken back: without the word for it, nothing is forgotten.
fn forget_original(words: &[Word]) -> Option<Find> {
    let all = plain(words);
    let to = match &all[..] {
        [.., "for", "good"] => all.len() - 2,
        [.., "forever"] => all.len() - 1,
        _ => all.len(),
    };
    let is_it = |word: &str| ["original", "originals"].contains(&word);
    let rest = match &all[..to] {
        // "Delete the original picture" can mean one with this word in it.
        ["forget", "the", "original", "picture" | "version"] => 4,
        [
            "forget" | "delete" | "remove" | "erase",
            "the" | "its",
            it,
            ..,
        ] if is_it(it) => 3,
        ["throw", "away", "the" | "its", it, ..] if is_it(it) => 4,
        ["get", "rid", "of", "the" | "its", it, ..] if is_it(it) => 5,
        ["throw", "the" | "its", it, "away"] if is_it(it) => 4,
        _ => return None,
    };
    let (which, is_certain) = match all[rest..to] {
        [] => (Which::It, false),
        ["of" | "from" | "behind", ..] => self::which(&words[rest + 1..to])?,
        _ => return None,
    };
    Some(Find {
        does: Does::ForgetOriginal(which),
        only_here: !is_certain,
    })
}

fn use_it(words: &[Word]) -> Option<Find> {
    let all = plain(words);
    let (used, which) = match &all[..] {
        ["copy", "the", "words" | "text", "in" | "from" | "of", ..] => (Use::CopyWords, 4),
        ["copy", ..] => (Use::Copy, 1),
        ["print", ..] => (Use::Print, 1),
        ["insert" | "paste", ..] => (Use::Insert, 1),
        _ => return None,
    };
    let (which, is_certain) = self::which(&words[which..])?;
    Some(Find {
        does: Does::Use(used, which),
        only_here: !is_certain,
    })
}

/// "Show it in the folder", "open its folder", "where is number 2 saved".
fn show_file(words: &[Word]) -> Option<Find> {
    let all = plain(words);
    let (which, is_certain) = match &all[..] {
        ["show" | "open", "its", "folder"] => (Which::It, false),
        [
            "show" | "open",
            ..,
            "in",
            "the" | "its" | "my",
            "folder" | "finder" | "explorer",
        ] => {
            let from = 1 + usize::from(all[1] == "me");
            self::which(words.get(from..words.len() - 3)?)?
        }
        ["where", "is" | "are", .., last] => {
            let to = words.len() - usize::from(*last == "saved");
            // "Where is the picture with the invoice" asks to find it.
            let it = self::which(&words[2..to])?;
            Some(it).filter(|(which, _)| !matches!(which, Which::Found(_)))?
        }
        _ => return None,
    };
    Some(Find {
        does: Does::ShowFile(which),
        only_here: !is_certain,
    })
}

fn open(words: &[Word]) -> Option<Find> {
    let all = plain(words);
    let rest = match &all[..] {
        ["open", "up", ..] => &words[2..],
        ["open", ..] => &words[1..],
        ["cut" | "trim" | "edit", ..] => return opens_to_change(words),
        // "The second one" alone chooses it.
        _ if numbers(&all).is_some() => words,
        _ => return None,
    };
    match which(rest)? {
        (Which::Found(search), is_certain) => {
            let phrase = Phrase::read(rest, false)?;
            // All of them are in the folder, and that is what "open my pictures" opens.
            if phrase.is_bare() {
                return None;
            }
            let does = match phrase.is_one {
                true => Does::Open(Which::Found(search)),
                false => Does::Show(phrase.search),
            };
            Some(Find {
                does,
                only_here: !is_certain,
            })
        }
        (Which::Shown, _) => None,
        (which, _) => here(Does::Open(which)),
    }
}

/// "Cut my last video" and "edit my last picture" need the window for that first. Only if they say which one: in "cut the video from 12
/// to 18 seconds" it is the one that is open.
fn opens_to_change(words: &[Word]) -> Option<Find> {
    let cuts = words.first()?.plain != "edit";
    let phrase = Phrase::read(&words[1..], false)?;
    let is_stretch = phrase.search.app.as_ref().is_some_and(|app| {
        let mut app = app.split_whitespace();
        app.any(|word| ["to", "until", "till"].contains(&word))
    });
    let can_be_cut = phrase.search.kind == Some(Kind::Video);
    if !phrase.is_one || phrase.is_bare() || is_stretch || cuts && !can_be_cut {
        return None;
    }
    let (which, is_certain) = which(&words[1..])?;
    Some(Find {
        does: Does::Open(which),
        only_here: !is_certain,
    })
}

fn show(words: &[Word]) -> Option<Find> {
    let all = plain(words);
    let (verb, rest) = match &all[..] {
        ["show", "me", ..] | ["look", "for" | "up", ..] | ["search", "for", ..] => (true, 2),
        ["show" | "find" | "list" | "search" | "display", ..] => (true, 1),
        ["where", "is" | "are", ..] => (true, 2),
        _ => (false, 0),
    };
    let rest = &words[rest..];
    if let [what, ..] = &plain(rest)[..]
        && ["everything", "all"].contains(what)
        && plain(rest)[1..]
            .iter()
            .all(|it| ["again", "of", "them"].contains(it))
    {
        return here(Does::Show(Search::default())).filter(|_| verb || *what == "everything");
    }
    let phrase = Phrase::read(rest, false)?;
    if phrase.search.is_everything() && !phrase.has_noun {
        return None;
    }
    let only_here = !(verb && phrase.is_certain());
    let does = match phrase.only || !verb {
        true => Does::Narrow(phrase.search),
        false => Does::Show(phrase.search),
    };
    let only_here = only_here || matches!(does, Does::Narrow(_));
    Some(Find { does, only_here })
}

/// Which ones are meant, and whether that is certain also if the pictures are not in front.
fn which(words: &[Word]) -> Option<(Which, bool)> {
    let all = plain(words);
    let is_noun = |word: &str| kind(word).is_some();
    Some(match &all[..] {
        ["it" | "this" | "that"] | ["this" | "that", "one"] => (Which::It, false),
        ["this" | "that", noun] if is_noun(noun) => (Which::It, false),
        ["them" | "these" | "everything" | "all"]
        | ["them", "all"]
        | ["all", "of", "them" | "these"]
        | ["all", "these"] => (Which::Shown, false),
        all if let Some(numbers) = numbers(all) => (Which::Numbers(numbers), false),
        _ => {
            let phrase = Phrase::read(words, false).filter(|it| it.has_noun)?;
            let is_certain = phrase.is_certain();
            let mut search = phrase.search;
            if phrase.is_last {
                search.most.get_or_insert(1);
            }
            // "Delete the pictures" says too little to take all of them for it.
            let says_which = search.most.is_some() || !search.is_bare();
            (
                (says_which || phrase.is_one).then_some(Which::Found(search))?,
                is_certain,
            )
        }
    })
}

/// "The second one", "number 2 and 4", "the first and the third picture".
fn numbers(words: &[&str]) -> Option<Vec<usize>> {
    let says_number = words
        .first()
        .is_some_and(|it| ["number", "numbers"].contains(it));
    let words = match words {
        [words @ .., noun] if kind(noun).is_some() => words,
        // In "number twenty one" it is a part of the number.
        [words @ .., "one" | "ones"] if !says_number => words,
        words => words,
    };
    let mut found = Vec::new();
    for part in words.split(|word| *word == "and") {
        let part = part.strip_prefix(&["the"]).unwrap_or(part);
        let number = match (part, ordinal(part)) {
            (_, Some((number, length))) if length == part.len() => number,
            // "One to two" would be one as well, so a mere number needs the word.
            ([.., _], _) if says_number => {
                let bare = part.strip_prefix(&["number"]).unwrap_or(part);
                let bare = bare.strip_prefix(&["numbers"]).unwrap_or(bare);
                // In a large library they are longer than those on a screen.
                let in_one_word = match bare {
                    [word] => answer::one_number(word),
                    _ => None,
                };
                in_one_word.or_else(|| answer::only_number(bare))?
            }
            _ => return None,
        };
        found.push(usize::try_from(number).ok().filter(|it| *it > 0)?);
    }
    found.dedup();
    Some(found).filter(|it| !it.is_empty())
}

/// "Second", "2nd", "twenty first", and how many words that are. Never "last".
pub(super) fn ordinal(words: &[&str]) -> Option<(u32, usize)> {
    const PLACES: [&str; 20] = [
        "first",
        "second",
        "third",
        "fourth",
        "fifth",
        "sixth",
        "seventh",
        "eighth",
        "ninth",
        "tenth",
        "eleventh",
        "twelfth",
        "thirteenth",
        "fourteenth",
        "fifteenth",
        "sixteenth",
        "seventeenth",
        "eighteenth",
        "nineteenth",
        "twentieth",
    ];
    let place = |word: &str| {
        let place = PLACES.iter().position(|it| *it == word)?;
        u32::try_from(place + 1).ok()
    };
    let (word, next) = (words.first()?, words.get(1));
    if let Some(digits) = ["st", "nd", "rd", "th"]
        .iter()
        .find_map(|ending| word.strip_suffix(ending))
        && let Some(number) = number(digits)
    {
        return Some((number, 1));
    }
    let tens = match *word {
        "twenty" => 20,
        "thirty" => 30,
        "thirtieth" => return Some((30, 1)),
        word => return place(word).map(|number| (number, 1)),
    };
    let one = next.and_then(|it| place(it)).filter(|it| *it < 10)?;
    Some((tens + one, 2))
}

pub(super) fn number(word: &str) -> Option<u32> {
    (!word.is_empty()).then(|| answer::one_number(word))?
}

/// What it is, and whether there is one of it. "Picture" means all kinds of still ones.
pub(super) fn kind(word: &str) -> Option<(Kind, bool)> {
    Some(match word {
        "picture" | "screenshot" | "image" => (Kind::Picture, true),
        "pictures" | "screenshots" | "images" => (Kind::Picture, false),
        "photo" => (Kind::Picture, true),
        "photos" => (Kind::Picture, false),
        "video" | "recording" => (Kind::Video, true),
        "videos" | "recordings" => (Kind::Video, false),
        "gif" => (Kind::Moving, true),
        "gifs" => (Kind::Moving, false),
        _ => return None,
    })
}

/// A part of a sentence that says which pictures are meant.
#[derive(Default)]
struct Phrase {
    search: Search,
    has_noun: bool,
    /// Only one of them is meant.
    is_one: bool,
    /// "The", and not "a" or none at all.
    is_definite: bool,
    /// "My", or "that I took".
    is_mine: bool,
    /// "Screenshot" and "recording" say by themselves who made it.
    is_made_here: bool,
    /// Most people keep their photos in another app.
    is_photo: bool,
    is_last: bool,
    only: bool,
    /// "Of" and "from" a name: that can be anywhere in the world.
    is_from: bool,
}

impl Search {
    /// Nothing but the kind is known.
    fn is_bare(&self) -> bool {
        let kind = self.kind;
        *self
            == Search {
                kind,
                ..Search::default()
            }
    }
}

impl Phrase {
    /// Nothing if a word does not fit. `is_open` takes such a word for one to look for.
    fn read(words: &[Word], is_open: bool) -> Option<Phrase> {
        let all = plain(words);
        let mut phrase = Phrase::default();
        let mut at = 0;
        while at < all.len() {
            let step = phrase.step(words, &all, at);
            at += match step {
                Some(length) => length,
                None if is_open => {
                    phrase.search.words.push(words[at].plain.clone());
                    1
                }
                None => return None,
            };
        }
        Some(phrase)
    }

    /// How many words from here on are understood.
    fn step(&mut self, words: &[Word], all: &[&str], at: usize) -> Option<usize> {
        let rest = &all[at..];
        if let Some((when, length)) = When::read(rest)
            && self.search.when.is_none()
        {
            self.search.when = Some(when);
            return Some(length);
        }
        if let Some((kind, is_one)) = kind(rest[0]) {
            self.noun(rest[0], kind, is_one);
            return Some(1);
        }
        if let Some(length) = self.small_word(rest) {
            return Some(length);
        }
        let (holds, length) = begins_content(rest)?;
        let from = at + length;
        let to = from + content(&all[from..]);
        let mut from = from;
        while from < to && ["the", "a", "an"].contains(&all[from]) {
            from += 1;
        }
        // "With my word tax", "with the tag tax".
        let named = all[from..to].iter().position(|it| NAMES.contains(it));
        let is_own = holds == Holds::OwnWord
            || from < to && all[from] == "my" && named == Some(1)
            || named == Some(0) && !all[from].starts_with("word");
        if let Some(named) = named.filter(|named| *named <= 1) {
            from += named + 1;
        }
        let said = &words[from..to];
        if said.is_empty() {
            return None;
        }
        self.hold(if is_own { Holds::OwnWord } else { holds }, said);
        Some(to - at)
    }

    fn noun(&mut self, word: &str, kind: Kind, is_one: bool) {
        // "Pictures and videos" are all there is.
        let is_other = self.has_noun && self.search.kind != Some(kind);
        self.search.kind = (!is_other).then_some(kind);
        self.is_made_here |= word.starts_with("screenshot") || word.starts_with("recording");
        self.is_photo |= word.starts_with("photo");
        self.is_one = is_one && !self.has_noun;
        self.has_noun = true;
    }

    /// What says nothing about what is in the picture.
    fn small_word(&mut self, rest: &[&str]) -> Option<usize> {
        const THEY: [&str; 4] = ["i", "we", "you", "openctrl"];
        const MADE: [&str; 10] = [
            "took", "taken", "take", "made", "make", "recorded", "saved", "captured", "edited",
            "have",
        ];
        if let [it, number, ..] = rest
            && is_newest(it)
            && let Some(number) = number_of(number)
        {
            self.search.most = Some(number);
            self.is_last = true;
            return Some(2);
        }
        Some(match rest {
            ["most", "recent", ..] => {
                self.is_last = true;
                2
            }
            [it, ..] if is_newest(it) => {
                self.is_last = true;
                1
            }
            ["the", ..] => {
                self.is_definite = true;
                1
            }
            ["my" | "our", ..] => {
                self.is_mine = true;
                1
            }
            ["only" | "just", ..] => {
                self.only = true;
                1
            }
            ["in" | "from", "my", "library" | "album" | "collection", ..] => {
                self.is_mine = true;
                3
            }
            ["that" | "which", they, have, made, ..]
                if THEY.contains(they) && *have == "have" && MADE.contains(made) =>
            {
                self.is_mine = true;
                4
            }
            ["that" | "which", they, made, ..] if THEY.contains(they) && MADE.contains(made) => {
                self.is_mine = true;
                3
            }
            [they, made, ..] if THEY.contains(they) && MADE.contains(made) => {
                self.is_mine = true;
                2
            }
            ["screen", "shot", ..] => {
                self.noun("screenshot", Kind::Picture, true);
                2
            }
            ["screen", "shots", ..] => {
                self.noun("screenshots", Kind::Picture, false);
                2
            }
            ["screen" | "moving", noun, ..] if kind(noun).is_some() => {
                let (_, is_one) = kind(noun)?;
                let kind = match rest[0] {
                    "moving" => Kind::Moving,
                    _ => kind(noun)?.0,
                };
                self.noun(noun, kind, is_one);
                2
            }
            ["taken" | "made" | "recorded" | "saved", ..] if self.has_noun => 1,
            [
                "a" | "an" | "any" | "some" | "all" | "and" | "again" | "one" | "ones" | "me"
                | "those",
                ..,
            ] => 1,
            _ => return None,
        })
    }

    fn hold(&mut self, holds: Holds, said: &[Word]) {
        let not_and = said.iter().filter(|word| word.plain != "and");
        match holds {
            Holds::Words => {
                let words = not_and.map(|word| word.plain.clone());
                self.search.words.extend(words);
            }
            Holds::OwnWord => self.search.own_word = Some(self::said(said)),
            Holds::App => {
                self.is_from = true;
                let is_app = |word: &str| ["app", "window", "program"].contains(&word);
                let end = said.iter().rposition(|word| !is_app(&word.plain));
                let said = &said[..end.map_or(said.len(), |end| end + 1)];
                self.search.app = Some(self::said(said));
            }
        }
    }

    /// "Open my pictures": nothing says which ones.
    fn is_bare(&self) -> bool {
        !self.is_last && self.search.is_bare()
    }

    /// Whether these can only be the pictures that openctrl took, wherever the person is now.
    fn is_certain(&self) -> bool {
        let is_theirs = self.is_mine || self.is_made_here;
        let says_what = !self.search.words.is_empty() || self.search.own_word.is_some();
        let is_known = self.is_last
            || self.search.when.is_some()
            || says_what && self.is_definite
            || self.is_mine;
        let is_ours = self.has_noun && !self.is_photo;
        is_ours && (is_theirs && !self.is_bare_and_made_here() || is_known && !self.is_from)
    }

    /// "Show a screenshot" alone is not enough.
    fn is_bare_and_made_here(&self) -> bool {
        !self.is_mine && self.is_bare()
    }
}

fn is_newest(word: &str) -> bool {
    ["last", "latest", "newest", "recent", "previous"].contains(&word)
}

fn number_of(word: &str) -> Option<usize> {
    usize::try_from(number(word)?).ok().filter(|it| *it > 0)
}

#[derive(Clone, Copy, PartialEq)]
enum Holds {
    Words,
    OwnWord,
    App,
}

/// What comes next says what is in the picture, what it is called, or where it is from. And how many words say so.
fn begins_content(rest: &[&str]) -> Option<(Holds, usize)> {
    const SAYS: [&str; 10] = [
        "says", "say", "has", "have", "had", "shows", "show", "contains", "contain", "mentions",
    ];
    Some(match rest {
        ["that" | "which" | "where" | "it", "it" | "they", says, ..] if SAYS.contains(says) => {
            (Holds::Words, 3)
        }
        ["that" | "which" | "it" | "they", says, ..] if SAYS.contains(says) => (Holds::Words, 2),
        [
            "with" | "containing" | "showing" | "saying" | "about" | "mentioning",
            ..,
        ] => (Holds::Words, 1),
        ["called" | "named", ..] => (Holds::OwnWord, 1),
        [
            "tagged" | "labeled" | "labelled" | "marked",
            "with" | "as",
            ..,
        ] => (Holds::OwnWord, 2),
        ["tagged" | "labeled" | "labelled" | "marked", ..] => (Holds::OwnWord, 1),
        ["from" | "in" | "of", ..] => (Holds::App, 1),
        _ => return None,
    })
}

/// How many of these words belong to what is in the picture. A day, "from" or "that I took" begins something new.
fn content(words: &[&str]) -> usize {
    let is_new = |at: usize| {
        let rest = &words[at..];
        When::read(rest).is_some()
            || at > 0 && begins_content(rest).is_some()
            || matches!(
                rest,
                ["that" | "which", "i" | "we" | "you" | "openctrl", ..]
            )
            || matches!(
                rest,
                ["i" | "we", "took" | "made" | "recorded" | "saved", ..]
            )
            || matches!(rest, ["in" | "on", "it" | "them"])
    };
    (0..words.len())
        .find(|at| is_new(*at))
        .unwrap_or(words.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::album::Stretch;

    fn does(text: &str) -> Does {
        read(text).unwrap_or_else(|| panic!("{text}")).does
    }

    fn with(words: &[&str]) -> Search {
        Search {
            kind: Some(Kind::Picture),
            words: words.iter().map(|word| (*word).into()).collect(),
            ..Search::default()
        }
    }

    fn of(kind: Kind) -> Search {
        Search {
            kind: Some(kind),
            ..Search::default()
        }
    }

    #[test]
    fn forgetting_an_original_is_understood() {
        for text in [
            "Forget the original.",
            "please forget the original",
            "delete the original",
            "delete its original for good",
            "forget the original of it",
            "erase the original forever",
            "throw the original away",
            "throw away the original",
            "get rid of the original",
            "forget the original picture",
            "delete the original of this picture",
        ] {
            let find = read(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(find.does, Does::ForgetOriginal(Which::It), "{text}");
            assert!(find.only_here, "{text}");
        }
        let numbers = Which::Numbers(vec![2, 3]);
        let text = "forget the originals of numbers 2 and 3";
        assert_eq!(does(text), Does::ForgetOriginal(numbers));
        let found = read("forget the original of the picture with the invoice").unwrap();
        let invoice = Which::Found(with(&["invoice"]));
        assert_eq!(found.does, Does::ForgetOriginal(invoice));
        assert!(!found.only_here, "it says which one");
        // It cannot be taken back, so nothing else may be taken for it.
        for text in [
            "back to the original",
            "show the original",
            "forget it",
            "forget the picture",
            "delete the original invoice",
            "delete the picture with the original invoice",
            "forget the original plan",
            "forget original",
        ] {
            let is_it = |it: &Find| matches!(it.does, Does::ForgetOriginal(_));
            assert!(!read(text).as_ref().is_some_and(is_it), "{text}");
        }
    }

    #[test]
    fn looking_for_pictures_is_understood() {
        let last_week = Some(When {
            stretch: Stretch::Week(1),
            since: false,
        });
        for (said, search) in [
            ("Show my pictures.", of(Kind::Picture)),
            ("please show me my videos", of(Kind::Video)),
            ("show my moving gifs", of(Kind::Moving)),
            ("show all my pictures and videos", Search::default()),
            ("show my last pictures", of(Kind::Picture)),
            (
                "show my last 5 screenshots",
                Search {
                    most: Some(5),
                    ..of(Kind::Picture)
                },
            ),
            ("find the picture with the invoice", with(&["invoice"])),
            (
                "where is the screenshot that says access denied",
                with(&["access", "denied"]),
            ),
            (
                "the picture with the invoice from last week",
                Search {
                    when: last_week,
                    ..with(&["invoice"])
                },
            ),
            (
                "find my screenshots from Tables last week",
                Search {
                    when: last_week,
                    app: Some("Tables".into()),
                    ..of(Kind::Picture)
                },
            ),
            (
                "find the video called Summer Holiday",
                Search {
                    own_word: Some("Summer Holiday".into()),
                    ..of(Kind::Video)
                },
            ),
            (
                "find the pictures I took last week",
                Search {
                    when: last_week,
                    ..of(Kind::Picture)
                },
            ),
        ] {
            let found = match does(said) {
                Does::Show(search) | Does::Narrow(search) => search,
                other => panic!("{said}: {other:?}"),
            };
            assert_eq!(found, search, "{said}");
        }
    }

    #[test]
    #[expect(clippy::too_many_lines, reason = "a list of cases")]
    fn what_to_do_with_one_is_understood() {
        let second = || Which::Numbers(vec![2]);
        for (said, meant) in [
            ("open the second one", Does::Open(second())),
            ("the second one", Does::Open(second())),
            ("number 2", Does::Open(second())),
            (
                "open number twenty one",
                Does::Open(Which::Numbers(vec![21])),
            ),
            (
                "open the 12th picture",
                Does::Open(Which::Numbers(vec![12])),
            ),
            ("open it", Does::Open(Which::It)),
            ("delete it", Does::Delete(Which::It)),
            ("throw it away", Does::Delete(Which::It)),
            ("put it in the trash", Does::Delete(Which::It)),
            (
                "delete the first and the third one",
                Does::Delete(Which::Numbers(vec![1, 3])),
            ),
            (
                "delete numbers 1, 2 and 3",
                Does::Delete(Which::Numbers(vec![1, 2, 3])),
            ),
            (
                "delete number one, two, and twelve",
                Does::Delete(Which::Numbers(vec![1, 2, 12])),
            ),
            (
                "delete the first, the second and the third one",
                Does::Delete(Which::Numbers(vec![1, 2, 3])),
            ),
            ("delete all of them", Does::Delete(Which::Shown)),
            (
                "delete my last screenshot",
                Does::Delete(Which::Found(Search {
                    most: Some(1),
                    ..of(Kind::Picture)
                })),
            ),
            (
                "add the word Tax to it",
                Does::Add(vec!["Tax".into()], Which::It),
            ),
            (
                "add the words tax and summer holiday to number 2",
                Does::Add(vec!["tax".into(), "summer holiday".into()], second()),
            ),
            (
                "tag the second one with tax",
                Does::Add(vec!["tax".into()], second()),
            ),
            (
                "give it the tag tax",
                Does::Add(vec!["tax".into()], Which::It),
            ),
            (
                "remove the word tax from it",
                Does::TakeOff(vec!["tax".into()], Which::It),
            ),
            (
                "take the tag tax off number 2",
                Does::TakeOff(vec!["tax".into()], second()),
            ),
            ("print number 2", Does::Use(Use::Print, second())),
            (
                "copy the words from it",
                Does::Use(Use::CopyWords, Which::It),
            ),
            ("show only videos", Does::Narrow(of(Kind::Video))),
            ("only videos", Does::Narrow(of(Kind::Video))),
            ("show it in the folder", Does::ShowFile(Which::It)),
            ("Show me number 2 in its folder", Does::ShowFile(second())),
            (
                "open the second one in its folder",
                Does::ShowFile(second()),
            ),
            ("open its folder", Does::ShowFile(Which::It)),
            ("where is it saved?", Does::ShowFile(Which::It)),
            (
                "show my last screenshot in its folder",
                Does::ShowFile(Which::Found(Search {
                    most: Some(1),
                    ..of(Kind::Picture)
                })),
            ),
            (
                "only those from yesterday",
                Does::Narrow(Search {
                    when: Some(When {
                        stretch: Stretch::Days { ago: 1, count: 1 },
                        since: false,
                    }),
                    ..Search::default()
                }),
            ),
            ("add the word tax", Does::Add(vec!["tax".into()], Which::It)),
            (
                "take the word tax off",
                Does::TakeOff(vec!["tax".into()], Which::It),
            ),
            (
                "remove the tag tax",
                Does::TakeOff(vec!["tax".into()], Which::It),
            ),
            ("open number 1204", Does::Open(Which::Numbers(vec![1_204]))),
            (
                "delete numbers two and three",
                Does::Delete(Which::Numbers(vec![2, 3])),
            ),
            ("दूसरी वाली खोलो", Does::Open(second())),
            ("இதை நீக்கு", Does::Delete(Which::It)),
            ("सिर्फ वीडियो दिखाओ", Does::Narrow(of(Kind::Video))),
        ] {
            assert_eq!(does(said), meant, "{said}");
        }
    }

    /// "The last one" is one, so nobody is asked which one they mean. To cut a video is to open the window for it.
    #[test]
    fn the_last_one_opens_at_once() {
        let last = |kind| {
            Does::Open(Which::Found(Search {
                most: Some(1),
                ..of(kind)
            }))
        };
        for (said, kind) in [
            ("open my last video", Kind::Video),
            ("open the latest recording", Kind::Video),
            ("open my last picture", Kind::Picture),
            ("edit my last picture", Kind::Picture),
            ("cut my last video", Kind::Video),
            ("Please edit the last recording.", Kind::Video),
            ("trim my latest video", Kind::Video),
            ("मेरा आखिरी वीडियो खोलो", Kind::Video),
            ("கடைசி வீடியோவை திற", Kind::Video),
            ("मेरा आखिरी वीडियो काटो", Kind::Video),
            ("mera aakhri video kaat do", Kind::Video),
            ("आखिरी तस्वीर एडिट करो", Kind::Picture),
            ("என் கடைசி வீடியோவை வெட்டு", Kind::Video),
            ("kadaisi video edit pannu", Kind::Video),
        ] {
            let find = read(said).unwrap_or_else(|| panic!("{said}"));
            assert_eq!(find.does, last(kind), "{said}");
            assert!(!find.only_here, "{said}");
        }
        let of_yesterday = Search {
            when: Some(When {
                stretch: Stretch::Days { ago: 1, count: 1 },
                since: false,
            }),
            words: vec!["browser".into()],
            ..of(Kind::Video)
        };
        let meant = Does::Open(Which::Found(of_yesterday));
        assert_eq!(does("cut the video with the browser from yesterday"), meant);
        for said in [
            "cut it",
            "cut this video",
            "cut my last picture",
            "cut the video from 12 to 18 seconds",
            "cut the last ten seconds",
            "trim the start of the video",
            "cut my videos",
            "edit the document",
            "इस वीडियो को काटो",
            "आखिरी 10 सेकंड काट दो",
            "शुरुआत काट दो",
            "கடைசி 10 நொடியை வெட்டு",
        ] {
            assert_eq!(read(said), None, "{said}");
        }
    }

    /// Everywhere else, these words are about what stands on the screen.
    #[test]
    fn only_a_clear_sentence_counts_when_something_else_is_in_front() {
        for said in [
            "show my pictures",
            "show my last pictures",
            "find the picture with the invoice",
            "find the screenshot from yesterday",
            "delete my last screenshot",
            "print my last screenshot",
            "मेरी तस्वीरें दिखाओ",
            "கடைசி ஸ்கிரீன்ஷாட்டை காட்டு",
        ] {
            assert!(!read(said).unwrap().only_here, "{said}");
        }
        for said in [
            "delete it",
            "open the second one",
            "number 2",
            "show only videos",
            "only videos",
            "from yesterday",
            "add the word tax to it",
            "copy it",
            "show it in the folder",
            "open its folder",
            "where is it saved",
            "add the word tax",
            "take the word tax off",
            "only those from yesterday",
            "show pictures of cats",
            "show pictures from Goa",
            "show my photos",
            "मेरी फोटो दिखाओ",
            "delete my last photo",
            "show all",
        ] {
            assert!(read(said).is_none_or(|it| it.only_here), "{said}");
        }
        for said in [
            "show my photos",
            "मेरी फोटो दिखाओ",
            "delete it",
            "only videos",
        ] {
            assert!(read(said).is_some(), "{said}");
        }
    }

    #[test]
    fn what_is_about_something_else_is_none() {
        for said in [
            "",
            " . ",
            "open my pictures",
            "open my pictures folder",
            "open the pictures folder",
            "take a screenshot",
            "take a picture of this window",
            "delete the pictures",
            "delete the mail from Sam",
            "add an arrow to it",
            "add it to my list",
            "add milk to my shopping list",
            "add milk",
            "take off",
            "remove the word",
            "open the folder",
            "show my tax folder",
            "where is my phone",
            "find cats",
            "find a flight to Goa",
            "show me the weather",
            "print",
            "copy",
            "send it to Sam",
            "open number",
            "number 0",
            "the last",
            "one",
            "show",
            "open mail",
            "make a video of this window",
        ] {
            assert_eq!(read(said), None, "{said}");
        }
    }

    #[test]
    fn a_very_long_text_is_no_problem() {
        let long = "show the picture with the invoice and the last ".repeat(300);
        let _ = (read(&long), typed(&long));
    }
}
