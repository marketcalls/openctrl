//! What openctrl typed itself. The AI plans several steps from one look, and the rows and fields that it named then are still
//! the same ones after that, although they hold something else.

use super::shown::words;
use super::tree::{Node, name_by_content};
use openctrl_core::action::Action;
use openctrl_core::passage::replaced;
use openctrl_core::screen::Role;

pub const ONLY_IN_FIELDS: &str = "Only words in a field can be selected.";
pub const NOT_SELECTED: &str = "These words could not be selected.";

struct Typed<E> {
    element: E,
    /// The newest look when this was typed.
    look: u64,
    before: Option<String>,
    text: String,
    /// The text took the place of all that was there.
    replaces: bool,
    /// What the field made of it. Nothing until somebody has looked.
    after: Option<String>,
}

impl<E> Typed<E> {
    /// Whether this came of it. Anything else in the field was put there by somebody else.
    fn explains(&self, content: &str) -> bool {
        if !self.text.contains(char::is_alphanumeric) {
            return content == self.text;
        }
        let before = self.before.as_deref().filter(|_| !self.replaces);
        holds(content, &self.text) && holds(content, before.unwrap_or_default())
    }
}

/// `E` is how the system names a field.
pub struct History<E>(Vec<Typed<E>>);

impl<E> Default for History<E> {
    fn default() -> History<E> {
        History(Vec::new())
    }
}

impl<E: Clone + PartialEq> History<E> {
    /// `look` is the newest one. `field` is what this was done to, with what was in it before.
    pub fn add(
        &mut self,
        action: &Action,
        role: Option<Role>,
        field: Option<(&E, Option<String>)>,
        look: u64,
    ) {
        // A password is not kept anywhere.
        let (Some(Role::TextField | Role::TextArea), Some((element, before))) = (role, field)
        else {
            return;
        };
        let (text, replaces) = match action {
            Action::Type(_, text) => (Some(text.clone()), false),
            Action::SetValue(_, text) => (Some(text.clone()), true),
            // As if all of the new text had been filled in.
            Action::Replace { old, new, .. } => {
                let before = before.as_deref();
                (before.and_then(|it| replaced(it, old, new)), true)
            }
            _ => (None, false),
        };
        if let Some(text) = text {
            self.put(element.clone(), look, before, &text, replaces);
        }
    }

    fn put(&mut self, element: E, look: u64, before: Option<String>, text: &str, replaces: bool) {
        self.0.push(Typed {
            element,
            look,
            before,
            text: text.into(),
            replaces,
            after: None,
        });
    }

    /// Nobody can ask for something from before this look any more.
    pub fn forget(&mut self, look: u64) {
        self.0.retain(|it| it.look >= look);
    }

    /// Notes what the fields made of the text.
    pub fn note(&mut self, elements: &[E], nodes: &[Node]) {
        for typed in self.0.iter_mut().filter(|it| it.after.is_none()) {
            let position = elements.iter().position(|it| *it == typed.element);
            let content = position.and_then(|it| nodes[it].value.as_ref());
            typed.after = content.filter(|it| typed.explains(it)).cloned();
        }
    }

    /// The window as it would be if openctrl had typed nothing since this look. Nothing if that makes no difference.
    pub fn undone(&self, elements: &[E], nodes: &[Node], look: u64) -> Option<Vec<Node>> {
        let mut undone: Option<Vec<Node>> = None;
        for typed in self.0.iter().rev().filter(|it| it.look >= look) {
            let Some(position) = elements.iter().position(|it| *it == typed.element) else {
                continue;
            };
            let now = undone.as_deref().unwrap_or(nodes);
            if typed.after.is_some() && now[position].value == typed.after {
                let undone = undone.get_or_insert_with(|| nodes.to_vec());
                undone[position].value = typed.before.clone();
            }
        }
        if let Some(nodes) = &mut undone {
            name_by_content(nodes);
        }
        undone
    }
}

/// Whether an editor would add something to it if somebody typed it: a bracket that closes, or a space in front of the next line.
pub fn is_code(text: &str) -> bool {
    let lines = || text.lines().filter(|it| !it.trim().is_empty());
    lines().count() > 1
        && (text.contains(['(', '[', '{', '<', '`', '"'])
            || lines().any(|it| it.starts_with([' ', '\t'])))
}

