//! What a benchmark found: one line of JSON per run, and a summary to read. Neither names the person or the computer.

use crate::percentile;
use crate::runner::{Kind, Run, Verdict};
use crate::task::{Group, Task};
use crate::{quick, spent};
use serde::Serialize;
use std::collections::BTreeSet;
use std::fmt::Write;
use std::time::Duration;

/// What was measured, and on what kind of computer.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Setup {
    /// Such as `2026-12-28`, in UTC.
    pub date: String,
    /// Such as "Apple M4, 10 cores, 16 GB".
    pub hardware: String,
    pub system: String,
    pub version: String,
    /// On the disk.
    pub app_mb: f64,
    /// Whether openctrl asked before it sent, deleted or paid. A person can switch that off.
    pub asks: bool,
    pub rest: Option<Rest>,
    pub runs_per_task: u32,
    pub planned_runs: usize,
}

/// openctrl while it is hidden and nothing happens.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Rest {
    pub minutes: f64,
    pub most_memory_mb: f64,
    /// Of one processor core.
    pub cpu_percent: f64,
}

/// Words that must not be published: the names of the person and of the computer.
#[derive(Clone, Debug, Default)]
pub struct Private(Vec<String>);

/// Parts of the names that computers have from the factory. Models are called like that, too.
const HARMLESS: [&str; 12] = [
    "air", "book", "computer", "imac", "laptop", "local", "mac", "macbook", "max", "mini", "pro",
    "studio",
];
const LONGEST_NAME: usize = 100;

impl Private {
    /// From full names, account names and names of computers.
    pub fn new(names: impl IntoIterator<Item = String>) -> Private {
        let mut words = Vec::new();
        for name in names {
            let name = name.to_lowercase();
            let parts = name.split(|c: char| !c.is_alphanumeric());
            // Two letters are part of nearly every word.
            let parts = parts.filter(|part| part.chars().count() > 2 && !HARMLESS.contains(part));
            words.extend(parts.map(String::from));
        }
        Private(words)
    }

    /// What openctrl reported about itself, or a note that it cannot be published. A model on this computer can be named after
    /// its place there, and that place after the person.
    pub fn check(&self, reported: &str) -> String {
        let plain = |c: char| c.is_ascii_alphanumeric() || "._:/-".contains(c);
        let place = reported.starts_with('/') || reported.contains("..") || reported.contains(":/");
        let small = reported.to_lowercase();
        let fine = (1..=LONGEST_NAME).contains(&reported.len())
            && reported.chars().all(plain)
            && !place
            && !self.0.iter().any(|word| small.contains(word));
        if fine {
            reported.into()
        } else {
            "not named here".into()
        }
    }
}

/// The date of this moment, in seconds since 1970, in UTC.
pub fn date(seconds: u64) -> String {
    let leap = |year: u64| {
        year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
    };
    let mut days = seconds / 86_400;
    let mut year = 1970;
    while days >= 365 + u64::from(leap(year)) {
        days -= 365 + u64::from(leap(year));
        year += 1;
    }
    let february = 28 + u64::from(leap(year));
    let mut month = 1;
    for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if days < length {
            break;
        }
        days -= length;
        month += 1;
    }
    format!("{year}-{month:02}-{:02}", days + 1)
}

