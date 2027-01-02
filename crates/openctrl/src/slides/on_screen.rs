//! With the real app for presentations of this computer, and with its real trash. Each test opens windows, presses the keys that close
//! them, and says what it saw. Nobody may touch the computer meanwhile:
//!
//! `cargo test -p openctrl slides::on_screen -- --ignored --nocapture --test-threads 1`

use super::desk::{Desk, System};
use super::{Slides, called};
use crate::face::{PATIENCE, face};
use crate::pictures::Store;
use crate::tools;
use openctrl_core::folder::Folder;
use openctrl_core::safety::{Rules, Told};
use openctrl_core::screen::{Running, Signal, Trouble};
use openctrl_core::slides::{Closed, Presentation, Presenter, Slide, Written, close};
use openctrl_core::task::{Hands, Outcome};
use openctrl_desktop::keep::{NotTrashed, Trashed};
use openctrl_picture::Letters;
use openctrl_ui::{Finished, Show};
use std::fs;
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
    assert!(
        beside.is_beside,
        "the app shows something else than the file now"
    );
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