/// What of this text goes into a field with several lines in one piece, and the keys behind it. Nothing if all of it is typed.
///
/// Letter by letter, every line break is a Return, and that presses the button of a question that comes up meanwhile. A part of a
/// long story has many of them, and takes long enough for something to come up. At its end, a Return can be meant as a key: in a
/// chat it sends.
pub fn in_one_piece(text: &str) -> Option<(&str, &str)> {
    /// A shorter one is typed in a few seconds, and nobody touches the clipboard for it.
    const LONG: usize = 1_000;
    if is_code(text) {
        return Some((text, ""));
    }
    let body = text.trim_end_matches(['\n', '\r', '\t']);
    let is_long = body.contains('\n') && body.chars().nth(LONG).is_some();
    is_long.then(|| text.split_at(body.len()))
}

/// Whether a text that came in one piece is there to its end. A field can take less than it gets, and the next part of a story would
/// then go on behind half of this one. `stays` is what was in the field without what was selected there. The same words can stand in
/// it already, and more than once in the text.
pub fn has_arrived(text: &str, stays: &str, now: &str) -> bool {
    let end = ending(text);
    let times = |it: &str| words(it).matches(&end).count();
    let is_all = || times(now) >= times(stays) + times(text);
    // An editor tells only the lines around the caret, and that is behind the text then.
    let is_in_view = || is_code(text) && times(now) > 0;
    end.is_empty() || is_all() || is_in_view()
}

/// The same for a document that is too long to be read: `before` and `now` are what stands in front of the caret.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn ends_with(text: &str, before: &str, now: &str) -> bool {
    now != before && words(now).ends_with(&ending(text))
}

/// Without the signs between the letters, which a field may write in its own way.
fn ending(text: &str) -> String {
    /// More would be more than an editor tells of some code, which has many short lines.
    const ENOUGH: usize = 20;
    let words = words(text);
    let start = words.char_indices().rev().nth(ENOUGH - 1);
    words[start.map_or(0, |(at, _)| at)..].into()
}

/// Whether all letters and digits of `part` are in this text in the same order. A field may add something or write it its own
/// way.
pub fn holds(text: &str, part: &str) -> bool {
    let plain = |text: &str| -> Vec<char> {
        let letters = text.chars().filter(|it| it.is_alphanumeric());
        letters.flat_map(char::to_lowercase).collect()
    };
    let mut there = plain(text).into_iter();
    plain(part).iter().all(|it| there.any(|other| other == *it))
}

#[cfg(test)]
mod tests {
    use super::super::tree::tests::tree;
    use super::*;

    fn elements(nodes: &[Node]) -> Vec<usize> {
        (1..=nodes.len()).collect()
    }

    fn row(content: &str) -> Vec<Node> {
        tree(&format!(
            "list\n  row\n    cell\n      field ={content}\n    button Remove"
        ))
    }

    #[test]
    fn code_is_what_an_editor_adds_something_to() {
        for code in [
            "f(a)\nb",
            "if a:\n  b",
            "if a:\n\tb",
            "<p>\nHi",
            "a = \"b\"\nc",
            "[1,\n2]",
        ] {
            assert!(is_code(code), "{code}");
        }
        for text in [
            "",
            "f(a)",
            "f(a)\n",
            "\n f(a)\n\n",
            "Milk\nBread",
            "Hi Kim,\n\nsee you.",
        ] {
            assert!(!is_code(text), "{text}");
        }
    }

    #[test]
    fn a_long_text_with_several_lines_goes_in_one_piece_without_the_keys_behind_it() {
        let line = "All night the wind pulled at the door. ".repeat(20);
        let long = format!("{line}\n\n{line}");
        assert_eq!(in_one_piece(&long), Some((&*long, "")));
        let sends = format!("{long}\n");
        assert_eq!(in_one_piece(&sends), Some((&*long, "\n")));
        // An editor gets the last line break of code with it, as before.
        assert_eq!(in_one_piece("f(a)\nb\n"), Some(("f(a)\nb\n", "")));
        for typed in ["Hi Kim,\n\nsee you.", &line.repeat(3), &line, ""] {
            assert_eq!(in_one_piece(typed), None, "{typed}");
        }
    }