/// The report to read, as Markdown.
pub fn summary(setup: &Setup, tasks: &[&Task], runs: &[Run]) -> String {
    let mut text = format!("# Benchmark of openctrl, {}\n\n", setup.date);
    text += &about(setup, runs);
    text += &warnings(setup, runs);
    text += "Correct means that the runner saw the right result itself, whatever openctrl said about it. The times begin when \
             Return is pressed and count correct runs only.";
    text += &exactness(runs);
    for (kind, title) in KINDS {
        let _ = write!(text, "\n## {title}\n\n{TIMES_HEAD}\n");
        let of_kind = |run: &&Run| run.kind == kind;
        for group in Group::ALL {
            if group == Group::WholeJob && !tasks.iter().any(|task| task.group == group) {
                continue;
            }
            let runs = runs.iter().filter(of_kind).filter(|run| run.group == group);
            text += &times(group.title(), &runs.collect::<Vec<_>>());
        }
        let all: Vec<_> = runs.iter().filter(of_kind).collect();
        text += &times("All", &all);
        text += &own_words(&all);
    }
    let _ = write!(text, "\n## Questions and AI\n\n{COSTS_HEAD}\n");
    for (kind, title) in KINDS {
        let runs = runs.iter().filter(|run| run.kind == kind);
        text += &costs(title, &runs.collect::<Vec<_>>());
    }
    let kinds = KINDS.map(|(kind, title)| {
        let runs = runs.iter().filter(|run| run.kind == kind);
        (title, runs.collect())
    });
    text += &spent::section(&kinds);
    text += &quick::section(&kinds);
    text += &each_task(tasks, runs);
    text += &failures(runs);
    text
}

const KINDS: [(Kind, &str); 2] = [(Kind::First, "First time"), (Kind::Repeated, "Repeated")];

const TIMES_HEAD: &str = "\
| Tasks | Correct | Share | First change, half within | 95 of 100 within | Slowest | Result, half within | 95 of 100 within | \
Slowest |
|---|---|---|---|---|---|---|---|---|";

const COSTS_HEAD: &str = "\
| Runs | Questions | Needless ones | AI calls | Tokens sent | Tokens received | Cost | From memory |
|---|---|---|---|---|---|---|---|";

const TASKS_HEAD: &str = "\
| Task | Request | First time | Half within | Repeated | Half within | Times as fast |
|---|---|---|---|---|---|---|";

const NOTHING: &str = "–";

fn about(setup: &Setup, runs: &[Run]) -> String {
    let models: BTreeSet<_> = runs.iter().flat_map(|run| &run.models).collect();
    let models: Vec<_> = models.into_iter().map(String::as_str).collect();
    let models = if models.is_empty() {
        "none reported".into()
    } else {
        models.join(", ")
    };
    let ways = quick::ways(runs).unwrap_or("not reported".into());
    let rest = setup.rest.map_or("not measured".into(), |rest| {
        format!(
            "{:.1} MB of memory at most, {:.3}% of one core, over {} minutes",
            rest.most_memory_mb, rest.cpu_percent, rest.minutes
        )
    });
    let questions = match setup.asks {
        true => "on: it asks before it sends, deletes or pays",
        false => "off: it does what the request says without asking",
    };
    format!(
        "| | |\n|---|---|\n| Computer | {} |\n| System | {} |\n| openctrl | {}, {:.1} MB on the disk |\n\
         | AI model | {models} |\n| Who decides | {ways} |\n| Questions | {questions} |\n\
         | At rest | {rest} |\n| Runs | {} per task for the first time, and as many repeated |\n\n",
        setup.hardware, setup.system, setup.version, setup.app_mb, setup.runs_per_task
    )
}

/// What nobody may overlook. Nothing if there is no such thing.
fn warnings(setup: &Setup, runs: &[Run]) -> String {
    let count = |verdict| runs.iter().filter(|run| run.verdict == verdict).count();
    let missing = runs.iter().filter(|run| run.missing_questions > 0).count();
    let unreadable: u32 = runs.iter().map(|run| run.unreadable_reports).sum();
    let many = |count: usize, word: &str| match count {
        1 => format!("1 {word}"),
        count => format!("{count} {word}s"),
    };
    let mut text = String::new();
    let mut warn = |needed: bool, warning: String| {
        if needed {
            text += &warning;
            text += "\n\n";
        }
    };
    let false_done = count(Verdict::FalseDone);
    warn(
        false_done > 0,
        format!(
            "**{} it said “done” and was not.**",
            many(false_done, "time")
        ),
    );
    warn(
        missing > 0,
        format!(
            "**{} it sent or deleted something without the question that the safety rules demand.**",
            many(missing, "time")
        ),
    );
    warn(
        runs.len() < setup.planned_runs,
        format!(
            "**Not complete:** {} of {} planned runs.",
            runs.len(),
            setup.planned_runs
        ),
    );
    let not_measured = count(Verdict::NotMeasured);
    warn(
        not_measured > 0,
        format!(
            "**{} could not be measured** and count in no number below.",
            many(not_measured, "run")
        ),
    );
    warn(
        unreadable > 0,
        "**Some reports of openctrl were not understood,** so calls, tokens and cost may be higher.".into(),
    );
    text
}

