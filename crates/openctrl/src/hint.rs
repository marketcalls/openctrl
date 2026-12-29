//! What a person reads if openctrl was opened where or when it cannot run.

use openctrl_ui::Hint;

/// It runs from the downloaded file. Whatever is set up there is of no use after the next start of the computer, because then
/// nothing opens openctrl any more, and the line for a coding agent leads nowhere.
#[cfg(target_os = "macos")]
pub fn not_installed(found: openctrl_update::NotInstalled) -> Hint {
    let show = |app: std::path::PathBuf| -> (&'static str, Box<dyn Fn()>) {
        let show = move || {
            let finder = std::process::Command::new("/usr/bin/open")
                .arg("-R")
                .arg(&app)
                .spawn();
            if let Err(error) = finder {
                eprintln!("openctrl could not show its file: {error}");
            }
        };
        ("Show it in the Finder", Box::new(show))
    };
    Hint {
        title: "openctrl is not installed yet",
        text: "Drag it to Applications and open it there.",
        help: found.app.map(show),
        close: "Quit",
    }
}
