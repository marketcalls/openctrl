//! Closes the window of a presentation, before openctrl writes its file anew or puts it away. The app does not notice by itself what
//! happens to a file that it shows, and on Windows nobody else can write it as long as it is open there.

use crate::action::{Action, Keys};
use crate::hands::{gap, is_at_it};
use crate::local::stuck;
use crate::own_window::OwnWindow;
use crate::safety::typing::is_for_slides;
use crate::safety::{Told, Verdict};
use crate::screen::{ControlId, Look, Running, Target, Trouble, Window, WindowId};
use crate::slides::Presenter;
use crate::task::{Hands, Outcome};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

/// What came of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    /// No window shows it.
    NotOpen,
    /// It was open, and now it is not.
    Gone,
    /// It is still open. Mostly the app asked whether to save, so somebody has changed it there, and openctrl chose "Cancel". Nobody may
    /// write over the file then.
    Stays,
}

/// One file can be open in several windows. More of them have only a similar name.
const MOST: usize = 3;
/// At most this long until the window is gone or the app asks something.
const CLOSES: Duration = Duration::from_millis(if cfg!(test) { 50 } else { 5_000 });
const A_MOMENT: Duration = Duration::from_millis(if cfg!(test) { 1 } else { 100 });
/// What the bar says when it goes on after the hands of the person.
const DOING: &str = "Closing the presentation";

/// Closes every window that shows this presentation, by the same rules as everything else and without ever asking the person. Blocks, so
/// never on the UI thread. An error is Stop, or that nobody can see the screen.
pub fn close(file: &Path, told: &Told, hands: &mut Hands) -> Result<Closed, Outcome> {
    let Some(name) = file.file_stem().and_then(|it| it.to_str()) else {
        return Ok(Closed::NotOpen);
    };
    // A change that is not saved yet, for example. What the rules would ask about is left out here, in every mode.
    let judge = hands.judge;
    let never_asks =
        |action: &Action, target: &Target, told: &Told| match judge(action, target, told) {
            Verdict::Ask(question) => Verdict::Never(question.title),
            verdict => verdict,
        };
    let mut hands = Hands {
        desktop: &mut *hands.desktop,
        person: &mut *hands.person,
        judge: &never_asks,
        signal: hands.signal,
        presenter: hands.presenter,
        did: false,
        entered: false,
    };
    let mut closing = Closing {
        name,
        apps: Apps::of(hands.presenter),
        told,
        hands: &mut hands,
    };
    for closed in 0..=MOST {
        let look = closing.look()?;
        match closing.shown_in(&look) {
            None if closed == 0 => return Ok(Closed::NotOpen),
            None => return Ok(Closed::Gone),
            Some(window) if closed == MOST || !closing.ends(&window, look)? => break,
            Some(_) => {}
        }
    }
    Ok(Closed::Stays)
}

/// Before that file is opened again, which brings it to the front. Waits for the first moment between two keys or clicks of the person, as
/// before every step that does so, and says whether there is one. Without it the file stays closed.
pub fn may_come_up(hands: &mut Hands) -> bool {
    !is_at_it(hands.desktop) || gap(hands.desktop, hands.signal) == Ok(true)
}

/// The apps that show presentations on this computer. Asking the system for them takes a moment, so whoever looks at many windows asks
/// once.
pub(crate) struct Apps {
    default: Option<Running>,
    names: Vec<String>,
}

impl Apps {
    pub(crate) fn of(presenter: Option<&dyn Presenter>) -> Apps {
        Apps {
            default: presenter.and_then(|it| it.app_for(None)),
            names: presenter.map_or_else(Vec::new, |it| it.names_of_apps()),
        }
    }

    pub(crate) fn have(&self, app: &Running) -> bool {
        let is_default = |it: &Running| it.id.eq_ignore_ascii_case(&app.id);
        let is_it = |name: &String| name.to_lowercase() == app.name.to_lowercase();
        is_for_slides(&app.id)
            || self.default.as_ref().is_some_and(is_default)
            || self.names.iter().any(is_it)
    }
}

struct Closing<'a, 'b> {
    /// Of the file, without its ending.
    name: &'a str,
    apps: Apps,
    told: &'a Told,
    hands: &'a mut Hands<'b>,
}

