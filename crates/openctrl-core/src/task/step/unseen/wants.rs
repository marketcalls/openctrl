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

/// "Continue" becomes "Pause" in a player, and everything else stays as it is.
pub(super) fn is_only_renamed(before: &Look, now: &Look) -> bool {
    let (could, can) = (usable(before), usable(now));
    let new = can.iter().filter(|it| !could.contains(it)).count();
    let lost = could.iter().filter(|it| !can.contains(it)).count();
    could.len() == can.len() && could.len() > 1 && new == 1 && lost == 1
}

/// Many pages ask "Delete it?" in the page itself, so no other window opens.
pub(super) fn asks_in_the_page(before: &Look, now: &Look) -> bool {
    let questions = |look: &Look| -> Vec<String> {
        let all = look.controls.iter();
        let all = all.filter(|it| it.role == Role::Dialog && !it.name.trim().is_empty());
        all.map(|it| it.name.clone()).collect()
    };
    let known = questions(before);
    questions(now).iter().any(|it| !known.contains(it))
}

/// "Thank you, your table is booked", and nothing there that leads on.
pub(super) fn is_over(now: &Look) -> bool {
    const SAYS: &str = "thank you, thanks for, confirmed, is booked, was booked, successfully, order number, booking number";
    const NOT_YET: &str = "not, isnt, yet, until, once, before, if, when, could, wasnt";
    let holds = |text: &str, list: &str| {
        let mut list = list.split(", ");
        list.any(|it| text.contains(&format!(" {it} ")))
    };
    let says = |it: &Control| {
        let text = format!(" {} ", words_of(&it.name).join(" "));
        let can_say = matches!(it.role, Role::Text | Role::Heading | Role::Group);
        can_say && holds(&text, SAYS) && !holds(&text, NOT_YET)
    };
    now.controls.iter().any(says) && !usable(now).iter().any(|(_, name)| is_on_the_way(name))
}

/// Whatever the request says, this is not the end of it.
pub(super) fn asks_for_a_password(before: &Look, now: &Look) -> bool {
    let asks = |look: &Look| {
        let mut all = look.controls.iter();
        all.any(|it| it.role == Role::PasswordField && it.enabled)
    };
    asks(now) && !asks(before)
}
