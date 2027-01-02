//! Windows, as the task loop sees it.
//!
//! What decides something (which controls to show, whether it is still the same one, when an app is done, where a pixel is)
//! only computes, so its tests run on every system: everything in `seen`, which the Mac uses too, and here `bitmap`, `kind`,
//! `habits`, `keys`, `input`, `points`, `monitors`, `pixels`, `names`, `same`, `sheet`, `solid`, `notice`, `pages`. The rest talks to the
//! system.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

mod bitmap;
mod habits;
mod input;
mod keys;
mod kind;
pub(crate) mod monitors;
pub(crate) mod names;
mod notice;
mod pages;
pub(crate) mod pixels;
pub(crate) mod points;
mod same;
mod sheet;
pub(crate) mod solid;

#[cfg_attr(not(target_os = "windows"), allow(unused_imports))]
use crate::seen::{aim, around, drawing, matching, menus, near, page, quiet, reading, tree, typed};

#[cfg(target_os = "windows")]
mod act;
#[cfg(target_os = "windows")]
pub mod apps;
#[cfg(target_os = "windows")]
mod aside;
#[cfg(target_os = "windows")]
mod clipboard;
#[cfg(target_os = "windows")]
mod date_field;
#[cfg(target_os = "windows")]
mod desk;
#[cfg(target_os = "windows")]
mod dials;
#[cfg(target_os = "windows")]
mod files;
#[cfg(target_os = "windows")]
mod find;
#[cfg(target_os = "windows")]
mod folders;
#[cfg(target_os = "windows")]
pub(crate) mod keep;
#[cfg(target_os = "windows")]
mod known;
#[cfg(target_os = "windows")]
mod media;
#[cfg(target_os = "windows")]
mod menu;
#[cfg(all(test, target_os = "windows"))]
mod on_pages;
#[cfg(all(test, target_os = "windows"))]
pub(crate) mod on_screen;
#[cfg(all(test, target_os = "windows"))]
mod on_windows;
#[cfg(target_os = "windows")]
mod opens;
#[cfg(target_os = "windows")]
pub mod permissions;
#[cfg(target_os = "windows")]
pub(crate) mod person;
#[cfg(target_os = "windows")]
pub(crate) mod picture;
#[cfg(target_os = "windows")]
pub(crate) mod post;
#[cfg(target_os = "windows")]
mod print;
#[cfg(target_os = "windows")]
pub mod programs;
#[cfg(target_os = "windows")]
mod read;
#[cfg(target_os = "windows")]
mod selected;
#[cfg(target_os = "windows")]
mod show;
#[cfg(target_os = "windows")]
pub mod stop;
#[cfg(target_os = "windows")]
pub(crate) mod system;
#[cfg(target_os = "windows")]
pub(crate) mod taking;
#[cfg(target_os = "windows")]
pub mod terminal;
#[cfg(all(test, target_os = "windows"))]
mod test_window;
#[cfg(target_os = "windows")]
pub mod text;
#[cfg(target_os = "windows")]
mod trash;
#[cfg(target_os = "windows")]
pub(crate) mod uia;
#[cfg(target_os = "windows")]
pub(crate) mod watch;
#[cfg(target_os = "windows")]
pub(crate) mod window;
#[cfg(target_os = "windows")]
mod worker;

#[cfg(target_os = "windows")]
pub use desktop::Windows;
#[cfg(target_os = "windows")]
pub use post::take_part;

#[cfg(target_os = "windows")]
mod desktop {
    use super::clipboard;
    use super::worker::{Silence, Worker};
    use crate::person;
    use crate::session::Session;
    use openctrl_core::action::Action;
    use openctrl_core::hands::PersonDid;
    use openctrl_core::safety::{Approved, Rules};
    use openctrl_core::screen::{
        ControlId, Desktop, InFront, Left, Look, Picture, Settled, Signal, Target, Trouble,
        WindowId, Word,
    };
    use std::path::Path;
    use std::time::{Duration, Instant};

    /// For one look and for one search. Each part of them has a limit of its own, and this holds if one of those does not.
    const LIMIT: Duration = Duration::from_secs(12);
    /// For a desk that has nothing to do.
    const AT_REST: Duration = Duration::from_secs(1);

    /// Reads the apps on this computer and works in them. Everything happens on a thread of its own.
    pub struct Windows {
        worker: Worker,
        session: Session,
        rules: Rules,
    }

    impl Windows {
        /// `notes` is a file in openctrl's own folder. On Windows nothing in other apps has to be changed to read them, so
        /// there is nothing to note and nothing to take back.
        pub fn new(_notes: &Path) -> Windows {
            Windows {
                worker: Worker::start(None),
                session: Session::default(),
                rules: Rules::default(),
            }
        }

        /// Every step is judged before it comes here. Only what may be in a picture of the whole screen shows after it was taken.
        pub fn with_rules(self, rules: Rules) -> Windows {
            Windows { rules, ..self }
        }

        /// Sees and touches no other app than this one.
        #[cfg(test)]
        pub fn only(process: u32) -> Windows {
            Windows {
                worker: Worker::start(Some(process)),
                session: Session::default(),
                rules: Rules::default(),
            }
        }

        /// The same, and takes it for a browser.
        #[cfg(test)]
        pub fn only_browser(process: u32) -> Windows {
            let mut windows = Windows::only(process);
            let known = windows.worker.ask(Some(LIMIT), None, move |desk| {
                desk.windows.take_for_browser(process);
            });
            assert_eq!(known, Ok(()));
            windows
        }
    }

