//! What a page still wants from somebody: what can be pressed or filled in, what it asks, and whether it says that all is done.

use super::super::opening::is_on_the_way;
use crate::safety::words_of;
use crate::screen::{Control, Look, Role};

/// What somebody can press or fill in, without what stands in a list: that is different after every filter.
pub(super) fn usable(look: &Look) -> Vec<(Role, &str)> {
    let all = look.controls.iter();
    let all = all.filter(|it| can_be_used(it) && it.enabled && it.row.is_none() && !it.in_list);
    all.map(|it| (it.role, it.name.as_str())).collect()
}

fn can_be_used(control: &Control) -> bool {
    use Role::*;
    matches!(
        control.role,
        Button
            | Link
            | CheckBox
            | RadioButton
            | Switch
            | PopUpButton
            | Slider
            | TextField
            | TextArea
            | PasswordField
    )
}

/// What somebody can choose, tick or fill in, also in a row: an offer often has one of its own. Without what every list and every chat
/// has, whether somebody needs it or not.
fn choices(look: &Look) -> Vec<(Role, &str)> {
    let is_choice = |it: &&Control| {
        let words = words_of(&it.name);
        let says = |all: &[&str]| words.iter().any(|word| all.contains(&word.as_str()));
        match it.role {
            Role::CheckBox | Role::RadioButton => words.first().is_none_or(|it| it != "select"),
            Role::PopUpButton => !says(&["sort", "filter"]),
            _ => is_to_fill_in(it),
        }
    };
    let all = look.controls.iter().filter(|it| it.enabled);
    all.filter(is_choice)
        .map(|it| (it.role, it.name.as_str()))
        .collect()
}

/// A field that a form can have. Not the one to search in and the one for a message: nearly every app has those.
pub(in crate::task) fn is_to_fill_in(control: &Control) -> bool {
    const EVERYWHERE: [&str; 7] = [
        "search", "find", "filter", "message", "reply", "chat", "comment",
    ];
    let words = || words_of(&control.name);
    match control.role {
        Role::PasswordField => true,
        Role::TextField | Role::TextArea => {
            !words().iter().any(|it| EVERYWHERE.contains(&it.as_str()))
        }
        _ => false,
    }
}

pub(super) fn has_new_choice(before: &Look, now: &Look) -> bool {
    is_any_new(&choices(before), &choices(now))
}

fn is_any_new<T: PartialEq>(before: &[T], now: &[T]) -> bool {
    now.iter().any(|it| !before.contains(it))
}

/// What the page says by itself, without what stands in its lists.
fn texts(look: &Look) -> impl Iterator<Item = &str> {
    let can_say = |it: &&Control| matches!(it.role, Role::Text | Role::Heading | Role::Group);
    let all = look.controls.iter().filter(can_say);
    all.filter(|it| it.row.is_none() && !it.in_list)
        .map(|it| it.name.as_str())
}

/// Whether the page wants something that it did not want before: a choice, an answer, or a press that leads on.
pub(super) fn wants_more(before: &Look, now: &Look) -> bool {
    let questions = |look| -> Vec<&str> { texts(look).filter(|it| is_question(it)).collect() };
    let ways_on = |look| -> Vec<&str> {
        let names = usable(look).into_iter().map(|(_, name)| name);
        names.filter(|it| is_on_the_way(it)).collect()
    };
    has_new_choice(before, now)
        || is_any_new(&questions(before), &questions(now))
        || is_any_new(&ways_on(before), &ways_on(now))
}

fn is_question(text: &str) -> bool {
    text.contains(['?', '？', '؟'])
}

/// "Continue" becomes "Pause" in a player, and everything else stays as it is. A button that becomes "Confirm" wants something.
pub(super) fn is_only_renamed(pressed: &str, before: &Look, now: &Look) -> bool {
    let (could, can) = (usable(before), usable(now));
    let new: Vec<_> = can.iter().filter(|it| !could.contains(it)).collect();
    let lost: Vec<_> = could.iter().filter(|it| !can.contains(it)).collect();
    let ([(_, new)], [(_, lost)]) = (&new[..], &lost[..]) else {
        return false;
    };
    // A key has no name.
    let is_it = pressed.is_empty() || *lost == pressed;
    could.len() == can.len() && could.len() > 1 && is_it && !is_on_the_way(new)
}

