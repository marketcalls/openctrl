//! Puts a finished picture, or the file of a video, into the app that was used before: it lies on the clipboard for a moment, one key
//! pastes it, and then everything that was on the clipboard is back.
//!
//! This only ever pastes. It presses no Return and no button, so nothing is sent. The key goes through the safety rules like any
//! other, and the desktop checks the stop signal and the focus right before it. If the person clicks into another window just then, it
//! waits for their hands and brings the right one back. If something else is open there by then, such as another chat, it does not paste.

use crate::action::{Action, Keys};
use crate::local;
use crate::own_window::OwnWindow;
use crate::safety::{Told, Verdict, pastes};
use crate::screen::{Control, Desktop, FILE_MANAGERS, Look, Role, Target, Trouble, WindowId};
use crate::task::{Hands, Outcome, is_same_title};
use std::cell::Cell;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

/// What goes there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    Picture,
    /// A file, as if somebody had copied it where the system shows files.
    Video,
}

impl Thing {
    fn name(self) -> &'static str {
        match self {
            Thing::Picture => "picture",
            Thing::Video => "video",
        }
    }

    /// What the bar says.
    fn doing(self) -> &'static str {
        match self {
            Thing::Picture => "Putting the picture into the app",
            Thing::Video => "Putting the video into the app",
        }
    }
}

/// Something that lies on the clipboard, and what was there before.
pub trait Loan {
    /// Nobody has copied anything else since.
    fn is_there(&self) -> bool;
    /// The person changed what was lent, and this shows how it was before. Perhaps they hid something in it.
    fn is_outdated(&self) -> bool {
        false
    }
    /// At once. What somebody has copied since stays.
    fn give_back(self: Box<Self>);
    /// The same in a while, because some apps fetch it only after the key. Does not wait for that.
    fn give_back_later(self: Box<Self>);
}

/// At most this long for the app to show it. Large pictures take a moment.
const SHOWS: Duration = Duration::from_secs(3);

/// `lend` puts it on the clipboard. If that would destroy what lies there, it says what the person can do instead. Blocks, so never on the
/// UI thread. The windows of openctrl do not count as the front: what comes next below them does.
pub fn insert(
    thing: Thing,
    lend: &mut dyn FnMut() -> Result<Box<dyn Loan>, String>,
    told: &Told,
    hands: &mut Hands,
) -> Outcome {
    match Place::find(thing, told, hands) {
        Ok(place) => place.paste(lend, told, hands),
        Err(end) => end,
    }
}

/// Where the person wants it, as it was when they said so.
pub struct Place {
    thing: Thing,
    look: Look,
    app: String,
    /// When that look began.
    since: Instant,
    paste: Action,
}

impl Place {
    /// In the app that was used before. Nothing is lent or pasted yet. If nothing can go there, it says what the person can do.
    pub fn find(thing: Thing, told: &Told, hands: &mut Hands) -> Result<Place, Outcome> {
        let since = Instant::now();
        let look = hands.desktop.look_at_front(false).map_err(local::stuck)?;
        Place::in_look(thing, local::without_menu(look, told, hands)?, since)
    }

    fn in_look(thing: Thing, look: Look, since: Instant) -> Result<Place, Outcome> {
        let app = app(&look);
        let Some(control) = goal(&look) else {
            return Err(Outcome::Said(format!(
                "I see no place for the {} in {app}.\nOpen the app and the text that it should go into, and say “insert it” again.",
                thing.name()
            )));
        };
        if let Some(why) = takes_none(thing, &look, control, &app) {
            return Err(Outcome::Said(why));
        }
        let keys = Keys {
            key: "v".into(),
            main: true,
            ..Keys::default()
        };
        Ok(Place {
            thing,
            paste: Action::Key(control.id, keys),
            app,
            since,
            look,
        })
    }

    /// Before `paste`, if what goes there had to be made first. That can take minutes: the person went to another window by then, or the
    /// page has built the field anew. Nothing was pasted if it ends here.
    pub fn look_again(&mut self, told: &Told, hands: &mut Hands) -> Result<(), Outcome> {
        let mut own = OwnWindow::new(&self.look, self.since, self.thing.doing());
        loop {
            let since = Instant::now();
            let look = hands.desktop.look_at_front(false).map_err(local::stuck)?;
            if number(&look) != number(&self.look) {
                let lost = Outcome::Stuck(Trouble::LostFocus(app(&look)));
                match own.begins_anew(&lost, told, hands)? {
                    true => continue,
                    false => return Err(lost),
                }
            }
            let (was_away, was_used) = self.was_left(own.since(), hands.desktop);
            if (was_away || was_used) && !self.is_shown(&look, was_used) {
                return Err(Outcome::Said(shows_something_else(&self.app)));
            }
            let look = local::without_menu(look, told, hands)?;
            *self = Place::in_look(self.thing, look, since)?;
            return Ok(());
        }
    }

    /// `lend` as for [`insert`].
    pub fn paste(
        &self,
        lend: &mut dyn FnMut() -> Result<Box<dyn Loan>, String>,
        told: &Told,
        hands: &mut Hands,
    ) -> Outcome {
        let loan = match lend() {
            Ok(loan) => loan,
            Err(why) => return Outcome::Said(why),
        };
        let mut own = OwnWindow::new(&self.look, self.since, self.thing.doing());
        match self.press(&mut own, told, &*loan, hands) {
            Ok(()) => {
                loan.give_back_later();
                tell(&self.look, &self.app, &own, hands)
            }
            // The key may have arrived, and then the app may still fetch it.
            Err(end @ Outcome::Stuck(Trouble::Unclear)) => {
                loan.give_back_later();
                end
            }
            Err(end) => {
                loan.give_back();
                end
            }
        }
    }