    impl Desktop for Windows {
        fn look(&mut self, picture: bool) -> Result<Look, Trouble> {
            self.session.is_open()?;
            self.worker
                .ask(Some(LIMIT), None, move |desk| desk.look(picture, true))?
        }

        fn look_at_front(&mut self, picture: bool) -> Result<Look, Trouble> {
            self.session.is_open()?;
            self.worker
                .ask(Some(LIMIT), None, move |desk| desk.look(picture, false))?
        }

        /// Not on the thread of the desk, because it needs nothing from there and can take a second.
        fn words(&mut self, picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
            super::text::lines(picture)
        }

        fn find(&mut self, action: &Action, look: &Look) -> Result<Target, Trouble> {
            self.session.is_open()?;
            let (action, look) = (action.clone(), look.clone());
            self.worker
                .ask(Some(LIMIT), None, move |desk| desk.find(&action, &look))?
        }

        fn act(&mut self, approved: Approved, signal: &Signal) -> Result<Option<String>, Trouble> {
            self.session.is_open()?;
            let (theirs, rules) = (signal.clone(), self.rules.clone());
            let done = self.worker.ask(None, Some(signal), move |desk| {
                // Each time, because it is a new desk after one that broke.
                desk.rules = rules;
                desk.act(&approved, &theirs)
            });
            match done {
                Ok(done) => done,
                // It can have ended after something was sent.
                Err(Silence::Ended) => Err(Trouble::Unclear),
                Err(silence) => Err(silence.into()),
            }
        }

        fn texts_in(&mut self, window: WindowId) -> Result<Vec<String>, Trouble> {
            self.session.is_open()?;
            self.worker
                .ask(Some(LIMIT), None, move |desk| desk.texts_in(window))?
        }

        fn copies(&mut self) -> Option<u64> {
            // It is zero if this program may not know it.
            let copies = clipboard::number();
            (copies != 0).then(|| copies.into())
        }

        fn in_front(&mut self) -> Option<InFront> {
            self.worker
                .ask(Some(LIMIT), None, |desk| {
                    desk.front_window().ok().map(super::system::in_front)
                })
                .ok()?
        }

        fn person_did(&mut self) -> PersonDid {
            let did = person::did();
            PersonDid {
                holds: did.holds || super::post::holds_anything(),
                ..did
            }
        }

        fn person_clicked_here(&mut self) -> Option<Instant> {
            let front = self.in_front()?.window;
            person::last_click_into(|window| window == front)
        }

        fn out_of_sight(&mut self, look: &Look, controls: &[ControlId]) -> Vec<ControlId> {
            let (look, controls) = (look.clone(), controls.to_vec());
            self.worker
                .ask(Some(LIMIT), None, move |desk| {
                    desk.out_of_sight(&look, &controls)
                })
                .unwrap_or_default()
        }

        fn settle(&mut self, limit: Duration) -> Settled {
            let most = limit + Duration::from_secs(1);
            self.worker
                .ask(Some(most), None, move |desk| desk.settle(limit))
                .unwrap_or(Settled::StillMoving)
        }

        fn person_left(&mut self) {
            self.session.person_left();
        }

        /// The desk itself goes on, because everything that it knows belongs to its thread. Not if an app that hangs holds it up,
        /// or it would hold up the next one as well.
        fn leaves(&mut self) -> Option<Left> {
            self.worker
                .ask(Some(AT_REST), None, super::desk::Desk::ends_the_call)
                .ok()?;
            Some(Box::new(self.worker.clone()))
        }

        fn goes_on_with(&mut self, left: Left) {
            if let Ok(worker) = left.downcast::<Worker>() {
                self.worker = *worker;
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::thread;

        /// Any of its notes will do.
        fn knows(windows: &mut Windows, number: u32) -> bool {
            let is_it = move |it: &(u32, Option<u64>)| it.0 == number;
            let known = windows.worker.ask(Some(LIMIT), None, move |desk| {
                desk.english.iter().any(is_it)
            });
            known.expect("the desk answers")
        }

        /// Every call of a coding agent has a desktop of its own, and comes on a thread of its own.
        #[test]
        fn the_next_desktop_knows_what_this_one_knew() {
            let mut first = Windows::only(std::process::id());
            let noted = first
                .worker
                .ask(Some(LIMIT), None, |desk| desk.english.push((7, None)));
            assert_eq!(noted, Ok(()));
            // On a busy computer, a desk at rest can be late as well.
            let left = (0..20).find_map(|_| first.leaves());
            let left = left.expect("a desk at rest");
            drop(first);
            let next = thread::spawn(move || {
                let mut next = Windows::only(std::process::id());
                let before = knows(&mut next, 7);
                next.goes_on_with(left);
                (before, knows(&mut next, 7))
            });
            assert_eq!(next.join().unwrap(), (false, true));
        }

        #[test]
        fn a_desk_that_an_app_holds_up_is_not_left_to_the_next_one() {
            let mut windows = Windows::only(std::process::id());
            let late = windows
                .worker
                .ask(Some(Duration::ZERO), None, |_| thread::sleep(AT_REST * 10));
            assert_eq!(late, Err(Silence::Late));
            assert!(windows.leaves().is_none());
        }
    }
}
