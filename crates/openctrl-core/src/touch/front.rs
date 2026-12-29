//! Windows come to the front by themselves, also while somebody speaks. What they said was meant for the one before.

use super::Touch;
use super::keys::Stroke;
use crate::safety::Told;
use crate::screen::{Desktop, Look};

impl Touch {
    /// What came to the front since they began to say this, if it is not for them to say where it goes.
    ///
    /// Within the same app only a question counts, because a click or a key of their own often brings up its next window.
    pub(super) fn came_up(
        &self,
        look: &Look,
        told: &Told,
        desktop: &mut dyn Desktop,
    ) -> Option<String> {
        // These look for what had its number a moment ago, and showing something does no harm.
        let is_safe = matches!(
            self,
            Touch::Numbered(..) | Touch::Move(..) | Touch::ShowNumbers | Touch::ShowGrid
        );
        let before = told.said_to.filter(|_| !is_safe)?;
        let is_new = |it: crate::screen::InFront| it.window != before.window;
        let came = match look.front.pid == before.pid {
            false => came_to_the_front(look),
            true if asks(look) && desktop.in_front().is_some_and(is_new) => shows_a_window(look),
            true => return None,
        };
        Some(format!("{came}\nSay it once more if you mean this window."))
    }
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