    /// The rules decide as always. In addition, it still has to lie there: the person may have copied something while they were asked, or
    /// in another window, and that must not end up in a message. Nor must what they have hidden since.
    fn press(
        &self,
        own: &mut OwnWindow,
        told: &Told,
        loan: &dyn Loan,
        hands: &mut Hands,
    ) -> Result<(), Outcome> {
        let judge = hands.judge;
        let judge = |action: &Action, target: &Target, told: &Told| {
            if pastes(action, target)
                && let Some(why) = why_not(loan)
            {
                return Verdict::Never(why.into());
            }
            judge(action, target, told)
        };
        let mut same = Hands {
            desktop: &mut *hands.desktop,
            person: &mut *hands.person,
            judge: &judge,
            signal: hands.signal,
            presenter: hands.presenter,
            did: hands.did,
            entered: hands.entered,
        };
        let may_paste = || why_not(loan).map_or(Ok(()), |why| Err(Outcome::Said(why.into())));
        let pasted = loop {
            let last = own.since();
            let still = |desktop: &mut dyn Desktop| self.is_still_open(last, desktop);
            match local::once(&self.paste, &self.look, told, &mut same, still) {
                Ok(ControlFlow::Break(_)) => break Ok(()),
                Ok(ControlFlow::Continue(())) => {}
                Err(end) => match own.begins_anew_if(&end, told, &mut same, &may_paste) {
                    Ok(true) => {}
                    Ok(false) => break Err(end),
                    Err(end) => break Err(end),
                },
            }
        };
        (hands.did, hands.entered) = (same.did, same.entered);
        pasted
    }

    /// Whether the picture still goes to whom it was meant for. `last` is when the window was looked at first, or last came back to the
    /// front.
    fn is_still_open(&self, last: Instant, desktop: &mut dyn Desktop) -> Result<(), Outcome> {
        let (was_away, was_used) = self.was_left(last, desktop);
        if !was_away && !was_used {
            return Ok(());
        }
        let now = desktop.look_at_front(false).map_err(local::stuck)?;
        // If it is another window, the desktop does not press the key.
        let is_here = number(&now) == number(&self.look);
        match is_here && !self.is_shown(&now, was_used) {
            true => Err(Outcome::Said(elsewhere(&self.app))),
            false => Ok(()),
        }
    }

    /// Whether the person was in another window since, and whether they did something in this one.
    fn was_left(&self, last: Instant, desktop: &mut dyn Desktop) -> (bool, bool) {
        let clicked = desktop.person_clicked_here();
        // Keys from before it came back went somewhere else.
        let was_used = clicked.is_some_and(|at| at >= self.since)
            || desktop.person_did().typed.is_some_and(|at| at >= last);
        (last > self.since, was_used)
    }

    /// Whether this look at the same window shows the same place. A chat has the same field for everybody, and nobody takes a picture
    /// back.
    fn is_shown(&self, now: &Look, was_used: bool) -> bool {
        let titles = title(&self.look).zip(title(now));
        titles.is_none_or(|(then, now)| is_same_title(then, now, self.since.elapsed()))
            && (!was_used || what_stands_there(now) == what_stands_there(&self.look))
    }
}

const COPIED_ELSE: &str =
    "Something else was copied in the meantime, so I did not paste.\nSay “insert it” again.";
const OLD_ONE: &str =
    "You changed the video meanwhile, so I did not paste the old one.\nSay “insert it” again.";

fn elsewhere(app: &str) -> String {
    format!("Something else is open in {app} now, so I did not paste.\nSay “insert it” again.")
}

fn shows_something_else(app: &str) -> String {
    format!(
        "The video is ready, but {app} shows something else now, so I did not paste it.\nGo to the place where it should be, and say “insert it” again."
    )
}

/// Without what is in a field, because the person may have written on in the same text.
fn what_stands_there(look: &Look) -> Vec<(Role, &str, Option<&str>)> {
    let all = look.controls.iter().map(|it| {
        let is_field = matches!(it.role, Role::TextField | Role::TextArea);
        let value = it.value.as_deref().filter(|_| !is_field);
        (it.role, it.name.as_str(), value)
    });
    all.collect()
}

/// Why this must not be pasted any more.
fn why_not(loan: &dyn Loan) -> Option<&'static str> {
    match (loan.is_there(), loan.is_outdated()) {
        (false, _) => Some(COPIED_ELSE),
        (true, true) => Some(OLD_ONE),
        (true, false) => None,
    }
}

const NOT_THERE: &str = "Something else was copied in the meantime, so it is not on the clipboard any more, and I did not paste.";

const NOT_SENT: &str =
    "You changed the video meanwhile, so I did not send the old one.\nSay it again.";
/// Nobody here knows whether it was sent by then.
const PASTED_BEFORE: &str = "You changed the video after I had pasted the old one, so I stopped.\nLook whether it was sent, and delete it there if \
                             you do not want that.";

/// The same for a task of the AI that hands something like this to somebody.
pub struct HandedOver {
    loan: Box<dyn Loan>,
    was_pasted: Cell<bool>,
    why_not: Cell<Option<&'static str>>,
}

impl HandedOver {
    pub fn new(loan: Box<dyn Loan>) -> HandedOver {
        HandedOver {
            loan,
            was_pasted: Cell::default(),
            why_not: Cell::default(),
        }
    }

