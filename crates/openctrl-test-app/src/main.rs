//! One window with one text field. Reports as JSON lines what reaches it, never the text itself.
//!
//! Events: `focused` when typing would go into the field, `changed` with the number of characters in it, and `full_screen`
//! when `--full-screen` was given and the change is complete. With `--tone` it plays a quiet tone until it ends.
//!
//! With `--controls` the window has one of every kind of control instead, and every event names the control that it is about.
//! `--many` adds 200 buttons, `--ticking` a text that never rests, `--sheet` an empty area to draw in, and `--movable` lets the
//! window change its size.
//!
//! With `--stage` it shows when each picture of it was drawn, for tests that record it, see `stage.rs`. `--plain` shows one color
//! instead, `--everywhere` covers the whole display, and `--beeps` plays a quiet beep now and then.

#[cfg(target_os = "macos")]
mod controls;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
mod stage;

fn main() {
    #[cfg(target_os = "macos")]
    {
        let wants = |wanted: &str| std::env::args().any(|arg| arg == wanted);
        if wants("--controls") {
            controls::run(controls::Wishes {
                many: wants("--many"),
                ticking: wants("--ticking"),
                movable: wants("--movable"),
                sheet: wants("--sheet"),
            });
        } else if wants("--stage") {
            stage::run(stage::Wishes {
                plain: wants("--plain"),
                everywhere: wants("--everywhere"),
                beeps: wants("--beeps"),
            });
        } else {
            mac::run(wants("--full-screen"), wants("--tone"));
        }
    }

    #[cfg(not(target_os = "macos"))]
    eprintln!("The test app runs only on macOS so far.");
}
