//! The app. So far it can only show whether macOS allows what openctrl needs.

#[cfg(target_os = "macos")]
mod permissions;

fn main() {
    #[cfg(target_os = "macos")]
    {
        let has = |name: &str| std::env::args().any(|arg| arg == name);
        if has("--permissions") {
            permissions::run(has("--watch"));
        } else {
            eprintln!("Use: openctrl --permissions [--watch]");
        }
    }
    #[cfg(not(target_os = "macos"))]
    eprintln!("openctrl runs only on macOS so far.");
}
