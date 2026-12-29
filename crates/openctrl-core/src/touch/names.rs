//! Which control a person means by the name that they say.

use crate::action::Action;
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

/// Whether a click does something with it now.
pub(super) fn is_for_pressing(control: &Control) -> bool {
    let is_entry = control.in_list && control.role.can_be_selected();
    let is_named = !control.name.trim().is_empty();
    control.enabled && (can_be_pressed(control.role) || is_entry && is_named)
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

/// The same for a click. The tab that is open already is called like its page, so it counts only if nothing else is.
pub(super) fn to_click<'a>(name: &str, controls: &'a [Control]) -> Vec<&'a Control> {
    let is_open = |it: &Control| it.role == Role::Tab && it.value.as_deref() == Some("selected");
    let others: Vec<_> = controls.iter().filter(|it| !is_open(it)).cloned().collect();
    let found = called(name, &others);
    if found.is_empty() {
        return called(name, controls);
    }
    let place = |found: &Control| controls.iter().find(|it| it.id == found.id);
    found.into_iter().filter_map(place).collect()
}

/// Whether the person has said all of its name.
pub(super) fn is_whole(name: &str, control: &Control) -> bool {
    let words = heard(name);
    let is_called = |words: &[String]| fit(words, &heard(&control.name)) == Some(0);
    let of_its_kind =
        |(words, roles): (Vec<String>, &[Role])| roles.contains(&control.role) && is_called(&words);
    is_called(&words) || without_kind(&words).is_some_and(of_its_kind)
}

/// The only one with exactly this name. An error if something else fits, too, so that nobody can tell.
pub(super) fn named<'a>(name: &str, controls: &'a [Control]) -> Result<Option<&'a Control>, ()> {
    match best(&heard(name), controls, None)[..] {
        [] => Ok(None),
        [(fit, control)] if fit < CLASSES => Ok(Some(control)),
        _ => Err(()),
    }
}

/// What "select India" or "tick I agree" means here, and what to do with it. Nothing if that is not certain.
pub(super) fn chosen<'a>(
    said: &str,
    name: &str,
    tick: Option<bool>,
    controls: &'a [Control],
) -> Option<(&'a Control, Action)> {
    let usable = controls.iter().filter(|it| is_for_pressing(it));
    let usable: Vec<_> = usable.cloned().collect();
    let place = |found: &Control| controls.iter().find(|it| it.id == found.id);
    if let Some(button) = named(said, &usable).ok()? {
        return Some((place(button)?, Action::Press(button.id)));
    }
    let Some(on) = tick else {
        let control = named(name, &usable).ok()??;
        return Some((place(control)?, Action::Press(control.id)));
    };
    let boxes = usable.iter().filter(|it| has_a_tick(it.role));
    let boxes: Vec<_> = boxes.cloned().collect();
    let found = match (&boxes[..], heard(name).join(" ").as_str()) {
        ([only], "box" | "checkbox" | "check box" | "it") => only,
        _ => match named(name, &boxes).ok()? {
            Some(found) => found,
            None => {
                let (name, _) = without_kind(&heard(name))?;
                named(&name.join(" "), &boxes).ok()??
            }
        },
    };
    Some((place(found)?, set(found, on)))
}

fn has_a_tick(role: Role) -> bool {
    matches!(role, Role::CheckBox | Role::Switch)
}

/// If it is so already, nothing happens.
fn set(control: &Control, on: bool) -> Action {
    Action::SetValue(control.id, if on { "on" } else { "off" }.into())
}

