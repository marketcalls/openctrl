//! Runs the benchmark, or proves that its checks can be trusted.

use openctrl_bench::jobs::{JOBS, MADE};
use openctrl_bench::options::{Command, HELP};
use openctrl_bench::prove::prove;
use openctrl_bench::server::{Received, Server};
use openctrl_bench::tasks::TASKS;
use std::process::ExitCode;
use std::time::Duration;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let done = match Command::read(&words) {
        Ok(Command::Prove) => prove_checks(),
        Ok(Command::Show(page)) => show(page).map_err(|error| error.to_string()),
        #[cfg(target_os = "macos")]
        Ok(Command::Run(options)) => mac::run(&options),
        #[cfg(target_os = "macos")]
        Ok(Command::Step1 {
            openctrl,
            test_app,
            seconds,
        }) => mac::step1(&openctrl, &test_app, seconds),
        #[cfg(not(target_os = "macos"))]
        Ok(_) => Err("This runs only on macOS so far.".into()),
        Err(problem) => {
            eprintln!("{problem}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

/// Until someone ends the program.
fn show(page: &str) -> std::io::Result<()> {
    let server = Server::start()?;
    server.begin(1);
    if let Some(home) = std::env::home_dir() {
        server.show_made(&home.join("openctrl-projects").join(MADE));
    }
    println!("http://{}{page}", server.address());
    let mut known = 0;
    loop {
        let received = server.received();
        for Received { what, .. } in &received[known..] {
            println!("{what:?}");
        }
        known = received.len();
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn prove_checks() -> Result<(), String> {
    let folder = std::env::temp_dir().join(format!("openctrl-bench-prove-{}", std::process::id()));
    let prove = |tasks| prove(tasks, &folder).map_err(|error| error.to_string());
    let proofs = [prove(&TASKS)?, prove(&JOBS)?].concat();
    for proof in &proofs {
        println!(
            "{}: accepts the right result, refuses {} wrong ones",
            proof.task,
            proof.refused.len()
        );
        for wrong in &proof.refused {
            println!("  refused: {wrong}");
        }
        for problem in &proof.problems {
            println!("  PROBLEM: {problem}");
        }
    }
    let bad = proofs.iter().filter(|proof| !proof.problems.is_empty());
    match bad.count() {
        0 => {
            println!("All {} checks can be trusted.", proofs.len());
            Ok(())
        }
        bad => Err(format!("{bad} checks cannot be trusted.")),
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use openctrl_bench::mac::{Mac, account, hardware, private, system};
    use openctrl_bench::openctrl::Openctrl;
    use openctrl_bench::options::{Options, is_made_for_it, keeps_windows_in, may_run_in};
    use openctrl_bench::report::{Setup, date, summary};
    use openctrl_bench::results::Results;
    use openctrl_bench::runner::{End, Limits, Runner, Subject, plan};
    use openctrl_bench::step1::{HEADER, measure};
    use openctrl_bench::world::World;
    use std::path::Path;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

    const AT_REST: Duration = Duration::from_secs(5 * 60);
    /// Before a task starts, nothing on the screen moves for this long.
    const CALM: Duration = Duration::from_millis(500);

    pub fn step1(openctrl: &Path, test_app: &Path, seconds: u64) -> Result<(), String> {
        let run = measure(openctrl, test_app, Duration::from_secs(seconds));
        println!("{HEADER}\n{}", run.map_err(|error| error.to_string())?);
        Ok(())
    }

    pub fn run(options: &Options) -> Result<(), String> {
        let account = account();
        may_run_in(account.as_deref(), options)?;
        keeps_windows_in(account.as_deref(), &options.tasks)?;
        let system = Mac::new(is_made_for_it(account.as_deref()))?;
        run_here(options, system).map_err(|error| error.to_string())
    }

    fn run_here(options: &Options, mac: Mac) -> Outcome<()> {
        let private = private();
        let home = std::env::home_dir().ok_or("This account has no home folder.")?;
        let mut world = World::new(&home.join("openctrl-bench-files"), mac, CALM)?;
        world.watch_projects(&home.join("openctrl-projects"));
        world.watch_documents(&home.join("Documents"));
        let mut app = Openctrl::new(&options.openctrl);
        println!("Please do not touch the keyboard or the mouse until this is over.");
        let version = app.try_out()?;
        let rest = match options.rest {
            true => Some(app.rest(AT_REST)?),
            false => None,
        };
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let setup = Setup {
            date: date(seconds),
            hardware: hardware(),
            system: system(),
            version: version.map_or("version not reported".into(), |name| private.check(&name)),
            app_mb: app.size_mb()?,
            asks: app.asks(),
            rest,
            runs_per_task: options.runs,
            planned_runs: plan(&options.tasks, options.runs).len(),
        };
        let name = format!("{}-{seconds}", setup.date);
        let mut results = Results::begin(Path::new("bench-results"), &name, &setup)?;
        let mut runner = Runner {
            world,
            app,
            limits: Limits::REAL,
            private,
        };
        let mut runs = Vec::new();
        let mut each = |run: &openctrl_bench::runner::Run| {
            runs.push(run.clone());
            println!(
                "{} of {}: {}, {:?}, {:?}",
                runs.len(),
                setup.planned_runs,
                run.task,
                run.kind,
                run.verdict
            );
            results.add(run)
        };
        let end = runner.benchmark(&options.tasks, options.runs, &mut each)?;
        let written = results.finish(&summary(&setup, &options.tasks, &runs))?;
        println!("The summary is in {}", written.display());
        match end {
            End::Complete => Ok(()),
            End::Disturbed => Err(
                "Stopped: three runs in a row could not be measured. The summary says why.".into(),
            ),
            End::Opened(app) => Err(format!(
                "Stopped: someone opened {0} while the benchmark was running. It was left as it is, with everything in it. \
                 Please save your work, close {0} and start again.",
                app.title()
            )
            .into()),
        }
    }
}
