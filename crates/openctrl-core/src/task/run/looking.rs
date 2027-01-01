//! How openctrl looks at the screen in a task, and what of it nobody may see.

use super::*;

/// A browser that was just asked for its controls has told the address of its page within some seconds.
const PAGE_COMES: Duration = Duration::from_millis(300);
const MOST_LOOKS_FOR_A_PAGE: u32 = 10;

impl Run<'_, '_> {
    pub(in crate::task) fn settle(&mut self) -> Result<Settled, Outcome> {
        self.hold()?;
        for _ in 0..SETTLES {
            let settled = self.worker.desktop.settle(SETTLE);
            self.hold()?;
            if settled == Settled::Quiet {
                return Ok(settled);
            }
        }
        Ok(Settled::StillMoving)
    }

    pub(in crate::task) fn look(&mut self, picture: bool) -> Result<Seen, Outcome> {
        self.read(|desktop| desktop.look(picture))
    }

    /// After a step. Asking all apps for their windows takes time, and the AI gets a new list with its next request. So this is
    /// the list from before, unless the step may have changed it.
    pub(in crate::task) fn look_after(&mut self, action: &Action) -> Result<Seen, Outcome> {
        // What an app paints is in no list.
        let picture = self.picture.is_some();
        // A saved task may go on in any of these windows, and no AI looks again.
        if self.expected.is_some() || is_about_windows(action) {
            return self.look(picture);
        }
        let mut seen = self.read(|desktop| desktop.look_at_front(picture))?;
        if matches!(
            seen.hidden,
            Some(Hidden::Unreadable(_) | Hidden::OutOfReach(_))
        ) {
            return Ok(seen);
        }
        let before = &self.memory.newest;
        let front = |seen: &Seen| seen.look.window.as_ref().map(|window| window.id);
        seen.look.others.clone_from(&before.look.others);
        // "Nothing changed" would be wrong if a window has opened behind this one, and the AI would do it once more.
        let is_known = front(&seen).is_some() && front(&seen) == front(before);
        if is_known && !seen.same_after(before, action, &self.memory.touched) {
            return Ok(seen);
        }
        self.look(picture)
    }

    pub(in crate::task) fn read(
        &mut self,
        look: impl Fn(&mut dyn Desktop) -> Result<Look, Trouble>,
    ) -> Result<Seen, Outcome> {
        let mut tried = false;
        let mut looks = 0;
        loop {
            self.hold()?;
            let began = Some(Instant::now());
            match look(&mut *self.worker.desktop) {
                Ok(look) if self.waits_for_its_page(&look, &mut looks) => {}
                // A person left it open. See `local::without_menu`.
                Ok(look) if !look.menu.is_empty() && !tried => {
                    tried = true;
                    self.close_menu(&look)?;
                }
                Ok(look) => {
                    return Ok(Seen {
                        began,
                        ..self.without_private(look)
                    });
                }
                Err(Trouble::Paused) => {}
                Err(Trouble::Locked) => self.wait_while_locked(),
                Err(Trouble::Stopped) => return Err(Outcome::Stopped),
                Err(trouble @ Trouble::NotPermitted(_)) => return Err(Outcome::Stuck(trouble)),
                Err(Trouble::OutOfReach(why)) => {
                    return Ok(Seen {
                        hidden: Some(Hidden::OutOfReach(why)),
                        ..Seen::default()
                    });
                }
                Err(trouble) if tried => {
                    return Ok(Seen {
                        hidden: Some(Hidden::Unreadable(trouble)),
                        ..Seen::default()
                    });
                }
                Err(_) => {
                    tried = true;
                    self.settle()?;
                }
            }
        }
    }

