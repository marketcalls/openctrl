//! A number that openctrl hides from the AI, such as a code from a message, and the page that the person had in front when they
//! said it. Hardly anybody knows the address of the page that asks for it.

use super::Told;
use super::said::{doubtful, sites_in};

/// Whoever says one of them with the number right behind it wants it written.
const WRITES: &str = "enter type put fill write insert";
/// The same, but only for what counts once. "Use my card" is about paying.
const USES: &str = "use";
/// What counts once. Nothing else has to be said with it.
const CODES: &str = "code otp pin passcode";
/// What may stand between the order and the number. Every other word can name another place, or somebody.
const BETWEEN: &str = "the a my this that is are it its one time once code otp pin passcode password verification security \
                       confirmation login number no id passport aadhaar aadhar pan card account phone mobile driving licence license \
                       voter customer booking reference pnr cvv cvc in from message sms text mail email here now just new i \
                       got received and please has come ye yeh mera है ये यह मेरा hai";
/// What may stand behind the number.
const BEHIND: &str = "here there now please it in into this that the field box page form and then press click hit tap submit \
                      continue confirm verify go on next enter type put fill write sign log login for me hai daalo dalo do \
                      karo bharo yahan है डालो दो करो भरो यहाँ podu pannu inge போடு பண்ணு இங்கே";
/// Then the number may belong to what is only being opened.
const GOES: &str = "open visit switch launch start";

impl Told {
    /// Whether the person gave this value with this place in front: "enter the code 482913", only "the code is 482913", or as the
    /// answer to a question that came up there. Only their own words count, and no other site may stand in them.
    pub(super) fn gave_it_here(&self, place: &str, value: &str) -> bool {
        let value = letters(value);
        let words = self.words.as_deref().unwrap_or_default();
        if value.is_empty() || place.is_empty() || words.is_empty() || self.refuses() {
            return false;
        }
        // What was added later is part of the request too, but something else may have been in front then.
        let is_later = |line: &&str| {
            let mut later = self.gave.iter().map(|gave| gave.words.trim());
            later.any(|later| later.contains(*line) || !later.is_empty() && line.contains(later))
        };
        let began_here =
            self.began_in.as_deref() == Some(place) && sites_in(words).next().is_none();
        let mut request = words.lines().filter(|line| began_here && !is_later(line));
        let mut later = self.gave.iter().filter(|gave| gave.place == place);
        let is_ordered = |line: &str| {
            let mut texts = [Some(line), self.english.as_deref()].into_iter().flatten();
            is_given(line, &value, false) && !texts.any(|text| puts_off(text, &value))
        };
        request.any(is_ordered)
            || later.any(|gave| {
                let gives = |line: &str| match gave.is_answer {
                    true => is_given(line, &value, true),
                    false => is_ordered(line),
                };
                sites_in(&gave.words).next().is_none() && gave.words.lines().any(gives)
            })
    }
}

fn letters(text: &str) -> String {
    let letters = text.chars().filter(|it| it.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

/// "Tomorrow enter the code", "when I say so, enter the code". What stands in another part of the sentence is about something else:
/// "I need a visit for tomorrow, enter the code".
fn puts_off(text: &str, value: &str) -> bool {
    let holds_it = |words: &str| letters(words).contains(value);
    let sentences = text.split(['.', '!', '?', ';', '\n', '।']);
    let Some(sentence) = sentences.into_iter().find(|it| holds_it(it)) else {
        return doubtful(text);
    };
    let mut parts = vec![String::new()];
    for words in sentence.split_inclusive(',') {
        for word in words.split_whitespace() {
            let is_new = matches!(word.to_lowercase().as_str(), "and" | "then");
            match parts.last_mut() {
                Some(part) if !is_new => *part += &format!("{word} "),
                _ => parts.push(String::new()),
            }
        }
        if words.ends_with(',') {
            parts.push(String::new());
        }
    }
    let Some(own) = parts.iter().position(|it| holds_it(it)) else {
        return doubtful(sentence);
    };
    let is_doubtful = |word: &str| !word.eq_ignore_ascii_case("first") && doubtful(word);
    let begins = |part: &String| part.split_whitespace().next().is_some_and(is_doubtful);
    parts[own].split_whitespace().any(is_doubtful) || parts[..own].iter().any(begins)
}

fn is_given(text: &str, value: &str, is_answer: bool) -> bool {
    let text = text.to_lowercase();
    let is_edge =
        |it: char| it.is_whitespace() || it.is_ascii_punctuation() || "“”„«»।".contains(it);
    let words: Vec<_> = text.split(is_edge).filter(|it| !it.is_empty()).collect();
    // "482 913" is the same number.
    let place = (0..words.len()).find_map(|start| {
        let mut ends = start + 1..=words.len();
        ends.find(|end| words[start..*end].concat() == value)
            .map(|end| (start, end))
    });
    let Some((start, end)) = place else {
        return false;
    };
    if is_answer {
        return true;
    }
    let is_in = |list: &str, word: &str| list.split_whitespace().any(|it| it == word);
    let (before, behind) = (&words[..start], &words[end..]);
    if !behind.iter().all(|word| is_in(BEHIND, word)) {
        return false;
    }
    let is_code = |words: &[&str]| words.iter().any(|word| is_in(CODES, word));
    let named = before.iter().rposition(|word| !is_in(BETWEEN, word));
    match named {
        // Nothing but the number and what it is, or "put it there" behind it.
        None => is_code(before) || behind.iter().any(|word| is_in(WRITES, word)),
        Some(verb) => {
            let orders = is_in(WRITES, before[verb])
                || is_in(USES, before[verb]) && is_code(&before[verb..]);
            // "Book a visit" goes nowhere.
            let is_thing = |at: usize| at > 0 && is_in("a the my this", before[at - 1]);
            let goes = |at: usize| is_in(GOES, before[at]) && !is_thing(at);
            orders && !(0..verb).any(goes)
        }
    }
}
