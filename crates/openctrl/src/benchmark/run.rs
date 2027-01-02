//! The app as a person starts it, with the benchmark in the place of the person.

use super::hearing::Hears;
use super::{engine, forget_tasks, way};
use crate::job::Tools;
use crate::services::LastAgent;
use crate::system::settings_folder;
use crate::tools::RealTools;
use crate::{home_and_ears, models, this_computer};
use openctrl_ui::{Events, Job, NewVersion, Options, Parts, Updater};
use std::io::{BufReader, stdin};
use std::process::ExitCode;

/// Said at every start. No other build contains these words, so they show whether a program is one that people may get.
/// `tests/who_may_answer.rs` looks for them.
const MARK: &str = "This openctrl is only for the benchmark: a program answers its questions.";

/// Coding agents cannot reach this one, because the program would let them in.
pub fn run(options: Options, forget: bool) -> ExitCode {
    eprintln!("{MARK}");
    let wanted = match way::wanted() {
        Ok(wanted) => wanted,
        Err(why) => {
            // Or it would measure another way than the one that was asked for.
            eprintln!("{why}");
            return ExitCode::FAILURE;
        }
    };
    let folder = settings_folder();
    if forget && let Err(error) = forget_tasks(&folder) {
        // Or a run would count as the first one although it was done from memory.
        eprintln!("The saved tasks of the benchmark could not be deleted: {error}");
        return ExitCode::FAILURE;
    }
    let events = Events::new(true);
    let computer = this_computer(&folder);
    let models = models();
    let tools = RealTools::new(folder.clone()).with_speech(models.clone());
    let (pictures, films) = (tools.pictures(), tools.recorder());
    let engine = engine(
        computer.clone(),
        tools,
        &folder,
        wanted,
        move |event| events.send_more(event.name(), &event.more()),
        BufReader::new(stdin()),
    );
    let (home, ears) = home_and_ears(
        folder,
        LastAgent::default(),
        computer,
        models,
        films.clone(),
    );
    let watch = engine.stopwatch();
    let ears = Hears { ears, watch };
    let (_, never) = futures::channel::mpsc::unbounded();
    let parts = Parts {
        engine,
        home,
        updater: ThisVersion,
        ears,
        pictures,
        films,
    };
    openctrl_ui::run(options, parts, never, || {});
    ExitCode::SUCCESS
}

/// What is measured must not become another version on the way.
struct ThisVersion;

impl Updater for ThisVersion {
    fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").into()
    }

    fn failed(&self) -> Option<String> {
        None
    }

    fn looked_today(&self) -> bool {
        true
    }

    fn look(&self) -> Job<Result<Option<NewVersion>, String>> {
        Box::new(|| Ok(None))
    }

    fn install(&self, _: Box<dyn Fn(u8) + Send>) -> Job<Result<(), String>> {
        Box::new(|| Err("A build for the benchmark is never updated.".into()))
    }

    fn hand_over(&self, _: bool) -> Job<()> {
        Box::new(|| {})
    }

    fn open_again(&self, _: bool) -> Job<bool> {
        Box::new(|| false)
    }

    fn open_download_page(&self) {}
}
