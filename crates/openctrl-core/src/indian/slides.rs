//! Whether somebody orders slides in Hindi or Tamil, or in one of their neighbours: "पानी पर एक प्रेजेंटेशन बनाओ", "ஒரு ppt பண்ணு". The
//! English words are written in the letters of the language or in Latin ones, and in Tamil they grow at their end.

mod back;
mod files;
mod words;

use super::orders::{DELETE, DO_NOT, GIVE, NOT, NOT_NEEDED, SEND, wants_a_change};
use super::{DOES, ONE, OPEN, WRITE, is, without_endings};
use crate::safety::Said;
use crate::spoken::plain_words;
pub(crate) use back::{comes_back, goes_back, surely_goes_back};
pub(crate) use files::{denies_something, keeps_the_old_one, says_it_is_open, stays_closed};
use words::{
    ABOUT, ADDS, ADDS_BEGUN, ADDS_WITH_DO, AND, ANY, BEGUN, BEGUN_AND_GIVES, DO_IS_MAKE, GIVES,
    HAS_TO_MAKE, HAVING, HAVING_MADE, HOW, HOW_IT_IS, HOW_MANY, INTO, INTO_ONE, IS, IS_KNOWN,
    IS_KNOWN_ENDS, IT, LATER, LATIN_SLIDE, LITTLE, MAKE, MAKES_IT, MAKING, MANY, ME, MORE, NEEDS,
    NUMBERS, PRESENTATION, READY, SHOWS, SLIDE, SOMETHING_ELSE, TAKES_OUT, TAKES_OUT_BEGUN, TELLS,
    THAT, THIS, THIS_ONE, TO_MAKE, TURNS, WAS, WHICH, WHICH_ENDS, WHOLE,
};
pub(crate) use words::{PICTURE, VIDEO};

/// So many words may stand between the slides and the verb.
const MOST_BETWEEN: usize = 4;

/// What these words say about making and changing slides, one after the other.
pub(crate) fn says_of_slides(text: &str) -> impl Iterator<Item = Said> {
    const PARTS: [char; 10] = [',', '.', '!', '?', ';', ':', '।', '۔', '؟', '،'];
    let parts = text
        .lines()
        .flat_map(|line| for_openctrl(line).split(PARTS));
    parts.flat_map(|part| {
        let words = plain_words(&plain(&without_endings(part)));
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        let says = sentences(&words).into_iter().filter_map(says);
        says.collect::<Vec<_>>()
    })
}

/// Whether it says to make or change some. "मुझे एक प्रेजेंटेशन चाहिए" only says what they need, and can be a text for somebody else.
pub(crate) fn says_to_make_some(text: &str) -> bool {
    let needs = || plain_words(&plain(text)).iter().any(|word| is(NEEDS, word));
    says_of_slides(text).any(|it| matches!(it, Said::Makes | Said::Changes)) && !needs()
}

/// Whether the picture or the video goes along that the person has in front of them: "इस तस्वीर को", and "இதை" alone, if that is no
/// presentation. `begins` is how the words for it begin, because in Tamil they grow at their end. If it `is_only_one`, "वीडियो
/// को … लगाओ" is enough, and only "एक वीडियो" is another one.
pub(crate) fn gets_this(
    words: &[&str],
    begins: &[&str],
    is_only_one: bool,
    may_be_it: bool,
) -> bool {
    let is_named = |word: &str| begins.iter().any(|known| word.starts_with(known));
    let is_put = is_only_one && (0..words.len()).any(|at| adds(words, at));
    let has_noun = |at: usize| {
        let before = at.checked_sub(1).map(|before| words[before]);
        let is_this = before.is_some_and(|word| is(THIS, word));
        let is_another = before.is_some_and(|word| is(ONE, word));
        is_named(words[at]) && (is_this || is_put && !is_another)
    };
    (0..words.len()).any(has_noun) || may_be_it && words.iter().any(|word| is(THIS_ONE, word))
}

/// "प्रेजेंटेशन बनाओ और मुझे बताओ" says two things. Not in "और एक प्रेजेंटेशन", where no verb stands before the "and", and not in what
/// somebody else is to hear: "राम को बोलो कि …".
fn sentences<'w, 's>(words: &'s [&'w str]) -> Vec<&'s [&'w str]> {
    let tells_that = |two: &[&str]| is(TELLS, two[0]) && is(THAT, two[1]);
    if words.windows(2).any(tells_that) {
        return vec![words];
    }
    let (mut all, mut begin) = (Vec::new(), 0);
    for at in 0..words.len() {
        let before = &words[begin..at];
        let ends = is(AND, words[at]) && before.iter().any(|word| is_verb(word));
        if ends {
            all.push(before);
            begin = at + 1;
        }
    }
    all.push(&words[begin..]);
    all
}

