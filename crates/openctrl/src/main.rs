//! The app. So far a plain test window, and a look at what macOS allows.

#[cfg(target_os = "macos")]
mod permissions;
#[cfg(target_os = "macos")]
mod start;

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    use start::Start;
    match Start::read(std::env::args().skip(1)) {
        Ok(Start::App(options)) => openctrl_ui::run(options),
        Ok(Start::Permissions { watch }) => permissions::run(watch),
        Err(problem) => {
            eprintln!("{problem}\n{}", start::HELP);
            return std::process::ExitCode::FAILURE;
        }
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("openctrl runs only on macOS so far.");
}