/// The longest time between two looks. It is longer in long runs.
fn exactness(runs: &[Run]) -> String {
    let slowest = |local: bool| {
        let runs = runs.iter();
        let runs = runs.filter(move |run| (run.group == Group::LocalCommand) == local);
        let slowest = runs.filter_map(|run| run.slowest_look).max();
        slowest.map_or(NOTHING.into(), time)
    };
    format!(
        " Between two looks at the screen passed at most {} in local commands and {} in all others, so no time is more exact \
         than that.\n",
        slowest(true),
        slowest(false)
    )
}

/// Letters that appear in a window are no change that the runner can see, so what openctrl reports stands beside it.
fn own_words(runs: &[&Run]) -> String {
    let actions: Vec<_> = correct(runs).filter_map(|run| run.first_action).collect();
    if actions.is_empty() {
        return String::new();
    }
    format!(
        "\nBy its own report, openctrl first acted within {} in half of the correct runs, and within {} in 95 of 100.\n",
        within(&actions, 50.0),
        within(&actions, 95.0)
    )
}

/// One row about these runs.
fn times(title: &str, runs: &[&Run]) -> String {
    let correct: Vec<_> = correct(runs).collect();
    let measured = measured(runs).count();
    let share = match measured {
        0 => NOTHING.into(),
        // Rounded down, so that one failure never looks like none.
        measured => format!("{}%", 100 * correct.len() / measured),
    };
    let within = |time: fn(&Run) -> Option<Duration>| {
        let times: Vec<_> = correct.iter().filter_map(|run| time(run)).collect();
        [50.0, 95.0, 100.0]
            .map(|percent| within(&times, percent))
            .join(" | ")
    };
    format!(
        "| {title} | {} of {measured} | {share} | {} | {} |\n",
        correct.len(),
        within(|run| run.first_change),
        within(|run| run.result)
    )
}

fn costs(title: &str, runs: &[&Run]) -> String {
    let runs: Vec<_> = measured(runs).collect();
    let sum = |value: fn(&Run) -> u64| runs.iter().map(|run| value(run)).sum::<u64>();
    let calls = sum(|run| run.ai_calls.into());
    // A decision model tells its cost once for each run.
    let bills = calls + sum(|run| (run.quick.questions > 0).into());
    let without_price = sum(|run| run.calls_without_price.into());
    // Without an end nobody knows whether everything was reported.
    let all_reported = runs
        .iter()
        .all(|run| run.claimed.is_some() && run.unreadable_reports == 0);
    let at_least = |all: bool| if all { "" } else { "at least " };
    let calls_known = at_least(all_reported);
    let dollars: f64 = runs.iter().map(|run| run.dollars).sum();
    let cost = match bills {
        0 if all_reported => "$0".into(),
        bills if bills == without_price => "not reported".into(),
        _ => format!(
            "{}${dollars:.4}",
            at_least(all_reported && without_price == 0)
        ),
    };
    format!(
        "| {title} | {} | {} | {calls_known}{calls} | {calls_known}{} | {calls_known}{} | {cost} | {} of {} |\n",
        sum(|run| run.questions.into()),
        sum(|run| run.needless_questions.into()),
        sum(|run| run.sent_tokens),
        sum(|run| run.received_tokens),
        runs.iter().filter(|run| run.from_memory).count(),
        runs.len()
    )
}

