//! Which control a person means by the name that they say.

use crate::screen::{Control, Role};
use crate::spoken::plain_words;

/// What a person calls these kinds of things, after or before the name.
const KINDS: [(&str, &[Role]); 15] = [
    ("button", &[Role::Button, Role::PopUpButton]),
    ("link", &[Role::Link]),
    ("tab", &[Role::Tab]),
    ("field", &FIELDS),
    ("line", &FIELDS),
    ("box", &[Role::TextField, Role::TextArea, Role::CheckBox]),
    ("checkbox", &[Role::CheckBox, Role::Switch]),
    ("switch", &[Role::Switch, Role::CheckBox]),
    ("option", &[Role::RadioButton, Role::MenuItem]),
    ("menu", &[Role::PopUpButton, Role::MenuItem]),
    ("item", &[Role::MenuItem, Role::Row]),
    ("list", &[Role::PopUpButton, Role::List]),
    ("row", &[Role::Row]),
    ("icon", &[Role::Button, Role::Link, Role::Image]),
    ("picture", &[Role::Image]),
];
const FIELDS: [Role; 3] = [Role::TextField, Role::TextArea, Role::PasswordField];

pub(super) fn takes_text(role: Role) -> bool {
    FIELDS.contains(&role)
}

/// Whether mail addresses belong into the field with this name.
pub(super) fn takes_addresses(name: &str) -> bool {
    let words = heard(name);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let is_mail = words.contains(&"email") || words.windows(2).any(|two| two == ["e", "mail"]);
    let has_text = ["subject", "message", "body", "text", "search"];
    matches!(
        words[..],
        ["to" | "cc" | "bcc" | "recipients" | "recipient"]
    ) || matches!(words[..], ["to" | "cc" | "bcc", "recipients"])
        || is_mail && !words.iter().any(|word| has_text.contains(word))
}

pub(super) fn can_be_pressed(role: Role) -> bool {
    use Role::*;
    matches!(
        role,
        Button
            | Link
            | MenuItem
            | CheckBox
            | RadioButton
            | Switch
            | Tab
            | PopUpButton
            | Slider
            | TextField
            | TextArea
            | PasswordField
            | Row
    )
}

/// All that fit equally well. The whole name counts more than its beginning, and that more than words in the middle of it.
pub(super) fn called<'a>(name: &str, controls: &'a [Control]) -> Vec<&'a Control> {
    let words = heard(name);
    let whole = best(&words, controls, None);
    // "The search field" can be the name itself, or say that a field is meant.
    let is_exact = whole.first().is_some_and(|(fit, _)| *fit < CLASSES);
    if !is_exact && let Some((words, roles)) = without_kind(&words) {
        let found = best(&words, controls, Some(roles));
        if !found.is_empty() {
            return found.into_iter().map(|(_, control)| control).collect();
        }
    }
    whole.into_iter().map(|(_, control)| control).collect()
}

/// The only one with exactly this name. An error if something else fits, too, so that nobody can tell.
pub(super) fn named<'a>(name: &str, controls: &'a [Control]) -> Result<Option<&'a Control>, ()> {
    match best(&heard(name), controls, None)[..] {
        [] => Ok(None),
        [(fit, control)] if fit < CLASSES => Ok(Some(control)),
        _ => Err(()),
    }
}

fn without_kind(words: &[String]) -> Option<(Vec<String>, &'static [Role])> {
    let kind = |word: &String| KINDS.iter().find(|(kind, _)| kind == word);
    let (first, last) = (words.first()?, words.last()?);
    let (rest, (_, roles)) = match (kind(last), kind(first)) {
        (Some(kind), _) => (&words[..words.len() - 1], kind),
        (None, Some(kind)) => (&words[1..], kind),
        (None, None) => return None,
    };
    (!rest.is_empty()).then(|| (rest.to_vec(), *roles))
}

/// Buttons and the like, then rows, then texts and pictures.
const CLASSES: usize = 3;

fn best<'a>(
    words: &[String],
    controls: &'a [Control],
    only: Option<&[Role]>,
) -> Vec<(usize, &'a Control)> {
    let fits = |control: &'a Control| {
        let class = match control.role {
            Role::Row => 1,
            role if can_be_pressed(role) => 0,
            _ => 2,
        };
        let allowed = only.is_none_or(|roles| roles.contains(&control.role));
        let fit = fit(words, &heard(&control.name)).filter(|_| allowed)?;
        Some((fit * CLASSES + class, control))
    };
    let mut found: Vec<_> = controls.iter().filter_map(fits).collect();
    let best = found.iter().map(|(fit, _)| *fit).min();
    found.retain(|(fit, _)| Some(*fit) == best);
    // The same thing can be in the list twice, one inside the other.
    let mut different: Vec<(usize, &Control)> = Vec::new();
    for (fit, control) in found {
        let is_inside = |(_, other): &(usize, &Control)| {
            other.place.holds_middle_of(control.place) && heard(&other.name) == heard(&control.name)
        };
        if !different.iter().any(is_inside) {
            different.push((fit, control));
        }
    }
    different
}

/// 0 for the whole name, 1 for its beginning, 2 for words in it.
fn fit(words: &[String], name: &[String]) -> Option<usize> {
    if words.is_empty() || name.is_empty() {
        return None;
    }
    // Speech to text writes "log in" where the button says "Login".
    if words == name || words.concat() == name.concat() {
        return Some(0);
    }
    if name.starts_with(words) {
        return Some(1);
    }
    let is_part = name.windows(words.len()).any(|part| part == words);
    is_part.then_some(2)
}

fn heard(name: &str) -> Vec<String> {
    let mut words = plain_words(name);
    for word in &mut words {
        let same = match word.as_str() {
            "okay" => "ok",
            "one" => "1",
            "two" => "2",
            "three" => "3",
            "four" => "4",
            "five" => "5",
            "six" => "6",
            "seven" => "7",
            "eight" => "8",
            "nine" => "9",
            _ => continue,
        };
        *word = same.into();
    }
    words.retain(|word| word != "the");
    words
}
