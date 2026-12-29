//! What openctrl says if the control that it needs cannot have the keyboard.

use openctrl_core::screen::Trouble;

/// Only names, and never what is in a field.
pub fn no_focus(name: &str, other: &str) -> Trouble {
    let quoted = |name: &str| match name.trim() {
        "" => "A control without a name".into(),
        name => format!("\u{201c}{name}\u{201d}"),
    };
    let (name, other) = (quoted(name), quoted(other));
    Trouble::Failed(format!(
        "{name} cannot have the keyboard. {other} has it. Name that one instead."
    ))
}
