//! What the presentations need of the computer around them. A test has one of its own, so that it opens nothing and never touches the
//! trash of whoever runs it.

use crate::{home, tools};
use openctrl_core::album::{Kind, Search};
use openctrl_core::folder::Folder;
use openctrl_core::safety::Rules;
use openctrl_core::screen::{Running, Signal, Trouble};
use openctrl_desktop::keep::{NotTrashed, Trashed};
use openctrl_desktop::slides;
use openctrl_picture::Letters;
use openctrl_ui::{Finished, Pictures};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub trait Desk: Send + Sync {
    /// Where a new file goes, the best place first.
    fn folders(&self) -> Vec<(Folder, PathBuf)>;

    /// See [`slides::app`].
    fn app_for(&self, wished: Option<&str>) -> Option<Running>;

    /// See [`slides::names_of_apps`].
    fn names_of_apps(&self) -> Vec<String>;

    /// See [`slides::open`].
    fn open(&self, file: &Path, app: &Running, signal: &Signal) -> Result<(), Trouble>;

    /// What openctrl must stay out of. Nothing if nobody can tell now.
    fn rules(&self) -> Option<Rules>;

    /// See [`slides::to_trash`].
    fn to_trash(&self, file: &Path) -> Result<Trashed, NotTrashed>;

    /// The fonts of this computer, to measure the texts. They are loaded once for several presentations.
    fn letters(&self) -> Letters;

    /// The newest one in the library, as it looks with everything that the person has put on it.
    /// An error is for the person.
    fn newest_picture(&self) -> Result<Option<Finished>, String>;
}

/// The real one.
pub struct System {
    /// Where the settings are.
    pub folder: PathBuf,
    pub pictures: Arc<dyn Pictures>,
}

impl Desk for System {
    fn folders(&self) -> Vec<(Folder, PathBuf)> {
        slides::folders()
    }

    fn app_for(&self, wished: Option<&str>) -> Option<Running> {
        slides::app(wished)
    }

    fn names_of_apps(&self) -> Vec<String> {
        slides::names_of_apps()
    }

    fn open(&self, file: &Path, app: &Running, signal: &Signal) -> Result<(), Trouble> {
        slides::open(file, app, signal)
    }

    fn rules(&self) -> Option<Rules> {
        home::look(&self.folder).map(tools::rules)
    }

    fn to_trash(&self, file: &Path) -> Result<Trashed, NotTrashed> {
        slides::to_trash(file)
    }

    fn letters(&self) -> Letters {
        self.pictures.letters()
    }

    fn newest_picture(&self) -> Result<Option<Finished>, String> {
        newest_of(&*self.pictures)
    }
}

pub(super) fn newest_of(all: &dyn Pictures) -> Result<Option<Finished>, String> {
    let newest = Search {
        kind: Some(Kind::Picture),
        most: Some(1),
        ..Search::default()
    };
    let found = all.search(&newest)?;
    let newest = found.first().map(|it| all.as_left(&it.id));
    newest.transpose()
}