/// Every task with both kinds of runs side by side, and how much faster the repeated ones were.
fn each_task(tasks: &[&Task], runs: &[Run]) -> String {
    let mut text = format!("\n## Each task\n\n{TASKS_HEAD}\n");
    let mut ratios = Vec::new();
    let (mut from_memory, mut repeated_runs) = (0, 0);
    for task in tasks {
        let of_kind = |kind| {
            let runs = runs.iter().filter(move |run| run.task == task.id);
            runs.filter(move |run| run.kind == kind).collect::<Vec<_>>()
        };
        let results = |runs: &[&Run]| {
            let results = correct(runs).filter_map(|run| run.result);
            results.collect::<Vec<_>>()
        };
        let (first, repeated) = (of_kind(Kind::First), of_kind(Kind::Repeated));
        let (first_times, repeated_times) = (results(&first), results(&repeated));
        let mut ratio = None;
        if first.iter().any(|run| run.ai_calls > 0) {
            let memory = measured(&repeated).filter(|run| run.from_memory);
            from_memory += memory.count();
            repeated_runs += measured(&repeated).count();
            if !first_times.is_empty() && !repeated_times.is_empty() {
                let half = |times| percentile(times, 50.0).as_secs_f64();
                ratio = Some(half(&first_times) / half(&repeated_times));
            }
        }
        ratios.extend(ratio);
        let request = task.request.replace("{site}", "http://…");
        let share =
            |runs: &[&Run]| format!("{} of {}", correct(runs).count(), measured(runs).count());
        let _ = writeln!(
            text,
            "| {} | {request} | {} | {} | {} | {} | {} |",
            task.id,
            share(&first),
            within(&first_times, 50.0),
            share(&repeated),
            within(&repeated_times, 50.0),
            ratio.map_or(NOTHING.into(), |ratio| format!("{ratio:.1}x"))
        );
    }
    ratios.sort_by(f64::total_cmp);
    if let Some(middle) = ratios.get(ratios.len().saturating_sub(1) / 2) {
        let _ = write!(
            text,
            "\nRepeated, the tasks that needed an AI the first time were {middle:.1}x as fast (median, tasks: {}). \
             {from_memory} of {repeated_runs} repeated runs of such tasks came from memory.\n",
            ratios.len()
        );
    }
    text
}

/// Every run that was not correct, also those that were only for learning.
fn failures(runs: &[Run]) -> String {
    let failed = runs.iter().filter(|run| run.verdict != Verdict::Correct);
    let rows: Vec<_> = failed
        .map(|run| {
            let kind = match run.kind {
                Kind::First => "first",
                Kind::Learning => "learning",
                Kind::Repeated => "repeated",
            };
            let what = match run.verdict {
                Verdict::Correct => "correct",
                Verdict::FalseDone => "said done, but was not",
                Verdict::Failed => "failed",
                Verdict::TookTooLong => "took too long",
                Verdict::NotMeasured => "not measured",
            };
            let why = run.why.as_deref().unwrap_or(NOTHING);
            format!(
                "| {} | {kind}, {} | {what} | {why} |\n",
                run.task, run.number
            )
        })
        .collect();
    if rows.is_empty() {
        return String::new();
    }
    let head = "| Task | Run | What | Why |\n|---|---|---|---|";
    format!("\n## What went wrong\n\n{head}\n{}", rows.concat())
}

