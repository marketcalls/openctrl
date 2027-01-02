//! Names as people say them, and as they stand in the picture.

/// Whether the words of a name are meant.
pub type Fits<'a> = &'a dyn Fn(&[String]) -> bool;

/// What a person says before a name although it is not in the picture.
const BEFORE: [&str; 10] = [
    "a", "an", "the", "this", "that", "my", "your", "our", "called", "named",
];
/// What it is, which the picture does not say either.
const WHAT: [&str; 17] = [
    "of",
    "button",
    "field",
    "link",
    "word",
    "words",
    "text",
    "label",
    "icon",
    "tab",
    "menu",
    "box",
    "style",
    "बटन",
    "பட்டன்",
    "பட்டனை",
    "फील्ड",
];

/// Without signs and capital letters. What an apostrophe joins stays one word.
pub fn plain(text: &str) -> Vec<String> {
    let text = text.replace(['\'', '\u{2019}'], "").to_lowercase();
    text.split(|letter| !is_in_word(letter))
        .filter(|word| !word.is_empty())
        .map(Into::into)
        .collect()
}

/// In Indian scripts a word also has signs that are no letters by themselves.
fn is_in_word(letter: char) -> bool {
    letter.is_alphanumeric()
        || matches!(letter, '\u{300}'..='\u{36f}' | '\u{200c}' | '\u{200d}')
        || matches!(letter, '\u{900}'..='\u{dff}') && !matches!(letter, '\u{964}' | '\u{965}')
}

/// Without "the" and "button", as long as something is left.
pub fn without_small(words: &[String]) -> Vec<String> {
    let without = |small: &[&str]| -> Vec<String> {
        let rest = words.iter().filter(|word| !small.contains(&word.as_str()));
        rest.cloned().collect()
    };
    let choices = [without(&[&BEFORE[..], &WHAT].concat()), without(&BEFORE)];
    let rest = choices.into_iter().find(|rest| !rest.is_empty());
    rest.unwrap_or_else(|| words.to_vec())
}

/// Whether only a few letters were heard wrong, or a word was heard as two.
pub fn nearly(said: &[String], written: &[String]) -> bool {
    let is_near = |one: &str, other: &str| {
        let (one_long, other_long) = (one.chars().count(), other.chars().count());
        let most = may_be_wrong(one_long.max(other_long));
        one_long.abs_diff(other_long) <= most && apart(one, other) <= most
    };
    let each = said.len() == written.len()
        && said
            .iter()
            .zip(written)
            .all(|(one, other)| is_near(one, other));
    each || is_near(&said.concat(), &written.concat())
}

/// A short word with another letter is another word.
fn may_be_wrong(letters: usize) -> usize {
    match letters {
        0..=4 => 0,
        5..=8 => 1,
        _ => 2,
    }
}

/// How many letters have to be changed, added or left out to make one of the other.
fn apart(one: &str, other: &str) -> usize {
    let other: Vec<char> = other.chars().collect();
    let mut row: Vec<usize> = (0..=other.len()).collect();
    for (at, from) in one.chars().enumerate() {
        let mut next = vec![at + 1];
        for (place, to) in other.iter().enumerate() {
            let changed = row[place] + usize::from(from != *to);
            next.push(changed.min(row[place + 1] + 1).min(next[place] + 1));
        }
        row = next;
    }
    row[other.len()]
}

/// As it may stand in a list or a message.
pub fn short(text: &str) -> String {
    const LONGEST: usize = 40;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= LONGEST {
        return text;
    }
    let begin: String = text.chars().take(LONGEST - 1).collect();
    format!("{}…", begin.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_and_capitals_make_no_difference() {
        assert_eq!(plain("  Don’t SAVE…"), ["dont", "save"]);
        assert_eq!(plain("E-mail: (new)"), ["e", "mail", "new"]);
        assert!(plain(" … ?! ").is_empty());
    }

    #[test]
    fn a_word_in_an_indian_script_stays_whole() {
        assert_eq!(plain("रद्द करें।"), ["रद्द", "करें"]);
        assert_eq!(plain("சேமி"), ["சேமி"]);
    }

    #[test]
    fn only_longer_words_may_be_heard_wrong() {
        let near = |said: &str, written: &str| nearly(&plain(said), &plain(written));
        assert!(near("cansel", "Cancel"));
        assert!(near("log in", "Login"));
        assert!(near("check out", "Checkout"));
        assert!(near("discriptian", "Description"));
        assert!(!near("safe", "Save"));
        assert!(!near("from", "form"));
        assert!(!near("invoice", "delivery"));
    }

    #[test]
    fn small_words_go_only_if_something_is_left() {
        let rest = |said: &str| without_small(&plain(said)).join(" ");
        assert_eq!(rest("the Save button"), "save");
        assert_eq!(rest("the text"), "text");
        assert_eq!(rest("the"), "the");
    }

    #[test]
    fn a_long_name_is_cut_between_letters() {
        assert_eq!(short(" Save \n as "), "Save as");
        let long = short(&"ä".repeat(90));
        assert_eq!(long.chars().count(), 40);
        assert!(long.ends_with('…'));
    }
}
