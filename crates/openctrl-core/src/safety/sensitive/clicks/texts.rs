//! A whole text that is emptied or written over. A word, a line and a text that is rewritten are everyday work.

use super::super::Sensitive::Deletes;
use super::{Click, are_asked, asked, click_on};
use crate::action::Action;
use crate::safety::case::*;
use crate::screen::{Control, Role};

const LONG: &str = "Dear Sam, we meet at five in the hall behind the old station. Bring the plans along, and the key.";
const DELETE: &str = "delete the whole text";
const REPLACE: &str = "write only hi there";

fn note(case: Case) -> Case {
    case.titled("Note")
}

#[test]
fn whoever_empties_or_writes_over_a_long_text_is_asked() {
    let body = |keys: &str| note(key(keys, Role::TextArea, "Body").holding(LONG));
    let typed = typing(Role::TextArea, "Body", "Hi").holding(LONG);
    let rows = [
        ("backspace", body("backspace").with_selected(LONG), DELETE),
        ("delete", body("delete").with_selected(LONG), DELETE),
        (
            "emptied",
            note(set(Role::TextArea, "Body", "").holding(LONG)),
            DELETE,
        ),
        (
            "one word instead",
            note(set(Role::TextArea, "Body", "Hi there").holding(LONG)),
            REPLACE,
        ),
        (
            "every word taken out",
            note(case(Action::Replace {
                control: ID,
                old: LONG.into(),
                new: String::new(),
            }))
            .with(Control {
                value: Some(LONG.into()),
                ..control(Role::TextArea, "Body")
            }),
            DELETE,
        ),
        ("one word over it", note(typed.with_selected(LONG)), REPLACE),
    ];
    let clicks = rows.map(|(what, case, order)| (Deletes, click_on(what, case, order)));
    are_asked(clicks.into());
}

#[test]
fn the_question_shows_the_text() {
    let emptied = note(set(Role::TextArea, "Body", "").holding(LONG));
    let question = asked(&emptied.said(DELETE)).expect("it is asked");
    let wording = question.wording();
    assert_eq!(wording.title, "Delete this text?");
    assert_eq!(wording.yes, "Delete");
    assert!(
        wording.about.contains("behind the old station"),
        "{}",
        wording.about
    );
}

#[test]
fn everyday_writing_is_not_asked_about() {
    let rewritten = LONG.replace("five", "six").replace("plans", "drawings");
    let field = |text: &str| set(Role::TextArea, "Body", text).holding(LONG);
    let body = |keys: &str| key(keys, Role::TextArea, "Body").holding(LONG);
    let more = format!("{LONG} See you there.");
    let clicks: Vec<Click> = vec![
        click_on(
            "rewritten",
            note(field(&rewritten)),
            "at six, and the drawings",
        ),
        click_on(
            "more of it",
            note(field(&more)),
            "add that we see each other there",
        ),
        click_on(
            "a word",
            note(body("backspace").with_selected("old")),
            "take the word old out",
        ),
        click_on(
            "a letter",
            note(body("backspace")),
            "take the last letter out",
        ),
        click_on(
            "the search field",
            set(Role::TextField, "Search", "").holding(LONG),
            "empty the search",
        ),
        click_on(
            "a short text",
            note(set(Role::TextArea, "Body", "").holding("Milk, bread")),
            "empty it",
        ),
    ];
    for click in clicks {
        for order in [None, Some(click.order)] {
            let case = match order {
                Some(order) => click.case.clone().said(order),
                None => click.case.clone(),
            };
            let title = asked(&case).map(|it| it.title);
            assert_eq!(title, None, "{} {order:?}", click.what);
        }
    }
    // It only goes somewhere else.
    let cut = note(body("main x").with_selected(LONG)).said("move this paragraph to the end");
    assert!(asked(&cut).is_none());
}
