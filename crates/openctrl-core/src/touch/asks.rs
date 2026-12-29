//! Whether the app asks something instead of doing it at once.

use super::{BETWEEN, LOOKS};
use crate::screen::{Control, Look, Role};
use crate::task::Hands;

/// The end of everything that openctrl says about a question of an app.
pub(crate) const HOW_TO_ANSWER: &str = "Say \u{201c}click\u{201d} and the name of the button.";
pub(super) const ASKS: &str =
    "It asks something first.\nSay \u{201c}click\u{201d} and the name of the button.";

pub(super) fn in_dialog(look: &Look) -> bool {
    look.window.as_ref().is_some_and(|window| window.dialog)
}

/// Whether the app wants to know something now, such as where to save it, or still waits for the answer to what it asked before.
/// "Saved" would be wrong then, and the person may not look.
pub(super) fn asks_first(before: &Look, hands: &mut Hands) -> bool {
    asks_now(before, hands, |_| true).unwrap_or(in_dialog(before))
}

/// The same after something was put somewhere, such as whether to replace what is there. A long copy only shows how far it is.
pub(super) fn asks_about_it(before: &Look, hands: &mut Hands) -> bool {
    asks_now(before, hands, can_be_answered) == Some(true)
}

/// Whether a question has come up since `before`. Nothing if the same window is still there.
fn asks_now(before: &Look, hands: &mut Hands, is_question: fn(&Look) -> bool) -> Option<bool> {
    let shown = |look: &Look| {
        let window = look.window.as_ref();
        window.map(|window| (window.id, window.title.clone()))
    };
    let id = |look: &Look| look.window.as_ref().map(|window| window.id);
    for _ in 0..LOOKS {
        hands.desktop.settle(BETWEEN);
        let Ok(now) = hands.desktop.look_at_front(false) else {
            return Some(false);
        };
        let is_new = in_dialog(&now) && (id(&now) != id(before) || !in_dialog(before));
        if is_new && is_question(&now) {
            return Some(true);
        }
        if !is_new && shown(&now) != shown(before) {
            return Some(false); // it is saved, or another tab is there
        }
    }
    None
}

/// Whether there is more to press than what ends it. If nobody can read the buttons, it may be a question.
fn can_be_answered(look: &Look) -> bool {
    const ENDS: [&str; 5] = [
        "Stop",
        "Cancel",
        "Close window",
        "Minimize window",
        "Zoom window",
    ];
    let buttons = look.controls.iter();
    let mut buttons = buttons.filter(|it| it.role == Role::Button && it.enabled);
    let is_answer = |it: &Control| !ENDS.contains(&it.name.trim());
    buttons
        .next()
        .is_none_or(|first| is_answer(first) || buttons.any(is_answer))
}
