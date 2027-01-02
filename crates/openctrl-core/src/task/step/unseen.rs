//! Whether a step brought up another page or another window that the AI has not seen. "Done" from the same reply says nothing about
//! it then: behind "Continue", a shop may offer something that is chosen already.
//!
//! Another look costs a request. So this counts only for what a press really opened, and not if something was only closed, if the same
//! window changed, or if the request ends with opening just that.

mod wants;

use super::fields::address_of;
use super::opening::{End, end_of, is_on_the_way, names};
use super::*;
use crate::screen::{Window, WindowId};
use crate::task::page::Seen;
use wants::{
    asks_for_a_password, has_new_choice, is_only_renamed, is_over, is_sent, new_dialogs, usable,
    wants_more,
};
pub(in crate::task) use wants::{is_to_fill_in, says_it_went_wrong};

/// What a step pressed, by name. A wait behind it belongs to it, because a page can come late.
#[derive(Clone, Default)]
pub(in crate::task) struct Pressed {
    name: String,
    role: Role,
}

/// A page or a window that the AI was shown in this task.
#[derive(Clone)]
pub(in crate::task) struct Page {
    window: WindowId,
    title: String,
    address: Option<String>,
}

impl Page {
    pub(in crate::task) fn of(look: &Look) -> Option<Page> {
        let window = look.window.as_ref()?;
        Some(Page {
            window: window.id,
            title: window.title.clone(),
            address: address_of(look),
        })
    }

    /// Without what only says how a page is shown: what stands behind "?", and a place within the page behind "#".
    fn place(&self) -> Option<&str> {
        let address = self.address.as_deref()?;
        let end = address.find(['?', '#']);
        // Some sites keep their pages behind this sign.
        let end = end.filter(|end| !address[*end..].starts_with("#/"));
        let end = end.filter(|end| !address[*end..].starts_with("#!"));
        Some(address[..end.unwrap_or(address.len())].trim_end_matches('/'))
    }

    /// Whether it is this one again, for somebody who comes from another place. An address tells that alone, because the title can
    /// count new messages.
    fn is(&self, known: &Page, from: &Page) -> bool {
        let place = |page: &Page| (page.window, page.place().map(String::from));
        let has_moved = self.address.is_some() && place(self) != place(from);
        place(self) == place(known) && (has_moved || self.has_title_of(known))
    }

    fn has_title_of(&self, other: &Page) -> bool {
        is_same_title(&self.title, &other.title, Duration::ZERO)
    }

    fn is_where_it_was(&self, from: &Page) -> bool {
        self.window == from.window && self.place() == from.place() && self.has_title_of(from)
    }
}

impl Run<'_, '_> {
    /// What the AI has to hear before "done" counts. Nothing if there is nothing to look at.
    pub(super) fn why_unfinished(
        &mut self,
        action: &Action,
        settled: Settled,
        seen: &Seen,
    ) -> Option<&'static str> {
        let finishes = finishes(action, &self.shown.look, self.reply.risky);
        let sent = finishes || goes_on(action, &self.shown.look);
        let opened = self.opened_unseen(action, seen);
        match settled {
            Settled::StillMoving if finishes || self.is_on_the_way_to_more(&seen.look) => {
                Some(STILL_LOADING)
            }
            _ if sent && self.form_stays(action, &seen.look) => Some(FORM_STAYS),
            _ if self.asks_in_the_page(sent, &seen.look) => Some(ASKS_NOW),
            _ if opened => Some(NOT_SEEN_YET),
            _ if sent => None,
            // Only a page that is known again is no reason any more.
            _ => (self.memory.unfinished)
                .filter(|why| *why != NOT_SEEN_YET || !self.is_back(&seen.look)),
        }
    }

    /// Whether the last button only leads to the next part, and the request does not end with that.
    fn is_on_the_way_to_more(&self, now: &Look) -> bool {
        let pressed = self.memory.pressed.as_ref();
        pressed.is_some_and(|it| is_on_the_way(&it.name) && !self.is_ordered(it, now))
    }

    /// Whether what came up is all that the request ends with.
    fn is_ordered(&self, pressed: &Pressed, now: &Look) -> bool {
        let before = &self.memory.newest.look;
        match end_of(self.memory.request(), &pressed.name) {
            End::Yes => true,
            End::IfNothingIsAsked => !wants_more(before, now),
            End::No => is_sent(&pressed.name, before, now),
        }
    }

    /// Many pages ask "Delete it?" in the page itself, so no other window opens. Behind a button that sends nothing, it can also be what
    /// somebody wanted to see.
    fn asks_in_the_page(&self, sent: bool, now: &Look) -> bool {
        let asked = new_dialogs(&self.memory.newest.look, now);
        let is_ordered = |title: &String| names(self.memory.request(), title);
        match sent {
            true => !asked.is_empty(),
            false => self.memory.pressed.is_some() && !asked.iter().all(is_ordered),
        }
    }

    /// Whether the step came back to a page that the AI has seen in this task. If it is still where it was, nobody knows: the next part
    /// of a form can have the same address and the same title.
    fn is_back(&self, now: &Look) -> bool {
        let pages = Page::of(&self.memory.newest.look).zip(Page::of(now));
        pages.is_some_and(|(from, page)| {
            let mut known = self.memory.pages.iter();
            !page.is_where_it_was(&from) && known.any(|it| page.is(it, &from))
        })
    }

    fn opened_unseen(&mut self, action: &Action, seen: &Seen) -> bool {
        if !matches!(action, Action::WaitFor(..)) {
            self.memory.pressed = pressed(action, &self.shown.look);
        }
        let (Some(pressed), None) = (&self.memory.pressed, &seen.hidden) else {
            return false;
        };
        let (before, now) = (&self.memory.newest.look, &seen.look);
        let is_new = is_another_window(before, now) || is_another_page(pressed, before, now);
        if !is_new || self.is_back(now) || only_closes(&pressed.name) {
            return false;
        }
        let is_over = || is_over(&pressed.name, before, now) || self.is_ordered(pressed, now);
        asks_for_a_password(before, now) || !is_over()
    }

    /// Whether the last step opened a dialog that the request ends with, such as "open the options".
    pub(in crate::task) fn is_dialog_ordered(&self, dialog: &Window) -> bool {
        let pressed = self.memory.pressed.as_ref();
        // Some dialogs are called "Files settings", with the name of the app.
        let title = dialog.title.replacen(&dialog.app.name, "", 1);
        !asks_for_a_password(&self.shown.look, &self.memory.newest.look)
            && pressed.is_some_and(|it| !is_on_the_way(&it.name))
            && names(self.memory.request(), &title)
    }
}

