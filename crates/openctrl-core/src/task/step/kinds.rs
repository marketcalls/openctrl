//! What kind of step one is, as far as the step itself and the list tell.

use super::*;

/// Whether it can do more than show, open or read something. Only then it can be a second time too much.
pub(crate) fn can_commit(action: &Action) -> bool {
    match action {
        Action::OpenApp(_)
        | Action::OpenUrl(_)
        | Action::OpenFolder(_)
        | Action::FocusWindow(_)
        | Action::Arrange(..)
        | Action::Adjust(_)
        | Action::Photograph(..)
        | Action::Hover(_)
        | Action::Scroll { .. }
        | Action::Select(..)
        | Action::ShowMenu(_)
        | Action::ReadText(_)
        | Action::WaitFor(..) => false,
        Action::CloseApp(_)
        | Action::EndApp(_)
        | Action::Press(_)
        | Action::Also(_)
        | Action::DoubleClick(_)
        | Action::RightClick(_)
        | Action::SetValue(..)
        | Action::Replace { .. }
        | Action::Menu(_)
        | Action::Drag { .. }
        | Action::Draw(..)
        | Action::Type(..)
        | Action::Key(..)
        | Action::ClickAt { .. }
        | Action::DragAt { .. } => true,
    }
}

/// Whether this step should finish something, such as a form. If that needs no yes, only the name of the button tells.
pub(super) fn finishes(action: &Action, look: &Look, risky: bool) -> bool {
    const FINISH: [&str; 14] = [
        "add", "apply", "book", "confirm", "create", "done", "finish", "ok", "register", "reserve",
        "save", "schedule", "submit", "update",
    ];
    let is_named_so = |control: &Control| {
        let first = control.name.split_whitespace().next().unwrap_or_default();
        FINISH.iter().any(|name| first.eq_ignore_ascii_case(name))
    };
    match action {
        Action::Press(id) => risky || control(look, *id).is_some_and(is_named_so),
        Action::Key(..) if drafts::only_breaks_a_line(action, look) => false,
        Action::DoubleClick(_) | Action::Key(..) | Action::Menu(_) | Action::ClickAt { .. } => {
            risky
        }
        _ => false,
    }
}

/// Whether a text in this field is one for somebody, or stands in something that was opened. In a form nothing goes out by it.
pub(super) fn is_for_a_message(control: &Control) -> bool {
    const NAMES: [&str; 5] = ["message", "messages", "reply", "chat", "comment"];
    let words = words_of(&control.name);
    control.role == Role::TextArea || words.iter().any(|word| NAMES.contains(&word.as_str()))
}

/// A chat in a list, a tab, a link
pub(super) fn opens_something(control: &Control) -> bool {
    let is_entry = matches!(
        control.role,
        Role::Row | Role::Cell | Role::Link | Role::Tab
    );
    is_entry || control.in_list
}

/// Whether the page should go on to its next part. "Next" also turns pages, so whoever only waits for it learns nothing.
pub(super) fn goes_on(action: &Action, look: &Look) -> bool {
    let Action::Press(id) = action else {
        return false;
    };
    let name = control(look, *id).map(|it| it.name.to_lowercase());
    let name = name.unwrap_or_default();
    let first = name.split_whitespace().next().unwrap_or_default();
    ["next", "continue", "proceed"].contains(&first) || ["go on", "forward"].contains(&name.trim())
}

/// Whether nothing is different after it, so that nothing is missing if it did not work.
pub(super) fn only_looks(action: &Action) -> bool {
    matches!(
        action,
        Action::ReadText(_) | Action::WaitFor(..) | Action::Hover(_)
    )
}

/// No window shows what was copied, and few show that something was saved.
pub(super) fn copies_or_saves(action: &Action, look: &Look) -> bool {
    let copies = |name: &str| {
        let first = name.split_whitespace().next().unwrap_or_default();
        first.eq_ignore_ascii_case("copy")
    };
    match action {
        Action::Key(_, keys) => {
            let alone = keys.main && !keys.alt && !keys.shift && !keys.other;
            alone && ["c", "s"].contains(&keys.key.as_str())
        }
        Action::Menu(names) => names
            .last()
            .is_some_and(|name| copies(name) || name.trim().eq_ignore_ascii_case("save")),
        // A button that saves a form says so on the page, or something is wrong with the form.
        Action::Press(id) => control(look, *id).is_some_and(|control| copies(&control.name)),
        _ => false,
    }
}

/// Whether it puts something on the clipboard, and nothing else. "Copy to Folder…" opens a window.
pub(super) fn copies(action: &Action) -> bool {
    match action {
        Action::Key(_, keys) => {
            let alone = keys.main && !keys.alt && !keys.shift && !keys.other;
            alone && ["c", "x"].contains(&keys.key.as_str())
        }
        Action::Menu(names) => (names.last())
            .is_some_and(|name| ["copy", "cut"].contains(&name.trim().to_lowercase().as_str())),
        _ => false,
    }
}

/// Whether an app that hangs may still do it later, all at once.
pub(super) fn commits_late(action: &Action) -> bool {
    matches!(
        action,
        Action::Press(_)
            | Action::Also(_)
            | Action::DoubleClick(_)
            | Action::ClickAt { .. }
            | Action::DragAt { .. }
            | Action::Menu(_)
            | Action::Key(..)
            | Action::Drag { .. }
            | Action::Draw(..)
            | Action::CloseApp(_)
    )
}