/// A line without what somebody else is to read: "राम को लिखो: एक प्रेजेंटेशन बनाओ".
fn for_openctrl(line: &str) -> &str {
    let writes = |words: &str| {
        let words = plain_words(words);
        words.iter().any(|word| is(WRITE, word) || is(TELLS, word))
    };
    match line.split_once(':') {
        Some((before, _)) if writes(before) => before,
        _ => line,
    }
}

fn is_verb(word: &str) -> bool {
    let verbs = [
        MAKE,
        DO_IS_MAKE,
        BEGUN_AND_GIVES,
        HAS_TO_MAKE,
        ADDS,
        DELETE,
        DOES,
        WRITE,
        GIVE,
        GIVES,
        TURNS,
        TELLS,
        IS,
    ];
    verbs.iter().any(|verbs| is(verbs, word))
}

/// Nothing if this part of a sentence does not speak of making or changing slides.
fn says(words: &[&str]) -> Option<Said> {
    let has = |list: &[&str]| words.iter().any(|word| is(list, word));
    // "எனக்கு சொல்லு" is for openctrl, and "ரவிகிட்ட சொல்லு" is not.
    let is_me = |at: usize| at > 0 && is(ME, words[at - 1]);
    let tells = |at: usize| is(TELLS, words[at]) && !is_me(at);
    if has(HOW) || (0..words.len()).any(tells) {
        return None;
    }
    let make = (0..words.len()).find_map(|at| Some((at, makes(&words[at..])?)));
    if let Some((at, length)) = make
        && denies(words, at, at + length)
    {
        return takes_back(words, at, length);
    }
    if make.is_some_and(|(at, length)| is_made(words, at, at + length)) || needs_one(words) {
        let is_one = words.iter().any(|word| is_a_slide(word)) && !has_many(words);
        return Some(match () {
            () if (has(TO_MAKE) && has(IS) || has(HAS_TO_MAKE)) && has(LATER) => Said::Told,
            () if is_one => Said::Changes,
            () => Said::Makes,
        });
    }
    // "बनाओ", "उसे बनाओ"
    let is_it = |word: &&str| is(LITTLE, word) || is(IT, word);
    if let Some((at, length)) = make
        && words[..at].iter().chain(&words[at + length..]).all(is_it)
    {
        return Some(Said::MakesIt);
    }
    let changes = adds_a_slide(words)
        || turns_into_slides(words)
        || puts_into_one(words)
        || !has(SOMETHING_ELSE) && (changes_one(words) || changes_all(words));
    changes.then_some(Said::Changes)
}

/// "इस प्रेजेंटेशन को", "presentation ah", "பிரசன்டேஷனை": with such a word behind it or such an end, it is one that everybody knows.
pub(crate) fn speaks_of_slides_there(text: &str) -> bool {
    let words = plain_words(&plain(text));
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let is_known = |at: usize| {
        let before = at.checked_sub(1).map(|at| words[at]);
        let next = words.get(at + 1);
        before.is_some_and(|word| is(THIS, word))
            || next.is_some_and(|word| is(IS_KNOWN, word))
            || IS_KNOWN_ENDS.iter().any(|end| words[at].ends_with(end))
    };
    (0..words.len()).any(|at| is_slides(words[at]) && is_known(at))
}

/// "इसे तमिल में कर दो", "இதை சின்னதாக்கு", "प्रेजेंटेशन को हिंदी में बनाओ": what becomes of one that is there.
pub(crate) fn changes_it(text: &str) -> bool {
    text.lines().any(|line| {
        let words = plain_words(&plain(line));
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        let has = |lists: &[&[&str]]| {
            let is_one = |word: &&str| lists.iter().any(|list| is(list, word));
            words.iter().any(is_one)
        };
        let becomes = |at: usize| {
            is(TURNS, words[at])
                || makes(&words[at..]).is_some()
                || is(INTO, words[at]) && does(&words[at + 1..]).is_some()
                || MAKES_IT.iter().any(|end| words[at].ends_with(end))
        };
        let is_it = has(&[THIS_ONE, IT]) || speaks_of_slides_there(line);
        let is_changed = is_it && !has(&[SOMETHING_ELSE]) && (0..words.len()).any(becomes);
        is_changed && !words.iter().any(says_no) || wants_a_change(line)
    })
}

