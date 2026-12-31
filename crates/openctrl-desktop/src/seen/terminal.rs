//! Terminals. What was written there last stands at the end, below everything that came before, and it goes on by itself.

use super::tree::{Node, takes_text};
use openctrl_core::safety::is_terminal;
use openctrl_core::screen::{Role, Target};

/// About as much as its window shows. No longer than any other text in a look, which would cut off its end.
const SHOWN: usize = 1900;
/// For whoever reads it: some hundred lines.
pub const READ: usize = 15_000;
const ABOVE: &str = "(What stands above this is left out.)";

/// Leaves the end of every long text in a terminal, for whoever looks at it, judges it or finds it again.
pub fn by_its_end(app: &str, nodes: &mut [Node]) {
    if !is_terminal(app) {
        return;
    }
    for node in nodes.iter_mut().filter(|it| takes_text(it.role)) {
        if let Some(text) = &mut node.value {
            *text = ending(text, SHOWN).into();
        }
    }
}

/// The same for whoever waits until something happens there. The text has the focus, and it is not only what somebody types.
pub fn to_watch(app: &str, nodes: &mut [Node]) {
    by_its_end(app, nodes);
    let of_a_terminal = nodes.iter_mut().filter(|_| is_terminal(app));
    of_a_terminal.for_each(|it| it.focused = false);
}

/// The last letters without the empty lines behind them, from the beginning of a line on if there is one.
pub fn ending(text: &str, most: usize) -> &str {
    let text = text.trim_end();
    let Some((start, _)) = text.char_indices().rev().nth(most.saturating_sub(1)) else {
        return text;
    };
    let is_whole = start == 0 || text[..start].ends_with('\n');
    let rest = &text[start..];
    match rest.split_once('\n') {
        Some((_, lines)) if !is_whole => lines,
        _ => rest,
    }
}

/// Whether an action is about the text of a terminal.
pub fn is_in(target: &Target) -> bool {
    let is_text = |it: &openctrl_core::screen::Control| it.role == Role::TextArea;
    is_terminal(&target.app.id) && target.control.as_ref().is_some_and(is_text)
}

pub fn read(text: &str) -> String {
    let end = ending(text, READ);
    match end.len() < text.trim_end().len() {
        true => format!("{ABOVE}\n{end}"),
        false => end.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tree::tests::tree;
    use super::super::tree::{control, said_by};
    use super::*;
    use openctrl_core::screen::ControlId;

    const TERMINAL: &str = "com.apple.Terminal";

    #[test]
    fn the_end_of_a_long_text_begins_with_a_whole_line() {
        assert_eq!(ending("one\ntwo\nthree\n\n  \n", 9), "two\nthree");
        assert_eq!(ending("one\ntwo\nthree", 8), "three");
        assert_eq!(ending("one\ntwo\nthree", 100), "one\ntwo\nthree");
        assert_eq!(ending("one\ntwo\nthree", 13), "one\ntwo\nthree");
        assert_eq!(
            ending("\u{1f600}\u{1f600}\u{1f600}", 2),
            "\u{1f600}\u{1f600}"
        );
        assert_eq!(ending(" \n", 5), "");
    }

    #[test]
    fn whoever_reads_hears_that_something_is_left_out() {
        assert_eq!(read("% ls\na.txt\n\n"), "% ls\na.txt");
        let long = "a line of text\n".repeat(2000) + "CI is green\n";
        let read = read(&long);
        assert!(read.starts_with(&format!("{ABOVE}\na line of text\n")));
        assert!(read.ends_with("\nCI is green"));
        assert!(read.len() <= READ + 100);
    }

    #[test]
    fn a_look_at_a_terminal_shows_its_end_and_any_other_text_its_beginning() {
        let mut nodes = tree("group\n  area shell =text");
        nodes[1].value = Some("first\n".to_owned() + &"a line\n".repeat(900) + "CI is green\n\n");
        nodes[1].focused = true;
        let shown = |app: &str| {
            let mut nodes = nodes.clone();
            by_its_end(app, &mut nodes);
            control(&nodes, 1, ControlId(1)).value.unwrap()
        };
        assert!(shown(TERMINAL).ends_with("a line\nCI is green"));
        assert!(shown("com.apple.TextEdit").starts_with("first\n"));

        let watched = |app: &str| {
            let mut nodes = nodes.clone();
            to_watch(app, &mut nodes);
            said_by(&nodes).any(|it| it.contains("CI is green"))
        };
        assert!(watched(TERMINAL));
        assert!(!watched("com.apple.TextEdit"));
    }
}