impl Closing<'_, '_> {
    /// Waits as long as the person said "wait".
    fn look(&mut self) -> Result<Look, Outcome> {
        loop {
            match self.hands.desktop.look(false) {
                Err(Trouble::Paused) => {
                    let desktop = &mut *self.hands.desktop;
                    let left = &mut || desktop.person_left();
                    let person = &mut *self.hands.person;
                    person.wait_until_back(self.hands.signal, None, left);
                }
                seen => return seen.map_err(stuck),
            }
        }
    }

    /// The window in front comes first.
    fn shown_in(&self, look: &Look) -> Option<Window> {
        let windows = look.window.iter().chain(&look.others);
        let mut windows = windows.filter(|it| !it.dialog && self.apps.have(&it.app));
        windows
            .find(|it| is_title_of(&it.title, self.name))
            .cloned()
    }

    /// Whether this window goes away.
    fn ends(&mut self, window: &Window, mut look: Look) -> Result<bool, Outcome> {
        let is_in_front = |look: &Look| look.window.as_ref().map(|it| it.id) == Some(window.id);
        let began = Instant::now();
        if !is_in_front(&look) {
            let mut own = OwnWindow::new(&look, began, DOING);
            if !self.does(Action::FocusWindow(window.id), &look, &mut own)? {
                return Ok(false);
            }
            look = self.look()?;
        }
        let Some(control) = has_the_keys(&look).filter(|_| is_in_front(&look)) else {
            return Ok(false);
        };
        let mut own = OwnWindow::new(&look, began, DOING);
        let close = Keys {
            key: "w".into(),
            main: true,
            ..Keys::default()
        };
        Ok(self.does(Action::Key(control, close), &look, &mut own)? && self.is_gone(window.id)?)
    }

    /// Waits until it is, or until the app asks something.
    fn is_gone(&mut self, window: WindowId) -> Result<bool, Outcome> {
        let end = Instant::now() + CLOSES;
        let mut was_missing = false;
        loop {
            self.hands.desktop.settle(A_MOMENT);
            let began = Instant::now();
            let look = self.look()?;
            let is_there = self.shown_in(&look).is_some_and(|it| it.id == window);
            let asks = look.window.as_ref().filter(|it| it.dialog);
            let asks = asks.filter(|it| self.apps.have(&it.app));
            // A window about which the app asks something stays in the list. So a question without it is about another presentation. But an
            // app that is busy may leave it out once, and a question can be called like the window that it hangs on.
            match asks {
                Some(question) if is_there || is_title_of(&question.title, self.name) => {
                    self.cancels(&look, began)?;
                    return Ok(false);
                }
                Some(_) if !was_missing => was_missing = true,
                _ if !is_there => return Ok(true),
                _ => {}
            }
            if Instant::now() >= end {
                return Ok(false);
            }
            thread::sleep(A_MOMENT);
        }
    }

    /// Escape means "Cancel" in every language, so the presentation stays as the person left it.
    fn cancels(&mut self, look: &Look, began: Instant) -> Result<(), Outcome> {
        let Some(control) = has_the_keys(look) else {
            return Ok(());
        };
        let escape = Keys {
            key: "escape".into(),
            ..Keys::default()
        };
        let mut own = OwnWindow::new(look, began, DOING);
        self.does(Action::Key(control, escape), look, &mut own)
            .map(|_| ())
    }

    /// Whether it was done.
    fn does(&mut self, action: Action, look: &Look, own: &mut OwnWindow) -> Result<bool, Outcome> {
        match own.step(&action, look, self.told, self.hands) {
            Err(Outcome::Stopped) => Err(Outcome::Stopped),
            done => Ok(done.is_ok()),
        }
    }
}

/// The control that gets what is typed, and if nobody can tell, anything in the window.
fn has_the_keys(look: &Look) -> Option<ControlId> {
    let focused = look.controls.iter().find(|it| it.focused);
    focused.or(look.controls.first()).map(|it| it.id)
}

