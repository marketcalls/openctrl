//! What the words after `openctrl-bench` mean, and whether the benchmark may run in this account.

use crate::jobs::JOBS;
use crate::task::{App, Open, Task};
use crate::tasks::{TASKS, named};
use std::path::PathBuf;

pub const HELP: &str = "\
Use: openctrl-bench run OPENCTRL [--task NAME]... [--whole-jobs] [--runs NUMBER] [--without-rest] [--use-my-own-account]
     openctrl-bench prove
     openctrl-bench show NAME
     openctrl-bench step1 OPENCTRL TEST_APP SECONDS_TO_MEASURE

run     Lets openctrl do the tasks, and writes raw results and a summary into bench-results/.
        OPENCTRL is the program of a benchmark build.
        --task NAME           only this task; can be given several times
        --whole-jobs          the second list: jobs with many steps, up to 12 minutes each. Better in YOLO mode, in which
                              openctrl asks nothing
        --runs NUMBER         runs per task, 5 by default
        --without-rest        does not measure memory and processor at rest, which takes 5 minutes
        --use-my-own-account  runs in an account that was not made for it, but only the tasks that need no other app
                              than the file manager: name them with --task
prove   Shows for every task that its check refuses wrong results. Needs no screen and no openctrl.
show    Shows the test page of a task, and prints what the page tells the runner. It ends with Control + C.";

/// The short name of an account that was made for the benchmark.
pub const ACCOUNT: &str = "openctrl-bench";

#[derive(Debug)]
pub enum Command {
    Run(Options),
    Prove,
    /// The address of a test page, to look at it without openctrl.
    Show(&'static str),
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
            ("show", [name]) => {
                let task = named(name).ok_or_else(|| format!("There is no task {name}"))?;
                let page = task.open.iter().find_map(|open| match open {
                    Open::Page(path) => Some(*path),
                    _ => None,
                });
                let page = page.ok_or_else(|| format!("The task {name} has no page"))?;
                Ok(Command::Show(page))
            }
            ("show", _) => Err("show needs the name of one task".into()),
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
                    tasks.push(named(name).ok_or_else(|| format!("There is no task {name}"))?);
                }
                "--whole-jobs" => tasks.extend(&JOBS),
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

/// Nobody keeps any work there.
pub fn is_made_for_it(account: Option<&str>) -> bool {
    account == Some(ACCOUNT)
}

/// The benchmark works with real apps and closes them without saving, so it keeps away from a person's own files and mail.
pub fn may_run_in(account: Option<&str>, options: &Options) -> Result<(), String> {
    if options.own_account || is_made_for_it(account) {
        return Ok(());
    }
    Err(format!(
        "This account was not made for the benchmark. It takes over the keyboard, works with real apps and closes them without \
         saving. Please make an account with the name {ACCOUNT} and start it there: docs/benchmarks/README.md shows how. If \
         you want it in this account all the same, add --use-my-own-account. Then it runs only the tasks that need no other \
         app than the file manager."
    ))
}

/// macOS keeps the windows of an app for its next start. A task needs the app without them, and then they are lost for good.
/// Nobody can see from outside whether there are any, so in the account of a person no app is started at all.
pub fn keeps_windows_in(account: Option<&str>, tasks: &[&Task]) -> Result<(), String> {
    let is_harmless = |task: &&&Task| task.apps().iter().all(|app| *app == App::Files);
    if is_made_for_it(account) || tasks.iter().all(|task| is_harmless(&task)) {
        return Ok(());
    }
    let harmless = TASKS.iter().filter(|task| is_harmless(&task));
    let harmless: Vec<_> = harmless.map(|task| format!("--task {}", task.id)).collect();
    Err(format!(
        "In this account, the benchmark runs only the tasks that need no other app than the file manager. For all others it \
         starts the browser, the text editor and other apps without their last windows, and macOS would then forget the \
         windows that you still had open there. Please add {}. All tasks run in an account with the name {ACCOUNT}: \
         docs/benchmarks/README.md shows how.",
        harmless.join(" ")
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
    fn the_whole_jobs_run_only_when_they_are_named() {
        let names = |words| {
            let options = run(words).unwrap();
            options.tasks.iter().map(|it| it.id).collect::<Vec<_>>()
        };
        let jobs: Vec<_> = JOBS.iter().map(|job| job.id).collect();
        assert_eq!(names("run ./openctrl --whole-jobs"), jobs);
        assert!(
            jobs.iter()
                .all(|job| !names("run ./openctrl").contains(job))
        );
        assert_eq!(names("run ./openctrl --task make-page"), ["make-page"]);
    }

    #[test]
    fn a_run_can_be_made_smaller() {
        let options = run("run --runs 2 --task add-up ./openctrl --task open-app --without-rest");
        let options = options.unwrap();
        let tasks: Vec<_> = options.tasks.iter().map(|task| task.id).collect();
        assert_eq!(tasks, ["add-up", "open-app"]);
        assert_eq!((options.runs, options.rest), (2, false));
    }

    #[test]
    fn the_page_of_a_task_can_be_shown_alone() {
        for (name, page) in [("make-page", "/trial"), ("sort-list", "/offers")] {
            match Command::read(&["show", name]) {
                Ok(Command::Show(path)) => assert_eq!(path, page),
                other => panic!("{other:?}"),
            }
        }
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
            ("show", "show needs the name of one task"),
            ("show add-up book-train", "show needs the name of one task"),
            ("show tidy-up", "There is no task tidy-up"),
            ("show rename-file", "The task rename-file has no page"),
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

    /// Someone quit the browser as told, with 30 pages that would come back at its next start.
    #[test]
    fn nobody_loses_the_windows_that_were_open_in_their_own_account() {
        let refused = |account, words: &str| {
            let options = run(words).unwrap();
            keeps_windows_in(account, &options.tasks).err()
        };
        let everything = "run ./openctrl --use-my-own-account";
        assert_eq!(refused(Some(ACCOUNT), everything), None);
        for account in [Some("sam"), None] {
            let why = refused(account, everything).unwrap();
            // It says what does work, and that really works.
            let (_, tasks) = why.split_once("Please add ").unwrap();
            let (tasks, _) = tasks.split_once(". All tasks").unwrap();
            assert_eq!(
                tasks,
                "--task rename-file --task make-folders --task move-files"
            );
            let harmless = format!("{everything} {tasks}");
            assert_eq!(refused(account, &harmless), None);
            let one_more = format!("{harmless} --task add-line");
            assert!(refused(account, &one_more).is_some());
        }
    }

    /// Also the apps that are not open at the start: openctrl opens them itself.
    #[test]
    fn a_task_names_every_app_that_it_opens() {
        let apps = |id| {
            let task = TASKS.iter().find(|task| task.id == id).unwrap();
            Vec::from_iter(task.apps())
        };
        assert_eq!(apps("open-page"), [App::Browser]);
        assert_eq!(apps("open-app"), [App::Calculator, App::TextEditor]);
        assert_eq!(apps("export-pdf"), [App::PictureViewer]);
        assert_eq!(apps("rename-by-list"), [App::Files, App::TextEditor]);
        assert_eq!(apps("move-files"), [App::Files]);
    }
}