/// A form of "make", whatever its end is.
pub(crate) fn speaks_of_making(word: &str) -> bool {
    let word = plain(word);
    MAKING.iter().any(|root| word.starts_with(root))
}

/// It was made already, it is to be later, somebody else is to do it, or nobody is.
pub(crate) fn only_tells(words: &[String]) -> bool {
    let words: Vec<_> = words.iter().map(|it| plain(it)).collect();
    let lists = [NOT, NOT_NEEDED, LATER, TELLS, HOW, IS, WAS];
    let has_one = |word: &String| {
        lists.iter().any(|list| is(list, word)) || DO_NOT.iter().any(|end| word.ends_with(end))
    };
    words.iter().any(has_one)
}

/// "कितनी स्लाइड", "எத்தனை ஸ்லைடு"
pub(crate) fn asks_how_many(words: &[&str]) -> bool {
    words
        .windows(2)
        .any(|it| is(HOW_MANY, it[0]) && is_a_slide(it[1]))
}

/// Whether a word only helps to order slides, and does not say what they are about: "एक", "प्रेजेंटेशन", "बनाओ".
pub(crate) fn belongs_to_the_order(word: &str) -> bool {
    let word = plain(word);
    let lists = [
        MAKE,
        DO_IS_MAKE,
        READY,
        BEGUN,
        BEGUN_AND_GIVES,
        HAVING,
        TO_MAKE,
        HAS_TO_MAKE,
        GIVES,
        GIVE,
        DOES,
        NEEDS,
        IS,
        LITTLE,
        ONE,
        ME,
    ];
    is_slides(&word) || is_number(&word) || lists.iter().any(|list| is(list, &word))
}

/// "मत बनाओ" and "प्रेजेंटेशन मत बनाओ" take everything back. "ज़्यादा स्लाइड मत बनाओ" is a wish about the others, and "उसे लंबा मत बनाओ"
/// says nothing against it.
fn takes_back(words: &[&str], at: usize, length: usize) -> Option<Said> {
    let Some(slides) = words.iter().position(|word| is_slides(word)) else {
        return (words.len() <= length + 1).then_some(Said::Not);
    };
    let is_little = |word: &&str| {
        [LITTLE, ONE, ANY, NOT, NOT_NEEDED]
            .iter()
            .any(|list| is(list, word))
            || is_number(word)
    };
    let others = words[..at].iter().enumerate();
    let mut others = others.filter(|(at, word)| *at != slides && !is_little(word));
    let is_bare = others.next().is_none();
    Some(match is_a_slide(words[slides]) && !is_bare {
        true => Said::ChangesNot,
        false => Said::Not,
    })
}

/// Ten slides, and not one: a number stands before the word, or the word ends with more than one.
fn has_many(words: &[&str]) -> bool {
    let is_whole = |word: &&str| is_slides(word) && !is_a_slide(word);
    let counts = |two: &[&str]| is_number(two[0]) && is_a_slide(two[1]);
    words.iter().any(is_whole)
        || words.iter().any(|word| is(MANY, word))
        || words.windows(2).any(counts)
}

/// How many of these words say to make something.
fn makes(words: &[&str]) -> Option<usize> {
    goes_on(words).or_else(|| makes_at_once(words))
}

fn makes_at_once(words: &[&str]) -> Option<usize> {
    match words {
        [ready, rest @ ..] if is(READY, ready) => does(rest).map(|length| length + 1),
        [begun, gives, ..] if is(BEGUN, begun) && (is(GIVES, gives) || is(GIVE, gives)) => Some(2),
        // "बना के दो"
        [begun, having, gives, ..]
            if is(BEGUN, begun) && is(HAVING, having) && (is(GIVES, gives) || is(GIVE, gives)) =>
        {
            Some(3)
        }
        // "பண்ணி எனக்கு சொல்லு"
        [begun, me, tells, ..]
            if is(BEGUN, begun) && is(ME, me) && (is(TELLS, tells) || is(SHOWS, tells)) =>
        {
            Some(3)
        }
        // "बनानी है"
        [to_make, is_there, ..] if is(TO_MAKE, to_make) && is(IS, is_there) => Some(2),
        [make, ..]
            if [MAKE, DO_IS_MAKE, BEGUN_AND_GIVES, HAS_TO_MAKE]
                .iter()
                .any(|list| is(list, make)) =>
        {
            Some(1)
        }
        _ => None,
    }
}