/// Whether the title of a window begins with the name of a file, with or without the ending of the file, and then says something else,
/// such as the name of the app. "Water (2)" and "Water and air" are other files than "Water".
pub(crate) fn is_title_of(title: &str, name: &str) -> bool {
    let title = title.trim_start_matches(['*', ' ']);
    let Some(rest) = title.strip_prefix(name) else {
        return false;
    };
    let rest = rest.strip_prefix(".pptx").unwrap_or(rest).trim_start();
    let parts = ['-', '\u{2013}', '\u{2014}', '|', '[', ':'];
    rest.is_empty() || (rest.starts_with(parts) && !rest.contains(".pptx"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hands::{LONGEST, PersonDid};
    use crate::safety::Rules;
    use crate::slides::{Look as Dress, Presentation, Presenter, Slide};
    use crate::task::fake::*;
    use crate::task::stage::{Stage, stage};
    use std::rc::Rc;

    fn presentation(name: &str) -> Presentation {
        Presentation {
            name: name.into(),
            look: Dress::default(),
            slides: vec![Slide {
                title: "Water runs".into(),
                ..Slide::default()
            }],
            ..Presentation::default()
        }
    }

    /// Notes, and behind them these presentations in an app that the real rules know.
    fn desk(files: &[&str], closes: Closes) -> (Stage, Rc<Presents>) {
        let notes = pane(1, "Notes", "Water", vec![text("Milk")]);
        let mut stage = stage(vec![notes.clone()], []);
        let presents = Presents::new(&stage.world);
        *presents.apps.borrow_mut() = vec![slides_app("Slides", "com.apple.iWork.Keynote")];
        let signal = stage.world.borrow().signal.clone();
        for file in files {
            let written = presents.write(&presentation(file), None, false, &signal);
            let app = presents.app_for(None).unwrap();
            presents
                .open(&written.unwrap().file, &app, &signal)
                .unwrap();
        }
        let mut world = stage.world.borrow_mut();
        world.show(notes);
        world.rules = Some(Rules::default());
        world.closes = Some(closes);
        drop(world);
        stage.presenter = Some(presents.clone());
        (stage, presents)
    }

    fn told(words: Option<&str>) -> Told {
        Told {
            words: words.map(Into::into),
            read_foreign_text: true,
            ..Told::default()
        }
    }

    fn closed(stage: &mut Stage, file: &str, words: Option<&str>) -> Result<Closed, Outcome> {
        let result = stage.hands(|hands| close(Path::new(file), &told(words), hands));
        assert!(
            stage.person.questions.is_empty(),
            "{:?}",
            stage.person.questions
        );
        result
    }

    fn titles(stage: &Stage) -> Vec<String> {
        let world = stage.world.borrow();
        world
            .panes
            .iter()
            .map(|it| it.window.title.clone())
            .collect()
    }

    /// Whoever asked for it, and whether or not they want to be asked about some steps.
    #[test]
    fn the_window_of_the_file_goes_and_all_others_stay() {
        for words in [
            Some("make the title on slide 3 larger"),
            Some("go on"),
            None,
        ] {
            for wants_no_questions in [false, true] {
                let files = ["Water", "Water (2)", "Water and air"];
                let (mut stage, _) = desk(&files, Closes::AtOnce);
                stage.person.wants_no_questions = wants_no_questions;
                assert_eq!(closed(&mut stage, "Water.pptx", words), Ok(Closed::Gone));
                let left = ["Water (2) - Slides", "Water and air - Slides", "Water"];
                let mut titles = titles(&stage);
                titles.sort_by_key(|it| left.iter().position(|left| left == it));
                assert_eq!(titles, left);
                assert_eq!(closed(&mut stage, "Water.pptx", words), Ok(Closed::NotOpen));
            }
        }
    }

    #[test]
    fn an_app_that_asks_whether_to_save_gets_no_answer() {
        let (mut stage, _) = desk(&["Water"], Closes::AfterAQuestion);
        assert_eq!(closed(&mut stage, "Water.pptx", None), Ok(Closed::Stays));
        assert_eq!(titles(&stage).last().unwrap(), "Water - Slides");
        let inputs = stage.inputs();
        assert_eq!(inputs.len(), 3, "{inputs:?}");
        assert!(inputs[2].starts_with("Close the question"), "{inputs:?}");
    }

    /// Somebody has worked on "Water", and its app still asks them about it. That says nothing about the other presentation.
    #[test]
    fn the_open_question_of_another_presentation_is_left_alone() {
        let (mut stage, presents) = desk(&["Water", "Water (2)"], Closes::AtOnce);
        let app = presents.app_for(None).unwrap();
        let mut question = dialog(70, "Water", "Keep this document?", vec![text("Cancel")]);
        question.window.app = app;
        // It comes to the front as soon as the window before it is gone.
        let mut world = stage.world.borrow_mut();
        let mut panes = world.panes.iter();
        let second = panes.position(|it| it.window.title == "Water (2) - Slides");
        let second = world.panes.remove(second.unwrap());
        world.show(question);
        world.show(second);
        drop(world);
        assert_eq!(closed(&mut stage, "Water (2).pptx", None), Ok(Closed::Gone));
        let inputs = stage.inputs();
        assert_eq!(inputs, ["Close the window in Water (2) - Slides"]);
    }

    /// The app is busy with its question and does not tell of its window in time. So nobody may write over the file yet.
    #[test]
    fn a_window_that_is_missing_while_its_app_asks_is_not_gone() {
        // The app calls the question like its window, or not at all.
        for title in ["", "Water"] {
            let (mut stage, _) = desk(&["Water"], Closes::AfterAQuestion);
            stage.after(2, Moment::Look, move |world| {
                let last = world.panes.len() - 1;
                world.panes[last].window.title = title.into();
                let behind = world.panes.remove(last - 1);
                assert_eq!(behind.window.title, "Water - Slides");
                world.after(0, Moment::Look, |world| {
                    let front = world.panes.len() - 1;
                    world.panes.insert(front, behind);
                });
            });
            assert_eq!(closed(&mut stage, "Water.pptx", None), Ok(Closed::Stays));
            let inputs = stage.inputs();
            assert!(inputs[2].starts_with("Close the question"), "{inputs:?}");
        }
    }

    /// The system says in the title that something is not saved. Nobody asks then whether it can go.
    #[test]
    fn what_is_not_saved_stays_open() {
        let (mut stage, _) = desk(&["Water"], Closes::AtOnce);
        for pane in &mut stage.world.borrow_mut().panes {
            pane.window.title = pane.window.title.replace(" - Slides", " \u{2014} Edited");
        }
        assert_eq!(closed(&mut stage, "Water.pptx", None), Ok(Closed::Stays));
        assert!(titles(&stage).contains(&"Water \u{2014} Edited".into()));
    }

    #[test]
    fn a_window_that_does_not_go_stays() {
        let (mut stage, _) = desk(&["Water"], Closes::Never);
        assert_eq!(closed(&mut stage, "Water.pptx", None), Ok(Closed::Stays));
    }

    #[test]
    fn stop_ends_it_before_the_next_input() {
        for moment in [Moment::Look, Moment::Find] {
            for times in 0..2 {
                let (mut stage, _) = desk(&["Water"], Closes::AtOnce);
                stage.after(times, moment, |world| world.signal.stop());
                assert_eq!(
                    closed(&mut stage, "Water.pptx", None),
                    Err(Outcome::Stopped)
                );
                assert!(titles(&stage).contains(&"Water - Slides".into()));
            }
        }
    }

    /// Somebody who says "wait" wants it all the same.
    #[test]
    fn after_a_pause_it_goes_on() {
        let (mut stage, _) = desk(&["Water"], Closes::AtOnce);
        stage.after(1, Moment::Look, |world| world.signal.pause());
        assert_eq!(closed(&mut stage, "Water.pptx", None), Ok(Closed::Gone));
    }

    #[test]
    fn it_comes_up_again_only_between_two_keys() {
        let may = |types_until: Option<Duration>| {
            let (mut stage, _) = desk(&[], Closes::AtOnce);
            let until = types_until.map(|it| Instant::now() + it);
            stage.world.borrow_mut().hands = Some(Box::new(move || PersonDid {
                typed: until.map(|it| it.min(Instant::now())),
                ..PersonDid::default()
            }));
            stage.hands(may_come_up)
        };
        assert!(may(None));
        assert!(may(Some(LONGEST / 2)));
        assert!(!may(Some(Duration::from_secs(3_600))));
    }

    #[test]
    fn a_title_names_the_file_as_the_apps_write_it() {
        for title in [
            "Water",
            "Water.pptx",
            "Water - Slides",
            "Water.pptx - Slides",
            "Water.pptx  -  Read-Only - Slides",
            "Water \u{2014} Edited",
            "*Water.pptx \u{2013} Slides",
        ] {
            assert!(is_title_of(title, "Water"), "{title}");
        }
        for title in [
            "",
            "Waterfall",
            "Water (2).pptx - Slides",
            "Water and air",
            "Water.docx - Letters",
            "Water - part two.pptx - Slides",
            "About Water",
        ] {
            assert!(!is_title_of(title, "Water"), "{title}");
        }
    }
}