/// What turns the own microphone on or off in the window of a call. In some, everybody has a button to mute them, and then nobody can
/// tell which one it is.
pub(super) fn of_microphone(on: bool, controls: &[Control]) -> Option<(&Control, Action)> {
    const MICROPHONE: [&str; 6] = [
        "microphone",
        "my microphone",
        "mic",
        "my mic",
        "audio",
        "my audio",
    ];
    // Behind the name there can be its keys or how it is set: "Mute (Ctrl+D)".
    let name = |control: &Control| {
        let name = control.name.split(['(', ',', '[']).next();
        heard(name.unwrap_or_default()).join(" ")
    };
    let is_about = |name: &str, begins: [&str; 3]| {
        let mut begins = begins.iter();
        begins.any(|begin| {
            let rest = name.strip_prefix(begin).map(str::trim);
            rest.is_some_and(|rest| {
                MICROPHONE.contains(&rest) || rest.is_empty() && !begin.contains(' ')
            })
        })
    };
    let action = |control: &Control| {
        let name = name(control);
        let mutes = is_about(&name, ["mute", "turn off", "switch off"]);
        let unmutes = is_about(&name, ["unmute", "turn on", "switch on"]);
        match has_a_tick(control.role) {
            true if MICROPHONE.contains(&name.as_str()) || unmutes => Some(set(control, on)),
            true => mutes.then(|| set(control, !on)),
            false => {
                let is_meant = control.role == Role::Button && if on { unmutes } else { mutes };
                is_meant.then_some(Action::Press(control.id))
            }
        }
    };
    let usable = controls.iter().filter(|it| it.enabled);
    let mut found = usable.filter_map(|control| Some((control, action(control)?)));
    match (found.next(), found.next()) {
        (Some(only), None) => Some(only),
        _ => None,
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
/// Somewhere in what an entry of a list says
const FAR: usize = 3;

fn best<'a>(
    words: &[String],
    controls: &'a [Control],
    only: Option<&[Role]>,
) -> Vec<(usize, &'a Control)> {
    let is_entry = |control: &Control| control.role == Role::Row || control.in_list;
    let fits = |control: &'a Control| {
        let name = heard(&control.name);
        let fit = match is_entry(control) {
            true => fit_of_entry(words, &name),
            false => fit(words, &name),
        };
        let allowed = only.is_none_or(|roles| roles.contains(&control.role));
        let fit = fit.filter(|_| allowed)?;
        // "Mark all as read" says no more about "Mark" than "Mark Miller, lunch?".
        let class = match control.role {
            Role::Row if fit == 1 => 0,
            Role::Row => 1,
            role if can_be_pressed(role) => 0,
            _ => 2,
        };
        Some((fit * CLASSES + class, control))
    };
    let mut found: Vec<_> = controls.iter().filter_map(fits).collect();
    let best = found.iter().map(|(fit, _)| *fit).min();
    let is_best = |fit: usize| Some(fit) == best;
    // "Miller Bakery" and "Sam Miller": whoever says "Miller" may mean either.
    let mut firsts = found.iter().filter(|(fit, _)| is_best(*fit));
    let among_entries = best >= Some(CLASSES) && firsts.all(|(_, control)| is_entry(control));
    let is_among = |fit: usize| among_entries && fit < FAR * CLASSES;
    found.retain(|(fit, control)| is_best(*fit) || is_among(*fit) && is_entry(control));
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

/// The same for an entry of a list. In many, how it is stands before who it is from, and what they wrote behind it: `FAR` for a
/// word in there.
fn fit_of_entry(words: &[String], name: &[String]) -> Option<usize> {
    const STATES: [&str; 7] = [
        "unread", "new", "pinned", "starred", "flagged", "selected", "muted",
    ];
    /// The words that can say who it is from, or what it is about.
    const WHO: usize = 4;
    let states = name
        .iter()
        .take_while(|word| STATES.contains(&word.as_str()))
        .count();
    let rest = &name[states..];
    let behind = fit(words, &rest[..rest.len().min(WHO + words.len())]);
    // Not the whole of it, because "Unread, Kim" can be one of several from Kim.
    let behind = behind.map(|fit| fit.max(1));
    let anywhere = fit(words, name).map(|fit| if fit < 2 { fit } else { FAR });
    anywhere.into_iter().chain(behind).min()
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
