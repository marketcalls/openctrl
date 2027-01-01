//! Puts a finished picture, or the file of a video, into the app that was used before: it lies on the clipboard for a moment, one key
//! pastes it, and then everything that was on the clipboard is back.
//!
//! This only ever pastes. It presses no Return and no button, so nothing is sent. The key goes through the safety rules like any
//! other, and the desktop checks the stop signal and the focus right before it.

use crate::action::{Action, Keys};
use crate::local;
use crate::safety::{Told, Verdict, pastes};
use crate::screen::{Control, FILE_MANAGERS, Look, Role, Target, Trouble};
use crate::task::{Hands, Outcome};
use std::cell::Cell;
use std::time::Duration;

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
    let look = hands.desktop.look_at_front(false).map_err(local::stuck);
    let look = match look.and_then(|look| local::without_menu(look, told, hands)) {
        Ok(look) => look,
        Err(end) => return end,
    };
    let app = app(&look);
    let Some(control) = goal(&look) else {
        return Outcome::Said(format!(
            "I see no place for the {} in {app}.\nOpen the app and the text that it should go into, and say “insert it” again.",
            thing.name()
        ));
    };
    if let Some(why) = takes_none(thing, &look, control, &app) {
        return Outcome::Said(why);
    }
    let paste = Action::Key(
        control.id,
        Keys {
            key: "v".into(),
            main: true,
            ..Keys::default()
        },
    );
    let loan = match lend() {
        Ok(loan) => loan,
        Err(why) => return Outcome::Said(why),
    };
    let pasted = press(&paste, &look, told, &*loan, hands);
    match pasted {
        Ok(()) => {
            loan.give_back_later();
            tell(&look, &app, hands)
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

const COPIED_ELSE: &str =
    "Something else was copied in the meantime, so I did not paste.\nSay “insert it” again.";
const OLD_ONE: &str =
    "You changed the video meanwhile, so I did not paste the old one.\nSay “insert it” again.";

/// The rules decide as always. In addition, it still has to lie there: the person may have copied something while they
/// were asked, or while they had the mouse, and that must not end up in a message. Nor must what they have hidden since.
fn press(
    paste: &Action,
    look: &Look,
    told: &Told,
    loan: &dyn Loan,
    hands: &mut Hands,
) -> Result<(), Outcome> {
    let judge = hands.judge;
    let judge = |action: &Action, target: &Target, told: &Told| {
        if !loan.is_there() {
            return Verdict::Never(COPIED_ELSE.into());
        }
        if loan.is_outdated() {
            return Verdict::Never(OLD_ONE.into());
        }
        judge(action, target, told)
    };
    let mut same = Hands {
        desktop: &mut *hands.desktop,
        person: &mut *hands.person,
        judge: &judge,
        signal: hands.signal,
        did: hands.did,
        entered: hands.entered,
    };
    let pasted = local::step(paste, look, told, &mut same);
    (hands.did, hands.entered) = (same.did, same.entered);
    pasted.map(drop)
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
fn tell(before: &Look, app: &str, hands: &mut Hands) -> Outcome {
    hands.desktop.settle(SHOWS);
    let has_changed = match hands.desktop.look_at_front(false) {
        Ok(now) => has_changed(before, &now),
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

fn has_changed(before: &Look, now: &Look) -> bool {
    let window = |look: &Look| look.window.as_ref().map(|it| (it.id, it.title.clone()));
    let controls = |look: &Look| -> Vec<_> {
        let all = look.controls.iter();
        all.map(|it| (it.role, it.name.clone(), it.value.clone(), it.place))
            .collect()
    };
    window(before) != window(now)
        || controls(before) != controls(now)
        || before.before_caret != now.before_caret
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::safety::{Approved, Question, Rules, fake};
    use crate::scene::Scene;
    use crate::screen::{ControlId, Desktop, Running, Settled, Signal, Window, WindowId};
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
        troubles: Vec<Trouble>,
        pasted: usize,
        /// With a picture on the clipboard at that moment.
        pasted_a_picture: usize,
        others: Vec<Action>,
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
                troubles: Vec::new(),
                pasted: 0,
                pasted_a_picture: 0,
                others: Vec::new(),
            }
        }

        fn mail() -> Desk {
            Desk::new("Mail", "com.example.mail", Role::TextArea)
        }

        fn window(&self) -> Option<Window> {
            self.has_window.then(|| Window {
                id: WindowId(3),
                app: self.app.clone(),
                ..Window::default()
            })
        }

        fn told(&self) -> Vec<&'static str> {
            self.board.told.borrow().clone()
        }
    }

    impl Desktop for Desk {
        fn look(&mut self, _: bool) -> Result<Look, Trouble> {
            Ok(Look {
                front: self.app.clone(),
                window: self.window(),
                controls: self.controls.clone(),
                ..Look::default()
            })
        }

        fn find(&mut self, _: &Action, _: &Look) -> Result<Target, Trouble> {
            Ok(Target {
                app: self.app.clone(),
                window: self.window(),
                control: self.controls.first().cloned(),
                language: Some("en".into()),
                complete: true,
                ..Target::default()
            })
        }

        fn act(&mut self, approved: Approved, signal: &Signal) -> Result<Option<String>, Trouble> {
            signal.check()?;
            let trouble = self.troubles.pop();
            if trouble == Some(Trouble::Paused) {
                // The person copies something before they let go of the mouse.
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
    }

    impl Person for Someone {
        fn show(&mut self, _: Scene) {}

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
        let mut hands = Hands {
            desktop: desk,
            person: &mut Someone { says: Consent::No },
            judge,
            signal,
            did: false,
            entered: false,
        };
        insert(thing, &mut lend, &told, &mut hands)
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
