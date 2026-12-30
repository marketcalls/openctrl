//! What openctrl typed itself. The AI plans several steps from one look, and the rows and fields that it named then are still
//! the same ones after that, although they hold something else.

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
