//! Whether a request ends with opening something: "open the last mail", "go to the basket". Whoever wanted only that is done once it is
//! open, and no AI has to look at it once more.

mod last;

use crate::safety::words_of;
use last::last_order;

/// How sure it is that a request ends with what came up behind a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    Yes,
    /// "Play the next episode" ends with it, but not if the page asks first who is watching.
    IfNothingIsAsked,
    No,
}

/// Whether the request ends with what came up behind the button of this name. "Continue" on the way to a page is not.
pub(super) fn end_of(request: &str, pressed: &str) -> End {
    let order = last_order(request);
    let name = words_of(pressed);
    let is_named = !name.is_empty() && holds(&order, &name);
    let goes_on = || GOES_ON.iter().any(|it| order.ends_with(&words_of(it)));
    let leads_on = is_on_the_way(pressed);
    if is_named && order.len() == 1 || is_new_one(&order, &name) || leads_on && goes_on() {
        return End::Yes;
    }
    match doing(&order) {
        Doing::Presses if is_named => End::Yes,
        Doing::Opens if is_named || !leads_on => End::Yes,
        Doing::MayOpen if is_named || !leads_on => End::IfNothingIsAsked,
        Doing::Chooses if is_named => End::IfNothingIsAsked,
        _ if is_named && order.len() == name.len() => End::IfNothingIsAsked,
        _ if is_begun_by(&order, &name) => End::IfNothingIsAsked,
        _ => End::No,
    }
}

/// Whether the request ends with opening what has this title, and the title says nothing else. "Open the report" names neither a dialog
/// that is called "Open" nor one that is called "The report is damaged".
pub(super) fn names(request: &str, title: &str) -> bool {
    /// What a title adds to the name of the thing.
    const AROUND: &str = "the a an and of for in to on your my this viewer preview window details";
    const SETTINGS: &str = "settings preferences options";
    let order = last_order(request);
    let words = words_of(title);
    let says_something = |it: &&String| !is_in(AROUND, it) && !it.chars().all(char::is_numeric);
    let words: Vec<_> = words.iter().filter(says_something).collect();
    let is_ordered = |word: &&String| {
        let is_it = |it: &String| it == *word || is_in(SETTINGS, it) && is_in(SETTINGS, word);
        order.iter().any(is_it)
    };
    let opens = matches!(doing(&order), Doing::Opens | Doing::MayOpen);
    opens
        && !title.contains(['?', '？', '؟'])
        && words.iter().any(|word| !is_verb(word))
        && words.iter().all(is_ordered)
}

/// Whether the button of this name leads to the next part of something that is not finished with it.
pub(super) fn is_on_the_way(name: &str) -> bool {
    const LEADS_ON: &str = "next, continue, proceed, go on, forward, skip, submit, confirm, ok, okay, agree, accept, allow, buy, \
        purchase, book, order, place order, place the order, place your order, send request, complete, finish, checkout, check out, \
        pay, reserve, register, sign in, sign up, log in, login, start, begin, apply, yes";
    /// Behind "Next" they only mean another one of the same kind.
    const ONE_OF_MANY: &str = "song track video episode photo picture image slide chapter result match month week day tab message";
    let name = words_of(name);
    if let [next, what, ..] = &name[..]
        && next == "next"
        && is_in(ONE_OF_MANY, what)
    {
        return false;
    }
    let name = name.join(" ");
    LEADS_ON
        .split(", ")
        .any(|it| name == it || name.starts_with(&format!("{it} ")))
}

/// Whoever says so wants the next part, and no more of it.
const GOES_ON: [&str; 6] = [
    "go on",
    "continue",
    "next",
    "turn the page",
    "next page",
    "next step",
];

/// What the verb of an order is about. It stands at the beginning: "the show" and "a watch" open nothing.
enum Doing {
    Opens,
    /// These have another meaning as well: "return to the list" and "switch to the yearly plan".
    MayOpen,
    Presses,
    Chooses,
    Other,
}

const OPENS: &str = "open show view display visit browse navigate search";
const MAY_OPEN: &str = "play watch launch";
const PRESSES: &str = "press click tap hit push";

fn is_verb(word: &str) -> bool {
    [OPENS, MAY_OPEN, PRESSES]
        .iter()
        .any(|all| is_in(all, word))
}

