//! What a person says to a question on the screen, so that nobody needs a hand to answer one.

mod repeats;

use crate::indian::{self, orders, replies};
use crate::scene::{Choice, Weight};
use crate::short::{Short, short};
use crate::spoken::plain_words;

pub use repeats::without_the_question;

/// How a yes can be spoken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ByVoice {
    /// Not at all, because whoever asks runs on this computer and could speak as well.
    #[default]
    Never,
    /// With the number that only the question shows. A video that plays in the room could say yes, but it cannot see that.
    WithNumber,
    /// It decides nothing that saying it as a command would not do as well.
    Plainly,
    /// It sends, pays, deletes or changes access, so only words count that can mean nothing else. "Okay" and "right" are also what
    /// people say to somebody beside them.
    Clearly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    Choice(usize),
    /// A yes that lacks the number.
    NumberMissing,
    NumberWrong,
    /// A yes to something that is never answered by voice.
    HandMissing,
    /// Perhaps a yes, and perhaps something else. So it is asked for again.
    Unclear,
    /// Not an answer, so perhaps the person wants something else.
    Other,
}

const YES: [&str; 18] = [
    "yes",
    "yeah",
    "yep",
    "yup",
    "sure",
    "ok",
    "okay",
    "right",
    "correct",
    "confirm",
    "confirmed",
    "fine",
    "absolutely",
    "definitely",
    "agreed",
    "allow",
    "accept",
    "approve",
];
/// Those of them that are also said to somebody else, or while somebody thinks.
const PERHAPS: [&str; 7] = ["sure", "ok", "okay", "right", "correct", "fine", "agreed"];
const NO: [&str; 9] = [
    "no", "nope", "not", "dont", "never", "cancel", "skip", "neither", "none",
];
/// "Yes, order it" is a yes to "Pay", and "yes, remove them" one to "Delete".
const THE_SAME: [&[&str]; 4] = [
    &[
        "pay", "order", "buy", "book", "purchase", "place", "checkout",
    ],
    &["delete", "remove", "clear", "erase", "empty", "discard"],
    &["send", "submit", "post", "publish", "share"],
    &["sign", "log", "out", "signout", "logout"],
];
/// "Leave it" and "keep it" say no to whatever was asked, unless that is what the button itself does.
const LEAVES: [&str; 3] = ["leave", "keep", "forget"];
const LEFT: [&str; 4] = ["it", "that", "this", "them"];
/// They change nothing about a yes or a no.
const AROUND: [&str; 26] = [
    "please", "it", "that", "this", "now", "do", "go", "ahead", "thanks", "thank", "you", "the",
    "a", "is", "i", "mind", "um", "uh", "number", "of", "them", "want", "and", "to", "with", "yet",
];
/// They turn what follows into its opposite.
const TURNS: [&str; 14] = [
    "not", "dont", "never", "without", "didnt", "doesnt", "isnt", "wasnt", "hasnt", "havent",
    "wont", "cant", "werent", "arent",
];
/// "It did" repeats the question, and so it is a yes.
const REPEATS: [&str; 8] = ["did", "does", "is", "was", "has", "have", "will", "can"];
const BEFORE_A_REPEAT: [&str; 6] = ["it", "that", "this", "they", "all", "everything"];
/// They come with such an answer and decide nothing: "it was sent", "it's all there".
const WITH_A_REPEAT: [&str; 8] = [
    "its",
    "thats",
    "all",
    "everything",
    "there",
    "done",
    "sent",
    "work",
];
/// Around the name of a choice.
const PICKS: [&str; 14] = [
    "the", "a", "please", "one", "option", "number", "choose", "pick", "take", "select", "use",
    "open", "app", "yes",
];
/// Alone, they name nothing.
const POINTS: [&str; 9] = ["it", "that", "this", "them", "is", "of", "the", "a", "i"];
const PLACES: [[&str; 3]; 5] = [
    ["first", "1st", "1"],
    ["second", "2nd", "2"],
    ["third", "3rd", "3"],
    ["fourth", "4th", "4"],
    ["fifth", "5th", "5"],
];

/// `number` is the one that the question shows now.
pub fn answer(words: &str, choices: &[Choice], yes: ByVoice, number: u8) -> Said {
    // Who says "one second" does not want the second one.
    let waits = short(words) == Some(Short::Wait);
    let words = without_do(plain_words(words));
    let judge = |words: &[String]| {
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        if words.is_empty() {
            return Said::Other;
        }
        if let Some(place) = picked(&words, choices, waits) {
            return Said::Choice(place);
        }
        yes_or_no(&words, choices).unwrap_or_else(|| for_a_button(&words, choices, yes, number))
    };
    match judge(&words) {
        Said::Other => in_english(&words).map_or(Said::Other, |words| judge(&words)),
        said => said,
    }
}

/// The same for the question whether somebody may go on, such as a coding agent after a stop. People repeat it then, or say it in
/// words of their own. Other questions have a button "Go on" too, but there "continue" is what somebody says to a player.
pub fn answer_about_going_on(words: &str, choices: &[Choice], yes: ByVoice, number: u8) -> Said {
    let said = answer(words, choices, yes, number);
    let in_its_words = match said {
        Said::Other => going_on(&without_do(plain_words(words)), choices),
        _ => None,
    };
    in_its_words.map_or(said, |words| answer(&words.join(" "), choices, yes, number))
}

/// Whether these words answer the question although the person explains something meanwhile and did not say for whom they are. "Ok",
/// "right" and a number alone are said all the time, and decide nothing then.
pub fn surely_answers(words: &str, choices: &[Choice], yes: ByVoice) -> bool {
    const ALL_THE_TIME: [&str; 9] = [
        "ok",
        "okay",
        "alright",
        "right",
        "sure",
        "fine",
        "correct",
        "absolutely",
        "definitely",
    ];
    let all = plain_words(words);
    let is_named = || {
        choices
            .iter()
            .any(|choice| plain_words(&choice.label) == all)
    };
    let says_little = indian::SAID_ALL_THE_TIME.contains(&all.join(" ").as_str())
        || all
            .iter()
            .all(|word| ALL_THE_TIME.contains(&&**word) || AROUND.contains(&&**word));
    if says_little && !is_named() {
        return false;
    }
    match answer(words, choices, yes, 0) {
        Said::Choice(_) => true,
        Said::NumberMissing | Said::NumberWrong | Said::HandMissing => {
            let all: Vec<_> = all.iter().map(String::as_str).collect();
            !numbers(&all).1.is_empty()
        }
        // They are asked again as soon as they say it to openctrl.
        Said::Unclear | Said::Other => false,
    }
}

/// "Yes 47" for "हाँ 47". Nothing if there is more in the words than a yes or a no and numbers. The words count only as a whole,
/// because one of them can be a part of something else, such as "हो" in "हो गया".
fn in_english(words: &[String]) -> Option<Vec<String>> {
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let (numbers, mut rest) = numbers(&words);
    rest.dedup();
    let said = match yes_or_no_in_english(&rest.join(" ")) {
        Some(word) => vec![word.into()],
        None => with_an_order(&rest)?,
    };
    // Two numbers stay two.
    let numbers = numbers
        .iter()
        .flat_map(|number| ["and".into(), number.to_string()]);
    Some(said.into_iter().chain(numbers).collect())
}

fn yes_or_no_in_english(phrase: &str) -> Option<&'static str> {
    if replies::LEAVE_IT.contains(&phrase) {
        return Some("no");
    }
    let mut known = indian::SHORT.iter();
    let (short, _) = known.find(|(_, phrases)| phrases.contains(&phrase))?;
    match short {
        Short::Yes if indian::LIKE_OKAY.contains(&phrase) => Some("okay"),
        Short::Yes => Some("yes"),
        Short::No => Some("no"),
        _ => None,
    }
}

/// "Yes send it" for "हाँ, भेज दो", and "yes" for "हाँ जी". What nobody here understands stays as it is, so it is no answer.
fn with_an_order(words: &[&str]) -> Option<Vec<String>> {
    const DO_IT: [&str; 2] = ["செய்", "செய்யுங்க"];
    const POLITE: [&str; 2] = ["जी", "ji"];
    let begins = (1..words.len()).rev();
    let first =
        begins.filter_map(|end| Some((yes_or_no_in_english(&words[..end].join(" "))?, end)));
    let (first, end) = first.max_by_key(|(_, end)| *end).unzip();
    let behind = &words[end.unwrap_or(0)..];
    let rest = behind.join(" ");
    let order = match yes_or_no_in_english(&rest) {
        _ if first.is_some() && POLITE.contains(&rest.as_str()) => String::new(),
        // A yes and a no together say nothing.
        Some(word) if first.is_some_and(|first| (first == "no") != (word == "no")) => return None,
        Some(word) => word.into(),
        None if DO_IT.contains(&rest.as_str()) || orders::only_does(behind) => "do it".into(),
        None => replies::in_english(&rest).unwrap_or_else(|| orders::in_english(&rest)),
    };
    (order != rest).then(|| {
        let first = first.into_iter().map(String::from);
        first.chain(plain_words(&order)).collect()
    })
}

