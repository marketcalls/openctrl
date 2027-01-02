//! With the real app for presentations of this computer, and with its real trash. Each test opens windows, presses the keys that close
//! them, and says what it saw. Nobody may touch the computer meanwhile:
//!
//! `cargo test -p openctrl slides::on_screen -- --ignored --nocapture --test-threads 1`

use super::desk::{Desk, System};
use super::{Deed, Slides, called};
use crate::face::{PATIENCE, face};
use crate::pictures::Store;
use crate::tools;
use openctrl_core::action::{Action, Position};
use openctrl_core::ai::{Ai, AiTrouble, Reply, Request, Step, Usage};
use openctrl_core::folder::Folder;
use openctrl_core::safety::{Rules, Told, Verdict};
use openctrl_core::screen::{Running, Signal, Trouble};
use openctrl_core::slides::{
    Change, Changes, Closed, Order, Portion, Presentation, Presenter, Slide, Written, close,
};
use openctrl_core::task::{Hands, Outcome, Worker};
use openctrl_desktop::keep::{NotTrashed, Trashed};
use openctrl_picture::Letters;
use openctrl_ui::{Finished, Show};
use std::cell::RefCell;
use std::fs;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The real computer, but new files go into a folder of the test and not into the documents of whoever runs it.
struct Here {
    system: System,
    folder: PathBuf,
}

impl Drop for Here {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

impl Desk for Here {
    fn folders(&self) -> Vec<(Folder, PathBuf)> {
        vec![(Folder::Documents, self.folder.clone())]
    }

    fn app_for(&self, wished: Option<&str>) -> Option<Running> {
        self.system.app_for(wished)
    }

    fn names_of_apps(&self) -> Vec<String> {
        self.system.names_of_apps()
    }

    fn open(&self, file: &Path, app: &Running, signal: &Signal) -> Result<(), Trouble> {
        self.system.open(file, app, signal)
    }

    fn rules(&self) -> Option<Rules> {
        Some(Rules::default())
    }

    fn to_trash(&self, file: &Path) -> Result<Trashed, NotTrashed> {
        self.system.to_trash(file)
    }

    fn letters(&self) -> Letters {
        self.system.letters()
    }