fn doing(order: &[String]) -> Doing {
    const BEFORE: &str = "can could would will you i we want wanna need to like id let lets me us just now first again help hey hi so \
        please kindly yes no okay ok";
    /// Somebody who says it to an AI wants to hear it, and somebody who wants to read for themselves says so.
    const THEMSELVES: &str = "i me we us";
    let begin = order.iter().take_while(|word| is_in(BEFORE, word)).count();
    let (before, rest) = order.split_at(begin);
    let Some((verb, rest)) = rest.split_first() else {
        return Doing::Other;
    };
    let next = rest.first().map_or("", String::as_str);
    let last = rest.last().map_or("", String::as_str);
    let begins = |with: &str| rest.starts_with(&words_of(with));
    let is_to_be_seen = match verb.as_str() {
        "go" => is_in(
            "to back into in inside home up down there see open online",
            next,
        ),
        "see" => !is_in("if whether that to", next),
        "look" => next == "at",
        "have" => begins("a look at"),
        "take" => begins("a look at") || begins("me to") || begins("us to") || begins("me back to"),
        "read" => before.iter().any(|word| is_in(THEMSELVES, word)),
        "bring" | "pull" => [next, last].contains(&"up"),
        // "In the shop open the basket", but not "from the open page take the kettle"
        "in" | "on" | "at" | "from" => rest.windows(2).any(|two| {
            is_in("open show view display", &two[0]) && is_in("the my me a an all our", &two[1])
        }),
        verb => is_in(OPENS, verb),
    };
    match verb.as_str() {
        _ if is_to_be_seen => Doing::Opens,
        "switch" | "return" | "back" if is_in("to back", next) => Doing::MayOpen,
        verb if is_in(MAY_OPEN, verb) => Doing::MayOpen,
        verb if is_in(PRESSES, verb) => Doing::Presses,
        "choose" | "select" | "pick" => Doing::Chooses,
        _ => Doing::Other,
    }
}

/// Whether the button only begins what they ordered: "Start" for the stopwatch, and "Accept" for a call.
fn is_begun_by(order: &[String], name: &[String]) -> bool {
    const BEGINS: [(&str, &str); 3] = [
        ("start begin", "start begin set run record"),
        ("accept answer", "answer accept take pick"),
        ("join", "join enter"),
    ];
    let says = |all: &str| order.iter().any(|word| is_in(all, word));
    let first = name.first();
    first.is_some_and(|first| {
        let mut all = BEGINS.iter();
        all.any(|(button, wanted)| is_in(button, first) && says(wanted))
    })
}

/// "Make a new note" for the button "New note". Whoever writes something into it orders more than that.
fn is_new_one(order: &[String], name: &[String]) -> bool {
    const AROUND: &str = "can you make create start begin give me a the please";
    let wanted = order.iter().filter(|word| !is_in(AROUND, word));
    name.first().is_some_and(|word| word == "new") && wanted.eq(name)
}

fn holds(order: &[String], part: &[String]) -> bool {
    order.windows(part.len().max(1)).any(|words| words == part)
}

/// Whether the word is one of these, which have a space between them.
fn is_in(all: &str, word: &str) -> bool {
    all.split_whitespace().any(|it| it == word)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_the_end_of(request: &str, pressed: &str) -> bool {
        end_of(request, pressed) == End::Yes
    }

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
            ("continue", "Continue"),
            ("could you please open the last mail", "Kim: lunch"),
            ("in the shop, open my orders", "Orders"),
            ("in the shop open the basket", "Basket"),
            ("have a look at the basket", "Basket"),
            ("bring the basket up", "Basket"),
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
            ("go for the yearly plan", "Yearly plan"),
            ("read me the last mail", "Kim: lunch"),
            ("see whether Tom has written", "Tom"),
            ("where is my order", "Orders"),
            ("open the chat with Tom and say hello", "Tom"),
            ("open the chat with Tom and I want to say hello", "Tom"),
            ("book a table", "Book a table"),
            ("from the open page take the kettle", "Kettle"),
            ("get the order picked up", "Orders"),
            ("go through the checkout", "Checkout"),
        ] {
            assert!(!is_the_end_of(request, pressed), "{request}: {pressed}");
        }
    }

    /// Each of these can end with the press, or the page can ask for more.
    #[test]
    fn what_can_mean_something_else_depends_on_the_page() {
        for (request, pressed) in [
            ("play the next episode", "Episode 5"),
            ("switch to the yearly plan", "Yearly plan"),
            ("return to the list", "All orders"),
            ("choose the yearly plan", "Yearly plan"),
            ("book a table", "Book a table"),
            ("start the stopwatch", "Start"),
            ("pick up the call", "Accept"),
        ] {
            let end = end_of(request, pressed);
            assert_eq!(end, End::IfNothingIsAsked, "{request}: {pressed}");
        }
    }

    #[test]
    fn another_song_is_no_way_to_something_else() {
        assert!(
            is_on_the_way("Next") && is_on_the_way("Next step") && is_on_the_way("Next: extras")
        );
        assert!(!is_on_the_way("Next song") && !is_on_the_way("Next photo"));
        assert!(is_on_the_way("Place order") && is_on_the_way("Complete booking"));
    }

    #[test]
    fn a_dialog_is_ordered_by_its_name_and_not_by_the_verb() {
        assert!(names("open the print options", "Print"));
        assert!(names("show me the preferences", "Settings"));
        assert!(!names("open the report", "Open"));
        assert!(!names("print the report", "Print"));
        assert!(!names("open the report", "Name is taken"));
        assert!(!names("open the report", ""));
        assert!(names("open the last photo", "Photo viewer"));
        assert!(!names("open the report", "No report"));
        assert!(!names("open the report", "Open the report?"));
    }
}
