//! Everything that stands around a control, also what is scrolled out of view.

use super::around::{self, Around, Said};
use super::reading::{Reading, read_steadily};
use super::words::{Part, tidy};
use openctrl_core::screen::{Field, Trouble};

const LONGEST_HINT: usize = 500;

/// The dialog, form or message around a control.
#[derive(Debug)]
pub struct Near {
    pub said: Vec<Said>,
    pub fields: Vec<Field>,
    pub unticked: Vec<String>,
    pub ticked: Vec<String>,
    pub chosen: Vec<String>,
    /// No text is missing, neither here nor in the rest of the window that can be seen.
    pub complete: bool,
    /// The app took too long, so what is missing may still be there.
    pub late: bool,
    pub certain: bool,
}

/// `seen` is what can be seen of the window, and `is_dialog` whether all of it is one. `read_all` reads one thing with
/// everything in it, also what is out of view, and has a limit of time.
pub fn near<E, F: Into<Trouble>>(
    seen: &Reading<E>,
    index: usize,
    is_dialog: bool,
    mut read_all: impl FnMut(&E) -> Result<Reading<E>, F>,
) -> Result<Near, Trouble> {
    let nodes = &seen.nodes;
    let found = around::around(nodes, index);
    // A part of a dialog could leave out the question.
    let found = found.filter(|it| !is_dialog || nodes[it.root].part == Part::Dialog);
    let whole_window = Around {
        root: 0,
        certain: true,
    };
    let Some(Around { root, certain }) = found.or(is_dialog.then_some(whole_window)) else {
        return Ok(Near {
            said: Vec::new(),
            fields: Vec::new(),
            unticked: Vec::new(),
            ticked: Vec::new(),
            chosen: Vec::new(),
            complete: seen.complete,
            late: seen.late,
            certain: false,
        });
    };
    let whole = read_steadily(|| read_all(&seen.elements[root])).map_err(Into::into)?;
    let (nodes_around, root) = match (whole.cut, seen.cut) {
        // Half of a question is not enough to judge the answer.
        (true, true) if certain => return Err(Trouble::NoAnswer),
        // Such as a very long page. What a person sees of it is there.
        (true, false) => (nodes, root),
        _ => (&whole.nodes, 0),
    };
    let mut said = around::said(nodes_around, root);
    let hint = tidy(&nodes[index].hint, LONGEST_HINT);
    if !hint.is_empty() && said.iter().all(|it| it.text != hint) {
        said.push(Said {
            text: hint,
            row: None,
            field: None,
            plain: false,
        });
    }
    Ok(Near {
        said,
        fields: around::fields(nodes_around, root),
        unticked: around::unticked(nodes_around, root),
        ticked: around::ticked(nodes_around, root),
        chosen: around::chosen(nodes_around, root),
        complete: seen.complete && whole.complete,
        late: seen.late || whole.late,
        certain,
    })
}

#[cfg(test)]
mod tests {
    use super::super::tree::tests::tree;
    use super::*;
    use openctrl_core::screen::Role;

    fn reading(drawing: &str) -> Reading<usize> {
        let nodes = tree(drawing);
        let elements = (0..nodes.len()).collect();
        Reading::new(nodes, elements)
    }

    const QUESTION: &str = "dialog\n  text Delete 3 files?\n  button OK";

    fn around_ok(
        seen: Reading<usize>,
        whole: impl Fn() -> Reading<usize>,
    ) -> Result<Near, Trouble> {
        near(&seen, 2, true, |_| Ok::<_, Trouble>(whole()))
    }

    #[test]
    fn what_did_not_answer_is_never_passed_off_as_everything() {
        let near = around_ok(reading(QUESTION), || reading(QUESTION)).unwrap();
        assert!(near.complete && near.certain);
        let holes = || Reading {
            complete: false,
            ..reading(QUESTION)
        };
        assert!(!around_ok(reading(QUESTION), holes).unwrap().complete);
        assert!(!around_ok(holes(), || reading(QUESTION)).unwrap().complete);
    }

    #[test]
    fn whether_the_app_was_late_is_known_of_both_readings() {
        let late = || Reading {
            late: true,
            ..reading(QUESTION)
        };
        assert!(
            !around_ok(reading(QUESTION), || reading(QUESTION))
                .unwrap()
                .late
        );
        assert!(around_ok(reading(QUESTION), late).unwrap().late);
        assert!(around_ok(late(), || reading(QUESTION)).unwrap().late);
        // Nothing stands around it, so only the window counts.
        let alone = |seen| near(&seen, 0, false, |_| Ok::<_, Trouble>(reading("button OK")));
        let window = || Reading {
            late: true,
            ..reading("button OK")
        };
        assert!(alone(window()).unwrap().late);
        assert!(!alone(reading("button OK")).unwrap().late);
    }

    #[test]
    fn half_of_a_question_is_not_enough() {
        let half = || Reading {
            complete: false,
            cut: true,
            ..reading(QUESTION)
        };
        assert_eq!(around_ok(half(), half).unwrap_err(), Trouble::NoAnswer);
        // What can be seen of it was all there. The rest is not, and that is said.
        let seen = around_ok(reading(QUESTION), half).unwrap();
        assert!(!seen.complete);
        assert_eq!(seen.said[0].text, "Delete 3 files?");
    }

    /// "Delete recurring event" with the button "OK": only the choice above it says how much that is.
    #[test]
    fn the_choice_that_is_on_is_named() {
        let window = "dialog\n  radio This event=off\n  radio All events=on\n  radio =on\n  radio Some\n  \
                      check Notify=on\n  button OK";
        let near = near(&reading(window), 6, true, |_| {
            Ok::<_, Trouble>(reading(window))
        });
        assert_eq!(near.unwrap().chosen, ["All events"]);
    }

    /// What somebody does not want to lose stands there, too, and its box is empty.
    #[test]
    fn boxes_and_switches_that_are_off_are_named() {
        let window = "dialog\n  check Browsing history=on\n  check Passwords=off\n  check Some=mixed\n  \
                      check Unknown\n  check Downloads=off\n  field Name=off\n  check =off\n  button Delete data";
        let read = || {
            let mut read = reading(window);
            read.nodes[5].role = Role::Switch;
            read
        };
        let near = near(&read(), 8, true, |_| Ok::<_, Trouble>(read())).unwrap();
        assert_eq!(near.unticked, ["Passwords", "Downloads"]);
        assert_eq!(near.ticked, ["Browsing history"]);
        // They stand among the others all the same.
        assert!(near.said.iter().any(|it| it.text == "Passwords"));
    }

    #[test]
    fn a_form_in_a_window_that_asks_something_does_not_hide_the_question() {
        let window = "group\n  text Delete everything?\n  form\n    button OK";
        let near = near(&reading(window), 3, true, |_| {
            Ok::<_, Trouble>(reading(window))
        });
        assert_eq!(near.unwrap().said[0].text, "Delete everything?");
    }
}