    /// The task goes by the rules as always, and pastes only as long as that lies there: what the person copied meanwhile is not for the
    /// one who gets it. If they changed what they want to send, it does nothing at all any more, or it would send a message without the
    /// video, or the video with what is hidden by now.
    pub fn judge(
        &self,
        action: &Action,
        target: &Target,
        judge: impl FnOnce() -> Verdict,
    ) -> Verdict {
        if self.why_not.get().is_none() && self.loan.is_outdated() {
            let why = match self.was_pasted.get() {
                true => PASTED_BEFORE,
                false => NOT_SENT,
            };
            self.why_not.set(Some(why));
        }
        if let Some(why) = self.why_not.get() {
            return Verdict::Never(why.into());
        }
        if !pastes(action, target) {
            return judge();
        }
        if !self.loan.is_there() {
            return Verdict::Never(NOT_THERE.into());
        }
        let verdict = judge();
        if !matches!(verdict, Verdict::Never(_)) {
            self.was_pasted.set(true); // also after a question that they may say yes to
        }
        verdict
    }

    /// For the person, if the task had to end because of that. Whatever the AI says about it then, it does not know better.
    pub fn why_not(&self) -> Option<&'static str> {
        self.why_not.get()
    }

    /// An app may fetch it only now.
    pub fn is_over(self) {
        self.loan.give_back_later();
    }
}

/// What has the keyboard. If nothing says that it does, anything stands for the window, and the desktop decides whether that is
/// good enough.
fn goal(look: &Look) -> Option<&Control> {
    look.window.as_ref()?;
    let has_focus = look.controls.iter().find(|it| it.focused);
    has_focus.or_else(|| look.controls.first())
}

/// Where it can never go, although a key would do no harm.
fn takes_none(thing: Thing, look: &Look, control: &Control, app: &str) -> Option<String> {
    let has_files = FILE_MANAGERS.contains(&look.front.id.as_str());
    if has_files && thing == Thing::Picture {
        return Some(format!(
            "{app} takes a picture only as a file.\nSay “save it”, and say the folder if you want another one."
        ));
    }
    (control.focused && control.role == Role::PasswordField).then(|| {
        format!(
            "The caret is in a field for a password, and no {} fits there.\nSay “click” and the name of the right place, and then “insert it” again.",
            thing.name()
        )
    })
}

fn app(look: &Look) -> String {
    match look.front.name.trim() {
        "" => "the app".into(),
        name => name.into(),
    }
}

/// Says that it is there only if something changed in the window.
fn tell(before: &Look, app: &str, own: &OwnWindow, hands: &mut Hands) -> Outcome {
    hands.desktop.settle(SHOWS);
    let has_changed = match hands.desktop.look_at_front(false) {
        // What they went to themselves says nothing about the picture.
        Ok(now) => {
            let is_elsewhere = number(before) != number(&now) && own.is_left(hands);
            !is_elsewhere && has_changed(before, &now)
        }
        Err(Trouble::Stopped) => return Outcome::Stopped,
        // It was pasted, and nobody can see what came of it.
        Err(_) => false,
    };
    match has_changed {
        true => Outcome::Done(format!("Pasted into {app}")),
        false => Outcome::Said(format!(
            "I pasted it, but I see no change in {app}.\nLook whether it is there. If not, say “copy it” or “save it”."
        )),
    }
}

fn number(look: &Look) -> Option<WindowId> {
    look.window.as_ref().map(|it| it.id)
}

fn title(look: &Look) -> Option<&str> {
    look.window.as_ref().map(|it| it.title.as_str())
}

