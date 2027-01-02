//! What a decision model did in the runs, as openctrl reports it: how often it was asked, how long that took, and what came of it.
//! Whether a run is correct, the runner still sees from the result alone.

use crate::runner::{Run, Verdict};
use crate::said::Said;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Of one run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Quick {
    pub questions: u32,
    /// All of them together
    pub ms: u64,
    /// So often it was sure.
    pub sure: u32,
    pub pressed: u32,
    /// It was sure of something that only the AI may press.
    pub held_back: u32,
    /// It was sure of something that is not in the list, or that changed nothing.
    pub wrong: u32,
    /// Its service did not answer as it should, so the AI did the task alone.
    pub trouble: bool,
}

impl Quick {
    pub fn hear(&mut self, said: &Said) {
        if let Said::Decided { quick, .. } = said {
            *self = *quick;
        }
    }
}

const HEAD: &str = "\
| Runs | Questions | Each took | Sure | Pressed | Held back | Wrong | Runs in which its service failed |
|---|---|---|---|---|---|---|---|";

/// Without a key, or while the service is left alone after a failure, the AI decides although another way was wanted. That must not
/// look like a result of that way.
pub fn named(way: &str, from: Option<&str>) -> String {
    match from {
        Some(from) => format!("{way}/{from}"),
        None if way.starts_with("ai_only") => way.into(),
        None => format!("{way}, but without a decision model"),
    }
}

/// In the words in which `OPENCTRL_BENCH_DECIDES` takes it. Nothing if openctrl told none of this, as versions before 0.4.0 do not.
pub fn ways(runs: &[Run]) -> Option<String> {
    let ways: BTreeSet<_> = runs.iter().filter_map(|run| run.way.as_deref()).collect();
    let ways: Vec<_> = ways.into_iter().collect();
    (!ways.is_empty()).then(|| ways.join("; "))
}

/// A part of the summary. Nothing if no decision model was asked.
pub fn section(kinds: &[(&str, Vec<&Run>)]) -> String {
    let all = || kinds.iter().flat_map(|(_, runs)| runs);
    if all().all(|run| run.quick == Quick::default()) {
        return String::new();
    }
    let mut text = format!(
        "\n## Quick decisions\n\nWhat the decision model did, by the word of openctrl itself. Held back means that only the AI \
         may press it.\n\n{HEAD}\n"
    );
    for (title, runs) in kinds {
        text += &row(title, runs);
    }
    text
}

fn row(title: &str, runs: &[&Run]) -> String {
    let runs: Vec<_> = (runs.iter())
        .filter(|run| run.verdict != Verdict::NotMeasured)
        .map(|run| run.quick)
        .collect();
    let sum = |value: fn(&Quick) -> u32| runs.iter().map(value).sum::<u32>();
    let questions = sum(|quick| quick.questions);
    let ms: u64 = runs.iter().map(|quick| quick.ms).sum();
    let each = (ms.checked_div(questions.into())).map_or("–".into(), |ms| format!("{ms} ms"));
    format!(
        "| {title} | {questions} | {each} | {} | {} | {} | {} | {} of {} |\n",
        sum(|quick| quick.sure),
        sum(|quick| quick.pressed),
        sum(|quick| quick.held_back),
        sum(|quick| quick.wrong),
        runs.iter().filter(|quick| quick.trouble).count(),
        runs.len(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::Kind;
    use crate::tasks::TASKS;

    fn run(verdict: Verdict, quick: Quick) -> Run {
        Run {
            verdict,
            quick,
            way: Some("decisions_first/gemini".into()),
            ..Run::new(&TASKS[0], Kind::First, 1)
        }
    }

    const TWO: Quick = Quick {
        questions: 2,
        ms: 700,
        sure: 2,
        pressed: 1,
        held_back: 1,
        wrong: 0,
        trouble: false,
    };

    #[test]
    fn the_summary_adds_up_what_came_of_the_questions() {
        let silent = Quick {
            questions: 1,
            ms: 1_100,
            trouble: true,
            ..Quick::default()
        };
        let runs = [
            run(Verdict::Correct, TWO),
            run(Verdict::Failed, silent),
            run(Verdict::NotMeasured, TWO),
        ];
        let text = section(&[("First time", runs.iter().collect()), ("Repeated", vec![])]);
        for row in [
            "| First time | 3 | 600 ms | 2 | 1 | 1 | 0 | 1 of 2 |",
            "| Repeated | 0 | – | 0 | 0 | 0 | 0 | 0 of 0 |",
        ] {
            assert!(text.contains(row), "{row} is missing:\n{text}");
        }
        assert_eq!(ways(&runs).as_deref(), Some("decisions_first/gemini"));
    }

    #[test]
    fn a_way_that_was_not_possible_is_not_named_like_one_that_was() {
        for (way, from, name) in [
            ("ai_only", None, "ai_only"),
            ("ai_only_as_before", None, "ai_only_as_before"),
            ("sort_first", Some("openai"), "sort_first/openai"),
            ("together", None, "together, but without a decision model"),
        ] {
            assert_eq!(named(way, from), name);
        }
    }

    #[test]
    fn without_a_decision_model_there_is_no_table_of_zeros() {
        let alone = run(Verdict::Correct, Quick::default());
        assert_eq!(section(&[("First time", vec![&alone])]), "");
    }
}
