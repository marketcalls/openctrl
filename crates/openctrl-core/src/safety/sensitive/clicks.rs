//! Everyday clicks in two tables: those that safe mode has to ask about, and those that it must not. Both are tests, because a
//! question too many is as wrong as one too few. Whoever adds a word or a rule runs both.

use super::super::case::*;
use super::super::{Told, Verdict, asked_anyway};
use super::Sensitive;
use crate::safety::{Question, Unasked};
use crate::task::can_commit;

mod access;
mod english;
mod languages;
mod moves;
mod pays;
mod sends;
mod texts;
mod wording;

/// A click, and what the person said that led to it.
pub struct Click {
    what: String,
    case: Case,
    order: &'static str,
}

pub fn click_on(what: &str, case: Case, order: &'static str) -> Click {
    Click {
        what: what.into(),
        case,
        order,
    }
}

/// What the person has to answer in safe mode. An order is no answer, so the step is judged without it as well.
pub fn asked(case: &Case) -> Option<Question> {
    let judge = |told: &Told| case.rules.judge(&case.action, &case.target, told);
    let question = match judge(&case.told) {
        Verdict::Ask(question) => question,
        Verdict::Go(_) if can_commit(&case.action) => asked_anyway(judge, &case.told)?,
        Verdict::Go(_) | Verdict::Never(_) => return None,
    };
    let is_asked = question.settled(true, &case.told).is_none();
    is_asked.then_some(question)
}

/// Said by nobody, ordered, wanted by a coding agent, and ordered after a text from outside was read.
fn in_every_way(click: &Click) -> [(&'static str, Case); 4] {
    let case = || click.case.clone();
    [
        ("plain", case()),
        ("ordered", case().said(click.order)),
        ("agent", case().agent()),
        ("after reading", case().said(click.order).after_reading()),
    ]
}

/// Each of them is asked about as this kind, in every way. YOLO mode does it without a question once it was ordered.
pub fn are_asked(clicks: Vec<(Sensitive, Click)>) {
    let mut wrong = Vec::new();
    for (kind, click) in &clicks {
        for (way, case) in in_every_way(click) {
            let is_closed = matches!(case.verdict(), Verdict::Never(_));
            let found = asked(&case).and_then(|it| it.sensitive_for(&case.told));
            if found != Some(*kind) && !(is_closed && way == "agent") {
                wrong.push(format!("{} ({way}): {found:?}, not {kind:?}", click.what));
            }
        }
        if let Some(why) = left_out(&click.case.clone().said(click.order)) {
            wrong.push(format!("{} (YOLO mode): left out, {why}", click.what));
        }
    }
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
}

/// None of them is asked about, in any way, and YOLO mode does it without a question, too.
pub fn are_not_asked(clicks: Vec<Click>) {
    let mut wrong = Vec::new();
    for click in &clicks {
        for (way, case) in in_every_way(click) {
            if let Some(question) = asked(&case) {
                wrong.push(format!("{} ({way}): {}", click.what, question.title));
            }
        }
        if let Some(why) = left_out(&click.case.clone().said(click.order)) {
            wrong.push(format!("{} (YOLO mode): left out, {why}", click.what));
        }
    }
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
}

pub fn left_out(case: &Case) -> Option<String> {
    match case.verdict() {
        Verdict::Ask(question) => match question.settled(false, &case.told) {
            Some(Unasked::LeftOut(why)) => Some(why),
            _ => None,
        },
        Verdict::Never(why) => Some(why),
        Verdict::Go(_) => None,
    }
}
