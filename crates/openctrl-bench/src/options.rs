//! What the words after `openctrl-bench` mean, and whether the benchmark may run in this account.

use crate::task::Task;
use crate::tasks::TASKS;
use std::path::PathBuf;

pub const HELP: &str = "\
Use: openctrl-bench run OPENCTRL [--task NAME]... [--runs NUMBER] [--without-rest] [--use-my-own-account]
     openctrl-bench prove
     openctrl-bench step1 OPENCTRL TEST_APP SECONDS_TO_MEASURE

run     Lets openctrl do the tasks, and writes raw results and a summary into bench-results/.
        OPENCTRL is the program of a benchmark build.
        --task NAME           only this task; can be given several times
        --runs NUMBER         runs per task, 5 by default
        --without-rest        does not measure memory and processor at rest, which takes 5 minutes
        --use-my-own-account  runs in an account that was not made for it
prove   Shows for every task that its check refuses wrong results. Needs no screen and no openctrl.";

/// The short name of an account that was made for the benchmark.
pub const ACCOUNT: &str = "openctrl-bench";

#[derive(Debug)]
pub enum Command {
    Run(Options),
    Prove,
    Step1 {
        openctrl: PathBuf,
        test_app: PathBuf,
        seconds: u64,
    },
}

#[derive(Debug)]
pub struct Options {
    pub openctrl: PathBuf,
    pub tasks: Vec<&'static Task>,
    pub runs: u32,
    pub rest: bool,
    pub own_account: bool,
}

impl Command {
    pub fn read(words: &[&str]) -> Result<Command, String> {
        let (first, rest) = words.split_first().ok_or("Nothing to do")?;
        match (*first, rest) {
            ("run", rest) => Options::read(rest).map(Command::Run),
            ("prove", []) => Ok(Command::Prove),
            ("prove", [word, ..]) => Err(format!("Unknown: {word}")),
            ("step1", rest) => {
                let needs = "step1 needs OPENCTRL TEST_APP SECONDS_TO_MEASURE";
                let [openctrl, test_app, seconds] = rest else {
                    return Err(needs.into());
                };
                Ok(Command::Step1 {
                    openctrl: openctrl.into(),
                    test_app: test_app.into(),
                    seconds: seconds.parse().map_err(|_| needs)?,
                })
            }
            (word, _) => Err(format!("Unknown: {word}")),
        }
    }
}

const MOST_RUNS: u32 = 100;

impl Options {
    fn read(words: &[&str]) -> Result<Options, String> {
        let mut openctrl = None;
        let mut tasks = Vec::new();
        let (mut runs, mut rest, mut own_account) = (5, true, false);
        let mut words = words.iter();
        while let Some(word) = words.next() {
            match *word {
                "--task" => {
                    let name = words.next().ok_or("--task needs a name")?;
                    let task = TASKS.iter().find(|task| task.id == *name);
                    tasks.push(task.ok_or_else(|| format!("There is no task {name}"))?);
                }
                "--runs" => {
                    let number = words.next().and_then(|number| number.parse().ok());
                    let number = number.filter(|number| (1..=MOST_RUNS).contains(number));
                    let needs = || format!("--runs needs a number from 1 to {MOST_RUNS}");
                    runs = number.ok_or_else(needs)?;
                }
                "--without-rest" => rest = false,
                "--use-my-own-account" => own_account = true,
                word if word.starts_with('-') || openctrl.is_some() => {
                    return Err(format!("Unknown: {word}"));
                }
                word => openctrl = Some(PathBuf::from(word)),
            }
        }
        if tasks.is_empty() {
            tasks.extend(&TASKS);
        }
        Ok(Options {
            openctrl: openctrl.ok_or("The program of openctrl is missing")?,
            tasks,
            runs,
            rest,
            own_account,
        })
    }
}

/// The benchmark works with real apps and closes them without saving, so it keeps away from a person's own files and mail.
pub fn may_run_in(account: Option<&str>, options: &Options) -> Result<(), String> {
    if options.own_account || account == Some(ACCOUNT) {
        return Ok(());
    }
    Err(format!(
        "This account was not made for the benchmark. It takes over the keyboard, works with real apps and closes them without \
         saving. Please make an account with the name {ACCOUNT} and start it there: docs/benchmarks/README.md shows how. If \
         you want it in this account all the same, add --use-my-own-account."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(words: &str) -> Result<Options, String> {
        let words: Vec<_> = words.split_whitespace().collect();
        match Command::read(&words)? {
            Command::Run(options) => Ok(options),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_plain_run_does_everything_in_an_account_of_its_own() {
        let options = run("run ./openctrl").unwrap();
        assert_eq!(options.openctrl, PathBuf::from("./openctrl"));
        assert_eq!((options.tasks.len(), options.runs), (20, 5));
        assert!(options.rest && !options.own_account);
    }

    #[test]
    fn a_run_can_be_made_smaller() {
        let options = run("run --runs 2 --task add-up ./openctrl --task open-app --without-rest");
        let options = options.unwrap();
        let tasks: Vec<_> = options.tasks.iter().map(|task| task.id).collect();
        assert_eq!(tasks, ["add-up", "open-app"]);
        assert_eq!((options.runs, options.rest), (2, false));
    }

    /// A mistyped word must not start something that takes over the keyboard.
    #[test]
    fn a_typing_mistake_starts_nothing() {
        for (words, problem) in [
            ("", "Nothing to do"),
            ("walk", "Unknown: walk"),
            ("run", "The program of openctrl is missing"),
            ("run ./openctrl --rusn 5", "Unknown: --rusn"),
            ("run ./openctrl ./other", "Unknown: ./other"),
            ("run ./openctrl --task", "--task needs a name"),
            ("run ./openctrl --task tidy-up", "There is no task tidy-up"),
            (
                "run ./openctrl --runs many",
                "--runs needs a number from 1 to 100",
            ),
            (
                "run ./openctrl --runs 0",
                "--runs needs a number from 1 to 100",
            ),
            ("prove it", "Unknown: it"),
            (
                "step1 ./openctrl",
                "step1 needs OPENCTRL TEST_APP SECONDS_TO_MEASURE",
            ),
        ] {
            let words: Vec<_> = words.split_whitespace().collect();
            assert_eq!(Command::read(&words).unwrap_err(), problem);
        }
    }

    #[test]
    fn it_runs_in_no_other_account_unless_someone_wants_that() {
        let plain = run("run ./openctrl").unwrap();
        assert!(may_run_in(Some(ACCOUNT), &plain).is_ok());
        for account in [Some("sam"), Some("openctrl-bench-2"), Some(""), None] {
            let refused = may_run_in(account, &plain).unwrap_err();
            assert!(refused.contains("--use-my-own-account"), "{refused}");
        }
        let wanted = run("run ./openctrl --use-my-own-account").unwrap();
        assert!(may_run_in(Some("sam"), &wanted).is_ok());
    }
}
