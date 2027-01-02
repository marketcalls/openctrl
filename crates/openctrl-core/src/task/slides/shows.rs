//! What stands on the screen after a presentation was handed over to an app. That an app came to the front says little: it can show
//! another presentation, its own start or a window for signing in.

use super::is_title_of;
use crate::screen::{Look, Running, Window};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Shows {
    /// The presentation, with nothing on it.
    It,
    /// It is open, and something with this title lies on it or is in front of it.
    Something(String),
    /// A new window of the app, and its title does not tell. Some apps write no name of a file there.
    Perhaps(String),
    /// The app shows something else, with this title.
    Else(String),
    /// The app is not there yet.
    Nothing,
}

impl Shows {
    /// `before` are the windows from the moment before it was handed over, and `name` is the file without its ending.
    pub(super) fn of(look: &Look, before: &Look, app: &Running, name: &str) -> Shows {
        let is_of_the_app = |it: &Window| it.app.id.eq_ignore_ascii_case(&app.id);
        let is_it = |it: &Window| is_of_the_app(it) && !it.dialog && is_title_of(&it.title, name);
        let front = look.window.as_ref();
        if front.is_some_and(is_it) {
            return Shows::It;
        }
        let title = |it: &Window| it.title.clone();
        if look.others.iter().any(is_it) {
            return Shows::Something(front.map(title).unwrap_or_default());
        }
        let was_there = |it: &Window| {
            let mut all = before.window.iter().chain(&before.others);
            all.any(|old| (old.id, &old.title) == (it.id, &it.title))
        };
        match front.filter(|it| is_of_the_app(it)) {
            Some(it) if it.dialog || was_there(it) => Shows::Else(title(it)),
            Some(it) => Shows::Perhaps(title(it)),
            None if look.front.id.eq_ignore_ascii_case(&app.id) => Shows::Else(String::new()),
            None => Shows::Nothing,
        }
    }

    /// Whether waiting any longer would change nothing. A window in front of it that is of another app can still go away.
    pub(super) fn is_settled(&self, look: &Look, app: &Running) -> bool {
        match self {
            Shows::It => true,
            Shows::Something(_) => look.front.id.eq_ignore_ascii_case(&app.id),
            _ => false,
        }
    }
}
