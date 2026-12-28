//! The same icon and version as openctrl.exe, with the name of the helper.

#[path = "../openctrl/build.rs"]
mod program;

fn main() -> impl std::process::Termination {
    program::main()
}