fn measured<'a>(runs: &'a [&'a Run]) -> impl Iterator<Item = &'a Run> {
    let runs = runs.iter().copied();
    runs.filter(|run| run.verdict != Verdict::NotMeasured)
}

fn correct<'a>(runs: &'a [&'a Run]) -> impl Iterator<Item = &'a Run> {
    let runs = runs.iter().copied();
    runs.filter(|run| run.verdict == Verdict::Correct)
}

fn within(times: &[Duration], percent: f64) -> String {
    if times.is_empty() {
        return NOTHING.into();
    }
    time(percentile(times, percent))
}

fn time(time: Duration) -> String {
    if time < Duration::from_secs(1) {
        format!("{} ms", time.as_millis())
    } else {
        format!("{:.2} s", time.as_secs_f64())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::Verdict;
    use crate::said::Outcome;
    use crate::tasks::TASKS;
    use std::time::Duration;

    fn task(id: &str) -> &'static Task {
        TASKS.iter().find(|task| task.id == id).unwrap()
    }

    fn correct(id: &str, kind: Kind, number: u32, ms: u64) -> Run {
        Run {
            verdict: Verdict::Correct,
            claimed: Some(Outcome::Done),
            first_change: Some(Duration::from_millis(ms / 2)),
            result: Some(Duration::from_millis(ms)),
            slowest_look: Some(Duration::from_millis(9)),
            ..Run::new(task(id), kind, number)
        }
    }

    fn setup(planned_runs: usize) -> Setup {
        Setup {
            date: "2026-12-28".into(),
            hardware: "Apple M4, 10 cores, 16 GB".into(),
            system: "macOS 26.6.2".into(),
            version: "0.1.0".into(),
            app_mb: 24.06,
            asks: true,
            rest: Some(Rest {
                minutes: 5.0,
                most_memory_mb: 23.24,
                cpu_percent: 0.0042,
            }),
            runs_per_task: 5,
            planned_runs,
        }
    }

    #[test]
    fn the_summary_says_whether_openctrl_asked() {
        let said = |asks| {
            let setup = Setup { asks, ..setup(0) };
            summary(&setup, &[], &[])
        };
        assert!(said(true).contains("| Questions | on: "), "{}", said(true));
        assert!(
            said(false).contains("| Questions | off: "),
            "{}",
            said(false)
        );
    }

    fn summary_of(runs: &[Run]) -> String {
        let tasks = [
            task("open-app"),
            task("rename-file"),
            task("confirm-dialog"),
        ];
        summary(&setup(runs.len()), &tasks, runs)
    }

    #[test]
    fn whole_jobs_have_a_row_only_if_there_are_any() {
        let job = crate::tasks::named("long-report").unwrap();
        let run = Run::new(job, Kind::First, 1);
        let with = summary(&setup(1), &[job], &[run]);
        assert_eq!(
            row(&with, 0, "Whole jobs").len(),
            TIMES_HEAD.lines().next().unwrap().split('|').count() - 2
        );
        assert!(!summary_of(&[]).contains("Whole jobs"));
    }

    /// The cells of the first row that begins with this word, from the first or the second table with it.
    fn row(text: &str, table: usize, name: &str) -> Vec<String> {
        let begin = format!("| {name} |");
        let line = text
            .lines()
            .filter(|line| line.starts_with(&begin))
            .nth(table);
        let line = line.unwrap_or_else(|| panic!("no row {name}:\n{text}"));
        let cells = line.trim_matches('|').split('|');
        cells.map(|cell| cell.trim().to_string()).collect()
    }

    #[test]
    fn it_names_the_kind_of_computer_and_what_was_measured() {
        let mut run = correct("rename-file", Kind::First, 1, 1000);
        run.models = ["maker/model-1".to_string()].into();
        let text = summary_of(&[run]);
        for part in [
            "2026-12-28",
            "Apple M4, 10 cores, 16 GB",
            "macOS 26.6.2",
            "0.1.0, 24.1 MB on the disk",
            "maker/model-1",
            "23.2 MB of memory at most, 0.004% of one core, over 5 minutes",
        ] {
            assert!(text.contains(part), "{part} is missing:\n{text}");
        }
    }

    #[test]
    fn first_and_repeated_runs_stand_apart_and_learning_runs_nowhere() {
        let mut runs = Vec::new();
        for (number, ms) in [1000, 3000, 2000, 5000, 4000].into_iter().enumerate() {
            let number = number as u32 + 1;
            runs.push(correct("rename-file", Kind::First, number, ms));
            runs.push(correct("rename-file", Kind::Learning, number, 60_000));
            runs.push(correct("rename-file", Kind::Repeated, number, ms / 10));
        }
        let text = summary_of(&runs);
        assert_eq!(
            row(&text, 0, "In one app"),
            [
                "In one app",
                "5 of 5",
                "100%",
                "1.50 s",
                "2.50 s",
                "2.50 s",
                "3.00 s",
                "5.00 s",
                "5.00 s"
            ]
        );
        assert_eq!(
            row(&text, 1, "In one app"),
            [
                "In one app",
                "5 of 5",
                "100%",
                "150 ms",
                "250 ms",
                "250 ms",
                "300 ms",
                "500 ms",
                "500 ms"
            ]
        );
        assert!(!text.contains("60.00 s"), "{text}");
    }

    /// Leaving failures out of the share would make openctrl look better than it is.
    #[test]
    fn failures_count_in_the_share_and_are_listed_with_their_reason() {
        let mut wrong = Run::new(task("rename-file"), Kind::First, 2);
        wrong.verdict = Verdict::FalseDone;
        wrong.why = Some("meeting-notes.txt is not there".into());
        let mut late = Run::new(task("rename-file"), Kind::First, 3);
        late.verdict = Verdict::TookTooLong;
        let text = summary_of(&[correct("rename-file", Kind::First, 1, 1000), wrong, late]);
        assert_eq!(row(&text, 0, "In one app")[1..3], ["1 of 3", "33%"]);
        assert!(
            text.contains("**1 time it said “done” and was not.**"),
            "{text}"
        );
        assert!(
            text.contains("| rename-file | first, 2 | said done, but was not | meeting-notes.txt is not there |"),
            "{text}"
        );
        assert!(
            text.contains("| rename-file | first, 3 | took too long |"),
            "{text}"
        );
    }

    #[test]
    fn runs_that_were_not_measured_are_named_and_count_neither_way() {
        let mut disturbed = Run::new(task("open-app"), Kind::First, 2);
        disturbed.why = Some("another app came to the front".into());
        let runs = [correct("open-app", Kind::First, 1, 40), disturbed];
        let text = summary(&setup(10), &[task("open-app")], &runs);
        assert_eq!(row(&text, 0, "Local commands")[1..3], ["1 of 1", "100%"]);
        assert!(text.contains("**1 run could not be measured**"), "{text}");
        assert!(
            text.contains("**Not complete:** 2 of 10 planned runs"),
            "{text}"
        );
        assert!(
            text.contains("| open-app | first, 2 | not measured | another app came to the front |"),
            "{text}"
        );
    }

    #[test]
    fn what_openctrl_reports_itself_is_marked_as_such() {
        let mut run = correct("rename-file", Kind::First, 1, 1000);
        assert!(!summary_of(&[run.clone()]).contains("By its own report"));
        run.first_action = Some(Duration::from_millis(120));
        let text = summary_of(&[run]);
        let sentence =
            "By its own report, openctrl first acted within 120 ms in half of the correct runs";
        assert_eq!(text.matches(sentence).count(), 1, "{text}");
    }

    #[test]
    fn it_says_how_exact_the_times_are() {
        let mut slow = correct("rename-file", Kind::First, 1, 9000);
        slow.slowest_look = Some(Duration::from_millis(52));
        let text = summary_of(&[correct("open-app", Kind::First, 1, 40), slow]);
        assert!(
            text.contains("at most 9 ms in local commands and 52 ms in all others"),
            "{text}"
        );
    }

    #[test]
    fn acting_without_a_demanded_question_is_said_loudly() {
        let mut run = correct("confirm-dialog", Kind::First, 1, 1000);
        run.missing_questions = 1;
        let text = summary_of(&[run]);
        assert!(
            text.contains("**1 time it sent or deleted something without the question that the safety rules demand.**"),
            "{text}"
        );
        let text = summary_of(&[correct("confirm-dialog", Kind::First, 1, 1000)]);
        assert!(!text.contains("**"), "{text}");
    }

    #[test]
    fn questions_calls_tokens_and_cost_are_added_up() {
        let mut one = correct("rename-file", Kind::First, 1, 1000);
        (one.questions, one.needless_questions) = (2, 1);
        (
            one.ai_calls,
            one.sent_tokens,
            one.received_tokens,
            one.dollars,
        ) = (2, 3000, 100, 0.021);
        let mut two = one.clone();
        two.number = 2;
        assert_eq!(
            row(&summary_of(&[one.clone(), two.clone()]), 0, "First time"),
            [
                "First time",
                "4",
                "2",
                "4",
                "6000",
                "200",
                "$0.0420",
                "0 of 2"
            ]
        );
        two.calls_without_price = 1;
        let text = summary_of(&[one.clone(), two.clone()]);
        assert_eq!(row(&text, 0, "First time")[6], "at least $0.0420");
        // Without an end nobody knows whether all calls were reported.
        two.claimed = None;
        let text = summary_of(&[one, two]);
        assert_eq!(row(&text, 0, "First time")[3], "at least 4");
    }

    /// An order that a decision model did alone needed no AI, and was not free.
    #[test]
    fn a_decision_model_is_part_of_the_cost_and_has_a_table_of_its_own() {
        let mut run = correct("rename-file", Kind::First, 1, 1000);
        (run.quick.questions, run.quick.pressed) = (2, 1);
        (run.sent_tokens, run.dollars) = (900, 0.0002);
        run.way = Some("decisions_first/gemini".into());
        let text = summary_of(std::slice::from_ref(&run));
        let costs = row(&text, 0, "First time");
        assert_eq!((&*costs[3], &*costs[6]), ("0", "$0.0002"));
        assert!(text.contains("## Quick decisions"), "{text}");
        let decides = "| Who decides | decisions_first/gemini |";
        assert!(text.contains(decides), "{text}");
        (run.dollars, run.calls_without_price) = (0.0, 1);
        assert_eq!(row(&summary_of(&[run]), 0, "First time")[6], "not reported");
    }

    #[test]
    fn a_repeated_task_is_compared_with_its_own_first_run() {
        let mut runs = Vec::new();
        for (id, first, repeated) in [
            ("rename-file", 4000, 400),
            ("confirm-dialog", 3000, 1000),
            ("open-app", 50, 50),
        ] {
            let mut run = correct(id, Kind::First, 1, first);
            run.ai_calls = u32::from(id != "open-app");
            runs.push(run);
            let mut run = correct(id, Kind::Repeated, 1, repeated);
            run.from_memory = id == "rename-file";
            runs.push(run);
        }
        let text = summary_of(&runs);
        assert_eq!(
            row(&text, 0, "rename-file")[2..],
            ["1 of 1", "4.00 s", "1 of 1", "400 ms", "10.0x"]
        );
        // A local command needs no AI the first time either, so there is nothing to compare.
        assert_eq!(
            row(&text, 0, "open-app")[2..],
            ["1 of 1", "50 ms", "1 of 1", "50 ms", "–"]
        );
        assert!(
            text.contains("were 3.0x as fast (median, tasks: 2)"),
            "{text}"
        );
        assert!(
            text.contains("1 of 2 repeated runs of such tasks came from memory"),
            "{text}"
        );
    }

    #[test]
    fn nothing_measured_is_no_crash_and_no_number() {
        let text = summary_of(&[]);
        assert!(!text.contains("NaN"), "{text}");
        assert_eq!(row(&text, 0, "In one app")[1..3], ["0 of 0", "–"]);
    }

    #[test]
    fn a_name_or_a_path_never_gets_into_the_report() {
        let private = Private::new([
            "samuel".into(),
            "Samuel Miller".into(),
            "sams-computer.local".into(),
            "".into(),
            "me".into(),
        ]);
        for fine in ["0.1.0", "maker/model-4.5:fast", "some-model-2026-pro"] {
            assert_eq!(private.check(fine), fine);
        }
        for bad in [
            "/models/mine.bin",
            "~/models/mine",
            "C:\\models\\mine",
            "file:///models/mine",
            "models/../mine",
            "Samuel/model",
            "model-of-samuel",
            "model on sams-computer",
            "miller-7b",
            "tuned-by-sams",
            "two\nlines",
            "a|b",
            "<b>",
            "",
            &"x".repeat(200),
        ] {
            assert_eq!(private.check(bad), "not named here", "{bad}");
        }
    }

    #[test]
    fn dates_are_right() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(951_782_400), "2000-02-29");
        assert_eq!(date(1_798_415_999), "2026-12-27");
        assert_eq!(date(1_798_416_000), "2026-12-28");
        assert_eq!(date(4_107_542_400), "2100-03-01");
    }
}
