//! Whether a request ends with opening something: "open the last mail", "go to the basket". Whoever wanted only that is done once it is
//! open, and no AI has to look at it once more.

use crate::indian;
use crate::safety::words_of;
use crate::spoken::plain_words;

/// Whether what came up behind the button of this name is what the request ends with. "Continue" on the way to a page is not.
pub(super) fn is_the_end_of(request: &str, pressed: &str) -> bool {
    let order = last_order(request);
    let name = words_of(pressed);
    let is_named = !name.is_empty() && holds(&order, &name);
    let presses = || order.iter().any(|word| PRESSES.contains(&word.as_str()));
    if is_named && (presses() || order.len() == name.len()) {
        return true;
    }
    let leads_on = is_on_the_way(pressed);
    let goes_on = || GOES_ON.iter().any(|it| order.ends_with(&words_of(it)));
    is_new_one(&order, &name)
        || if leads_on {
            goes_on() || is_named && opens(&order)
        } else {
            opens(&order)
        }
}

/// Whether the request ends with opening what has this title. "Open the report" does not name a dialog that is called "Open".
pub(super) fn names(request: &str, title: &str) -> bool {
    let order = last_order(request);
    let same = |one: &str, two: &str| {
        let settings = |it: &str| ["settings", "preferences", "options"].contains(&it);
        one == two || settings(one) && settings(two)
    };
    let title = words_of(title);
    let mut title = title.iter().filter(|it| it.chars().count() > 2);
    opens(&order) && title.any(|it| !is_verb(it) && order.iter().any(|word| same(word, it)))
}

/// Whether the button of this name leads to the next part of something that is not finished with it.
pub(super) fn is_on_the_way(name: &str) -> bool {
    const LEADS_ON: &str = "next, continue, proceed, go on, forward, skip, submit, confirm, ok, okay, agree, accept, allow, buy, book, \
        order, checkout, check out, pay, reserve, register, sign in, sign up, log in, login, start, begin, apply, yes";
    let name = words_of(name).join(" ");
    LEADS_ON
        .split(", ")
        .any(|it| name == it || name.starts_with(&format!("{it} ")))
}

const OPENS: [&str; 15] = [
    "open", "show", "go", "switch", "view", "display", "visit", "see", "watch", "play", "return",
    "search", "launch", "browse", "navigate",
];
/// Whoever says so wants the next part, and no more of it.
const GOES_ON: [&str; 6] = [
    "go on",
    "continue",
    "next",
    "turn the page",
    "next page",
    "next step",
];
const PRESSES: [&str; 8] = [
    "press", "click", "tap", "hit", "push", "choose", "select", "pick",
];

const ASKS: [&str; 8] = ["is", "are", "was", "were", "does", "did", "when", "why"];

fn is_verb(word: &str) -> bool {
    OPENS.contains(&word) || PRESSES.contains(&word)
}

/// "Make a new note" for the button "New note". Whoever writes something into it orders more than that.
fn is_new_one(order: &[String], name: &[String]) -> bool {
    const AROUND: [&str; 11] = [
        "can", "you", "make", "create", "start", "begin", "give", "me", "a", "the", "please",
    ];
    let wanted = order.iter().filter(|word| !AROUND.contains(&word.as_str()));
    name.first().is_some_and(|word| word == "new") && wanted.eq(name)
}

/// "Is the shop open" opens nothing, and "go on" does not say where to.
fn opens(order: &[String]) -> bool {
    const MORE: [&str; 3] = ["take me to", "bring up", "pull up"];
    let is_question = order.first().is_some_and(|it| ASKS.contains(&it.as_str()));
    let goes = order.windows(2).any(|two| {
        OPENS.contains(&two[0].as_str())
            && !(two[0] == "go" && ["on", "ahead"].contains(&two[1].as_str()))
    });
    let says = |more: &&str| holds(order, &words_of(more));
    !is_question && (goes || MORE.iter().any(says))
}

fn holds(order: &[String], part: &[String]) -> bool {
    order.windows(part.len().max(1)).any(|words| words == part)
}

/// What they want last, without "please" and "for me". In an Indian language that nobody translated, the verb stands at the end.
fn last_order(request: &str) -> Vec<String> {
    const POLITE: [&str; 12] = [
        "please", "thanks", "thank", "you", "now", "for", "me", "ok", "okay", "quickly", "then",
        "so",
    ];
    // That one would turn "is the shop open" into an order.
    let asks = plain_words(request)
        .first()
        .is_some_and(|it| ASKS.contains(&it.as_str()));
    let english = indian::in_english(request).filter(|_| !asks);
    let request = english.as_deref().unwrap_or(request);
    // A point in the middle of a word belongs to an address.
    let request = request.replace(". ", "\n");
    let sentences = request.split([',', ';', '!', '?', '\n']);
    let orders = sentences.flat_map(|sentence| {
        let words = plain_words(sentence);
        let parts = words.split(|word| ["and", "then"].contains(&word.as_str()));
        parts.map(<[String]>::to_vec).collect::<Vec<_>>()
    });
    let is_polite = |word: &String| POLITE.contains(&word.as_str());
    let mut orders = orders.filter(|order| !order.iter().all(is_polite));
    let last = orders.next_back().unwrap_or_default();
    let begin = last.iter().take_while(|word| is_polite(word)).count();
    let end = last.iter().rposition(|word| !is_polite(word));
    last[begin..end.map_or(begin, |end| end + 1)].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_that_ends_with_opening_something_is_known() {
        for (request, pressed) in [
            ("open the settings", "Settings"),
            ("open the last mail", "Kim: lunch on Friday"),
            ("Open the mail from Kim, please.", "Lunch on Friday"),
            ("go to the shop and show me the basket", "Basket"),
            ("search for a kettle", "Search"),
            ("go to example.org", "Example"),
            ("press continue", "Continue"),
            ("light, next", "Next"),
            ("go to the next page", "Next page"),
            ("can you turn the page", "Next"),
            ("fill in my name and go on", "Next"),
            ("the code is 4829, continue please", "Continue"),
            ("make a new note", "New note"),
            ("settings kholo", "Settings"),
            ("सेटिंग्स खोलो", "Settings"),
            ("take me to the checkout", "Checkout"),
        ] {
            assert!(is_the_end_of(request, pressed), "{request}: {pressed}");
        }
        for (request, pressed) in [
            ("book a table for four", "Continue"),
            ("open the shop and buy a kettle", "Kettle"),
            // On the way to it, and who knows what stands there.
            ("open the story about tea", "Continue"),
            ("is the shop open", "Opening hours"),
            ("go on with the booking until it is paid", "Continue"),
            ("make a new note about the kettle", "New note"),
            ("write to Kim that I am late", "New message"),
            ("", "Settings"),
        ] {
            assert!(!is_the_end_of(request, pressed), "{request}: {pressed}");
        }
    }

    #[test]
    fn a_dialog_is_ordered_by_its_name_and_not_by_the_verb() {
        assert!(names("open the print options", "Print"));
        assert!(names("show me the preferences", "Settings"));
        assert!(!names("open the report", "Open"));
        assert!(!names("print the report", "Print"));
        assert!(!names("open the report", "Name is taken"));
        assert!(!names("open the report", ""));
    }
}
