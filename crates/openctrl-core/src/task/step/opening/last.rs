//! What somebody wants last, out of everything that they said: "go to the shop and show me the basket, please" is "show me the basket".

use crate::indian;
use crate::spoken::plain_words;
use crate::task::questions::is_in;

/// The words of it, without "please" and "for me". In an Indian language that nobody translated, the verb stands at the end.
pub(super) fn last_order(request: &str) -> Vec<String> {
    let english = in_english(request);
    let request = english.as_deref().unwrap_or(request);
    // A point in the middle of a word belongs to an address.
    let request = request.replace(". ", "\n");
    let sentences = request.split([',', ';', '!', '?', '\n']);
    let orders = sentences.flat_map(parts);
    let mut orders =
        orders.filter(|order| !order.iter().all(|word| is_polite(word)) && !only_describes(order));
    let last = orders.next_back().unwrap_or_default();
    let begin = last.iter().take_while(|word| is_polite(word)).count();
    let end = last.iter().rposition(|word| !is_polite(word));
    last[begin..end.map_or(begin, |end| end + 1)].to_vec()
}

fn is_polite(word: &str) -> bool {
    const POLITE: &str = "please thanks thank you now for me ok okay quickly then so";
    is_in(POLITE, word)
}

fn in_english(request: &str) -> Option<String> {
    // That one would turn "is the shop open" into an order.
    const ASKS: &str = "is are was were does did when why";
    let asks = plain_words(request)
        .first()
        .is_some_and(|it| is_in(ASKS, it));
    let shown = || indian::shows(request).then(|| format!("show {request}"));
    let english = indian::in_english(request).or_else(shown);
    english.filter(|_| !asks)
}

/// "Open the chat with Tom and say hello" are two orders, and "open the chat with Tom and Kim" is one.
fn parts(sentence: &str) -> Vec<Vec<String>> {
    let words: Vec<_> = sentence.split_whitespace().collect();
    let mut parts = vec![String::new()];
    for (at, word) in words.iter().enumerate() {
        let next = words.get(at + 1);
        let joins = *word == "and" && next.is_some_and(|next| is_a_thing(next));
        match ["and", "then"].contains(&word.to_lowercase().as_str()) && !joins {
            true => parts.push(String::new()),
            false => {
                let last = parts.last_mut();
                last.into_iter().for_each(|it| *it += &format!(" {word}"));
            }
        }
    }
    parts.iter().map(|part| plain_words(part)).collect()
}

/// Whether a name or a thing begins with this word, and no order. In doubt it is an order, because then somebody looks once more.
fn is_a_thing(word: &str) -> bool {
    const BEGINS: &str = "the a an my our your his her their this that these those all";
    const NO_NAMES: &str = "i im id ill ive ok";
    let plain = plain_words(word).join(" ");
    let is_large = word.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit());
    is_in(BEGINS, &plain) || is_large && !is_in(NO_NAMES, &plain)
}

/// "It is the second one" only says more about what was ordered before. "It has to be paid today" is something to do.
fn only_describes(order: &[String]) -> bool {
    let [it, is, ..] = order else {
        return order.first().is_some_and(|it| is_in("its thats", it));
    };
    is_in("its thats", it) || is_in("it that this he she they", it) && is_in("is was are were", is)
}
