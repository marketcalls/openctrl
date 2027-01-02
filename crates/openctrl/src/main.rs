//! The app: connects the bar with what carries out a command.
// Without this, Windows opens a black console window next to the bar.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(all(
    any(target_os = "macos", target_os = "windows"),
    any(test, feature = "benchmark")
))]
mod benchmark;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod clip;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod decisions;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod draft;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod ears;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod ending;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod engine;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod face;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod fault;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod films;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod hint;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod home;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod job;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod learned;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod models;
#[cfg(target_os = "macos")]
mod permissions;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod pictures;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod purse;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod running;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod services;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod slides;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod speech_page;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod speech_service;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod start;
#[cfg(test)]
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod stories;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod system;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod tools;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod update;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod voice;

#[cfg(any(target_os = "macos", target_os = "windows"))]
use job::Tools;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use openctrl_desktop::link::{Listener, Place};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use running::Begin;

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn main() -> std::process::ExitCode {
    use start::Start;
    // This program once more, which only recognizes speech. It has no window and must not touch anything of the app.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|it| it == openctrl_speech::HELPER)
    {
        openctrl_speech::helper_main();
        return std::process::ExitCode::SUCCESS;
    }
    let no_update = update::Before::default();
    let start = Start::read(std::env::args().skip(1));
    // Never the app itself: whoever closes the terminal would end it.
    #[cfg(target_os = "windows")]
    if matches!(
        start,
        Err(_) | Ok(Start::Tell(_) | Start::Permissions { .. })
    ) {
        openctrl_desktop::windows::terminal::print_where_it_was_started();
    }
    match start {
        // This is how tests start it, next to the openctrl that the person uses.
        Ok(Start::App(options)) if options.events => run(options, None, no_update, || {}),
        // Before anything else, and without the line, so that the one in the right place can start.
        #[cfg(target_os = "macos")]
        Ok(Start::App(_)) if let Some(found) = openctrl_update::not_installed() => {
            openctrl_ui::say(hint::not_installed(found));
        }
        Ok(Start::App(options)) => match Place::usual().map(|place| running::begin(&place)) {
            Ok(Begin::Shown) => {}
            Ok(Begin::Older) => openctrl_ui::say(hint::OLDER_RUNS),
            Ok(Begin::Alone(line)) => run(options, Some(line), no_update, || {}),
            Ok(Begin::Unknown) | Err(_) => run(options, None, no_update, || {}),
        },
        Ok(Start::UpdateFailed(options, before) | Start::Again(options, before)) => {
            run(options, None, before, || {});
        }
        Ok(Start::Updated(options, before, folder)) => {
            // Without its sign, the old version takes its place again. So this is not worth more than a line in the log.
            let signs = openctrl_update::Signs::begin(&folder);
            run(options, None, before, || {
                if let Err(error) = signs.and_then(openctrl_update::Signs::ready) {
                    eprintln!("openctrl could not tell the old version that it runs: {error}");
                }
            });
        }
        #[cfg(feature = "benchmark")]
        Ok(Start::Benchmark { options, forget }) => return benchmark::run(options, forget),
        #[cfg(target_os = "macos")]
        Ok(Start::Permissions { watch }) => permissions::run(watch),
        #[cfg(target_os = "windows")]
        Ok(Start::Permissions { .. }) => println!("Windows needs no permission for this."),
        Ok(Start::Tell(answer)) => println!("{answer}"),
        Err(problem) => {
            eprintln!("{problem}\n{}", start::HELP);
            return std::process::ExitCode::FAILURE;
        }
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn run(
    options: openctrl_ui::Options,
    line: Option<Listener>,
    before: update::Before,
    ready: impl FnOnce() + 'static,
) {
    let folder = system::settings_folder();
    let computer = this_computer(&folder);
    let models = models();
    let tools = tools::RealTools::new(folder.clone())
        .with_pictures(&system::large_folder())
        .with_speech(models.clone())
        .with_screenshots()
        .with_tidy_slides();
    let (pictures, films) = (tools.pictures(), tools.recorder());
    let engine = engine::LocalEngine::new(computer.clone(), tools);
    let updater = update::Releases::new(&folder, before);
    let last_agent = services::LastAgent::default();
    let (home, ears) = home_and_ears(folder, last_agent.clone(), computer, models, films.clone());
    // Beside the openctrl that the person uses, a test must not start another one.
    if !options.events {
        let (listens, works) = (ears.is_wanted(), engine.works());
        fault::starts_anew(fault::RAN, pictures::give_back_in_time, move || {
            fault::start_the_next(listens.load(std::sync::atomic::Ordering::Relaxed), works());
        });
    }
    let (start_again, started_again) = futures::channel::mpsc::unbounded();
    let agents = engine.agents(last_agent, move || {
        let _ = start_again.unbounded_send(()); // the app is about to end
    });
    std::thread::spawn(move || {
        let line = line.map_or_else(
            || Place::usual().map(|place| running::wait_for_line(&place)),
            Ok,
        );
        match line {
            Ok(line) => std::sync::Arc::new(agents).serve(&line),
            Err(error) => eprintln!("openctrl cannot be reached by coding agents: {error}"),
        }
    });
    let parts = openctrl_ui::Parts {
        engine,
        home,
        updater,
        ears,
        pictures,
        films,
    };
    #[cfg(target_os = "windows")]
    openctrl_ui::takes_part_with(openctrl_desktop::windows::take_part);
    openctrl_ui::run(options, parts, started_again, ready);
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn this_computer(folder: &std::path::Path) -> system::ThisComputer {
    system::ThisComputer {
        spoken: speech_service::language_before(folder),
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn models() -> models::Models {
    let store = openctrl_speech::Store::new(system::speech_folder())
        .with_packed(system::packed_speech_folder());
    models::Models::new(store)
}

/// The settings load and delete the models that the ears use.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn home_and_ears(
    folder: std::path::PathBuf,
    last_agent: services::LastAgent,
    computer: system::ThisComputer,
    models: models::Models,
    films: std::sync::Arc<films::Films>,
) -> (home::FileHome<system::ThisComputer>, ears::RealEars) {
    let (ears, orders) = ears::RealEars::start(
        folder.clone(),
        models.clone(),
        computer.spoken.clone(),
        films.clone(),
    );
    let hears = orders.clone();
    films.when_one_begins(move || hears.look());
    let speech = speech_page::SpeechPage::new(models, orders);
    let home = home::FileHome::new(folder, computer, last_agent, speech, films);
    (home, ears)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn main() {
    eprintln!("openctrl runs only on macOS and Windows so far.");
}
