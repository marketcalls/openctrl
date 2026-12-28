//! What a "not" or a "without" in a request is about. In "look on Example for shoes without laces" it is not about the place.

use super::names::read;

/// They turn the meaning around, wherever they stand.
pub(super) const REFUSALS: [&str; 11] = [
    "not", "dont", "never", "without", "except", "unless", "instead", "cancel", "avoid", "wont",
    "cant",
];
const FORBIDS: [&str; 5] = ["dont", "never", "avoid", "wont", "cant"];
/// "Not" forbids after one of these, and is about a thing in "not for children".
const BEFORE_NOT: &str = "do does did should must may can could will would please rather or try";
/// "Shoes that don't have laces" only says which shoes.
const DESCRIBES: [&str; 3] = ["that", "which", "who"];
const POINTS_BACK: &str = "it there that them this those these here";

/// A new part of the request begins with one of them.
const VERBS: &str = "\
    open go visit launch look find search check read write type put add enter insert paste copy save send tell show play make \
    create draw close start use buy order book get take set turn click press scroll download fill note remind call move rename \
    print change edit translate summarize sum compare touch choose select pick switch give ask see";
const BEFORE_A_VERB: &str = "and please then also just now afterwards you can";

/// The parts of a request that say what to do, and those that say what not to do.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Parts {
    wanted: Vec<String>,
    refused: Vec<String>,
}

impl Parts {
    pub(super) fn of(request: &str) -> Parts {
        let words: Vec<_> = request.split_whitespace().collect();
        let mut parts = Parts::default();
        let mut before = None;
        for (word, is_refused) in words.iter().zip(refused(&words)) {
            let list = match is_refused {
                true => &mut parts.refused,
                false => &mut parts.wanted,
            };
            match list.last_mut().filter(|_| before == Some(is_refused)) {
                Some(part) => {
                    part.push(' ');
                    part.push_str(word);
                }
                None => list.push((*word).into()),
            }
            before = Some(is_refused);
        }
        parts
    }

    /// Whether it is in a part that says what to do, and in none that says the opposite.
    pub(super) fn want(&self, is_in: impl Fn(&str) -> bool) -> bool {
        self.wanted.iter().any(|part| is_in(part)) && !self.refused.iter().any(|part| is_in(part))
    }

    pub(super) fn refuse_nothing(&self) -> bool {
        self.refused.is_empty()
    }
}

/// For each word whether it belongs to a refusal.
fn refused(raw: &[&str]) -> Vec<bool> {
    let words: Vec<_> = raw.iter().map(|word| read(word).words.concat()).collect();
    let mut refused = vec![false; words.len()];
    let mut at = 0;
    while at < words.len() {
        if !REFUSALS.contains(&words[at].as_str()) {
            at += 1;
            continue;
        }
        let forbids = forbids(&words, at);
        let mut next = at + 1..words.len();
        let end = next.find(|&next| begins_anew(raw, &words, next, forbids));
        let end = end.unwrap_or(words.len());
        // "Look at my notes, but don't change anything" is about the notes too.
        let is_about_all = forbids || is_about_before(&words, at, end);
        refused[if is_about_all { 0 } else { at }..end].fill(true);
        at = end;
    }
    refused
}

/// Whether it says not to do something, and not only which thing is meant.
fn forbids(words: &[String], at: usize) -> bool {
    let word = |at: Option<usize>| at.and_then(|at| words.get(at)).map_or("", String::as_str);
    let (before, after) = (word(at.checked_sub(1)), word(Some(at + 1)));
    let describes = |back: usize| DESCRIBES.contains(&word(at.checked_sub(back)));
    match words[at].as_str() {
        "not" if is_in(BEFORE_NOT, before) => !describes(2),
        "not" => after.is_empty() || after == "to" || is_in(VERBS, after),
        "without" => after.ends_with("ing"),
        word => FORBIDS.contains(&word) && !describes(1),
    }
}

/// Whether a refusal that began before this word ends here. "Do not open it and write" can forbid both, so there it goes on.
fn begins_anew(raw: &[&str], words: &[String], at: usize, forbids: bool) -> bool {
    const STOPS: [char; 4] = ['.', '!', '?', ';'];
    let verb = |at: usize| {
        let word = words[at..].iter().find(|word| !is_in(BEFORE_A_VERB, word));
        word.is_some_and(|word| is_in(VERBS, word))
    };
    // Not after "Dr."
    let is_stop = |at: usize| raw[at].ends_with(STOPS) && words[at].chars().count() > 3;
    let lists_more = || {
        let end = (at..words.len())
            .find(|&at| is_stop(at))
            .unwrap_or(words.len() - 1);
        words[at..=end]
            .iter()
            .any(|word| word == "or" || word == "nor")
    };
    let pauses = raw[at - 1].ends_with([',', ':']) || raw[at - 1].ends_with(STOPS);
    match words[at].as_str() {
        _ if is_stop(at - 1) => true,
        "but" | "however" => true,
        "then" => !forbids || words[at - 1] != "and",
        "and" => !forbids && verb(at),
        _ => pauses && verb(at) && !(forbids && lists_more()),
    }
}

fn is_about_before(words: &[String], at: usize, end: usize) -> bool {
    let about = &words[at + 1..end];
    words[at] == "unless"
        || (words[at] == "cancel" && about.len() < 2)
        || about.iter().any(|word| is_in(POINTS_BACK, word))
}

fn is_in(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|it| it == word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_reaches_as_far_as_what_it_is_about() {
        for (request, refused) in [
            ("open Notes", &[][..]),
            (
                "look on Example for shoes without laces",
                &["without laces"],
            ),
            (
                "find it without eggs and put it into Notes",
                &["without eggs"],
            ),
            (
                "don't open Mail, Chat and Notes, then go to Example",
                &["don't open Mail, Chat and Notes,"],
            ),
            ("don't open Mail but go to Example", &["don't open Mail"]),
            ("not Dr. Miller. Ask Sam", &["not Dr. Miller."]),
            (
                "shoes that don't have laces and open Example",
                &["don't have laces"],
            ),
            (
                "don't open Mail, go to Example or Notes. Ask Sam",
                &["don't open Mail, go to Example or Notes."],
            ),
            // About all that was said before.
            (
                "open Notes, but don't touch it. Look at Mail",
                &["open Notes, but don't touch it."],
            ),
            ("open Notes? No, don't", &["open Notes? No, don't"]),
            (
                "don't open Mail and write to Sam",
                &["don't open Mail and write to Sam"],
            ),
            (
                "look at Notes without changing a word",
                &["look at Notes without changing a word"],
            ),
            (
                "open Notes unless Sam calls",
                &["open Notes unless Sam calls"],
            ),
            ("", &[]),
            ("not", &["not"]),
        ] {
            assert_eq!(Parts::of(request).refused, refused, "{request}");
        }
    }
}