    #[test]
    fn a_text_is_there_only_with_its_end() {
        let part = |number| {
            format!("{number}. The cat slept.\n\n\u{201c}The sea is not angry any more.\u{201d}")
        };
        let (one, two) = (part(1), part(2));
        assert!(has_arrived(&one, "", &one));
        // An app writes line breaks, quotation marks and spaces in its own way.
        let other = one.replace("\n\n", "\r").replace('\u{201c}', "\"");
        assert!(has_arrived(&one, "", &other));
        assert!(!has_arrived(&one, "", &one[..one.len() / 2]));
        // Every part of this story ends with the same words.
        let both = format!("{one}{two}");
        assert!(has_arrived(&two, &one, &both));
        assert!(!has_arrived(&two, &one, &both[..both.len() - 20]));
        assert!(!has_arrived(&both, "", &one));
        assert!(has_arrived("\u{1f600}", "", "\u{1f600}"));

        assert!(ends_with(&two, &one, &both));
        assert!(!ends_with(&two, &one, &one));
        assert!(!ends_with(&two, &one, &both[..both.len() - 20]));
    }

    #[test]
    fn what_openctrl_typed_since_the_look_is_taken_back_step_by_step() {
        let (first, second, third) = (row(""), row("a"), row("a, b"));
        let elements = elements(&first);
        let mut history = History::default();
        history.put(elements[3], 1, Some("".into()), "a", false);
        history.note(&elements, &second);
        history.put(elements[3], 2, Some("a".into()), "b", false);
        history.note(&elements, &third);
        // Also the name that the row and the cell got from it.
        assert_eq!(history.undone(&elements, &third, 1), Some(first));
        assert_eq!(history.undone(&elements, &third, 2), Some(second));
        assert_eq!(history.undone(&elements, &third, 3), None);
        history.forget(2);
        assert_eq!(history.undone(&elements, &third, 1), Some(row("a")));
    }

    /// Otherwise the next step for the same field finds another text in it than the AI has seen, and does not run.
    #[test]
    fn words_that_were_replaced_are_taken_back_too() {
        let [first, second] = ["at five, Kim", "at six, Kim"].map(row);
        let elements = elements(&first);
        let mut history = History::default();
        let replace = Action::Replace {
            control: openctrl_core::screen::ControlId(1),
            old: "five".into(),
            new: "six".into(),
        };
        let field = (&elements[3], Some("at five, Kim".into()));
        history.add(&replace, Some(Role::TextArea), Some(field), 1);
        history.note(&elements, &second);
        assert_eq!(history.undone(&elements, &second, 1), Some(first));
        assert_eq!(history.undone(&elements, &row("at six"), 1), None);
    }

    #[test]
    fn what_somebody_else_wrote_is_not_taken_back() {
        let elements = elements(&row(""));
        let mut history = History::default();
        history.put(elements[3], 1, Some("letter.txt".into()), "note", true);
        // The app shows another file there.
        history.note(&elements, &row("photo.png"));
        assert_eq!(history.undone(&elements, &row("photo.png"), 1), None);
        history.note(&elements, &row("note.txt"));
        assert!(history.undone(&elements, &row("note.txt"), 1).is_some());
        assert_eq!(history.undone(&elements, &row("photo.png"), 1), None);
        // A text that says next to nothing, or that was added to another one.
        for (text, content) in [("!", "photo.png"), ("", "photo.png"), ("p", "photo.png")] {
            let mut history = History::default();
            history.put(elements[3], 1, Some("letter.txt".into()), text, false);
            history.note(&elements, &row(content));
            assert_eq!(history.undone(&elements, &row(content), 1), None, "{text}");
        }
    }

    #[test]
    fn a_field_may_write_a_text_in_its_own_way_but_not_lose_a_part_of_it() {
        assert!(holds("+1 (555) 010-2030", "15550102030"));
        assert!(holds("Offer for Riverside (new)", "offer for riverside"));
        assert!(!holds("(new)", "Offer for Riverside"));
        assert!(!holds("Riverside offer", "offer Riverside"));
        assert!(holds("anything", ""));
    }
}