/// "बनाके मारा को भेजो", "ready பண்ணி குடு": having made it, the same breath goes on with the next order. How many words the first of
/// them has, and nothing if none follows, as in "बनाकर भेजी है".
fn goes_on(words: &[&str]) -> Option<usize> {
    let ready = usize::from(words.first().is_some_and(|word| is(READY, word)));
    let length = match words[ready..] {
        [begun, having, ..] if is(BEGUN, begun) && is(HAVING, having) => 2,
        [made, ..] if is(HAVING_MADE, made) => 1,
        _ => return None,
    };
    let rest = &words[ready + length..];
    let orders = [GIVE, GIVES, DOES, DO_IS_MAKE, MAKE, SEND, SHOWS, OPEN];
    let last = rest.iter().rev().find(|word| !is(LITTLE, word))?;
    let is_order = orders.iter().any(|list| is(list, last));
    (is_order && !rest.iter().any(says_no)).then_some(ready + length)
}

fn says_no(word: &&str) -> bool {
    is(NOT, word) || is(NOT_NEEDED, word) || DO_NOT.iter().any(|end| word.ends_with(end))
}

/// How many of these words are "do", as in "करो" and "कर दो".
fn does(words: &[&str]) -> Option<usize> {
    match words {
        [does, ..]
            if is(DOES, does)
                || is(DO_IS_MAKE, does)
                || is(HAS_TO_MAKE, does)
                || is(&["करा", "करना", "কর", "kara", "karna"], does) =>
        {
            Some(1)
        }
        [having, gives, ..]
            if is(&["कर", "kar"], having) && (is(GIVE, gives) || is(GIVES, gives)) =>
        {
            Some(2)
        }
        _ => None,
    }
}

/// "मत बनाओ", "बनाओ मत"
fn denies(words: &[&str], from: usize, to: usize) -> bool {
    let is_no =
        |word: Option<&&str>| word.is_some_and(|word| is(NOT, word) || is(NOT_NEEDED, word));
    is_no(from.checked_sub(1).and_then(|before| words.get(before))) || is_no(words.get(to))
}

/// Whether slides are what is made there: right before the verb, as these languages say it, or right behind it.
fn is_made(words: &[&str], from: usize, to: usize) -> bool {
    let is_little = |word: &&str| is(LITTLE, word) || is(ONE, word);
    let counts = |word: Option<&&str>| word.is_some_and(|word| is_slides(word));
    let mut before = words[..from].iter().rev().take(MOST_BETWEEN + 1);
    let mut behind = words[to..].iter().take(MOST_BETWEEN + 1);
    // "चाय बनाओ presentation के लिए" makes tea.
    counts(before.find(|word| !is_little(word)))
        || words[..from].iter().all(is_little) && counts(behind.find(|word| !is_little(word)))
}

/// "मुझे बारिश पर एक प्रेजेंटेशन चाहिए"
fn needs_one(words: &[&str]) -> bool {
    let needs = |at: &usize| is(NEEDS, words[*at]) && *at > 0 && is_slides(words[at - 1]);
    (0..words.len()).find(needs).is_some_and(|at| {
        let mut others = words[..at].iter().chain(&words[at + 1..]);
        others.any(|word| is(ONE, word) || is(ABOUT, word) || is_number(word))
    })
}

/// "जोड़ो", "add பண்ணு", "लगा दो"
fn adds(words: &[&str], at: usize) -> bool {
    let behind = &words[at + 1..];
    is(ADDS, words[at])
        || is(ADDS_WITH_DO, words[at]) && does(behind).is_some()
        || is(ADDS_BEGUN, words[at]) && behind.first().is_some_and(|word| is(GIVE, word))
}

/// "एक स्लाइड और जोड़ो", "ஒரு ஸ்லைடு add பண்ணு"
fn adds_a_slide(words: &[&str]) -> bool {
    (0..words.len()).any(|at| {
        let mut before = words[..at]
            .iter()
            .rev()
            .skip_while(|word| is(LITTLE, word) || is(ONE, word));
        adds(words, at)
            && before.next().is_some_and(|word| is_a_slide(word))
            && !denies(words, at, at + 1)
    })
}

/// "इसे प्रेजेंटेशन में बदल दो", "இதை ஒரு presentation-ஆ மாத்து"
fn turns_into_slides(words: &[&str]) -> bool {
    let turns = |it: &[&str]| is_slides(it[0]) && is(INTO, it[1]) && is(TURNS, it[2]);
    words.windows(3).any(turns)
}

