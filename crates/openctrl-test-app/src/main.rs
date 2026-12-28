//! One window with one text field. Reports as JSON lines what reaches it, never the text itself.
//!
//! Events: `focused` when typing would go into the field, `changed` with the number of characters in it, and `full_screen`
//! when `--full-screen` was given and the change is complete.

#[cfg(target_os = "macos")]
mod mac;

fn main() {
    #[cfg(target_os = "macos")]
    mac::run(std::env::args().any(|arg| arg == "--full-screen"));

    #[cfg(not(target_os = "macos"))]
    eprintln!("The test app runs only on macOS so far.");
}
