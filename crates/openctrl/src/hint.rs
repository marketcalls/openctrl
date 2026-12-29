//! What a person reads if openctrl was opened where or when it cannot run.

#[cfg(target_os = "macos")]
use openctrl_ui::Help;
use openctrl_ui::Hint;

/// The person has opened a new version, and would believe that the old one is the new one. Nobody ends that one from here, because
/// it may be in the middle of a task.
pub const OLDER_RUNS: Hint = Hint {
    title: "An older openctrl is still running",
    text: if cfg!(target_os = "macos") {
        "Quit it in the menu bar, then open this one again."
    } else {
        "Quit it with its icon next to the clock, then open this one again."
    },
    help: None,
    close: "Close",
};

/// It runs from the downloaded file. Whatever is set up there is of no use after the next start of the computer, because then
/// nothing opens openctrl any more, and the line for a coding agent leads nowhere.
#[cfg(target_os = "macos")]
pub fn not_installed(found: openctrl_update::NotInstalled) -> Hint {
    let show = |app: std::path::PathBuf| Help {
        label: "Show it in the Finder",
        press: Box::new(move || {
            let finder = std::process::Command::new("/usr/bin/open")
                .arg("-R")
                .arg(&app)
                .spawn();
            if let Err(error) = finder {
                eprintln!("openctrl could not show its file: {error}");
            }
        }),
    };
    Hint {
        title: "openctrl is not installed yet",
        text: "Drag it to Applications and open it there.",
        help: found.app.map(show),
        close: "Quit",
    }
}
