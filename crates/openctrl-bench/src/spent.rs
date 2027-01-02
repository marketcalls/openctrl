//! Where the time of an order goes, by the clock of openctrl itself: waiting for the AI, waiting for words that never come, and each
//! stretch until the first step. The runner cannot see that from outside. What openctrl says here counts for no result.

use crate::percentile;
use crate::runner::{Run, Verdict};
use crate::said::Said;
use serde::{Deserialize, Serialize};
use std::fmt::Write;
use std::time::Duration;

/// Of one run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Spent {
    /// Without the time in which openctrl carried out the steps that were there already.
    pub ai_ms: u64,
    /// Requests that brought nothing but the word that the task is done.
    pub only_done: u32,
    /// How often openctrl waited until some words are there, and how often they never came.
    pub waits: u32,
    pub vain_waits: u32,
    pub vain_ms: u64,
    pub first: FirstStep,
}

/// The stretches until the first step, one after the other. One that there was not is nothing, and its time belongs to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct FirstStep {
    /// From the last word that somebody said until all of them were there. The runner types, so it never has this one.
    pub hears_ms: Option<u64>,
    /// Until the first look at the screen
    pub begins_ms: Option<u64>,
    /// Until the request to the AI goes out
    pub looks_ms: Option<u64>,
    /// Until the first step of the AI is there
    pub thinks_ms: Option<u64>,
    /// Until something happens on the screen
    pub acts_ms: Option<u64>,
    /// The step came from the AI, also if that had begun to think while somebody still spoke. Then there is no time for it here.
    pub with_ai: bool,
}

impl Spent {
    pub fn hear(&mut self, said: &Said) {
        match *said {
            Said::AiCall {
                waited_ms,
                only_done,
                ..
            } => {
                self.ai_ms += waited_ms;
                self.only_done += u32::from(only_done);
            }
            Said::Waited { ms, in_vain } => {
                self.waits += 1;
                if in_vain {
                    self.vain_waits += 1;
                    self.vain_ms += ms;
                }
            }
            Said::Finished { first, .. } => self.first = first.unwrap_or_default(),
            _ => {}
        }
    }
}

const WAITS_HEAD: &str = "\
| Runs | Waited for the AI | For each run | Calls that brought only “done” | Waits for words | In vain | Time of those |
|---|---|---|---|---|---|---|";

const STRETCHES_HEAD: &str = "\
| Runs | Until it looks at the screen | Until it asks the AI | Until its first step | Until it acts | Without an AI, all of it |
|---|---|---|---|---|---|";

/// A part of the summary. Nothing if openctrl told none of this, as versions before 0.4.0 do not.
pub fn section(kinds: &[(&str, Vec<&Run>)]) -> String {
    let all = || kinds.iter().flat_map(|(_, runs)| runs);
    if all().all(|run| run.spent == Spent::default()) {
        return String::new();
    }
    let mut text = format!(
        "\n## Where the time goes\n\nBy the clock of openctrl itself. Waiting for the AI is without the time in which steps of \
         the same reply were carried out.\n\n{WAITS_HEAD}\n"
    );
    for (title, runs) in kinds {
        text += &waits(title, runs);
    }
    let _ = write!(
        text,
        "\nThe stretches until the first step, one after the other, in correct runs. Half of them took no longer. \
         The last column has the runs whose first step needed no AI, and the others have the rest.\n\n{STRETCHES_HEAD}\n"
    );
    for (title, runs) in kinds {
        text += &stretches(title, runs);
    }
    text
}

fn waits(title: &str, runs: &[&Run]) -> String {
    let runs: Vec<_> = (runs.iter())
        .filter(|run| run.verdict != Verdict::NotMeasured)
        .collect();
    let sum = |value: fn(&Run) -> u64| runs.iter().map(|run| value(run)).sum::<u64>();
    let ai_ms = sum(|run| run.spent.ai_ms);
    let each = ai_ms.checked_div(runs.len() as u64);
    format!(
        "| {title} | {} | {} | {} of {} | {} | {} | {} |\n",
        seconds(ai_ms),
        each.map_or("–".into(), seconds),
        sum(|run| run.spent.only_done.into()),
        sum(|run| run.ai_calls.into()),
        sum(|run| run.spent.waits.into()),
        sum(|run| run.spent.vain_waits.into()),
        seconds(sum(|run| run.spent.vain_ms)),
    )
}

fn stretches(title: &str, runs: &[&Run]) -> String {
    let correct = (runs.iter()).filter(|run| run.verdict == Verdict::Correct);
    let (with_ai, without): (Vec<_>, Vec<_>) = correct
        .map(|run| run.spent.first)
        .partition(|first: &FirstStep| first.with_ai);
    let half = |runs: &[FirstStep], stretch: fn(&FirstStep) -> Option<u64>| {
        let times = runs.iter().filter_map(stretch);
        let times: Vec<_> = times.map(Duration::from_millis).collect();
        match times.is_empty() {
            true => "–".into(),
            false => seconds(percentile(&times, 50.0).as_millis() as u64),
        }
    };
    format!(
        "| {title} | {} | {} | {} | {} | {} |\n",
        half(&with_ai, |first| first.begins_ms),
        half(&with_ai, |first| first.looks_ms),
        half(&with_ai, |first| first.thinks_ms),
        half(&with_ai, |first| first.acts_ms),
        half(&without, |first| {
            Some(first.begins_ms.unwrap_or_default() + first.acts_ms?)
        }),
    )
}