    fn newest_picture(&self) -> Result<Option<Finished>, String> {
        Ok(None)
    }
}

fn slides(name: &str) -> Arc<Slides> {
    let name = format!("openctrl-test-{}-on-screen-{name}", std::process::id());
    let folder = std::env::temp_dir().join(name);
    fs::create_dir_all(&folder).unwrap();
    // The system may say it in another way than the variable, and the title of the window follows the system.
    let folder = folder.canonicalize().unwrap();
    #[cfg(windows)]
    let folder = PathBuf::from(folder.to_str().unwrap().trim_start_matches(r"\\?\"));
    let system = System {
        folder: folder.clone(),
        pictures: Arc::new(Store::new(&folder)),
    };
    let here = Here {
        system,
        folder: folder.clone(),
    };
    Arc::new(Slides::with(&folder.join("openctrl"), Box::new(here)))
}

fn presentation(name: &str, title: &str) -> Presentation {
    Presentation {
        name: name.into(),
        look: Default::default(),
        slides: vec![
            Slide {
                title: title.into(),
                under: "A test of openctrl. It closes by itself".into(),
                ..Slide::default()
            },
            Slide {
                title: "What happens here".into(),
                points: vec!["One window opens".into(), "And it closes again".into()],
                ..Slide::default()
            },
        ],
        ..Presentation::default()
    }
}

fn closes(slides: &Arc<Slides>, file: &Path) -> Result<Closed, Outcome> {
    let notes = std::env::temp_dir().join("openctrl-test-asked-apps");
    let signal = Signal::default();
    let rules = Rules::default();
    let (mut person, _buttons) = face(Show::new().0, &signal, PATIENCE);
    let command = slides.begins(None);
    let mut hands = Hands {
        desktop: &mut *tools::desktop(&notes, rules.clone()),
        person: &mut person,
        judge: &|action, target, told| rules.judge(action, target, told),
        signal: &signal,
        presenter: Some(&command),
        did: false,
        entered: false,
    };
    close(file, &Told::default(), &mut hands)
}

/// Says what an AI would say, and asks nobody.
struct Played(RefCell<Vec<Step>>);

impl Ai for Played {
    fn ask(
        &self,
        _: &Request,
        _: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Result<Reply, AiTrouble> {
        for step in self.0.take() {
            if each(step).is_break() {
                break;
            }
        }
        let (text, usage) = (String::new(), Usage::default());
        Ok(Reply { text, usage })
    }

    fn used(&self) -> Usage {
        Usage::default()
    }

    fn sees(&self) -> bool {
        false
    }
}

/// A whole command, from the words of the person to its end. Gives back what "undo that" takes back.
fn does(slides: &Arc<Slides>, words: &str, order: Order) -> Deed {
    let notes = std::env::temp_dir().join("openctrl-test-asked-apps");
    let (signal, rules) = (Signal::default(), Rules::default());
    // A bar that nobody can see any more stops its task.
    let (show, _bar) = Show::new();
    let (mut person, _buttons) = face(show, &signal, PATIENCE);
    let command = slides.begins(None);
    let steps = vec![Step::Slides(order), Step::Done("It is done".into())];
    let told = Told {
        words: Some(words.into()),
        ..Told::default()
    };
    let report = Worker {
        desktop: &mut *tools::desktop(&notes, rules.clone()),
        ai: &Played(RefCell::new(steps)),
        decisions: None,
        person: &mut person,
        judge: &|action, target, told| rules.judge(action, target, told),
        signal: &signal,
        budget: Default::default(),
        computer: Default::default(),
        workshop: None,
        hears: None,
        presenter: Some(&command),
    }
    .work(told);
    println!("“{words}”: {:?}", report.outcome);
    assert!(matches!(report.outcome, Outcome::Done(_)), "{report:?}");
    command.did().expect("nothing was written")
}

/// The titles of all windows that show a presentation with this name, also with a number behind it.
fn windows(name: &str) -> Vec<String> {
    let notes = std::env::temp_dir().join("openctrl-test-asked-apps");
    let look = tools::desktop(&notes, Rules::default()).look(false);
    let look = look.unwrap();
    let windows = look.window.into_iter().chain(look.others);
    let titles = windows.map(|it| it.title).filter(|it| it.contains(name));
    titles.collect()
}

/// An app that was not running yet needs a while. Gives back how long it took.
fn is_shown(file: &Path) -> Option<Duration> {
    let notes = std::env::temp_dir().join("openctrl-test-asked-apps");
    let mut desktop = tools::desktop(&notes, Rules::default());
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(90) {
        if let Ok(look) = desktop.look(false) {
            let mut windows = look.window.iter().chain(&look.others);
            if let Some(window) = windows.find(|it| it.title.contains(&called(file))) {
                println!("The window “{}” of {}", window.title, window.app.name);
                return Some(began.elapsed());
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    None
}

fn opens(slides: &Arc<Slides>, name: &str) -> Option<Written> {
    let command = slides.begins(None);
    let Some(app) = command.app_for(None) else {
        println!("NOT TRIED: the system knows no app that changes presentations");
        return None;
    };
    println!("The system takes {} ({})", app.name, app.id);
    let signal = Signal::default();
    let written = command.write(&presentation(name, "It opens"), None, false, &signal);
    let written = written.unwrap();
    command.open(&written.file, &app, &signal).unwrap();
    let took = is_shown(&written.file).expect("its window never came");
    println!("It was there after {} ms", took.as_millis());
    Some(written)
}

#[test]
#[ignore = "opens the app for presentations, and closes its windows"]
fn a_new_presentation_opens_in_the_app_of_this_computer() {
    let slides = slides("opens");
    let Some(written) = opens(&slides, "Openctrl opens") else {
        return;
    };
    assert_eq!(closes(&slides, &written.file), Ok(Closed::Gone));
    // Opening and closing it has changed nothing, or the next change would come beside it.
    let known = slides.begins(None).kept();
    assert!(known[0].is_untouched, "the app has changed the file");
}

#[test]
#[ignore = "opens the app for presentations, and closes its windows"]
fn a_presentation_that_is_open_is_not_written_over() {
    let slides = slides("is-open");
    let Some(written) = opens(&slides, "Openctrl holds") else {
        return;
    };
    let before = fs::read(&written.file).unwrap();
    let (command, signal) = (slides.begins(None), Signal::default());
    let newest = command.kept().remove(0);
    let changed = presentation("Openctrl holds", "It was changed");
    let beside = command.write(&changed, Some(&newest), false, &signal);
    let beside = beside.unwrap();
    println!(
        "While it was open, the change went into {}",
        called(&beside.file)
    );
    // The app of a Mac works on a copy of its own and says nowhere that it shows the file. So nothing that somebody does in the
    // window is lost, as long as closing it does not put the old slides back.
    if cfg!(target_os = "macos") && !beside.is_beside {
        is_shown(&written.file).expect("its window went away");
        assert_eq!(closes(&slides, &written.file), Ok(Closed::Gone));
        let known = command.kept().remove(0);
        assert!(known.is_untouched, "closing the window undid the change");
        return;
    }
    assert!(beside.is_beside, "it was written over while open");
    assert!(fs::read(&written.file).unwrap() == before);

    assert_eq!(closes(&slides, &written.file), Ok(Closed::Gone));
    let over = command
        .write(&changed, Some(&newest), false, &signal)
        .unwrap();
    println!("Once it was closed, it went into {}", called(&over.file));
    assert!(!over.is_beside);
}

#[test]
#[ignore = "opens the app for presentations, and uses the real trash"]
fn undo_that_closes_the_window_and_do_it_again_opens_it() {
    let slides = slides("undo");
    let command = slides.begins(None);
    let signal = Signal::default();
    let Some(app) = command.app_for(None) else {
        println!("NOT TRIED: the system knows no app that changes presentations");
        return;
    };
    let new = presentation("Openctrl goes back", "It goes away and comes back");
    let written = command.write(&new, None, false, &signal).unwrap();
    command.open(&written.file, &app, &signal).unwrap();
    is_shown(&written.file).expect("its window never came");
    let deed = command.did().unwrap();
    let mut close = |file: &Path| closes(&slides, file);
    println!(
        "{:?}",
        slides.take_back(&deed, &mut close, &signal).unwrap()
    );
    assert!(!written.file.exists());
    println!("{:?}", slides.do_again(&deed, &mut close, &signal).unwrap());
    assert!(written.file.exists());
    is_shown(&written.file).expect("its window did not come back");
    assert_eq!(close(&written.file), Ok(Closed::Gone));
}

/// As a person does it who needs room for something else.
fn minimizes(file: &Path) {
    let (notes, rules) = (
        std::env::temp_dir().join("openctrl-test-asked-apps"),
        Rules::default(),
    );
    let mut desktop = tools::desktop(&notes, rules.clone());
    let look = desktop.look(false).unwrap();
    let mut windows = look.window.iter().chain(&look.others);
    let window = windows.find(|it| it.title.contains(&called(file)));
    let action = Action::Arrange(window.unwrap().id, Position::Minimized);
    let target = desktop.find(&action, &look).unwrap();
    match rules.judge(&action, &target, &Told::default()) {
        Verdict::Go(approved) => drop(desktop.act(approved, &Signal::default()).unwrap()),
        other => panic!("{other:?}"),
    }
}

#[test]
#[ignore = "opens the app for presentations, and closes its windows"]
fn a_change_comes_into_the_same_file_and_a_new_window() {
    changes_in_one_window("Openctrl changes", |_| {});
}

/// A Mac says other things about it than about a window on the screen.
#[test]
#[ignore = "opens the app for presentations, and closes its windows"]
fn a_change_finds_the_window_that_was_minimized() {
    changes_in_one_window("Openctrl is small", minimizes);
}

/// The app shows it, and may have saved something of its own by then. It still stays one file and one window, also after "undo that".
fn changes_in_one_window(name: &str, before_it: impl FnOnce(&Path)) {
    let slides = slides(&name.replace(' ', "-"));
    if slides.begins(None).app_for(None).is_none() {
        println!("NOT TRIED: the system knows no app that changes presentations");
        return;
    }
    let new = presentation(name, "It has two slides");
    let portion = Portion {
        name: new.name,
        slides: new.slides,
        ..Portion::default()
    };
    does(&slides, "make a presentation", Order::Make(portion));
    let file = slides.begins(None).kept().remove(0).file;
    is_shown(&file).expect("its window never came");
    before_it(&file);
    std::thread::sleep(Duration::from_secs(5));

    let third = Slide {
        title: "It has three slides now".into(),
        ..Slide::default()
    };
    let changes = Changes {
        all: vec![Change::AddAfter {
            slide: 2,
            new: Box::new(third),
        }],
        ..Changes::default()
    };
    let deed = does(&slides, "add a slide at the end", Order::Change(changes));
    let is_one = |many: usize| {
        let known = slides.begins(None).kept();
        let files: Vec<_> = known.iter().map(|it| called(&it.file)).collect();
        assert_eq!(
            (files, windows(name)),
            (vec![called(&file)], vec![called(&file)])
        );
        assert_eq!(known[0].presentation.slides.len(), many);
        assert!(known[0].is_untouched, "the app has changed the file");
    };
    is_shown(&file).expect("the new window never came");
    is_one(3);

    let mut close = |file: &Path| closes(&slides, file);
    let told = slides.take_back(&deed, &mut close, &Signal::default());
    println!("“undo that”: {:?}", told.unwrap());
    is_shown(&file).expect("the one before did not come back");
    is_one(2);
    assert_eq!(close(&file), Ok(Closed::Gone));
}