/// "Go on 47" for "let it carry on 47" and for "जारी रखो 47", if the question is whether somebody may go on.
fn going_on(words: &[String], choices: &[Choice]) -> Option<Vec<String>> {
    const GO_ON: [&str; 2] = ["go", "on"];
    const WHO: [&str; 8] = ["let", "it", "him", "her", "them", "the", "agent", "that"];
    let mut labels = choices
        .iter()
        .filter(|choice| choice.weight == Weight::Main)
        .map(|choice| plain_words(&choice.label));
    if !labels.any(|label| label == GO_ON) {
        return None;
    }
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let (numbers, mut rest) = numbers(&words);
    rest.retain(|word| !WHO.contains(word));
    // "Yes, go on" says it twice.
    if rest.len() > 1 && short(rest[0]) == Some(Short::Yes) {
        rest.remove(0);
    }
    let turned = rest.iter().position(|word| TURNS.contains(word));
    let what = turned.map_or(0, |at| at + 1);
    if short(&rest[what..].join(" ")) == Some(Short::GoOn) {
        rest.splice(what.., GO_ON);
    }
    let said = rest.into_iter().map(String::from);
    Some(said.chain(numbers.iter().map(u32::to_string)).collect())
}

/// To a question with one button that does it and one that does not.
fn for_a_button(words: &[&str], choices: &[Choice], yes: ByVoice, number: u8) -> Said {
    let of = |weights: &[Weight]| choices.iter().position(|c| weights.contains(&c.weight));
    let label = |place: Option<usize>| {
        place.map_or_else(Vec::new, |at| without_do(plain_words(&choices[at].label)))
    };
    let (no, main) = (of(&[Weight::No]), of(&[Weight::Main, Weight::Danger]));
    let (no_label, yes_label) = (label(no), label(main));
    let words = &match left(words, &yes_label) {
        Left::AsItIs => words.to_vec(),
        Left::No(words) => words,
        // "Leave this group?" "Leave it." Nobody can say which of the two that is.
        Left::Perhaps => return Said::Unclear,
    };
    let means_nothing =
        |word: &&str| YES.contains(word) || NO.contains(word) || AROUND.contains(word);
    let is_no = |said: &[&str]| numbers(said).1.iter().all(means_nothing);
    if without(words, &no_label).is_some_and(|left| is_no(&left)) {
        return no.map_or(Said::Other, Said::Choice);
    }

    let named = without(words, &yes_label);
    let is_named = named.is_some();
    let (said, rest) = said_number(named.as_deref().unwrap_or(words));
    // "Save it" is the opposite of "Don't save", so one word of such a name means nothing.
    let turned = yes_label.iter().any(|word| NO.contains(&word.as_str()));
    let is_label = |word: &str| {
        let mut labels = no_label.iter().chain(yes_label.iter().filter(|_| !turned));
        labels.any(|it| it == word)
    };
    // Only behind a yes, because alone it can be a new command.
    let says_the_same = |word: &str| {
        let mut all = THE_SAME.iter().filter(|all| all.contains(&word));
        !turned && all.any(|all| yes_label.iter().any(|it| all.contains(&it.as_str())))
    };
    if !rest
        .iter()
        .all(|word| means_nothing(word) || is_label(word) || says_the_same(word))
    {
        return Said::Other;
    }
    // "No, don't save" agrees with "Don't save", and "Cancel it" is no way out of "Cancel booking?".
    let agrees = is_named && yes_label.iter().any(|word| TURNS.contains(&word.as_str()));
    let cancels = yes != ByVoice::Plainly && yes_label.first().is_some_and(|it| it == "cancel");
    let refuses = |word: &&str| match *word {
        "no" | "nope" => !agrees,
        "cancel" => !cancels,
        word => NO.contains(&word),
    };
    if rest.iter().any(refuses) {
        return no.map_or(Said::Other, Said::Choice);
    }
    let Some(main) = main else {
        return Said::Other;
    };
    let is_yes =
        |word: &&str| YES.contains(word) || (!turned && yes_label.iter().any(|it| it == word));
    let tells_to = |two: &[&str]| matches!(two, ["go", "ahead"] | ["do", "it" | "that"]);
    let tells_to = rest.windows(2).any(tells_to);
    let means_yes = is_named || rest.contains(&"cancel") || rest.iter().any(is_yes) || tells_to;
    // A button can be called "OK" itself. And "cancel" alone can also be meant for the question "Cancel booking?".
    let perhaps = |word: &str| PERHAPS.contains(&word) || AROUND.contains(&word);
    let is_clear = tells_to
        || is_named && !yes_label.iter().all(|word| perhaps(word))
        || (rest.iter()).any(|word| YES.contains(word) && !PERHAPS.contains(word));
    let is_its_number = |said: u32| said == u32::from(number);
    match (yes, &said[..]) {
        (ByVoice::Never, _) if means_yes => Said::HandMissing,
        // Without the sound beside it, the number is not needed any more, and it still says which question is meant.
        (ByVoice::Plainly, [said]) if is_its_number(*said) => Said::Choice(main),
        (ByVoice::Clearly, [said]) if is_its_number(*said) => Said::Choice(main),
        (ByVoice::Clearly, []) if is_clear => Said::Choice(main),
        (ByVoice::Clearly, _) if means_yes => Said::Unclear,
        (ByVoice::WithNumber, [said]) if is_its_number(*said) => Said::Choice(main),
        (ByVoice::WithNumber, [_, ..]) => Said::NumberWrong,
        (_, [_, ..]) => Said::Other,
        _ if !means_yes => Said::Other,
        (ByVoice::Plainly, []) => Said::Choice(main),
        (ByVoice::WithNumber | ByVoice::Never | ByVoice::Clearly, []) => Said::NumberMissing,
    }
}

enum Left<'a> {
    AsItIs,
    /// The same with a plain no.
    No(Vec<&'a str>),
    Perhaps,
}

/// "No, leave it" and "keep it".
fn left<'a>(words: &[&'a str], yes_label: &[String]) -> Left<'a> {
    let is_pair = |two: &[&str]| LEAVES.contains(&two[0]) && LEFT.contains(&two[1]);
    let Some(at) = words.windows(2).position(is_pair) else {
        return Left::AsItIs;
    };
    let is_the_button = yes_label.iter().any(|it| it == words[at]);
    let has_answered = words.iter().any(|it| YES.contains(it) || NO.contains(it));
    match is_the_button {
        true if words[at] == "leave" && !has_answered => Left::Perhaps,
        true => Left::AsItIs,
        false => Left::No([&words[..at], &["no"], &words[at + 2..]].concat()),
    }
}

/// "Do not" is one word, as in "don't".
fn without_do(words: Vec<String>) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for word in words {
        match all.last_mut() {
            Some(last) if last == "do" && word == "not" => *last = "dont".into(),
            _ => all.push(word),
        }
    }
    all
}

/// What is left of the words if this whole name is among them. "Cancel the booking" names "Cancel booking".
fn without<'a>(words: &[&'a str], name: &[String]) -> Option<Vec<&'a str>> {
    let means_nothing = |word: &&str| AROUND.contains(word);
    let name: Vec<_> = name.iter().map(String::as_str).collect();
    let name: Vec<_> = name.into_iter().filter(|it| !means_nothing(it)).collect();
    let same = |a: &str, b: &str| a == b || digit(a).is_some_and(|it| digit(b) == Some(it));
    let end_of_name = |start: usize| {
        let mut at = start;
        for part in &name {
            while at > start && words.get(at).is_some_and(means_nothing) {
                at += 1;
            }
            words.get(at).filter(|word| same(word, part))?;
            at += 1;
        }
        Some(at)
    };
    let mut starts = (0..words.len()).filter(|_| !name.is_empty());
    starts.find_map(|start| {
        let end = end_of_name(start)?;
        Some([&words[..start], &words[end..]].concat())
    })
}