/// The dialogs in the page that were not there before, by name.
pub(super) fn new_dialogs(before: &Look, now: &Look) -> Vec<String> {
    let dialogs = |look: &Look| -> Vec<String> {
        let all = look.controls.iter();
        let all = all.filter(|it| it.role == Role::Dialog && !it.name.trim().is_empty());
        all.map(|it| it.name.clone()).collect()
    };
    let known = dialogs(before);
    let mut all = dialogs(now);
    all.retain(|it| !known.contains(it));
    all
}

/// "Thank you, your table is booked", and nothing there that is left to do. Shops say "thank you" on every page, so what else the page
/// holds decides: in doubt, somebody looks at it.
pub(super) fn is_over(pressed: &str, before: &Look, now: &Look) -> bool {
    const SAYS: &str = "thank you, thanks for, confirmed, is booked, was booked, successfully, order number, booking number";
    const NOT_YET: &str = "not, isnt, yet, until, once, before, if, when, could, wasnt, after, to be, choose, how to, almost, \
        will be confirmed, will be booked";
    let says = |text: &str| {
        let words = format!(" {} ", words_of(text).join(" "));
        holds(&words, SAYS) && !holds(&words, NOT_YET) && !is_question(text)
    };
    let known = usable(before);
    let is_harmless = |(_, name): &(Role, &str)| {
        let was_there = known.iter().any(|(_, it)| it == name);
        leads_out(name) || was_there && *name != pressed && !is_on_the_way(name)
    };
    texts(now).any(says) && choices(now).is_empty() && usable(now).iter().all(is_harmless)
}

/// Whether one of them stands in the text, which has a space around every word.
fn holds(text: &str, list: &str) -> bool {
    let mut list = list.split(", ");
    list.any(|it| text.contains(&format!(" {it} ")))
}

/// What a page offers to somebody who is done with it.
fn leads_out(name: &str) -> bool {
    const OUT: &str = "home, back, close, print, download, save as, share, menu, search, help, contact, about, privacy, terms, \
        imprint, account, my, orders, your orders, bookings, your bookings, view order, view your, view my, see your, see my, track, \
        receipt, invoice, add to calendar, go to, return to, continue shopping, keep shopping, sign out, log out";
    let name = format!("{} ", words_of(name).join(" "));
    OUT.split(", ")
        .any(|it| name.starts_with(&format!("{it} ")))
}

/// Whether the page says now that something did not work, and did not say it before.
pub(in crate::task) fn says_it_went_wrong(before: &Look, now: &Look) -> bool {
    const ALSO: &str = "sorry, oops, went wrong, ended, expired, unavailable, no longer, denied, offline, try again, problem";
    /// What is longer is an article or a mail, and such words stand in every one.
    const LONGEST: usize = 15;
    let is_short = |text: &&str| text.split_whitespace().count() <= LONGEST;
    let known: Vec<_> = texts(before).collect();
    let mut new = texts(now).filter(is_short).filter(|it| !known.contains(it));
    new.any(|text| {
        let words = format!(" {} ", words_of(text).join(" "));
        holds(&words, WRONG) || holds(&words, ALSO)
    })
}

const WRONG: &str =
    "not, cannot, cant, couldnt, error, failed, wrong, missing, invalid, required, again, unable";

/// Behind "Send" and "Post": what was written is gone, and the page neither wants anything nor says that something went wrong.
pub(super) fn is_sent(pressed: &str, before: &Look, now: &Look) -> bool {
    let sends = words_of(pressed)
        .first()
        .is_some_and(|it| ["send", "post", "publish", "reply"].contains(&it.as_str()));
    let fields = |look: &Look| -> Vec<String> {
        let is_field = |it: &&Control| matches!(it.role, Role::TextField | Role::TextArea);
        let all = look.controls.iter().filter(is_field);
        all.map(|it| it.name.clone()).collect()
    };
    let (wrote, writes) = (fields(before), fields(now));
    let is_wrong = |text: &str| holds(&format!(" {} ", words_of(text).join(" ")), WRONG);
    let all = usable(now).into_iter().map(|(_, name)| name);
    let went_wrong = texts(now).chain(all).any(is_wrong);
    sends
        && !wrote.is_empty()
        && !wrote.iter().any(|it| writes.contains(it))
        && !went_wrong
        && !wants_more(before, now)
}

/// Whatever the request says, this is not the end of it.
pub(super) fn asks_for_a_password(before: &Look, now: &Look) -> bool {
    let asks = |look: &Look| {
        let mut all = look.controls.iter();
        all.any(|it| it.role == Role::PasswordField && it.enabled)
    };
    asks(now) && !asks(before)
}
