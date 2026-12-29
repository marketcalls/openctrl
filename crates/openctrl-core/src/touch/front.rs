//! Windows come to the front by themselves, also while somebody speaks. What they said was meant for the one before.

use super::Touch;
use super::keys::Stroke;
use crate::action::{Action, Keys};
use crate::safety::{Told, Verdict};
use crate::screen::{Control, ControlId, Look, Target};
use crate::task::Hands;

pub(crate) const IF_THIS_WINDOW: &str = "Say it once more if you mean this window.";

impl Touch {
    /// What came to the front since they began to say this, if it is not for them to say where it goes.
    ///
    /// Within the same app only a question counts, because a click or a key of their own often brings up its next window.
    pub(super) fn came_up(&self, look: &Look, told: &Told, hands: &mut Hands) -> Option<String> {
        // These look for what had its number a moment ago, and showing something does no harm.
        let is_safe = matches!(
            self,
            Touch::Numbered(..) | Touch::Move(..) | Touch::ShowNumbers | Touch::ShowGrid
        );
        let before = told.said_to.filter(|_| !is_safe)?;
        let is_new = |it: crate::screen::InFront| it.window != before.window;
        let came = match look.front.pid == before.pid {
            false => came_to_the_front(look),
            true if asks(look) && hands.desktop.in_front().is_some_and(is_new) => {
                shows_a_window(look)
            }
            true => return None,
        };
        let again = format!("{came}\n{IF_THIS_WINDOW}");
        Some(stays_closed(look, told, hands).unwrap_or(again))
    }
}

/// Why nothing would happen there the second time either, if not even Escape does something.
fn stays_closed(look: &Look, told: &Told, hands: &Hands) -> Option<String> {
    let text = |control: &Control| control.name.clone();
    let target = Target {
        app: look.front.clone(),
        window: look.window.clone(),
        around: look.controls.iter().map(text).collect(),
        complete: !look.cut,
        ..Target::default()
    };
    let why = |action| match (hands.judge)(&action, &target, &told.chosen()) {
        Verdict::Never(why) => Some(why),
        Verdict::Go(_) | Verdict::Ask(_) => None,
    };
    let escape = Keys {
        key: "escape".into(),
        ..Keys::default()
    };
    let window = look.window.as_ref().map(|window| window.id);
    why(Action::Key(ControlId::default(), escape))?;
    why(Action::FocusWindow(window.unwrap_or_default()))
}

/// What came up between two presses of the same key. Whoever presses Escape several times wants every question closed.
pub(super) fn came_between(before: &Look, now: &Look, stroke: &Stroke) -> Option<String> {
    let id = |look: &Look| look.window.as_ref().map(|window| window.id);
    if before.front.pid != now.front.pid {
        return Some(came_to_the_front(now));
    }
    let is_new = asks(now) && id(before) != id(now);
    (is_new && !stroke.only_leaves()).then(|| shows_a_window(now))
}

fn asks(look: &Look) -> bool {
    look.window.as_ref().is_some_and(|window| window.dialog)
}

fn came_to_the_front(look: &Look) -> String {
    format!("{} came to the front.", look.front.name)
}

fn shows_a_window(look: &Look) -> String {
    format!("{} shows a new window.", look.front.name)
}