/// The numbers that can be the one of the question, and all other words. If some follow the yes, it is one of them.
fn said_number<'a>(words: &[&'a str]) -> (Vec<u32>, Vec<&'a str>) {
    let words: Vec<_> = words.iter().map(|word| without_ending(word)).collect();
    let (all, rest) = numbers(&words);
    let yes = words.iter().position(|word| YES.contains(word));
    let after = yes.map_or_else(Vec::new, |yes| numbers(&words[yes + 1..]).0);
    (if after.is_empty() { all } else { after }, rest)
}

/// "47th" is how some models write what they hear.
fn without_ending(word: &str) -> &str {
    let mut endings = ["st", "nd", "rd", "th"].iter();
    let number = endings.find_map(|end| word.strip_suffix(end));
    let is_long = |it: &&str| it.len() > 1 && it.bytes().all(|it| it.is_ascii_digit());
    number.filter(is_long).unwrap_or(word)
}

fn quiet(choices: &[Choice]) -> impl Iterator<Item = (usize, &Choice)> {
    let choices = choices.iter().enumerate();
    choices.filter(|(_, choice)| choice.weight == Weight::Quiet)
}

/// The answer to a question that is asked with "Yes, it worked" and "No, it did not". Whoever answers uses other words than
/// these, and a yes that counts as a no would do something a second time. What fits neither or both is no answer.
fn yes_or_no(words: &[&str], choices: &[Choice]) -> Option<Said> {
    let begins_with = |word: &str| {
        let labels = quiet(choices).map(|(at, choice)| (at, plain_words(&choice.label)));
        let mut labels = labels.filter(|(_, label)| label.first().is_some_and(|it| it == word));
        let only = labels.next()?;
        labels.next().is_none().then_some(only)
    };
    let ((yes, yes_label), (no, no_label)) = (begins_with("yes")?, begins_with("no")?);
    let has = |list: &[&str]| words.iter().any(|word| list.contains(word));
    if has(&["cancel", "skip", "never", "neither"]) {
        return None;
    }
    let general = |word: &str| {
        let lists: [&[&str]; 6] = [
            &YES,
            &["no", "nope"],
            &AROUND,
            &TURNS,
            &REPEATS,
            &WITH_A_REPEAT,
        ];
        lists.iter().any(|list| list.contains(&word))
    };
    let is_in = |label: &[String], word: &str| label.iter().any(|it| it == word);
    let known = |word: &&str| general(word) || is_in(&yes_label, word) || is_in(&no_label, word);
    let says_word_of = |label: &[String]| {
        let own = |word: &&str| is_in(label, word) && (*word == "all" || !general(word));
        words.iter().any(own)
    };
    let pairs = |first: &[&str], second: &[&str]| {
        let fits = |two: &[&str]| first.contains(&two[0]) && second.contains(&two[1]);
        words.windows(2).any(fits)
    };
    let turned = has(&TURNS);
    let repeats = pairs(&BEFORE_A_REPEAT, &REPEATS) || says_word_of(&yes_label);
    let is_yes = has(&YES) || (!turned && repeats);
    let is_no = turned || has(&["no", "nope"]) || says_word_of(&no_label);
    let is_clear = words.iter().all(known) && !pairs(&["not"], &YES) && is_yes != is_no;
    Some(match is_clear {
        true => Said::Choice(if is_yes { yes } else { no }),
        false => Said::Other,
    })
}

/// Whether the words can mean this choice at all. "It did" is no part of "No, it did not".
fn can_mean(words: &[&str], label: &str) -> bool {
    let turned = |words: &[&str]| {
        let turns = |word: &&str| matches!(*word, "no" | "nope") || TURNS.contains(word);
        words.iter().any(turns)
    };
    let plain = plain_words(label);
    let plain: Vec<_> = plain.iter().map(String::as_str).collect();
    let says = |list: &[&str]| words.iter().any(|word| list.contains(word));
    let opposite = match plain.first() {
        Some(&"yes") => says(&["no", "nope"]),
        Some(&"no") => says(&["yes", "yeah", "yep", "yup"]),
        _ => false,
    };
    // In "No, only a part" the first word answers, and in "No sugar" it belongs to the rest.
    let answers = label
        .trim()
        .get(2..)
        .is_some_and(|rest| plain.first() == Some(&"no") && !rest.starts_with(char::is_whitespace));
    let same = if answers {
        let words = words.strip_prefix(&["no"]).unwrap_or(words);
        turned(&plain[1..]) == turned(words)
    } else {
        turned(&plain) == turned(words)
    };
    plain == words || (!opposite && same)
}

/// One of the answers that are as good as each other, by its name or its place. Nothing if the name says another one than the
/// place, because then nobody can tell.
fn picked(words: &[&str], choices: &[Choice], waits: bool) -> Option<usize> {
    let labels: Vec<_> = quiet(choices)
        .map(|(at, choice)| (at, &choice.label, in_digits(&plain_words(&choice.label))))
        .collect();
    let only = |is: &dyn Fn(&[String]) -> bool| {
        let can = labels.iter().filter(|(_, label, _)| can_mean(words, label));
        let mut found = can.filter(|(.., label)| is(label));
        let first = found.next()?.0;
        found.next().is_none().then_some(first)
    };
    let same = |said: &[String]| {
        only(&|label| label.len() == said.len() && label.iter().zip(said).all(|(a, b)| is_it(a, b)))
    };
    let part = |said: &[String]| {
        only(&|label| {
            said.iter()
                .all(|word| label.iter().any(|it| is_it(it, word)))
        })
    };
    let says_nothing = |words: &[String]| words.iter().all(|word| POINTS.contains(&word.as_str()));
    let all = in_digits(words);
    if says_nothing(&all) {
        return None;
    }
    if let Some(place) = same(&all) {
        return Some(place);
    }
    if waits {
        return part(&all);
    }
    let mut short = all.clone();
    short.retain(|word| !PICKS.contains(&word.as_str()));
    let points = ["number", "option"].iter().any(|it| words.contains(it))
        || !short.is_empty() && words.contains(&"one");
    if short.is_empty() && words.contains(&"one") {
        short.push("one".into());
    }
    let name = part(&all).or_else(|| {
        let short = Some(&short).filter(|short| !says_nothing(short))?;
        same(short).or_else(|| part(short))
    });
    // Between "3 pm" and "4 pm", "three" is no place.
    let has_numbers = labels.iter().any(|(.., label)| counts(label));
    let place = place(&short, labels.len()).and_then(|(place, is_number)| {
        let (at, ..) = labels.get(place)?;
        Some((*at, is_number && has_numbers))
    });
    match (name, place) {
        (Some(name), Some((place, _))) if points && name != place => None,
        (None, Some((place, false))) => Some(place),
        (name, _) => name,
    }
}

/// The place that the words say, from 0, and whether they say it with a mere number.
fn place(words: &[String], count: usize) -> Option<(usize, bool)> {
    let [word] = words else {
        return None;
    };
    if word == "last" {
        return Some((count.checked_sub(1)?, false));
    }
    let number = digit(word).map(|digit| digit.to_string());
    let word = number.as_ref().unwrap_or(word);
    let place = PLACES
        .iter()
        .position(|names| names.contains(&word.as_str()))?;
    Some((place, number.is_some()))
}

/// "One" and "1" are the same, but only "one" can also count nothing, as in "the red one".
fn is_it(one: &str, other: &str) -> bool {
    one == other || [one, other].iter().all(|it| ["one", "1"].contains(it))
}

/// Whether there is a number in the name of an answer.
fn counts(label: &[String]) -> bool {
    label.first().is_some_and(|word| word == "one")
        || label.iter().any(|word| word.starts_with(char::is_numeric))
}

/// With every number in digits, whether it was said or written, and alone, as in "3 pm" for "3pm". Only "one" stays.
fn in_digits(words: &[impl AsRef<str>]) -> Vec<String> {
    let is_place = |word: &str| {
        let ending = word.trim_start_matches(|c: char| c.is_ascii_digit());
        ending.len() < word.len() && ["st", "nd", "rd", "th"].contains(&ending)
    };
    let mut pieces: Vec<String> = Vec::new();
    for word in words.iter().map(AsRef::as_ref) {
        if is_place(word) {
            pieces.push(word.into());
            continue;
        }
        let letters: Vec<_> = word.chars().collect();
        let parts = letters.chunk_by(|a, b| a.is_numeric() == b.is_numeric());
        pieces.extend(parts.map(|part| part.iter().collect::<String>()));
    }
    let mut all: Vec<String> = Vec::new();
    let mut words = pieces.iter().map(String::as_str).peekable();
    while let Some(word) = words.next() {
        let number = if let Some(tens) = tens(word) {
            let one = words.next_if(|next| digit(next).is_some_and(|it| it > 0));
            Some(tens + one.and_then(digit).unwrap_or_default())
        } else {
            teen(word).or_else(|| digit(word)).or_else(|| whole(word))
        };
        let place = PLACES.iter().find(|names| names[0] == word);
        all.push(match (number, place) {
            (Some(number), _) if word != "one" => number.to_string(),
            (_, Some([_, place, _])) => (*place).into(),
            _ => word.into(),
        });
    }
    all
}

