//! Which window the hand of the person reaches with a click.

use super::names::{MENU, lists_windows};
use super::system;
use crate::person::Reached;

/// What a click on this pixel reaches, at the moment of the click. All of these questions go to Windows and to no app, because the
/// watcher asks them while the click waits for it.
pub fn reached(pixel: (i32, i32)) -> Reached {
    let Some(window) = system::at(pixel) else {
        return Reached::default();
    };
    if system::is_own(system::thread_and_process(window).1) {
        return Reached::default();
    }
    let class = system::class(window);
    // A question, a list and the like belong to another window. A menu says no such thing, but it is open in the one in front.
    let below = match class == MENU {
        true => system::foreground(),
        false => system::root_owner(window),
    };
    let all = [Some(window), below.filter(|it| *it != window)];
    Reached {
        windows: all.into_iter().flatten().map(system::number).collect(),
        switches: lists_windows(&class),
    }
}
