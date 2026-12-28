//! The app: connects the bar with what carries out a command.
// Without this, Windows opens a black console window next to the bar.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod engine;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod home;
#[cfg(target_os = "macos")]
mod permissions;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod start;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod system;

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn main() -> std::process::ExitCode {
    use start::Start;
    match Start::read(std::env::args().skip(1)) {
        Ok(Start::App(options)) => {
            let engine = engine::LocalEngine::new(system::ThisComputer);
            let home = home::FileHome::new(system::settings_folder(), system::ThisComputer);
            openctrl_ui::run(options, engine, home);
        }
        #[cfg(target_os = "macos")]
        Ok(Start::Permissions { watch }) => permissions::run(watch),
        #[cfg(target_os = "windows")]
        Ok(Start::Permissions { .. }) => println!("Windows needs no permission for this."),
        Err(problem) => {
            eprintln!("{problem}\n{}", start::HELP);
            return std::process::ExitCode::FAILURE;
        }
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn main() {
    eprintln!("openctrl runs only on macOS and Windows so far.");
}