/// Nothing if there is more in the words than one number, or none.
pub(crate) fn only_number(words: &[&str]) -> Option<u32> {
    let words = match words {
        ["number", words @ ..] => words,
        words => words,
    };
    if let [word] = words
        && let Some(number) = teen(word).or_else(|| sounds_like(word))
    {
        return Some(number);
    }
    match numbers(words) {
        (found, rest) if rest.is_empty() && found.len() == 1 => found.first().copied(),
        _ => hundreds(words),
    }
}

/// "Three hundred and twelve", "three twelve", "three one two". Only from real numbers, or "one to two" would become one.
fn hundreds(words: &[&str]) -> Option<u32> {
    let from_one = |word: &str| digit(word).filter(|it| *it > 0);
    let (first, rest) = words.split_first()?;
    let (first, rest) = match (*first, rest) {
        ("hundred", rest) => (1, rest),
        ("a", ["hundred", rest @ ..]) => (1, rest),
        (_, ["hundred", rest @ ..]) => (from_one(first)?, rest),
        (_, [ten, one]) if let (Some(ten), Some(one)) = (digit(ten), digit(one)) => {
            return Some(from_one(first)? * 100 + ten * 10 + one);
        }
        (_, [ten, ..]) if teen(ten).or_else(|| tens(ten)).is_some() => (from_one(first)?, rest),
        _ => return None,
    };
    let below = match rest {
        [] => 0,
        ["and", rest @ ..] | rest => match rest {
            [one] => teen(one).or_else(|| tens(one)).or_else(|| from_one(one))?,
            [ten, one] => tens(ten)? + from_one(one)?,
            _ => return None,
        },
    };
    Some(first * 100 + below)
}

/// Whether the text says this number, as digits or spoken.
pub(crate) fn has_number(text: &str, number: u32) -> bool {
    let text = text.to_lowercase();
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    let alone = |word: &&str| teen(word).or_else(|| digit(word)).or_else(|| whole(word));
    numbers(&words).0.contains(&number)
        || words.iter().filter_map(alone).any(|it| it == number)
        || number == 100 && words.contains(&"hundred")
}

/// The numbers among the words, whether as digits or spoken, and the words that are left.
fn numbers<'a>(words: &[&'a str]) -> (Vec<u32>, Vec<&'a str>) {
    let (mut numbers, mut rest) = (Vec::new(), Vec::new());
    let mut at = 0;
    while at < words.len() {
        let next = words
            .get(at + 1)
            .and_then(|word| digit(word).or_else(|| sounds_like(word)));
        let found = if let Some(tens) = tens(words[at]) {
            Some(next.map_or((tens, 1), |one| (tens + one, 2)))
        } else if let Some(first) = digit(words[at]) {
            Some(next.map_or((first, 1), |second| (first * 10 + second, 2)))
        } else if let (Some(first), Some(second)) = (
            sounds_like(words[at]),
            words.get(at + 1).and_then(|word| digit(word)),
        ) {
            Some((first * 10 + second, 2))
        } else {
            whole(words[at]).map(|number| (number, 1))
        };
        match found {
            Some((number, length)) => {
                numbers.push(number);
                at += length;
            }
            None => {
                rest.push(words[at]);
                at += 1;
            }
        }
    }
    (numbers, rest)
}

/// Written in the digits of any language of India.
fn whole(word: &str) -> Option<u32> {
    let digits = word.chars().map(|c| {
        c.to_digit(10).or_else(|| {
            let zeros = [
                0x0660, 0x06f0, 0x0966, 0x09e6, 0x0a66, 0x0ae6, 0x0b66, 0x0be6, 0x0c66, 0x0ce6,
                0x0d66,
            ];
            let from = |zero: &u32| u32::from(c).checked_sub(*zero).filter(|digit| *digit < 10);
            zeros.iter().find_map(from)
        })
    });
    let digits: Vec<_> = digits.collect::<Option<_>>()?;
    let is_short = (1..=4).contains(&digits.len());
    is_short.then(|| digits.iter().fold(0, |all, digit| all * 10 + digit))
}

const DIGITS: [&str; 10] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
];
const TEENS: [&str; 10] = [
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
/// From twenty.
const TENS: [&str; 8] = [
    "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

/// Nothing if it takes more than one, such as "twenty-five".
pub(crate) fn in_one_word(number: u32) -> Option<&'static str> {
    let number = usize::try_from(number).ok()?;
    let below_twenty = || DIGITS.iter().chain(&TEENS).nth(number);
    let round = || TENS.get((number / 10).checked_sub(2)?);
    match number {
        ..20 => below_twenty().copied(),
        _ if number % 10 == 0 => round().copied(),
        _ => None,
    }
}

/// One word that is a number and nothing else: "5", "five", "twenty".
pub(crate) fn one_number(word: &str) -> Option<u32> {
    let has_digits = word.bytes().all(|it| it.is_ascii_digit());
    let written = has_digits.then(|| word.parse().ok()).flatten();
    written.or_else(|| (0..100).find(|number| in_one_word(*number) == Some(word)))
}

/// "First" and "1st", "second" and so on.
pub(crate) fn nth(word: &str) -> Option<usize> {
    const NAMES: [&str; 12] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth", "eleventh", "twelfth",
    ];
    let written = || {
        let endings = ["st", "nd", "rd", "th"].iter();
        let mut digits = endings.filter_map(|ending| word.strip_suffix(ending));
        digits.next()?.parse().ok().filter(|it| *it > 0)
    };
    let named = NAMES.iter().position(|name| *name == word);
    named.map(|place| place + 1).or_else(written)
}

fn digit(word: &str) -> Option<u32> {
    let spoken = DIGITS.iter().position(|digit| *digit == word);
    spoken
        .and_then(|digit| u32::try_from(digit).ok())
        .or_else(|| whole(word).filter(|_| word.chars().count() == 1))
}

/// Only beside another digit.
fn sounds_like(word: &str) -> Option<u32> {
    match word {
        "to" | "too" => Some(2),
        "tree" => Some(3),
        "for" => Some(4),
        "ate" => Some(8),
        _ => None,
    }
}

fn teen(word: &str) -> Option<u32> {
    let place = TEENS.iter().position(|teen| *teen == word)?;
    u32::try_from(place + 10).ok()
}