    /// Waits a moment if the page in front has not told its address yet. Each window gets this time only once, or a page that
    /// never tells it would hold up every step.
    fn waits_for_its_page(&mut self, look: &Look, looks: &mut u32) -> bool {
        let window = look.window.as_ref().filter(|it| has_no_address(it));
        let late = window.map(|it| it.id);
        if late.is_none() || late == self.gave_up_on {
            return false;
        }
        if *looks == MOST_LOOKS_FOR_A_PAGE {
            self.gave_up_on = late;
            return false;
        }
        *looks += 1;
        self.wait(words::PAGE_IS_LATE.into(), PAGE_COMES);
        true
    }

    fn close_menu(&mut self, look: &Look) -> Result<(), Outcome> {
        let mut hands = Hands {
            desktop: &mut *self.worker.desktop,
            person: &mut *self.worker.person,
            judge: self.worker.judge,
            signal: self.worker.signal,
            presenter: self.worker.presenter,
            did: false,
            entered: false,
        };
        let close = Action::ShowMenu(vec![]);
        match local::step(&close, look, &self.memory.told, &mut hands) {
            Err(Outcome::Stopped) => Err(Outcome::Stopped),
            // Then the next steps fail and say why.
            _ => self.settle().map(|_| ()),
        }
    }

    /// Nothing of a window that is out of reach for openctrl gets any further than here.
    fn without_private(&self, mut look: Look) -> Seen {
        let front = self.private(&look.front, look.window.as_ref());
        let is_of_the_system = asks_for_the_system(&look.front.id);
        let is_without_address = look.window.as_ref().is_some_and(has_no_address);
        look.menu.clear();
        look.others
            .retain(|w| self.private(&w.app, Some(w)).is_none());
        if front.is_some() {
            // Whoever stands on a closed page of the system settings can still leave it.
            let window = look.window.as_ref().filter(|w| w.address.is_none());
            look.controls
                .retain(|c| window.is_some() && self.leads_out(&look.front, window, c));
            look = Look {
                number: look.number,
                window: window
                    .filter(|_| !look.controls.is_empty())
                    .map(|w| Window {
                        title: String::new(),
                        address: None,
                        ..w.clone()
                    }),
                controls: look.controls,
                others: look.others,
                ..Look::default()
            };
        }
        if look.controls.len() > CONTROLS {
            // Scrolling an open menu changes nothing in the list, so there it would never see the rest.
            match look.controls.iter().filter(|it| it.in_menu).count() > CONTROLS {
                true => look.controls.retain(|it| it.in_menu),
                false => look.controls.truncate(CONTROLS),
            }
            look.cut = true;
        }
        Seen {
            look,
            hidden: front.map(|why| match is_of_the_system {
                true => Hidden::Asks(why),
                false if is_without_address => Hidden::NoAddress,
                false => Hidden::Private(why),
            }),
            at: Some(Instant::now()),
            ..Seen::default()
        }
    }

    fn leads_out(&self, app: &Running, window: Option<&Window>, control: &Control) -> bool {
        let target = Target {
            app: app.clone(),
            window: window.cloned(),
            control: Some(control.clone()),
            ..Target::default()
        };
        let verdict = (self.worker.judge)(&Action::Press(control.id), &target, &self.memory.told);
        matches!(verdict, Verdict::Go(_))
    }

    /// If the rules would not even let openctrl go to this window, the AI must not see it either.
    pub(in crate::task) fn private(
        &self,
        app: &Running,
        window: Option<&Window>,
    ) -> Option<String> {
        if window.is_some_and(has_no_address) {
            return Some(words::NO_ADDRESS.into());
        }
        let action = Action::FocusWindow(window.map(|w| w.id).unwrap_or_default());
        let target = Target {
            app: app.clone(),
            window: window.cloned(),
            ..Target::default()
        };
        match (self.worker.judge)(&action, &target, &self.memory.told) {
            Verdict::Never(why) => Some(why),
            Verdict::Go(_) | Verdict::Ask(_) => None,
        }
    }
}

/// A browser whose page can be any.
fn has_no_address(window: &Window) -> bool {
    matches!(window.address, Some(Err(_)))
}
