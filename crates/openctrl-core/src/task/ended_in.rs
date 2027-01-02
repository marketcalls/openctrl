//! The window in which an order ended. "Show it" brings it to the front once more, for somebody who works elsewhere by then.

use super::memory::Rest;
use super::page::Seen;
use super::same::is_same_title;
use super::{Hands, Outcome};
use crate::action::Action;
use crate::local;
use crate::safety::Told;
use crate::screen::{Look, Running, Window};
use std::fmt;
use std::time::Duration;

/// Every look gives the windows new numbers, so this holds what stays the same.
#[derive(Clone, PartialEq, Eq)]
pub struct EndedIn {
    app: Running,
    title: String,
}

/// Without the title, which can be private.
impl fmt::Debug for EndedIn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("EndedIn")
    }
}

/// The time in a title may have gone on for so long.
const A_DAY: Duration = Duration::from_secs(24 * 60 * 60);

impl EndedIn {
    pub(super) fn of(look: &Look) -> Option<EndedIn> {
        look.window.as_ref().map(|window| EndedIn {
            app: window.app.clone(),
            title: window.title.clone(),
        })
    }

    /// Puts it in front and does nothing in it. If it is not there any more, the end says so in words for the person.
    pub fn comes_to_the_front(&self, hands: &mut Hands) -> Result<(), Outcome> {
        let look = hands.desktop.look(false).map_err(local::stuck)?;
        let window = self.find(&look).ok_or_else(|| {
            let app = &self.app.name;
            Outcome::Said(format!("I do not find that window of {app} any more"))
        })?;
        let is_there = look.window.as_ref().is_some_and(|it| it.id == window.id);
        if is_there {
            return Ok(());
        }
        let focus = Action::FocusWindow(window.id);
        local::step(&focus, &look, &Told::default(), hands).map(|_| ())
    }

    /// The page in a browser can have another title by now, so the only window of the app is the one. Of several, nobody can tell.
    fn find<'a>(&self, look: &'a Look) -> Option<&'a Window> {
        let all = || look.window.iter().chain(&look.others);
        // The system gives the number of an app that has ended to another one.
        let is_of_the_app = |it: &&Window| it.app.pid == self.app.pid && it.app.id == self.app.id;
        let is_it = |it: &&Window| is_same_title(&self.title, &it.title, A_DAY);
        let mut of_the_app = all().filter(is_of_the_app);
        let only = of_the_app.next().filter(|_| of_the_app.next().is_none());
        all().filter(is_of_the_app).find(is_it).or(only)
    }
}

impl Rest {
    /// After every step that worked. `seen` is the window it led to, and nothing if the person is in front there by now: then the
    /// order works on in the last one that it saw.
    pub(super) fn works_in(&mut self, action: &Action, seen: Option<&Seen>) {
        let seen = seen.unwrap_or(&self.newest);
        match action {
            // Of these there is nothing to see in any window.
            Action::Adjust(_) | Action::Photograph(..) => {}
            Action::CloseApp(name) | Action::EndApp(name) => {
                self.ended_in.take_if(|it| it.app.name == *name);
            }
            _ if seen.hidden.is_none() => self.ended_in = EndedIn::of(&seen.look),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Dial;
    use crate::ai::Step;
    use crate::task::fake::*;
    use crate::task::stage::{Stage, stage};

    fn mail(number: u64, title: &str) -> Pane {
        pane(
            number,
            "Mail",
            title,
            vec![button("Archive", Effect::Nothing)],
        )
    }

    fn other() -> Pane {
        pane(9, "Diary", "Today", vec![field("Text", "")])
    }

    /// What is in front after an order in the first of these windows, once the person has gone to another app and wants to see it.
    fn shown(before: Vec<Pane>, changes: impl FnOnce(&mut Stage)) -> (String, Result<(), Outcome>) {
        let mut stage = stage(
            before,
            [says([press("Archive")]), says([done("Archived it")])],
        );
        let report = stage.play("archive the newest mail");
        let ended_in = report.ended_in.expect("a window");
        changes(&mut stage);
        stage.world.borrow_mut().person_switches_to(other());
        let shown = stage.hands(|hands| ended_in.comes_to_the_front(hands));
        let front = stage.world.borrow().front().window.title.clone();
        (front, shown)
    }

    fn renamed(stage: &mut Stage, title: &str) {
        stage.world.borrow_mut().front_mut().window.title = title.into();
    }

    #[test]
    fn the_window_of_an_order_comes_back_and_nothing_is_done_in_it() {
        let (front, shown) = shown(vec![mail(2, "Drafts"), mail(3, "Inbox (4)")], |_| {});
        assert_eq!((front.as_str(), shown), ("Inbox (4)", Ok(())));
    }

    #[test]
    fn a_page_with_a_new_title_is_found_if_there_is_no_other() {
        let (front, shown) = shown(vec![mail(3, "Inbox")], |it| renamed(it, "Archive"));
        assert_eq!((front.as_str(), shown), ("Archive", Ok(())));
        let both = vec![mail(2, "Drafts"), mail(3, "Inbox")];
        let (front, shown) = self::shown(both, |it| renamed(it, "Archive"));
        assert_eq!(front, "Today", "nobody can tell which one it was");
        let Err(Outcome::Said(why)) = shown else {
            panic!("{shown:?}");
        };
        assert!(why.contains("Mail"), "{why}");
    }

    #[test]
    fn whoever_closed_something_is_shown_nothing() {
        for action in [
            Action::CloseApp("Mail".into()),
            Action::Adjust(Dial::Louder),
        ] {
            let replies = [says([step(Step::Do(action))]), says([done("Done")])];
            let report = stage(vec![mail(3, "Inbox")], replies).play("close mail");
            assert_eq!(report.ended_in, None);
        }
        let report = stage(vec![mail(3, "Inbox")], [says([done("Nothing to do")])]);
        assert_eq!({ report }.play("look at it").ended_in, None, "no step");
    }
}