fn tens(word: &str) -> Option<u32> {
    let place = TENS.iter().position(|tens| *tens == word)?;
    u32::try_from(place).ok().map(|place| (place + 2) * 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choices(labels: &[(&str, Weight)]) -> Vec<Choice> {
        let choice = |(label, weight): &(&str, Weight)| Choice {
            label: (*label).into(),
            weight: *weight,
        };
        labels.iter().map(choice).collect()
    }

    fn send() -> Vec<Choice> {
        choices(&[("Send", Weight::Main), ("Don’t send", Weight::No)])
    }

    const YES: Said = Said::Choice(0);
    const NO: Said = Said::Choice(1);

    #[test]
    fn a_harmless_question_takes_a_plain_yes() {
        let open = choices(&[("Open", Weight::Main), ("Don’t open", Weight::No)]);
        for words in [
            "Yes.",
            "yes please",
            "Yeah, open it.",
            "Open.",
            "open it please",
            "OK",
            "Sure, go ahead!",
            "Go ahead",
            "Do it.",
            "yes yes",
        ] {
            assert_eq!(answer(words, &open, ByVoice::Plainly, 47), YES, "{words}");
            assert_eq!(
                answer(words, &open, ByVoice::Never, 47),
                Said::HandMissing,
                "{words}"
            );
        }
        for words in [
            "please",
            "it",
            "",
            "...",
            "Open sketch.example.in",
            "yes but the other one",
            "yes to the mail",
        ] {
            assert_eq!(
                answer(words, &open, ByVoice::Plainly, 47),
                Said::Other,
                "{words}"
            );
        }
    }

    /// They explain something for a video while a task asks them.
    #[test]
    fn beside_an_explanation_only_a_clear_answer_counts() {
        let maras = choices(&[("Mara Berg", Weight::Quiet), ("Mara Roth", Weight::Quiet)]);
        let answers = |words, choices: &[Choice], yes| surely_answers(words, choices, yes);
        for words in ["Mara Berg", "Mara Roth, please.", "the second one", "दूसरा"] {
            let is_known = answer(words, &maras, ByVoice::Plainly, 47) != Said::Other;
            assert_eq!(
                answers(words, &maras, ByVoice::Plainly),
                is_known,
                "{words}"
            );
        }
        assert!(answers("the second one", &maras, ByVoice::Plainly));
        for words in ["Yes.", "No.", "yes please", "send it", "हाँ", "ஆமா"] {
            assert!(answers(words, &send(), ByVoice::Plainly), "{words}");
        }
        for (words, yes) in [
            ("yes 47", ByVoice::WithNumber),
            ("yes", ByVoice::WithNumber),
            ("yes", ByVoice::Never),
        ] {
            assert!(answers(words, &send(), yes), "{words}");
        }
        for words in [
            "OK",
            "okay, right",
            "sure",
            "that's right",
            "thank you",
            "अच्छा",
            "ठीक है",
            "சரி",
            "47",
            "",
            "and then you open the second window",
            "Mara Berg is the one who sends them",
            "no, this one is wrong",
        ] {
            for (choices, yes) in [
                (&maras, ByVoice::Plainly),
                (&send(), ByVoice::Plainly),
                (&send(), ByVoice::WithNumber),
            ] {
                assert!(!answers(words, choices, yes), "{words}");
            }
        }
        let do_it = choices(&[("Do it", Weight::Quiet), ("Leave it", Weight::Quiet)]);
        assert!(answers("do it", &do_it, ByVoice::Plainly));
    }

    /// Somebody who works without their hands says "yes", and nothing is sent because of an "okay" to somebody in the room.
    #[test]
    fn what_sends_or_deletes_takes_only_words_that_mean_nothing_else() {
        let said = |words: &str, yes: &str, no: &str| {
            let choices = choices(&[(yes, Weight::Main), (no, Weight::No)]);
            answer(words, &choices, ByVoice::Clearly, 47)
        };
        let to_send = |words: &str| said(words, "Send", "Don’t send");
        for words in [
            "Yes.",
            "yes please",
            "Yeah",
            "Yes, okay.",
            "Go ahead",
            "OK, go ahead!",
            "Do it.",
            "Send.",
            "send it",
            "Sure, send it.",
            "confirm",
            "yes 47",
            "forty seven",
            "हाँ",
            "जी हाँ",
            "haan",
            "ஆமா",
            "అవును",
            "ಹೌದು",
            "അതെ",
            "হ্যাঁ",
            "હા",
            "ਹਾਂ",
            "ہاں",
        ] {
            assert_eq!(to_send(words), YES, "{words}");
        }
        for words in [
            "Okay.",
            "OK",
            "Right.",
            "All right",
            "Sure",
            "fine, fine",
            "Correct.",
            "yes 74",
            "ठीक है",
            "अच्छा",
            "जी",
            "theek hai",
            "accha",
            "சரி",
            "seri",
            "సరే",
            "ಸರಿ",
            "ശരി",
            "ঠিক আছে",
            "ਠੀਕ ਹੈ",
            "ٹھیک ہے",
        ] {
            assert!(
                matches!(to_send(words), Said::Unclear | Said::Other),
                "{words}"
            );
            assert_ne!(to_send(words), YES, "{words}");
        }
        for words in ["Okay.", "Sure", "ठीक है", "சரி", "yes 74"] {
            assert_eq!(to_send(words), Said::Unclear, "{words}");
        }
        for words in ["No.", "don’t send it", "cancel", "नहीं", "இல்லை"] {
            assert_eq!(to_send(words), NO, "{words}");
        }
        for words in ["send it to Alex", "please", "", "what does it say"] {
            assert_eq!(to_send(words), Said::Other, "{words}");
        }
        // Saying what stands on the button says it all, unless it is such a word itself.
        assert_eq!(said("OK", "OK", "Cancel"), Said::Unclear);
        assert_eq!(said("yes", "OK", "Cancel"), YES);
        let booking = |words: &str| said(words, "Cancel booking", "Keep it");
        assert_eq!(booking("cancel"), Said::Unclear);
        assert_eq!(booking("cancel the booking"), YES);
        assert_eq!(booking("no"), NO);
    }

    #[test]
    fn a_risky_one_takes_a_yes_only_with_its_number() {
        for words in [
            "Yes 47.",
            "yes, forty seven",
            "Forty-seven",
            "send 47",
            "Send it, four seven.",
            "47",
            "yes 4 7",
            "yes for seven",
            "Yes ४७",
            "௪௭",
            "yes number 47",
        ] {
            assert_eq!(
                answer(words, &send(), ByVoice::WithNumber, 47),
                YES,
                "{words}"
            );
        }
        for words in ["Yes.", "send it", "OK go ahead"] {
            assert_eq!(
                answer(words, &send(), ByVoice::WithNumber, 47),
                Said::NumberMissing,
                "{words}"
            );
        }
        for words in [
            "yes 74",
            "yes 48",
            "yes 7",
            "yes forty",
            "47 48",
            "yes 147",
            "yes 46 47",
        ] {
            assert_eq!(
                answer(words, &send(), ByVoice::WithNumber, 47),
                Said::NumberWrong,
                "{words}"
            );
        }
        for words in ["send 47 copies", "add 47 to it", "yes 47 but to Sam"] {
            assert_eq!(
                answer(words, &send(), ByVoice::WithNumber, 47),
                Said::Other,
                "{words}"
            );
        }
        // A dangerous one is no different, and a number helps nobody who runs on this computer.
        let delete = choices(&[("Delete", Weight::Danger), ("Don’t delete", Weight::No)]);
        assert_eq!(answer("delete 47", &delete, ByVoice::WithNumber, 47), YES);
        assert_eq!(
            answer("delete 47", &delete, ByVoice::Never, 47),
            Said::HandMissing
        );
    }

    #[test]
    fn a_no_always_counts() {
        for words in [
            "No.",
            "no no",
            "Nope",
            "Don't.",
            "Don’t send it",
            "do not send",
            "No thanks",
            "never mind",
            "Cancel.",
            "cancel it",
            "no, don't",
        ] {
            for yes in [ByVoice::Never, ByVoice::WithNumber, ByVoice::Plainly] {
                assert_eq!(answer(words, &send(), yes, 47), NO, "{words}");
            }
        }
        // They want something else.
        for words in [
            "No, send it to Sam",
            "not that one, the second mail",
            "don't open the mail",
        ] {
            assert_eq!(
                answer(words, &send(), ByVoice::Plainly, 47),
                Said::Other,
                "{words}"
            );
        }
    }

    #[test]
    fn the_words_of_a_button_count_only_for_that_button() {
        let plainly = |words: &str, all: &[Choice]| answer(words, all, ByVoice::Plainly, 47);
        // "No" agrees with a button that says no itself, but only together with its name.
        let close = choices(&[("Don’t save", Weight::Main), ("Back", Weight::No)]);
        assert_eq!(plainly("no, don't save", &close), YES);
        assert_eq!(plainly("no", &close), NO);
        // Only its name chooses such a button. "Cancel it" alone can mean the question as well.
        let cancel = choices(&[("Cancel booking", Weight::Main), ("Back", Weight::No)]);
        assert_eq!(plainly("cancel the booking", &cancel), YES);
        assert_eq!(plainly("cancel it", &cancel), NO);
        // Another thing that they want to cancel.
        let send = choices(&[("Send", Weight::Main), ("Cancel", Weight::No)]);
        assert_eq!(plainly("cancel", &send), NO);
        assert_eq!(plainly("cancel the meeting with Sam", &send), Said::Other);
        // A name that says nothing is not named by a word that says nothing.
        let go = choices(&[("Go ahead", Weight::Main), ("Back", Weight::No)]);
        assert_eq!(plainly("please", &go), Said::Other);
        assert_eq!(plainly("go ahead", &go), YES);
    }

    #[test]
    fn a_choice_is_taken_by_its_name_or_its_place() {
        let which = choices(&[
            ("Photo Studio", Weight::Quiet),
            ("Sound Studio", Weight::Quiet),
            ("Studio", Weight::Quiet),
            ("Cancel", Weight::No),
        ]);
        for (words, place) in [
            ("Photo Studio.", 0),
            ("the photo one", 0),
            ("open sound studio please", 1),
            ("Studio", 2),
            ("the first one", 0),
            ("one", 0),
            ("number two", 1),
            ("2", 1),
            ("The second.", 1),
            ("the last one", 2),
            ("cancel", 3),
            ("no", 3),
        ] {
            assert_eq!(
                answer(words, &which, ByVoice::Plainly, 47),
                Said::Choice(place),
                "{words}"
            );
        }
        for words in [
            "the fourth one",
            "open the calculator",
            "yes",
            "studio two",
            "photo and sound",
        ] {
            assert_eq!(
                answer(words, &which, ByVoice::Plainly, 47),
                Said::Other,
                "{words}"
            );
        }
        let worked = choices(&[
            ("Yes, it worked", Weight::Quiet),
            ("No, it did not", Weight::Quiet),
            ("Skip", Weight::No),
        ]);
        assert_eq!(
            answer("Yes.", &worked, ByVoice::Plainly, 47),
            Said::Choice(0)
        );
        assert_eq!(
            answer("It worked", &worked, ByVoice::Plainly, 47),
            Said::Choice(0)
        );
        assert_eq!(answer("no", &worked, ByVoice::Plainly, 47), Said::Choice(1));
        assert_eq!(
            answer("skip", &worked, ByVoice::Plainly, 47),
            Said::Choice(2)
        );
    }

    /// If "three" counted as a place here, the meeting would be at four.
    #[test]
    fn a_number_in_the_answers_counts_more_than_a_place() {
        let said = |words: &str, labels: &[&str]| {
            let labels: Vec<_> = labels.iter().map(|label| (*label, Weight::Quiet)).collect();
            let mut labels = choices(&labels);
            labels.extend(choices(&[("Skip", Weight::No)]));
            match answer(words, &labels, ByVoice::Plainly, 47) {
                Said::Choice(place) => Some(place),
                Said::Other => None,
                other => panic!("{words}: {other:?}"),
            }
        };
        let times = ["2 pm", "3 pm", "4 pm"];
        let joined = ["2pm", "3pm", "4pm"];
        let tickets = ["Two tickets", "Three tickets", "Four tickets"];
        for labels in [&times, &joined, &tickets] {
            for (words, place) in [
                ("Three.", Some(1)),
                ("3", Some(1)),
                ("३", Some(1)),
                ("the third one", Some(2)),
                ("The third.", Some(2)),
                ("the last one", Some(2)),
                ("the first one", Some(0)),
                ("one", None),
                ("five", None),
                ("5", None),
                // It could be the name or the place.
                ("number three", None),
                ("option 3", None),
            ] {
                assert_eq!(said(words, labels), place, "{words} of {labels:?}");
            }
        }
        for words in ["three pm", "3 pm", "at 3pm please", "the three pm one"] {
            let expected = (!words.starts_with("at")).then_some(1);
            assert_eq!(said(words, &times), expected, "{words}");
            assert_eq!(said(words, &joined), expected, "{words}");
        }
        assert_eq!(said("three tickets", &["2 tickets", "3 tickets"]), Some(1));

        let halves = ["3 pm", "3:30 pm", "4 pm"];
        assert_eq!(said("three", &halves), None, "two of them begin with it");
        assert_eq!(said("3", &halves), None);
        assert_eq!(said("three thirty", &halves), Some(1));
        assert_eq!(said("four", &halves), Some(2));

        let rooms = ["Room 12", "Room 14", "Room 21", "Room 20"];
        for (words, place) in [
            ("twelve", Some(0)),
            ("fourteen", Some(1)),
            ("room twenty one", Some(2)),
            ("twenty", Some(3)),
            ("two", None),
            ("twenty two", None),
            ("the second one", Some(1)),
        ] {
            assert_eq!(said(words, &rooms), place, "{words}");
        }
        let one = ["2 rooms", "1 room"];
        assert_eq!(said("one", &one), Some(1));
        assert_eq!(said("the second one", &one), Some(1));

        let floors = ["3rd floor", "4th floor", "5th floor"];
        assert_eq!(said("third", &floors), Some(0));
        assert_eq!(said("the fourth floor", &floors), Some(1));
        assert_eq!(said("the third one", &floors), None, "or the fifth floor");
        // Here a number can only be a place, also beside a "one" that counts nothing.
        let colors = ["The red one", "The blue one", "The green one"];
        assert_eq!(said("number two", &colors), Some(1));
        assert_eq!(said("two", &colors), Some(1));
        assert_eq!(said("option 1", &["Option 2", "Option 1"]), Some(1));
    }

    /// "One second" is no wish for the second answer.
    #[test]
    fn whoever_asks_for_a_moment_chooses_nothing() {
        let which = choices(&[
            ("Photo Studio", Weight::Quiet),
            ("Sound Studio", Weight::Quiet),
            ("Second Hand Shop", Weight::Quiet),
            ("Cancel", Weight::No),
        ]);
        for words in [
            "One second.",
            "a second",
            "Just a second",
            "one second please",
        ] {
            let said = answer(words, &which, ByVoice::Plainly, 47);
            assert_eq!(said, Said::Other, "{words}");
        }
        let long = choices(&[("5 minutes", Weight::Quiet), ("One minute", Weight::Quiet)]);
        let said = answer("one minute", &long, ByVoice::Plainly, 47);
        assert_eq!(said, Said::Choice(1), "that is what it is called");
    }

    /// Few people say only "yes". Who repeats what shall happen must not be asked the same once more.
    #[test]
    fn a_yes_can_repeat_what_shall_happen() {
        let said = |words: &str, yes: &str, no: &str| {
            let choices = choices(&[(yes, Weight::Main), (no, Weight::No)]);
            answer(words, &choices, ByVoice::Clearly, 47)
        };
        let to_send = |words: &str| said(words, "Send", "Don’t send");
        for words in [
            "हाँ जी",
            "हाँ भेज दो",
            "हाँ, भेज दो।",
            "जी हाँ, भेजिए",
            "भेज दो",
            "हाँ कर दो",
            "haan bhej do",
            "haan ji",
            "ஆமா அனுப்பு",
            "ஆமா, அனுப்பிடுங்க",
            "அனுப்பு",
            "ஆமா பண்ணு",
        ] {
            assert_eq!(to_send(words), YES, "{words}");
        }
        for words in ["नहीं, मत भेजो", "मत भेजो", "இல்ல அனுப்பாதே", "அனுப்ப வேண்டாம்"]
        {
            assert_eq!(to_send(words), NO, "{words}");
        }
        for words in [
            "हाँ हटा दो",
            "हाँ, रवि को भेज दो",
            "भेज दो बाद में",
            "पहले दिखाओ फिर भेजो",
            "yes, delete it",
        ] {
            assert_eq!(to_send(words), Said::Other, "{words}");
        }
        for (words, yes, no) in [
            ("yes, order it", "Pay", "Don’t pay"),
            ("yes, buy it", "Pay", "Don’t pay"),
            ("हाँ, ऑर्डर कर दो", "Pay", "Don’t pay"),
            ("yes, remove them", "Delete", "Don’t delete"),
            ("हाँ, हटा दो", "Clear list", "Don’t delete"),
        ] {
            assert_eq!(said(words, yes, no), YES, "{words}");
        }
        // Without a yes, another verb can be a new command.
        assert_eq!(said("order it", "Pay", "Don’t pay"), Said::Other);
    }

    /// A no is no end, and "leave it" is a no. Only whoever says stop ends the task.
    #[test]
    fn leave_it_is_a_no_to_what_was_asked() {
        let to = |words: &str, yes: &str| {
            let choices = choices(&[(yes, Weight::Main), ("Don’t", Weight::No)]);
            answer(words, &choices, ByVoice::Clearly, 47)
        };
        for words in [
            "leave it",
            "Leave it, please.",
            "no, leave it",
            "leave that",
            "keep it",
            "no, keep it",
            "forget it",
            "never mind",
            "no, not now",
            "no, not yet",
            "no thanks",
            "வேண்டாம்",
            "வேணாம்",
            "vendam",
            "இல்ல, வேண்டாம்",
            "வேண்டாம், அனுப்பாதே",
            "వద్దు",
            "vaddu",
            "ಬೇಡ",
            "ಬಿಡು",
            "വേണ്ട",
            "venda",
            "नको",
            "nako",
            "रहने दो",
            "नहीं, रहने दो",
            "rehne do",
            "না, থাক",
            "રહેવા દો",
            "ਰਹਿਣ ਦਿਓ",
            "رہنے دو",
        ] {
            assert_eq!(to(words, "Send"), NO, "{words}");
        }
        for words in [
            "stop",
            "enough",
            "रुको",
            "बस",
            "நிறுத்து",
            "போதும்",
            "ఆపు",
            "leave",
            "keep going",
        ] {
            assert_eq!(to(words, "Send"), Said::Other, "{words}");
        }
        assert_eq!(to("no, keep it", "Delete"), NO);
        assert_eq!(to("keep it", "Keep"), YES);
        assert_eq!(to("leave it", "Leave group"), Said::Unclear);
        assert_eq!(to("yes, leave it", "Leave group"), YES);
        assert_eq!(to("no, leave it", "Leave group"), NO);
    }

    /// Nobody says only "yes" in these languages either.
    #[test]
    fn a_yes_with_its_verb_counts_in_all_the_languages() {
        let to = |words: &str, yes: &str| {
            let choices = choices(&[(yes, Weight::Main), ("Don’t", Weight::No)]);
            answer(words, &choices, ByVoice::Clearly, 47)
        };
        let table = "Send: అవును పంపు|అవును, పంపండి|হ্যাঁ পাঠাও|হ্যাঁ, পাঠিয়ে দাও|हो पाठव|हो, पाठवा|હા મોકલી દો|ಹೌದು ಕಳುಹಿಸು|ಹೌದು, ಕಳಿಸಿ|അതെ അയയ്ക്കൂ
                     Send: അതെ, അയക്കൂ|ਹਾਂ ਭੇਜ ਦਿਓ|ہاں بھیج دو|ହଁ ପଠାଅ|avunu pampu|haudu kalisu|అవును చెయ్యి|ಹೌದು ಮಾಡು|അതെ ചെയ്യൂ|হ্যাঁ করো
                     Send: હા કરો|ਹਾਂ ਕਰੋ|ہاں کرو|అవును send చెయ్యి|হ্যাঁ send করো
                     Pay: हाँ खरीद लो|haan kharid lo|ஆமா வாங்கு|ஆமா, வாங்குங்க|అవును కొను|ಹೌದು ಖರೀದಿಸಿ|അതെ വാങ്ങൂ|হ্যাঁ কিনে নাও|हो विकत घे
                     Pay: હા ખરીદો|ਹਾਂ ਖਰੀਦੋ|ہاں خرید لو|हाँ पैसे दे दो|ಹೌದು ಪಾವತಿಸಿ
                     Delete: అవును తొలగించు|ಹೌದು ಅಳಿಸಿ|അതെ മായ്ക്കൂ|হ্যাঁ মুছে দাও|हो काढून टाक|હા કાઢી નાખો|ਹਾਂ ਮਿਟਾ ਦਿਓ|ہاں مٹا دو
                     Sign out: हाँ साइन आउट कर दो|haan sign out kar do|ஆமா சைன் அவுட் பண்ணு
                     Log out: हाँ साइन आउट कर दो|yes, sign out
                     Cancel booking: हाँ रद्द कर दो|ஆமா ரத்து பண்ணு
                     Allow: ஆமா அனுமதி|हाँ इजाज़त दे दो|అవును అనుమతించు";
        for line in table.lines() {
            let (yes, all) = line.trim().split_once(": ").unwrap();
            for words in all.split('|') {
                assert_eq!(to(words, yes), YES, "{words}");
            }
        }
        let forbids =
            "না পাঠিও না|পাঠিও না|పంపకు|పంపవద్దు|नको, पाठवू नको|അയക്കരുത്|ಬೇಡ, ಕಳುಹಿಸಬೇಡ|ਨਾ ਭੇਜੋ|مت بھیجو";
        for words in forbids.split('|') {
            assert_eq!(to(words, "Send"), NO, "{words}");
        }
        // Another verb than the one of the question, or something else with it.
        let others = "అవును తొలగించు|হ্যাঁ মুছে দাও|हो विकत घे|हाँ खरीद लो|ਹਾਂ ਮਿਟਾ ਦਿਓ|হ্যাঁ কাল পাঠাও|అవును రేపు పంపు|పంపు తర్వాత";
        for words in others.split('|') {
            assert_eq!(to(words, "Send"), Said::Other, "{words}");
        }
    }

    /// The model on this computer says nothing in English.
    #[test]
    fn a_yes_and_a_no_count_in_indian_languages_too() {
        let said = |words: &str| answer(words, &send(), ByVoice::WithNumber, 47);
        for words in [
            "हाँ 47",
            "हां, ४७।",
            "जी हाँ 47",
            "ठीक है 47",
            "47 हाँ",
            "हाँ 4 7",
            "haan 47",
            "ஆமாம் 47",
            "சரி, 47.",
            "అవును 47",
            "ಹೌದು 47",
            "അതെ 47",
            "হ্যাঁ 47",
            "હા 47",
            "हो 47",
            "ਹਾਂ 47",
            "ہاں 47",
        ] {
            assert_eq!(said(words), YES, "{words}");
            let by_hand = answer(words, &send(), ByVoice::Never, 47);
            assert_eq!(by_hand, Said::HandMissing, "{words}");
        }
        for words in ["हाँ", "ठीक है।", "ஆமாம்", "हाँ हाँ"]
        {
            assert_eq!(said(words), Said::NumberMissing, "{words}");
        }
        for words in ["हाँ 48", "ஆமாம் 74", "हाँ 47 48", "47 हाँ 48", "हाँ 7"]
        {
            assert_eq!(said(words), Said::NumberWrong, "{words}");
        }
        for words in [
            "नहीं",
            "नहीं नहीं",
            "नहीं 47",
            "जी नहीं",
            "இல்லை",
            "కాదు",
            "ಬೇಡ",
            "അല്ല",
            "না",
            "ના",
            "ਨਹੀਂ",
            "نہیں",
        ] {
            for yes in [ByVoice::Never, ByVoice::WithNumber, ByVoice::Plainly] {
                assert_eq!(answer(words, &send(), yes, 47), NO, "{words}");
            }
        }
        // A yes to something else, and a word for "yes" that is only a part of another one here.
        for words in [
            "हाँ 47 पर नहीं",
            "हो गया 47",
            "हाँ लेकिन Sam को",
            "जी नहीं हाँ 47",
        ] {
            assert_eq!(said(words), Said::Other, "{words}");
        }
        let plainly = |words: &str| answer(words, &did_it(), ByVoice::Plainly, 47);
        assert_eq!(plainly("हाँ"), YES);
        assert_eq!(plainly("नहीं"), NO);
        assert_eq!(plainly("இல்லை"), NO);
    }

    #[test]
    fn the_name_of_a_button_chooses_this_button() {
        let ask = |yes, no| choices(&[(yes, Weight::Danger), (no, Weight::No)]);
        let said =
            |words: &str, choices: &[Choice]| answer(words, choices, ByVoice::WithNumber, 47);
        let unsaved = ask("Don\u{2019}t Save", "Go back");
        for (words, wanted) in [
            ("don't save 47", YES),
            ("Do not save it, 47.", YES),
            ("yes, don't save 47", YES),
            ("yes 47", YES),
            ("47", YES),
            ("don't save", Said::NumberMissing),
            ("don't save 48", Said::NumberWrong),
            ("yes", Said::NumberMissing),
            ("go back", NO),
            ("Go back, please.", NO),
            ("no, go back", NO),
            ("no", NO),
            ("don't", NO),
            ("cancel", NO),
            // The opposite of the yes, which is a wish of its own.
            ("save it", Said::Other),
            ("save it 47", Said::Other),
            ("yes, save it 47", Said::Other),
            ("yes, save it", Said::Other),
            ("save", Said::Other),
        ] {
            assert_eq!(said(words, &unsaved), wanted, "{words}");
            let by_hand = answer(words, &unsaved, ByVoice::Never, 47);
            assert_ne!(by_hand, YES, "{words}");
        }
        assert_eq!(
            answer("save it", &unsaved, ByVoice::Plainly, 47),
            Said::Other
        );

        let booking = ask("Cancel booking", "Don\u{2019}t cancel it");
        for (words, wanted) in [
            ("cancel booking 47", YES),
            ("cancel the booking 47", YES),
            ("cancel it 47", YES),
            ("yes, cancel it 47", YES),
            ("cancel booking", Said::NumberMissing),
            ("cancel it", Said::NumberMissing),
            ("don't cancel it", NO),
            ("don't cancel the booking", NO),
            ("don't cancel it 47", NO),
            ("no, don't cancel", NO),
            ("no", NO),
        ] {
            assert_eq!(said(words, &booking), wanted, "{words}");
        }
        let going = ask("Not going", "Don\u{2019}t do it");
        for (words, wanted) in [
            ("not going 47", YES),
            ("not going", Said::NumberMissing),
            ("going 47", Said::Other),
            ("no", NO),
        ] {
            assert_eq!(said(words, &going), wanted, "{words}");
        }
        // A no in front of a name without one stays a no.
        for words in [
            "no, send 47",
            "don't send 47",
            "no, don't send it 47",
            "never send it 47",
        ] {
            assert_eq!(said(words, &send()), NO, "{words}");
        }
    }

    #[test]
    fn the_number_counts_in_all_the_ways_it_is_said() {
        let buy = choices(&[
            ("Buy 2 tickets", Weight::Danger),
            ("Don\u{2019}t buy", Weight::No),
        ]);
        let said = |words: &str| answer(words, &buy, ByVoice::WithNumber, 47);
        for words in [
            "yes 47th",
            "yes, the 47th",
            "yes with 47",
            "yes with the number 47",
            "Buy 2 tickets 47",
            "buy two tickets, forty seven",
            "Buy 2 tickets, yes 47",
            "2 tickets, yes 47",
        ] {
            assert_eq!(said(words), YES, "{words}");
        }
        for words in [
            "Buy 2 tickets 48",
            "Buy 2 tickets, yes 48",
            "yes 2",
            "yes 2 47",
            "yes 47 2",
            "2 47",
            "yes 47, yes 48",
            "yes 48th",
            "47 tickets, yes 2",
        ] {
            assert_eq!(said(words), Said::NumberWrong, "{words}");
        }
        assert_eq!(said("Buy 2 tickets"), Said::NumberMissing);
        assert_eq!(said("don't buy 2 tickets"), NO);
        assert_eq!(said("Buy 3 tickets to Pune, yes 47"), Said::Other);
    }

    fn did_it() -> Vec<Choice> {
        choices(&[
            ("Yes, it worked", Weight::Quiet),
            ("No, it did not", Weight::Quiet),
            ("Skip", Weight::No),
        ])
    }

    /// If a yes counts as a no here, the AI does it again, and somebody gets a message twice.
    #[test]
    fn every_plain_yes_is_a_yes_and_every_plain_no_a_no() {
        let said = |words: &str, choices: &[Choice]| answer(words, choices, ByVoice::Plainly, 47);
        for words in [
            "Yes, it did.",
            "Yes it did",
            "It did.",
            "Yeah, it did",
            "Yep",
            "Yeah.",
            "Yup, it did",
            "Sure",
            "Sure, it did.",
            "OK",
            "Correct.",
            "Yes, that worked.",
            "that worked",
            "Yes, it has",
            "yes yes",
            "Yes, please",
            "It worked, thanks",
            "Yes, it was sent",
            "yes, it is done",
        ] {
            assert_eq!(said(words, &did_it()), YES, "{words}");
        }
        for words in [
            "No.",
            "Nope",
            "No, it did not.",
            "No, it didn't.",
            "It didn't.",
            "it did not",
            "It did not work.",
            "it hasn't worked",
            "It has not worked",
            "didn't work",
            "no no",
            "No, that didn't work",
            "No, it was not sent",
        ] {
            assert_eq!(said(words, &did_it()), NO, "{words}");
        }
        for words in ["skip", "cancel", "never mind"] {
            assert_eq!(said(words, &did_it()), Said::Choice(2), "{words}");
        }
        // Nobody can tell, so the words themselves go on.
        for words in [
            "Yes, no, wait",
            "No, it did",
            "Yes, it did not",
            "yes, but not to Sam",
            "not sure",
            "I'm not sure",
            "I don't know",
            "did it?",
            "maybe",
            "it",
            "Yes, but it went to Kim",
        ] {
            assert_eq!(said(words, &did_it()), Said::Other, "{words}");
        }

        let all = choices(&[
            ("Yes, all of it", Weight::Quiet),
            ("No, only a part", Weight::Quiet),
            ("Skip", Weight::No),
        ]);
        for (words, wanted) in [
            ("yes", YES),
            ("Yes, it is", YES),
            ("all of it", YES),
            ("yes, it's all there", YES),
            ("no", NO),
            ("only a part", NO),
            ("only a part of it", NO),
            ("No, only a part of it", NO),
            ("not all of it", NO),
            ("no, not all", NO),
            ("yes, only a part", Said::Other),
            ("none of it", Said::Other),
        ] {
            assert_eq!(said(words, &all), wanted, "{words}");
        }
    }

    #[test]
    fn a_choice_with_a_no_in_it_needs_a_no() {
        let said = |words: &str, labels: &[&str]| {
            let labels: Vec<_> = labels.iter().map(|label| (*label, Weight::Quiet)).collect();
            let mut labels = choices(&labels);
            labels.extend(choices(&[("Skip", Weight::No)]));
            answer(words, &labels, ByVoice::Plainly, 47)
        };
        let send = ["Send now", "Don\u{2019}t send it"];
        assert_eq!(said("send it", &send), Said::Other);
        assert_eq!(said("don't send it", &send), NO);
        let tea = ["Yes, with sugar", "No, thanks"];
        for (words, wanted) in [
            ("yes, thanks", YES),
            ("no, thanks", NO),
            ("yes", YES),
            ("no", NO),
            ("with sugar", YES),
            ("no sugar", Said::Other),
        ] {
            assert_eq!(said(words, &tea), wanted, "{words}");
        }
        let sugar = ["Two sugars", "No sugar"];
        assert_eq!(said("sugar", &sugar), Said::Other);
        assert_eq!(said("no sugar", &sugar), NO);
        assert_eq!(said("no", &sugar), NO);
        let days = ["Yes", "No", "Only on Friday"];
        for (words, place) in [
            ("yeah", 0),
            ("nope", 1),
            ("only on Friday", 2),
            ("yes, on Friday", 2),
        ] {
            assert_eq!(said(words, &days), Said::Choice(place), "{words}");
        }
    }

    fn go_on() -> Vec<Choice> {
        choices(&[("Go on", Weight::Main), ("Don’t go on", Weight::No)])
    }

    /// "Let “A coding agent” go on?" People repeat the question, or say it in their own words.
    #[test]
    fn whoever_lets_an_agent_go_on_can_say_it_in_many_ways() {
        for words in [
            "Yes.",
            "Go on.",
            "yes, go on",
            "Yes, let it go on.",
            "Let it go on",
            "let the agent continue",
            "Continue.",
            "carry on",
            "okay, keep going",
            "go ahead",
            "हाँ",
            "जारी रखो",
            "haan, jaari rakho",
            "हाँ, जारी रखो",
            "தொடரு",
        ] {
            assert_eq!(
                answer_about_going_on(words, &go_on(), ByVoice::Plainly, 47),
                YES,
                "{words}"
            );
        }
        for words in [
            "No.",
            "Don't go on.",
            "no, don't let it go on",
            "Don't let it.",
            "don't continue",
            "never let it go on",
            "नहीं",
        ] {
            assert_eq!(
                answer_about_going_on(words, &go_on(), ByVoice::Plainly, 47),
                NO,
                "{words}"
            );
        }
    }

    /// Whoever wants something else gets that, and the agent stays where it is.
    #[test]
    fn what_only_sounds_like_going_on_lets_no_agent_go_on() {
        for words in [
            "stop",
            "let it",
            "let the music go on",
            "continue the song",
            "go on with the shopping list",
            "open the calendar",
            "is it still going on",
        ] {
            let said = answer_about_going_on(words, &go_on(), ByVoice::Plainly, 47);
            assert_eq!(said, Said::Other, "{words}");
        }
        // To any other question, it is no answer.
        for words in ["let it carry on", "जारी रखो"] {
            let said = answer_about_going_on(words, &send(), ByVoice::Plainly, 47);
            assert_eq!(said, Said::Other, "{words}");
        }
    }

    #[test]
    fn beside_a_film_an_agent_goes_on_only_with_the_number() {
        for (words, said) in [
            ("yes 47", YES),
            ("go on 47", YES),
            ("let it go on, 47", YES),
            ("continue 47", YES),
            ("जारी रखो 47", YES),
            ("yes 46", Said::NumberWrong),
            ("let it continue 46", Said::NumberWrong),
            ("yes", Said::NumberMissing),
            ("continue", Said::NumberMissing),
            ("no", NO),
        ] {
            let heard = answer_about_going_on(words, &go_on(), ByVoice::WithNumber, 47);
            assert_eq!(heard, said, "{words}");
        }
    }

    /// "Go on? It cannot be undone." The one who says "continue" there may mean the music.
    #[test]
    fn to_a_question_of_the_rules_other_words_for_going_on_are_no_yes() {
        for words in [
            "continue 47",
            "let it go on, 47",
            "carry on 47",
            "जारी रखो 47",
        ] {
            let heard = answer(words, &go_on(), ByVoice::WithNumber, 47);
            assert_eq!(heard, Said::Other, "{words}");
        }
        // That stands on the button.
        let heard = answer("go on 47", &go_on(), ByVoice::WithNumber, 47);
        assert_eq!(heard, YES);
    }
}
