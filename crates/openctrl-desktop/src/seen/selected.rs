//! What a command would apply to: the names of what is selected in a list.

use super::tree::{Node, content_of_row, is_secret};
use super::words::tidy;
use openctrl_core::screen::Role;

const MOST: usize = 100;
const LONGEST_NAME: usize = 200;

/// An empty name stands for something that is selected but does not say what it is, or for all that are too many. `all_known`
/// is false if the list did not tell everything.
pub fn names<E>(rows: &[E], all_known: bool, mut name: impl FnMut(&E) -> String) -> Vec<String> {
    let fits = if rows.len() > MOST {
        MOST - 1
    } else {
        rows.len()
    };
    let mut names: Vec<_> = rows[..fits].iter().map(&mut name).collect();
    if fits < rows.len() || !all_known {
        names.push(String::new());
    }
    names
}

/// The name of a file stands in a field, because it can be changed there. Everything else is called like all of its text.
pub fn name_in(nodes: &[Node]) -> String {
    let fields = nodes
        .iter()
        .filter(|it| it.role == Role::TextField && !is_secret(it));
    let filled = fields.filter_map(|it| Some((it.name.as_str(), it.value.as_deref()?)));
    let mut filled = filled.filter(|(_, content)| !content.trim().is_empty());
    let name = match filled.clone().find(|(name, _)| name.is_empty()) {
        Some((_, content)) => content.into(),
        None => {
            let row = content_of_row(nodes);
            let mut parts: Vec<&str> = filled.by_ref().map(|it| it.1).collect();
            parts.retain(|it| !row.contains(it));
            parts.push(&row);
            parts.join(" ")
        }
    };
    tidy(&name, LONGEST_NAME)
}

#[cfg(test)]
mod tests {
    use super::super::tree::tests::tree;
    use super::*;

    #[test]
    fn a_file_is_called_like_the_text_in_its_field_and_a_message_like_all_of_its_text() {
        let name = |drawing: &str| name_in(&tree(drawing));
        let file = "row\n  cell\n    field =letter.txt\n  cell\n    text Today";
        assert_eq!(name(file), "letter.txt");
        assert_eq!(
            name("row\n  text Today\n  field Name=photo.png"),
            "photo.png Today"
        );
        assert_eq!(name("row\n  field Name=photo.png"), "photo.png");
        assert_eq!(name("row\n  text Sam\n  text Lunch?"), "Sam Lunch?");
        assert_eq!(name("group\n  text Sam"), "Sam");
        assert_eq!(name("text Sam"), "Sam");
        assert_eq!(name("row\n  field =\n  group"), "");
    }

    #[test]
    fn more_than_fit_and_what_did_not_answer_are_not_left_out_silently() {
        let named = |count: usize, all_known| {
            let rows: Vec<usize> = (0..count).collect();
            names(&rows, all_known, |it| format!("file {it}"))
        };
        assert_eq!(named(2, true), ["file 0", "file 1"]);
        assert_eq!(named(0, false), [""]);
        assert_eq!(named(MOST, true).len(), MOST);
        let many = named(MOST + 1, true);
        assert_eq!((many.len(), many.last().unwrap().as_str()), (MOST, ""));
    }

    #[test]
    fn a_selected_row_does_not_tell_the_code_in_it() {
        let name = |drawing: &str| name_in(&tree(drawing));
        assert_eq!(name("row\n  text My card\n  field PIN=4711"), "My card");
        assert_eq!(name("row\n  field PIN=4711"), "");
    }
}