/// "इसे प्रेजेंटेशन में डालो", "இந்த படத்தை ப்ரெசென்டேஷன்ல போடு": what somebody has in front of them goes into one that is there. Not "इसे
/// प्रेजेंटेशन फोल्डर में डालो".
fn puts_into_one(words: &[&str]) -> bool {
    let is_it = |word: &&str| {
        let mut nouns = PICTURE.iter().chain(VIDEO);
        is(THIS_ONE, word) || nouns.any(|begin| word.starts_with(begin))
    };
    let goes_there = |at: usize| {
        let is_whole = is_slides(words[at]) && !is_a_slide(words[at]);
        let verb = (at + 1..words.len()).find(|at| !is(INTO_ONE, words[*at]));
        is_whole && words[..at].iter().any(is_it) && verb.is_some_and(|at| adds(words, at))
    };
    !words.iter().any(says_no) && (0..words.len()).any(goes_there)
}

/// "स्लाइड 3 का शीर्षक बड़ा करो", "மூணாவது ஸ்லைடை நீக்கு"
fn changes_one(words: &[&str]) -> bool {
    let is_which = |at: Option<usize>| {
        let word = at.and_then(|at| words.get(at));
        word.is_some_and(|word| {
            is_number(word) || is(WHICH, word) || WHICH_ENDS.iter().any(|end| word.ends_with(end))
        })
    };
    let names_one = (0..words.len())
        .any(|at| is_a_slide(words[at]) && (is_which(at.checked_sub(1)) || is_which(Some(at + 1))));
    let changes = |(at, word): (usize, &&str)| {
        let begun = is(&["हटा", "मिटा", "बदल", "hata", "mita"], word) || is(ADDS_BEGUN, word);
        let begun = begun && words.get(at + 1).is_some_and(|it| is(GIVE, it));
        begun
            || takes_it_out(words, at)
            || [ADDS, DELETE, DOES, DO_IS_MAKE, MAKE, WRITE]
                .iter()
                .any(|list| is(list, word))
            || MAKES_IT.iter().any(|end| word.ends_with(end))
    };
    names_one
        && !words.iter().any(says_no)
        && (words.iter().enumerate().any(changes) || wants_a_change(&words.join(" ")))
}

/// "स्लाइड 4 को निकाल दो", and not "स्लाइड 3 का प्रिंट निकालो"
fn takes_it_out(words: &[&str], at: usize) -> bool {
    let begun =
        || is(TAKES_OUT_BEGUN, words[at]) && words.get(at + 1).is_some_and(|word| is(GIVE, word));
    let mut before = words[..at]
        .iter()
        .rev()
        .skip_while(|word| is(LITTLE, word) || is_number(word));
    (is(TAKES_OUT, words[at]) || begun()) && before.next().is_some_and(|word| is_a_slide(word))
}

/// "प्रेजेंटेशन छोटी करो", "प्रेजेंटेशन को ठीक कर दो"
fn changes_all(words: &[&str]) -> bool {
    let is_whole = |word: &str| is_slides(word) && !is_a_slide(word);
    let says_no = |word: &&str| is(NOT, word) || is(NOT_NEEDED, word);
    let changes = |at: usize| {
        let behind = &words[at + 1..];
        let little = behind
            .iter()
            .take_while(|word| is(LITTLE, word) || is(MORE, word));
        let Some((how, rest)) = behind[little.count()..].split_first() else {
            return false;
        };
        is(HOW_IT_IS, how) && does(rest).is_some()
            || is(TURNS, how)
            || MAKES_IT.iter().any(|end| how.ends_with(end))
    };
    !words.iter().any(says_no) && (0..words.len()).any(|at| is_whole(words[at]) && changes(at))
}

pub(crate) fn is_slides(word: &str) -> bool {
    let begins = |(begin, parts): &(&str, &[&str])| {
        let rest = word.strip_prefix(begin);
        rest.is_some_and(|rest| parts.iter().any(|part| rest.contains(part)))
    };
    is_a_slide(word)
        || PRESENTATION.iter().any(begins)
        || WHOLE.iter().any(|begin| word.starts_with(begin))
}

fn is_a_slide(word: &str) -> bool {
    is(LATIN_SLIDE, word) || SLIDE.iter().any(|begin| word.starts_with(begin))
}

fn is_number(word: &str) -> bool {
    word.starts_with(char::is_numeric) || is(NUMBERS, word)
}

/// Without the dot below a letter, because half of all people leave it out: "प्रेज़ेंटेशन" and "प्रेजेंटेशन".
fn plain(text: &str) -> String {
    let text = text.replace('\u{95b}', "ज").replace('\u{95c}', "ड");
    text.replace('\u{a36}', "ਸ").replace('\u{93c}', "")
}