/// Only what can open something. What the AI opens by its name or its address is there in front of the person, as they wanted it.
fn pressed(action: &Action, look: &Look) -> Option<Pressed> {
    let (name, role) = match action {
        Action::Press(id) | Action::DoubleClick(id) => {
            let control = control(look, *id)?;
            (control.name.clone(), control.role)
        }
        Action::Menu(names) => (names.last()?.clone(), Role::MenuItem),
        Action::Key(..) | Action::ClickAt { .. } => Default::default(),
        _ => return None,
    };
    Some(Pressed { name, role })
}

/// Not for a dialog: that one is a reason of its own.
fn is_another_window(before: &Look, now: &Look) -> bool {
    let (Some(old), Some(new)) = (&before.window, &now.window) else {
        return false;
    };
    let was_there = before.others.iter().any(|it| it.id == new.id);
    // If the one in front was closed, the one behind it comes up by itself.
    let is_over_the_old_one = now.others.iter().any(|it| it.id == old.id);
    let is_new = !was_there || is_over_the_old_one;
    new.id != old.id && !new.dialog && is_new && !usable(now).is_empty()
}

/// The same window with another page in it. A system tells it by the address in a browser, and elsewhere by the title. Some pages
/// have only one of both, and the next part of a form often has neither: then it shows in what can be used there.
fn is_another_page(pressed: &Pressed, before: &Look, now: &Look) -> bool {
    let (Some(old), Some(new)) = (Page::of(before), Page::of(now)) else {
        return false;
    };
    // These change what the same page shows.
    let switches = matches!(
        pressed.role,
        Role::CheckBox
            | Role::RadioButton
            | Role::Switch
            | Role::Tab
            | Role::PopUpButton
            | Role::Slider
            | Role::TextField
            | Role::TextArea
    );
    if old.window != new.window || switches {
        return false;
    }
    let (can, could) = (usable(now), usable(before));
    let has_new = can.iter().any(|it| !could.contains(it));
    let has_lost = could.iter().any(|it| !can.contains(it));
    let goes_on = is_on_the_way(&pressed.name);
    let is_renamed = || is_only_renamed(&pressed.name, before, now);
    let is_moved = old.place().zip(new.place()).map(|(from, to)| {
        // From a mail back to the list that it stands in
        let is_back = from
            .strip_prefix(to)
            .is_some_and(|rest| rest.starts_with('/'));
        from != to && !is_back
    });
    match is_moved {
        // While it loads, it has nothing yet that is new.
        Some(true) => has_new || goes_on || has_new_choice(before, now),
        _ if goes_on => has_new && !is_renamed() || has_new_choice(before, now),
        Some(false) if old.place() != new.place() => false,
        _ => !new.has_title_of(&old) && has_new && has_lost && !is_renamed(),
    }
}

/// Whether the button of this name closes something or takes it away, so that what comes up was there before. "Delete account" and
/// "Cancel order" often ask for more on a page of their own.
fn only_closes(name: &str) -> bool {
    const CLOSES: &str = "cancel, back, go back, dismiss, exit, quit, hide, minimize, minimise, collapse, no, no thanks, not now, \
        later, delete, remove, archive, discard, erase, trash, move to trash, move to bin, sign out, log out, log off";
    let words = words_of(name);
    let begins = |start: &str| words.join(" ").starts_with(start);
    CLOSES.split(", ").any(|it| words.join(" ") == it) || begins("close") || begins("back to ")
}

#[cfg(test)]
mod tests;