fn seconds(ms: u64) -> String {
    format!("{:.2} s", ms as f64 / 1_000.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::Kind;
    use crate::tasks::TASKS;

    fn said(line: &str) -> Said {
        Said::read(line).unwrap_or_else(|| panic!("not understood: {line}"))
    }

    fn run(verdict: Verdict, lines: &[&str]) -> Run {
        let mut run = Run::new(&TASKS[0], Kind::First, 1);
        run.verdict = verdict;
        for line in lines {
            run.spent.hear(&said(line));
        }
        run.ai_calls = 2;
        run
    }

    fn told() -> Run {
        run(
            Verdict::Correct,
            &[
                r#"{"event":"ai_call","model":"m-1","sent_tokens":1,"known_tokens":0,"received_tokens":1,"waited_ms":1800,"only_done":false}"#,
                r#"{"event":"waited","ms":700,"in_vain":false}"#,
                r#"{"event":"waited","ms":10000,"in_vain":true}"#,
                r#"{"event":"ai_call","model":"m-1","sent_tokens":1,"known_tokens":0,"received_tokens":1,"waited_ms":700,"only_done":true}"#,
                r#"{"event":"finished","outcome":"done","first":{"begins_ms":4,"looks_ms":120,"thinks_ms":1500,"acts_ms":30,"with_ai":true}}"#,
            ],
        )
    }

    #[test]
    fn known_waits_give_exactly_these_times() {
        let expected = Spent {
            ai_ms: 2_500,
            only_done: 1,
            waits: 2,
            vain_waits: 1,
            vain_ms: 10_000,
            first: FirstStep {
                hears_ms: None,
                begins_ms: Some(4),
                looks_ms: Some(120),
                thinks_ms: Some(1_500),
                acts_ms: Some(30),
                with_ai: true,
            },
        };
        assert_eq!(told().spent, expected);
    }

    #[test]
    fn the_summary_shows_them_for_each_kind_of_run() {
        let disturbed = Run {
            verdict: Verdict::NotMeasured,
            ..told()
        };
        // Quick, and wrong: that is no first step to be proud of.
        let quick = r#"{"event":"finished","outcome":"done","first":{"begins_ms":0,"looks_ms":10,"thinks_ms":20,"acts_ms":0,"with_ai":true}}"#;
        let (one, wrong) = (told(), run(Verdict::Failed, &[quick]));
        let text = section(&[
            ("First time", vec![&one, &wrong, &disturbed]),
            ("Repeated", vec![]),
        ]);
        for row in [
            "| First time | 2.50 s | 1.25 s | 1 of 4 | 2 | 1 | 10.00 s |",
            "| First time | 0.00 s | 0.12 s | 1.50 s | 0.03 s | – |",
            "| Repeated | 0.00 s | – | 0 of 0 | 0 | 0 | 0.00 s |",
            "| Repeated | – | – | – | – | – |",
        ] {
            assert!(text.contains(row), "{row} is missing:\n{text}");
        }
    }

    /// Without an AI, the whole time until something happens is in the last stretch. Beside orders with one, that would look like a
    /// long wait before the steps of the AI are carried out.
    #[test]
    fn an_order_without_an_ai_stands_in_a_column_of_its_own() {
        let without = |first: &str| {
            let line = format!(r#"{{"event":"finished","outcome":"done","first":{{{first}}}}}"#);
            run(Verdict::Correct, &[&line])
        };
        let opens = without(r#""acts_ms":90"#);
        let learned = without(r#""begins_ms":10,"acts_ms":300"#);
        let text = section(&[
            ("First time", vec![&told(), &opens, &learned, &opens]),
            ("Repeated", vec![&learned]),
        ]);
        for row in [
            "| First time | 0.00 s | 0.12 s | 1.50 s | 0.03 s | 0.09 s |",
            "| Repeated | – | – | – | – | 0.31 s |",
        ] {
            assert!(text.contains(row), "{row} is missing:\n{text}");
        }
    }

    /// It thought while somebody still spoke. So nobody waited for it, and it was used all the same.
    #[test]
    fn an_order_for_which_the_ai_thought_early_is_none_without_an_ai() {
        let early = r#"{"event":"finished","outcome":"done","first":{"hears_ms":900,"begins_ms":5,"acts_ms":80,"with_ai":true}}"#;
        let text = section(&[("First time", vec![&run(Verdict::Correct, &[early])])]);
        let row = "| First time | 0.01 s | – | – | 0.08 s | – |";
        assert!(text.contains(row), "{row} is missing:\n{text}");
    }

    /// The app of today is measured against versions that do not know these events.
    #[test]
    fn a_version_that_tells_nothing_of_it_gets_no_table_of_zeros() {
        let old = run(
            Verdict::Correct,
            &[
                r#"{"event":"ai_call","model":"m-1","sent_tokens":1,"known_tokens":0,"received_tokens":1}"#,
                r#"{"event":"finished","outcome":"done"}"#,
            ],
        );
        assert_eq!(old.spent, Spent::default());
        assert_eq!(section(&[("First time", vec![&old])]), "");
    }
}