fn has_changed(before: &Look, now: &Look) -> bool {
    let controls = |look: &Look| -> Vec<_> {
        let all = look.controls.iter();
        all.map(|it| (it.role, it.name.clone(), it.value.clone(), it.place))
            .collect()
    };
    number(before) != number(now)
        || title(before) != title(now)
        || controls(before) != controls(now)
        || before.before_caret != now.before_caret
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hands::{PersonDid, WAITS};
    use crate::safety::{Approved, Question, Rules, fake};
    use crate::scene::Scene;
    use crate::screen::{ControlId, Running, Settled, Signal, Window};
    use crate::task::{Consent, Person};
    use std::cell::RefCell;
    use std::rc::Rc;

    const KEEPS: &str = "Say “copy it” instead.";

    /// What is on the clipboard, and what happened to it.
    #[derive(Default)]
    struct Board {
        has_picture: Cell<bool>,
        is_locked: Cell<bool>,
        is_outdated: Cell<bool>,
        told: RefCell<Vec<&'static str>>,
    }

    struct Lent(Rc<Board>);

    impl Loan for Lent {
        fn is_there(&self) -> bool {
            self.0.has_picture.get()
        }

        fn is_outdated(&self) -> bool {
            self.0.is_outdated.get()
        }

        fn give_back(self: Box<Self>) {
            self.0.has_picture.set(false);
            self.0.told.borrow_mut().push("back");
        }

        fn give_back_later(self: Box<Self>) {
            self.0.told.borrow_mut().push("later");
        }
    }

    struct Desk {
        board: Rc<Board>,
        app: Running,
        controls: Vec<Control>,
        has_window: bool,
        /// Whether the app takes pictures.
        takes: bool,
        /// Its title says that something was changed.
        marks_its_title: bool,
        troubles: Vec<Trouble>,
        title: &'static str,
        /// Directly before each key, for as long as there are some.
        happens: Vec<fn(&mut Desk)>,
        /// The same a little earlier, when openctrl has looked already.
        happens_before: Vec<fn(&mut Desk)>,
        /// Another window is in front.
        is_behind: bool,
        did: PersonDid,
        /// The last one, and whether it went into the other window.
        clicked_here: Option<(Instant, bool)>,
        /// The person goes to another window as soon as it is pasted.
        leaves_after_it: bool,
        /// They copy something in it while openctrl waits for their hands.
        copies_meanwhile: bool,
        came_back: usize,
        pasted: usize,
        /// The place was built anew, and there is no other one any more.
        only_takes: Option<ControlId>,
        /// With a picture on the clipboard at that moment.
        pasted_a_picture: usize,
        others: Vec<Action>,
        /// What the bar says.
        shown: Rc<RefCell<Vec<String>>>,
    }

    impl Desk {
        fn new(app: &str, id: &str, role: Role) -> Desk {
            let control = Control {
                id: ControlId(1),
                role,
                name: "Message".into(),
                value: Some(String::new()),
                enabled: true,
                focused: true,
                ..Control::default()
            };
            Desk {
                board: Rc::default(),
                app: Running {
                    name: app.into(),
                    id: id.into(),
                    pid: 7,
                },
                controls: vec![control],
                has_window: true,
                takes: true,
                marks_its_title: false,
                troubles: Vec::new(),
                title: "Sam",
                happens: Vec::new(),
                happens_before: Vec::new(),
                is_behind: false,
                did: PersonDid::default(),
                clicked_here: None,
                leaves_after_it: false,
                copies_meanwhile: false,
                came_back: 0,
                pasted: 0,
                only_takes: None,
                pasted_a_picture: 0,
                others: Vec::new(),
                shown: Rc::default(),
            }
        }

        fn mail() -> Desk {
            Desk::new("Mail", "com.example.mail", Role::TextArea)
        }

        fn window(&self) -> Option<Window> {
            self.has_window.then(|| Window {
                id: WindowId(3),
                app: self.app.clone(),
                title: self.title.into(),
                ..Window::default()
            })
        }

        fn told(&self) -> Vec<&'static str> {
            self.board.told.borrow().clone()
        }

        /// The person clicks into another window.
        fn is_left(&mut self) {
            self.is_behind = true;
            self.clicks();
        }

        fn clicks(&mut self) {
            let now = Instant::now();
            self.did.clicked = Some(now);
            self.clicked_here = Some((now, self.is_behind));
        }

        /// They click on somebody else in the list of the chat app, and its window comes to the front with that.
        fn is_kim(&mut self) {
            self.is_behind = false;
            self.clicks();
            self.says("See you at five, Kim");
        }

        /// What stands in the chat above the field.
        fn says(&mut self, text: &str) {
            self.controls.truncate(1);
            self.controls.push(Control {
                id: ControlId(5),
                role: Role::Text,
                name: text.into(),
                ..Control::default()
            });
        }
    }

    impl Desktop for Desk {
        fn look(&mut self, _: bool) -> Result<Look, Trouble> {
            if self.is_behind {
                let front = Running {
                    name: "Letters".into(),
                    id: "com.example.letters".into(),
                    pid: 8,
                };
                return Ok(Look {
                    window: Some(Window {
                        id: WindowId(4),
                        app: front.clone(),
                        ..Window::default()
                    }),
                    front,
                    ..Look::default()
                });
            }
            Ok(Look {
                front: self.app.clone(),
                window: self.window(),
                controls: self.controls.clone(),
                ..Look::default()
            })
        }

        fn find(&mut self, action: &Action, _: &Look) -> Result<Target, Trouble> {
            if matches!(action, Action::Key(..))
                && let Some(happens) = self.happens_before.pop()
            {
                happens(self);
            }
            if let Action::Key(id, _) = action
                && self.only_takes.is_some_and(|only| only != *id)
            {
                return Err(Trouble::Gone);
            }
            Ok(Target {
                app: self.app.clone(),
                window: self.window(),
                control: self.controls.first().cloned(),
                language: Some("en".into()),
                complete: true,
                ..Target::default()
            })
        }

        fn person_did(&mut self) -> PersonDid {
            self.did
        }

        fn person_clicked_here(&mut self) -> Option<Instant> {
            // The one into the other window is none into this one.
            let (at, is_behind) = self.clicked_here?;
            (is_behind == self.is_behind).then_some(at)
        }

        fn act(&mut self, approved: Approved, signal: &Signal) -> Result<Option<String>, Trouble> {
            signal.check()?;
            if *approved.action() == Action::FocusWindow(WindowId(3)) {
                self.is_behind = false;
                self.came_back += 1;
                return Ok(None);
            }
            if let Some(happens) = self.happens.pop() {
                happens(self);
            }
            if self.is_behind {
                return Err(Trouble::LostFocus("Letters".into()));
            }
            let trouble = self.troubles.pop();
            if trouble == Some(Trouble::Paused) {
                // The person says "wait" and copies something.
                self.board.has_picture.set(false);
            }
            if let Some(trouble) = trouble {
                return Err(trouble);
            }
            match approved.action() {
                Action::Key(_, keys) if keys.main && keys.key == "v" => {
                    self.pasted += 1;
                    self.pasted_a_picture += usize::from(self.board.has_picture.get());
                    if self.takes {
                        self.controls.push(Control {
                            id: ControlId(2),
                            role: Role::Image,
                            ..Control::default()
                        });
                    }
                    if self.marks_its_title {
                        self.title = "* Sam";
                    }
                    if self.leaves_after_it {
                        self.is_left();
                    }
                }
                other => self.others.push(other.clone()),
            }
            Ok(None)
        }

        fn settle(&mut self, _: Duration) -> Settled {
            Settled::Quiet
        }
    }

    struct Someone {
        says: Consent,
        shown: Rc<RefCell<Vec<String>>>,
        /// They copy something while openctrl waits for their hands.
        copies: Option<Rc<Board>>,
    }

    impl Person for Someone {
        fn show(&mut self, scene: Scene) {
            if let Scene::Working(now) = scene {
                if let Some(board) = self.copies.take() {
                    board.has_picture.set(false);
                }
                self.shown.borrow_mut().push(now.title);
            }
        }

        fn wants_no_questions(&self) -> bool {
            true
        }

        fn allows(&mut self, _: &Question, _: bool, _: &Signal) -> Consent {
            self.says
        }

        fn answers(&mut self, _: &str, _: &str, _: &[String], _: &Signal) -> Option<crate::Wish> {
            None
        }

        fn wait_for_resume(&mut self, _: &Signal) {}

        fn added(&mut self) -> Vec<crate::Wish> {
            vec![]
        }
    }

    type Judge = dyn Fn(&Action, &Target, &Told) -> Verdict;

    fn run(desk: &mut Desk, signal: &Signal, judge: &Judge) -> Outcome {
        run_with(Thing::Picture, desk, signal, judge)
    }

    fn run_with(thing: Thing, desk: &mut Desk, signal: &Signal, judge: &Judge) -> Outcome {
        let told = Told {
            words: Some("insert it".into()),
            ..Told::default()
        };
        let board = desk.board.clone();
        let mut lend = || {
            if board.is_locked.get() {
                return Err(KEEPS.into());
            }
            board.has_picture.set(true);
            Ok(Box::new(Lent(board.clone())) as Box<dyn Loan>)
        };
        let mut someone = Someone {
            says: Consent::No,
            shown: desk.shown.clone(),
            copies: desk.copies_meanwhile.then(|| desk.board.clone()),
        };
        let mut hands = Hands {
            desktop: desk,
            person: &mut someone,
            judge,
            signal,
            presenter: None,
            did: false,
            entered: false,
        };
        insert(thing, &mut lend, &told, &mut hands)
    }

    /// A video that is made only after the place was found. All of this happens meanwhile.
    fn run_later(desk: &mut Desk, happens: &[fn(&mut Desk)]) -> Outcome {
        let told = Told::default();
        let board = desk.board.clone();
        let lend = &mut || {
            board.has_picture.set(true);
            Ok(Box::new(Lent(board.clone())) as Box<dyn Loan>)
        };
        let mut someone = Someone {
            says: Consent::No,
            shown: desk.shown.clone(),
            copies: None,
        };
        let signal = Signal::default();
        let judge = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
        let mut with = |desk: &mut Desk, does: &mut dyn FnMut(&mut Hands) -> Outcome| {
            does(&mut Hands {
                desktop: desk,
                person: &mut someone,
                judge: &judge,
                signal: &signal,
                presenter: None,
                did: false,
                entered: false,
            })
        };
        let mut place = None;
        with(desk, &mut |hands| {
            place = Place::find(Thing::Video, &told, hands).ok();
            Outcome::Stopped
        });
        let mut place = place.expect("there is one");
        happens.iter().for_each(|happens| happens(desk));
        with(desk, &mut |hands| match place.look_again(&told, hands) {
            Ok(()) => place.paste(lend, &told, hands),
            Err(end) => end,
        })
    }

    /// They said where it goes and went on with something else. Nobody has to come back and say it again.
    #[test]
    fn a_video_goes_to_its_place_although_it_took_minutes() {
        let built_anew: fn(&mut Desk) = |desk| {
            let field = desk.controls[0].clone();
            desk.controls[0] = Control {
                id: ControlId(9),
                ..field
            };
            desk.only_takes = Some(ControlId(9));
        };
        let writes: fn(&mut Desk) = |desk| {
            desk.did.typed = Some(Instant::now());
            desk.controls[0].value = Some("Here it is:".into());
        };
        for (what, happens, came_back) in [
            ("nothing", vec![], 0),
            ("the page is built anew", vec![built_anew], 0),
            ("they write on there", vec![writes, built_anew], 0),
            ("they go away", vec![Desk::is_left as fn(&mut Desk)], 1),
            ("both", vec![built_anew, Desk::is_left], 1),
        ] {
            let mut desk = Desk::new("Chat", "com.example.chat", Role::TextField);
            let end = run_later(&mut desk, &happens);
            assert_eq!(end, Outcome::Done("Pasted into Chat".into()), "{what}");
            assert_eq!((desk.pasted, desk.came_back), (1, came_back), "{what}");
        }
    }

    /// Nobody takes a video back from somebody who was not meant.
    #[test]
    fn a_video_that_took_minutes_goes_nowhere_else() {
        let calls: fn(&mut Desk) = |desk| desk.is_behind = true;
        let with_keys: fn(&mut Desk) = |desk| {
            desk.did.typed = Some(Instant::now());
            desk.did.switched = desk.did.typed;
            (desk.is_behind, desk.title) = (true, "Kim");
        };
        let types_a_password: fn(&mut Desk) = |desk| desk.controls[0].role = Role::PasswordField;
        let lost = Outcome::Stuck(Trouble::LostFocus("Letters".into()));
        let other = Outcome::Said(shows_something_else("Chat"));
        for (what, happens, end) in [
            ("a call comes up", calls, Some(lost)),
            ("another chat", Desk::is_kim, Some(other.clone())),
            ("another one behind their window", with_keys, Some(other)),
            ("a password", types_a_password, None),
        ] {
            let mut desk = Desk::new("Chat", "com.example.chat", Role::TextField);
            desk.says("Hello, this is Sam");
            let came = run_later(&mut desk, &[happens]);
            match end {
                Some(end) => assert_eq!(came, end, "{what}"),
                None => assert!(matches!(came, Outcome::Said(_)), "{what}"),
            }
            assert_eq!((desk.pasted, desk.told()), (0, vec![]), "{what}");
        }
    }

    fn by_the_rules(desk: &mut Desk) -> Outcome {
        let judge = |action: &Action, target: &Target, told: &Told| {
            Rules::default().judge(action, target, told)
        };
        run(desk, &Signal::default(), &judge)
    }

    #[test]
    fn it_is_pasted_once_and_the_clipboard_comes_back() {
        for (app, id, role) in [
            ("Mail", "com.example.mail", Role::TextArea),
            ("Letters", "com.example.letters", Role::TextArea),
            ("Tables", "com.example.tables", Role::Cell),
            ("Chat", "com.example.chat", Role::TextField),
        ] {
            let mut desk = Desk::new(app, id, role);
            assert_eq!(
                by_the_rules(&mut desk),
                Outcome::Done(format!("Pasted into {app}"))
            );
            assert_eq!((desk.pasted, desk.pasted_a_picture), (1, 1), "{app}");
            assert_eq!(desk.told(), ["later"], "{app}");
            // No Return, and no button.
            assert!(desk.others.is_empty(), "{app}");
        }
    }

    #[test]
    fn nobody_is_told_that_it_is_there_if_nothing_changed() {
        let mut desk = Desk::mail();
        desk.takes = false;
        let Outcome::Said(text) = by_the_rules(&mut desk) else {
            panic!("it says so");
        };
        assert!(text.contains("no change in Mail"), "{text}");
        assert_eq!((desk.pasted, desk.told()), (1, vec!["later"]));
    }

    #[test]
    fn what_cannot_come_back_stays_on_the_clipboard() {
        let mut desk = Desk::mail();
        desk.board.is_locked.set(true);
        assert_eq!(by_the_rules(&mut desk), Outcome::Said(KEEPS.into()));
        assert_eq!(desk.pasted, 0);
    }

    #[test]
    fn a_stop_comes_before_the_key_and_gives_everything_back() {
        let mut desk = Desk::mail();
        let signal = Signal::default();
        signal.stop();
        let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
        assert_eq!(run(&mut desk, &signal, &go), Outcome::Stopped);
        assert_eq!((desk.pasted, desk.told()), (0, vec!["back"]));
    }

    #[test]
    fn the_rules_stay_in_charge() {
        let mut desk = Desk::mail();
        let never = |_: &Action, _: &Target, _: &Told| Verdict::Never("Not there.".into());
        let end = run(&mut desk, &Signal::default(), &never);
        assert_eq!(end, Outcome::Said("Not there.".into()));
        assert_eq!((desk.pasted, desk.told()), (0, vec!["back"]));
    }

    /// Otherwise a password that they have just copied would be in the message.
    #[test]
    fn what_the_person_copied_in_between_is_not_pasted() {
        let mut desk = Desk::mail();
        desk.troubles = vec![Trouble::Paused];
        assert_eq!(by_the_rules(&mut desk), Outcome::Said(COPIED_ELSE.into()));
        assert_eq!(desk.pasted, 0);
    }

    #[test]
    fn a_key_that_may_have_arrived_is_not_sent_again() {
        let mut desk = Desk::mail();
        desk.troubles = vec![Trouble::Unclear];
        assert_eq!(by_the_rules(&mut desk), Outcome::Stuck(Trouble::Unclear));
        assert_eq!((desk.pasted, desk.told()), (0, vec!["later"]));
        let mut desk = Desk::mail();
        desk.troubles = vec![Trouble::LostFocus("Chat".into())];
        assert_eq!(
            by_the_rules(&mut desk),
            Outcome::Stuck(Trouble::LostFocus("Chat".into()))
        );
        assert_eq!((desk.pasted, desk.told()), (0, vec!["back"]));
    }

    /// It waits until their hands rest. Then the picture goes where it was ordered to, once, and nothing into their window.
    #[test]
    fn a_click_into_another_window_does_not_keep_a_picture_out() {
        let mut desk = Desk::mail();
        desk.happens = vec![Desk::is_left, Desk::is_left];
        assert_eq!(
            by_the_rules(&mut desk),
            Outcome::Done("Pasted into Mail".into())
        );
        assert_eq!((desk.pasted, desk.pasted_a_picture), (1, 1));
        assert_eq!((desk.came_back, desk.told()), (2, vec!["later"]));
    }

    /// The field has the same name for everybody, and the window often the same title. Nobody takes a picture back.
    #[test]
    fn nothing_is_pasted_for_somebody_else_after_they_opened_another_chat() {
        let with_keys: fn(&mut Desk) = |desk| {
            desk.did.typed = Some(Instant::now());
            desk.did.switched = desk.did.typed;
            (desk.is_behind, desk.title) = (true, "Kim");
        };
        let in_a_pause: fn(&mut Desk) = |desk| {
            desk.is_kim();
            desk.troubles = vec![Trouble::Held];
        };
        let comes_back: [fn(&mut Desk); 2] = [Desk::is_kim, Desk::is_left];
        for (what, before, happens) in [
            ("away and back", vec![], vec![with_keys]),
            (
                "in the same window",
                vec![Desk::is_kim as fn(&mut Desk)],
                vec![],
            ),
            ("back by themselves", comes_back.to_vec(), vec![]),
            ("while they hold a key", vec![], vec![in_a_pause]),
        ] {
            let mut desk = Desk::new("Chat", "com.example.chat", Role::TextField);
            desk.says("Hello, this is Sam");
            desk.takes = true;
            (desk.happens_before, desk.happens) = (before, happens);
            let end = by_the_rules(&mut desk);
            assert_eq!(end, Outcome::Said(elsewhere("Chat")), "{what}");
            assert_eq!((desk.pasted, desk.told()), (0, vec!["back"]), "{what}");
        }
    }

    /// The picture goes to where it was ordered to, so what they did there is no reason to hold it back.
    #[test]
    fn whoever_writes_on_in_the_same_document_gets_their_picture() {
        let mut desk = Desk::mail();
        desk.happens_before = vec![|desk| {
            desk.did.typed = Some(Instant::now());
            desk.clicks();
            desk.controls[0].value = Some("And this is how it looks:".into());
        }];
        let end = by_the_rules(&mut desk);
        assert_eq!(end, Outcome::Done("Pasted into Mail".into()));
        assert_eq!((desk.pasted, desk.told()), (1, vec!["later"]));
        // One more message from somebody else came in while they were away.
        let mut desk = Desk::new("Chat", "com.example.chat", Role::TextField);
        desk.title = "(2) Sam";
        desk.happens = vec![|desk| {
            desk.is_left();
            desk.title = "(3) Sam";
        }];
        let end = by_the_rules(&mut desk);
        assert_eq!(end, Outcome::Done("Pasted into Chat".into()));
    }

    /// Many apps put a star or a word there as soon as something was changed.
    #[test]
    fn a_title_that_changes_with_the_picture_shows_that_it_is_there() {
        for goes_away in [false, true] {
            let mut desk = Desk::mail();
            desk.marks_its_title = true;
            desk.takes = false;
            let switches: fn(&mut Desk) = |desk| {
                desk.did.switched = Some(Instant::now());
                desk.is_behind = true;
            };
            desk.happens.extend(goes_away.then_some(switches));
            let end = by_the_rules(&mut desk);
            assert_eq!(end, Outcome::Done("Pasted into Mail".into()), "{goes_away}");
            assert_eq!(desk.came_back, usize::from(goes_away));
        }
    }

    /// The key would mean something else together with theirs. Nothing was pasted, so this is no second time.
    #[test]
    fn a_key_that_they_hold_does_not_keep_a_picture_out() {
        let mut desk = Desk::mail();
        desk.troubles = vec![Trouble::Held, Trouble::Held];
        assert_eq!(
            by_the_rules(&mut desk),
            Outcome::Done("Pasted into Mail".into())
        );
        assert_eq!((desk.pasted, desk.came_back), (1, 0));
    }

    /// In the one for cutting, for example. Then the app is the first one below it, and nobody has gone to another one.
    #[test]
    fn what_they_type_in_a_window_of_openctrl_does_not_keep_a_picture_out() {
        let mut desk = Desk::mail();
        desk.happens = vec![|desk| {
            desk.did.typed = Some(Instant::now());
            desk.troubles = vec![Trouble::LostFocus("openctrl".into())];
        }];
        let end = by_the_rules(&mut desk);
        assert_eq!(end, Outcome::Done("Pasted into Mail".into()));
        assert_eq!((desk.pasted, desk.came_back), (1, 0));
        assert_eq!(desk.shown.borrow()[0], WAITS);
    }

    /// A call, for example. And whoever goes away again and again wants to be somewhere else.
    #[test]
    fn nobody_fights_over_the_window_for_a_picture() {
        let calls: fn(&mut Desk) = |desk| desk.is_behind = true;
        let switches: fn(&mut Desk) = |desk| {
            desk.did.switched = Some(Instant::now());
            desk.is_behind = true;
        };
        for (happens, times) in [
            (vec![calls; 9], 0),
            (vec![Desk::is_left; 9], 3),
            // That they went away before says nothing about what comes up by itself later.
            (vec![calls, switches], 1),
            (vec![calls, Desk::is_left], 1),
        ] {
            let mut desk = Desk::mail();
            desk.happens = happens;
            let lost = Trouble::LostFocus("Letters".into());
            assert_eq!(by_the_rules(&mut desk), Outcome::Stuck(lost));
            assert_eq!((desk.pasted, desk.came_back), (0, times));
            assert_eq!(desk.told(), ["back"]);
        }
    }

    /// Whoever goes to another window often does that to copy something, or to change the video once more. Then there is nothing left
    /// to do in the app, so nobody is taken back to it.
    #[test]
    fn what_cannot_be_pasted_any_more_takes_nobody_away_from_their_window() {
        let copies: fn(&mut Desk) = |desk| {
            desk.is_left();
            desk.board.has_picture.set(false);
        };
        let changes: fn(&mut Desk) = |desk| {
            desk.is_left();
            desk.board.is_outdated.set(true);
        };
        for (happens, why) in [(copies, COPIED_ELSE), (changes, OLD_ONE)] {
            let mut desk = Desk::mail();
            desk.happens = vec![happens];
            assert_eq!(by_the_rules(&mut desk), Outcome::Said(why.into()));
            assert_eq!((desk.pasted, desk.came_back), (0, 0), "{why}");
            assert!(desk.shown.borrow().is_empty(), "nobody is waited for");
        }
        let mut desk = Desk::mail();
        desk.happens = vec![Desk::is_left];
        desk.copies_meanwhile = true;
        assert_eq!(by_the_rules(&mut desk), Outcome::Said(COPIED_ELSE.into()));
        assert_eq!((desk.pasted, desk.came_back), (0, 0));
    }

    #[test]
    fn the_bar_says_what_goes_there() {
        for (thing, name) in [(Thing::Picture, "picture"), (Thing::Video, "video")] {
            let mut desk = Desk::mail();
            desk.happens = vec![Desk::is_left];
            let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
            run_with(thing, &mut desk, &Signal::default(), &go);
            let doing = format!("Putting the {name} into the app");
            assert_eq!(*desk.shown.borrow(), [WAITS.into(), doing]);
        }
    }

    /// Another window is in front because they went there, and that says nothing about the picture.
    #[test]
    fn nobody_is_told_that_it_is_there_because_they_went_elsewhere() {
        let mut desk = Desk::mail();
        desk.takes = false;
        desk.leaves_after_it = true;
        let Outcome::Said(text) = by_the_rules(&mut desk) else {
            panic!("it says so");
        };
        assert!(text.contains("no change in Mail"), "{text}");
        assert_eq!((desk.pasted, desk.came_back), (1, 0));
    }

    #[test]
    fn where_no_picture_can_go_the_person_hears_what_to_say() {
        let empty = Desk {
            controls: Vec::new(),
            ..Desk::mail()
        };
        let closed = Desk {
            has_window: false,
            ..Desk::mail()
        };
        for mut desk in [
            empty,
            closed,
            Desk::new("Files", "explorer.exe", Role::Row),
            Desk::new("Files", "com.apple.finder", Role::Row),
            Desk::new("Bank", "com.example.bank", Role::PasswordField),
        ] {
            let Outcome::Said(text) = by_the_rules(&mut desk) else {
                panic!("it says so");
            };
            assert!(text.contains('“'), "{text}");
            assert_eq!((desk.pasted, desk.told()), (0, vec![]), "{text}");
        }
    }

    /// It is a file, so it also goes where files are. What is said about it calls it a video.
    #[test]
    fn a_video_goes_where_files_go() {
        let inserts = |desk: &mut Desk| {
            let judge = |action: &Action, target: &Target, told: &Told| {
                Rules::default().judge(action, target, told)
            };
            run_with(Thing::Video, desk, &Signal::default(), &judge)
        };
        for (app, id, role) in [
            ("Chat", "com.example.chat", Role::TextField),
            ("Files", "com.apple.finder", Role::Row),
            ("Files", "explorer.exe", Role::Row),
        ] {
            let mut desk = Desk::new(app, id, role);
            let end = Outcome::Done(format!("Pasted into {app}"));
            assert_eq!(inserts(&mut desk), end, "{id}");
            assert_eq!((desk.pasted, desk.told()), (1, vec!["later"]), "{id}");
        }
        let empty = Desk {
            controls: Vec::new(),
            ..Desk::mail()
        };
        for mut desk in [
            empty,
            Desk::new("Bank", "com.example.bank", Role::PasswordField),
        ] {
            let Outcome::Said(text) = inserts(&mut desk) else {
                panic!("it says so");
            };
            assert!(
                text.contains("video") && !text.contains("picture"),
                "{text}"
            );
            assert_eq!(desk.pasted, 0);
        }
    }

    fn key(key: &str) -> Action {
        let keys = Keys {
            key: key.into(),
            main: true,
            ..Keys::default()
        };
        Action::Key(ControlId(1), keys)
    }

    /// They hid something while the task went on. It may neither send the old one, nor a message without any.
    #[test]
    fn a_task_ends_if_what_it_sends_was_changed() {
        for (before, why) in [(key("k"), NOT_SENT), (key("v"), PASTED_BEFORE)] {
            let board = Rc::new(Board::default());
            board.has_picture.set(true);
            let handed = HandedOver::new(Box::new(Lent(board.clone())));
            let judge = |action: &Action| {
                let target = Target::default();
                handed.judge(action, &target, || fake::go(action, &target))
            };
            assert!(matches!(judge(&before), Verdict::Go(_)));
            assert_eq!(handed.why_not(), None);
            board.is_outdated.set(true);
            for action in [key("v"), key("k"), Action::Press(ControlId(2))] {
                assert!(matches!(judge(&action), Verdict::Never(said) if said == why));
            }
            // Nothing is as it was, whatever they do next.
            board.is_outdated.set(false);
            assert!(matches!(judge(&key("v")), Verdict::Never(_)));
            assert_eq!(handed.why_not(), Some(why));
        }
    }

    #[test]
    fn a_task_pastes_only_while_the_picture_is_there() {
        let board = Rc::new(Board::default());
        let handed = HandedOver::new(Box::new(Lent(board.clone())));
        let menu = |name: &str| Action::Menu(vec!["Edit".into(), name.into()]);
        for is_there in [true, false] {
            board.has_picture.set(is_there);
            for (action, pastes) in [
                (key("v"), true),
                (menu("Paste"), true),
                (key("k"), false),
                (menu("Select All"), false),
            ] {
                let mut asked = 0;
                let verdict = handed.judge(&action, &Target::default(), || {
                    asked += 1;
                    Verdict::Never("The rules say so.".into())
                });
                let Verdict::Never(why) = verdict else {
                    panic!("nobody allowed it");
                };
                let is_refused = pastes && !is_there;
                assert_eq!(asked, usize::from(!is_refused), "{action:?}");
                assert_eq!(why == NOT_THERE, is_refused, "{action:?}");
            }
        }
    }
}
