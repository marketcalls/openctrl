//! A computer that keeps presentations and shows them in an app. Nothing of it is a real file.

use super::world::{Moment, Pane, Shared, pane, text};
use crate::folder::Folder;
use crate::screen::{Running, Signal, Trouble};
use crate::slides::{Divided, Kept, NotWritten, Presentation, Presenter, Written};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The windows of the app begin with this number, one for each file.
const WINDOWS: u64 = 60;

pub struct Presents {
    world: Shared,
    /// The newest first.
    pub kept: RefCell<Vec<Kept>>,
    /// Those that are installed. The first one is what the system would take.
    pub apps: RefCell<Vec<Running>>,
    /// What it was told to do, in order.
    pub calls: RefCell<Vec<String>>,
    /// Instead of the next times that it would write.
    pub not_written: RefCell<VecDeque<NotWritten>>,
    /// The slide with this number becomes two.
    pub divides: Cell<Option<usize>>,
    /// The system says so, instead of opening anything.
    pub not_opened: RefCell<Option<Trouble>>,
    /// It was handed over, and no window comes.
    pub starts_slowly: Cell<bool>,
    /// The app shows these instead of the file, the last one in front.
    pub shows: RefCell<Vec<Pane>>,
    pub picture: RefCell<Option<String>>,
    /// The disk took neither the picture nor the content.
    pub keeps_nothing: Cell<bool>,
    /// Where all of them are.
    pub folder: Cell<Option<Folder>>,
}

pub fn slides_app(name: &str, id: &str) -> Running {
    Running {
        id: id.into(),
        ..pane(1, name, "", vec![]).window.app
    }
}

impl Presents {
    /// With an app called "Slides".
    pub fn new(world: &Shared) -> Rc<Presents> {
        Rc::new(Presents {
            world: world.clone(),
            kept: RefCell::default(),
            apps: RefCell::new(vec![slides_app("Slides", "example.slides")]),
            calls: RefCell::default(),
            not_written: RefCell::default(),
            divides: Cell::new(None),
            not_opened: RefCell::default(),
            starts_slowly: Cell::new(false),
            shows: RefCell::default(),
            picture: RefCell::default(),
            keeps_nothing: Cell::default(),
            folder: Cell::new(Some(Folder::Documents)),
        })
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }

    /// The titles of the slides in this file.
    pub fn titles(&self, file: &str) -> Vec<String> {
        let kept = self.kept.borrow();
        let found = kept.iter().find(|it| name_of(&it.file) == file);
        let slides = &found.expect("a file with this name").presentation.slides;
        slides.iter().map(|it| it.title.clone()).collect()
    }

    /// Somebody saved something else into it.
    pub fn is_changed(&self, file: &str) {
        let mut kept = self.kept.borrow_mut();
        let found = kept.iter_mut().find(|it| name_of(&it.file) == file);
        found.expect("a file with this name").is_untouched = false;
    }

    /// What the app shows of it.
    fn window(&self, file: &str, app: &Running) -> Pane {
        let all = self.kept.borrow();
        let number = all.iter().rev().position(|it| name_of(&it.file) == file);
        let number = WINDOWS + number.unwrap_or(all.len()) as u64;
        let titles = all.iter().find(|it| name_of(&it.file) == file);
        let titles = titles.iter().flat_map(|it| &it.presentation.slides);
        let titles = titles.map(|it| text(&it.title)).collect();
        let mut pane = pane(number, &app.name, &format!("{file} - {}", app.name), titles);
        pane.window.app = app.clone();
        pane
    }

    fn free(&self, name: &str) -> String {
        let kept = self.kept.borrow();
        let is_free = |file: &String| !kept.iter().any(|it| name_of(&it.file) == *file);
        let others = (2..).map(|number| format!("{name} ({number})"));
        let mut names = std::iter::once(name.to_owned()).chain(others);
        names.find(is_free).expect("a free name")
    }
}

/// Without the folder and the ending.
fn name_of(file: &Path) -> &str {
    file.file_stem().and_then(|it| it.to_str()).expect("a name")
}

/// Cut in the middle, as far as anybody can see from its title.
fn divided(presentation: &Presentation, slide: Option<usize>) -> (Presentation, Vec<Divided>) {
    let mut now = presentation.clone();
    let Some(slide) = slide.filter(|it| *it <= now.slides.len()) else {
        return (now, Vec::new());
    };
    now.slides.insert(slide, now.slides[slide - 1].clone());
    let divided = Divided {
        slide,
        now: slide..=slide + 1,
    };
    (now, vec![divided])
}

impl Presenter for Presents {
    fn write(
        &self,
        presentation: &Presentation,
        before: Option<&Kept>,
        goes_on: bool,
        signal: &Signal,
    ) -> Result<Written, NotWritten> {
        self.world.borrow_mut().not_after_the_end("Writing slides");
        signal.check().map_err(NotWritten::Trouble)?;
        if let Some(why) = self.not_written.borrow_mut().pop_front() {
            self.calls.borrow_mut().push("write nothing".into());
            return Err(why);
        }
        let before = before.filter(|it| it.is_untouched);
        let name = before.map_or_else(
            || self.free(&presentation.name),
            |it| name_of(&it.file).to_owned(),
        );
        let file = PathBuf::from(format!("{name}.pptx"));
        let (presentation, divided) = divided(presentation, self.divides.take());
        let many = presentation.slides.len();
        self.calls
            .borrow_mut()
            .push(format!("write {many} into {name}"));
        let kept = Kept {
            presentation: presentation.clone(),
            file: file.clone(),
            is_untouched: true,
            goes_on,
        };
        self.kept.borrow_mut().retain(|it| it.file != file);
        self.kept.borrow_mut().insert(0, kept);
        self.world.borrow_mut().now(Moment::Written);
        Ok(Written {
            file,
            is_beside: name != presentation.name,
            is_kept: !self.keeps_nothing.get(),
            presentation,
            divided,
        })
    }

    fn app_for(&self, wished: Option<&str>) -> Option<Running> {
        let apps = self.apps.borrow();
        let wished = wished.and_then(|name| apps.iter().find(|it| it.name == name));
        wished.or(apps.first()).cloned()
    }

    fn names_of_apps(&self) -> Vec<String> {
        let apps = self.apps.borrow();
        apps.iter().map(|it| it.name.clone()).collect()
    }

    fn open(&self, file: &Path, app: &Running, signal: &Signal) -> Result<(), Trouble> {
        self.world.borrow_mut().not_after_the_end("Opening slides");
        signal.check()?;
        let file = name_of(file);
        let has_no_app = app.id.is_empty();
        self.calls.borrow_mut().push(match has_no_app {
            true => format!("show {file} in its folder"),
            false => format!("open {file} in {}", app.name),
        });
        if let Some(why) = self.not_opened.take() {
            return Err(why);
        }
        let mut panes = self.shows.take();
        if panes.is_empty() && !has_no_app && !self.starts_slowly.get() {
            panes.push(self.window(file, app));
        }
        for pane in panes {
            self.world.borrow_mut().show(pane);
        }
        Ok(())
    }

    fn folder_of(&self, _: &Path) -> Option<Folder> {
        self.folder.get()
    }

    fn newest_picture(&self) -> Result<Option<String>, Trouble> {
        if self.keeps_nothing.get() {
            return Err(Trouble::Failed("There is no room on the disk".into()));
        }
        Ok(self.picture.borrow().clone())
    }

    fn kept(&self) -> Vec<Kept> {
        self.kept.borrow().clone()
    }
}
