//! Presentations on this computer: writes them as files, opens them in the app that shows them, and keeps what stands in them. The core
//! says what and when, through its [`Presenter`].
//!
//! - [`OneCommand`] is that presenter for one command of the person, or for one call of a coding agent. All that it writes is one [`Deed`],
//!   so "undo that" takes all of it back, see `deed`.
//! - `kept` holds the content of the last presentations on the disk, and `version` is one of them.
//! - `desk` is the computer around it, and a test has one of its own.
//!
//! What the others rely on: nothing is written over that somebody else has made or changed. Then the new file comes beside it. Nothing
//! here asks the person, and nothing runs on the UI thread.

mod deed;
mod desk;
#[cfg(test)]
pub mod fake;
mod kept;
#[cfg(test)]
mod on_screen;
#[cfg(test)]
mod tests;
mod version;

use desk::Desk;
use kept::Kept;
use openctrl_core::action::Action;
use openctrl_core::folder::Folder;
use openctrl_core::safety::{Told, Verdict};
use openctrl_core::screen::{Running, Signal, Target, Trouble};
use openctrl_core::slides::{self, MOST_SLIDES, NotWritten, Presentation, Presenter, Written};
use openctrl_picture::file;
use openctrl_slides::{Made, NotMade, PictureFile};
use openctrl_ui::{Finished, Pictures};
use std::cell::Cell;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};
use version::Version;

pub use deed::{Deed, Windows};

/// One for the whole app, because it knows what was written last.
pub struct Slides {
    desk: Box<dyn Desk>,
    kept: Kept,
    /// The app in which one was opened last. After "undo that", it opens there again.
    app: Mutex<Option<Running>>,
}

impl Slides {
    /// Reads nothing yet. `folder` is where openctrl keeps everything of its own.
    pub fn new(folder: &Path, pictures: Arc<dyn Pictures>) -> Slides {
        let desk = desk::System {
            folder: folder.into(),
            pictures,
        };
        Slides::with(folder, Box::new(desk))
    }

    fn with(folder: &Path, desk: Box<dyn Desk>) -> Slides {
        Slides {
            desk,
            kept: Kept::new(folder.join("slides")),
            app: Mutex::default(),
        }
    }

    /// For one command. With the deed of a command that goes on, both are one.
    pub fn begins(self: &Arc<Self>, goes_on: Option<Deed>) -> OneCommand {
        OneCommand {
            slides: self.clone(),
            deed: goes_on.unwrap_or_default(),
            in_hand: None,
            wrote: Cell::new(false),
        }
    }

    fn make(&self, presentation: &Presentation, signal: &Signal) -> Result<Made, NotWritten> {
        let picture = |name: &str| {
            let bytes = self.kept.picture(name)?;
            // Somebody else may get the file. What openctrl knows about a picture can be private, such as the title of a window.
            let about = String::new();
            Some(PictureFile { bytes, about })
        };
        let made = openctrl_slides::make(presentation, &self.desk.letters(), &picture, signal);
        let made = made.map_err(|why| match why {
            NotMade::Halted(trouble) => NotWritten::Trouble(trouble),
            why => NotWritten::Refused(why.to_string()),
        })?;
        match made.presentation.slides.len() {
            many if many > MOST_SLIDES => Err(NotWritten::TooMany(many)),
            _ => Ok(made),
        }
    }

    /// In the place of `over`, if nobody has touched that, and otherwise into a new file. Gives back where it is.
    fn put(&self, name: &str, bytes: &[u8], over: Option<&Version>) -> Result<PathBuf, Trouble> {
        let name = file_name(name);
        let over = over.map(|it| {
            let is_ours = || it.is_untouched();
            openctrl_desktop::slides::write_over(&it.file, &name, bytes, is_ours)
        });
        let put = match over {
            Some(Err(why)) if !is_shut(&why) => Err(why),
            Some(Ok(file)) => Ok(file),
            _ => self.put_new(&name, bytes),
        };
        put.map_err(|why| Trouble::Failed(in_words(&why)))
    }

    /// In the first folder that the system lets openctrl use.
    fn put_new(&self, name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
        let mut shut = io::Error::from(ErrorKind::NotFound);
        for (_, folder) in self.desk.folders() {
            match openctrl_desktop::slides::write_new(&folder, name, bytes) {
                Err(why) if is_shut(&why) => shut = why,
                done => return done,
            }
        }
        Err(shut)
    }

    /// For the next change, and for a later day. Says whether the disk has taken it for that.
    fn keeps(&self, file: PathBuf, made: Made, goes_on: bool) -> (Version, bool) {
        let version = Version::new(file, &made.bytes, made.presentation, goes_on);
        let is_kept = self.kept.put(version.clone());
        (version, is_kept)
    }

    /// Forgets the presentations whose files are gone, now and from time to time. The person may never ask for one again.
    pub fn keeps_tidy(self: &Arc<Self>) {
        const NOW_AND_THEN: Duration = Duration::from_secs(30 * 60);
        let slides = Arc::downgrade(self);
        let tidies = move || {
            while let Some(slides) = slides.upgrade() {
                slides.kept.looks_around(SystemTime::now());
                drop(slides);
                thread::sleep(NOW_AND_THEN);
            }
        };
        // Without a thread for it, the next start tries it again.
        let _ = thread::Builder::new().name("slides".into()).spawn(tidies);
    }

    /// If the person keeps the app closed, it stays closed. The core has judged that already, so this is the second lock.
    fn open(&self, file: &Path, app: &Running, signal: &Signal) -> Result<(), Trouble> {
        let failed = |why: &str| Err(Trouble::Failed(why.into()));
        let Some(rules) = self.desk.rules() else {
            return failed(UNREADABLE);
        };
        let target = Target {
            app: app.clone(),
            ..Target::default()
        };
        let opens = Action::OpenApp(app.name.clone());
        // Without an app, the folder opens.
        if !app.id.is_empty()
            && let Verdict::Never(why) = rules.judge(&opens, &target, &Told::default())
        {
            return failed(&why);
        }
        self.desk.open(file, app, signal)?;
        *self.app.lock().unwrap_or_else(PoisonError::into_inner) = Some(app.clone());
        Ok(())
    }

    fn folder_of(&self, file: &Path) -> Option<Folder> {
        let mut folders = self.desk.folders().into_iter();
        let is_in = |(_, place): &(Folder, PathBuf)| file.parent() == Some(place);
        folders.find(is_in).map(|(folder, _)| folder)
    }

    fn last_app(&self) -> Option<Running> {
        let app = self.app.lock();
        app.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

const UNREADABLE: &str = "I cannot read my settings, so I do not know what I must stay out of.\nSay “open the settings”.";

/// For [`Worker`](openctrl_core::task::Worker) and [`Hands`](openctrl_core::task::Hands).
pub fn presenter(command: Option<&OneCommand>) -> Option<&dyn Presenter> {
    command.map(|it| it as &dyn Presenter)
}

/// What one command does with presentations. Dropping it changes nothing.
pub struct OneCommand {
    slides: Arc<Slides>,
    deed: Deed,
    /// The picture that the person gave along.
    in_hand: Option<Finished>,
    wrote: Cell<bool>,
}

impl OneCommand {
    /// "Put it on slide 2", said about a picture in a window of openctrl. Then the newest one is this, and no other one.
    pub fn with_picture(self, in_hand: Option<Finished>) -> OneCommand {
        OneCommand { in_hand, ..self }
    }

    /// What "undo that" takes back. Nothing if it has written nothing.
    pub fn did(&self) -> Option<Deed> {
        self.wrote.get().then(|| self.deed.clone())
    }
}

impl Presenter for OneCommand {
    fn write(
        &self,
        presentation: &Presentation,
        before: Option<&slides::Kept>,
        goes_on: bool,
        signal: &Signal,
    ) -> Result<Written, NotWritten> {
        signal.check().map_err(NotWritten::Trouble)?;
        let made = self.slides.make(presentation, signal)?;
        let divided = made.divided.clone();
        let before = before.and_then(|it| self.slides.kept.of(&it.file));
        // Making it can take seconds. From here on it takes a moment, and nobody can stop it half way.
        signal.check().map_err(NotWritten::Trouble)?;
        let name = &made.presentation.name;
        let put = self.slides.put(name, &made.bytes, before.as_ref());
        let file = put.map_err(NotWritten::Trouble)?;
        let is_beside = match &before {
            Some(before) => before.file.file_name() != file.file_name(),
            None => !has_this_name(&file, name),
        };
        let (now, is_kept) = self.slides.keeps(file, made, goes_on);
        let before = before.filter(|it| it.file == now.file);
        self.deed.wrote(before, now.clone());
        self.wrote.set(true);
        Ok(Written {
            file: now.file,
            presentation: now.presentation,
            divided,
            is_beside,
            is_kept,
        })
    }

    fn app_for(&self, wished: Option<&str>) -> Option<Running> {
        self.slides.desk.app_for(wished)
    }

    fn names_of_apps(&self) -> Vec<String> {
        self.slides.desk.names_of_apps()
    }

    fn open(&self, file: &Path, app: &Running, signal: &Signal) -> Result<(), Trouble> {
        if self.slides.kept.of(file).is_none() {
            return Err(Trouble::Failed(NOT_OURS.into()));
        }
        self.slides.open(file, app, signal)
    }

    fn folder_of(&self, file: &Path) -> Option<Folder> {
        self.slides.folder_of(file)
    }

    fn newest_picture(&self) -> Result<Option<String>, Trouble> {
        let newest = match &self.in_hand {
            Some(picture) => Some(picture.clone()),
            None => (self.slides.desk.newest_picture()).map_err(Trouble::Failed)?,
        };
        let Some(newest) = newest else {
            return Ok(None);
        };
        let bytes = for_a_slide(&newest).ok_or(ErrorKind::InvalidData);
        let put = bytes.map_err(io::Error::from);
        let put = put.and_then(|it| self.slides.kept.put_picture(&it));
        put.map(Some).map_err(|why| {
            Trouble::Failed(match why.kind() {
                ErrorKind::StorageFull | ErrorKind::QuotaExceeded => {
                    "There is no room for the picture on the disk".into()
                }
                _ => format!("The picture could not be put aside: {why}"),
            })
        })
    }

    fn kept(&self) -> Vec<slides::Kept> {
        let known = self.slides.kept.all().into_iter();
        let known = known.map(|it| slides::Kept {
            is_untouched: it.seems_untouched(),
            presentation: it.presentation,
            file: it.file,
            goes_on: it.goes_on,
        });
        known.collect()
    }
}

const NOT_OURS: &str = "I only open presentations that I have written and that are still there.\nSay “open my documents” to find another one.";

/// For the AI that begins while the person still speaks. It hears what there is, or it would be asked something else later. But nothing
/// is written and nothing opens.
pub struct OnlyTells(pub OneCommand);

impl Presenter for OnlyTells {
    fn write(
        &self,
        _: &Presentation,
        _: Option<&slides::Kept>,
        _: bool,
        _: &Signal,
    ) -> Result<Written, NotWritten> {
        Err(NotWritten::Trouble(Trouble::Stopped))
    }

    fn app_for(&self, wished: Option<&str>) -> Option<Running> {
        self.0.app_for(wished)
    }

    fn names_of_apps(&self) -> Vec<String> {
        self.0.names_of_apps()
    }

    fn open(&self, _: &Path, _: &Running, _: &Signal) -> Result<(), Trouble> {
        Err(Trouble::Stopped)
    }

    fn folder_of(&self, file: &Path) -> Option<Folder> {
        self.0.folder_of(file)
    }

    fn newest_picture(&self) -> Result<Option<String>, Trouble> {
        Ok(None)
    }

    fn kept(&self) -> Vec<slides::Kept> {
        self.0.kept()
    }
}

/// As every system allows it, without the ending.
fn file_name(name: &str) -> String {
    file::name(slides::without_ending(name)).unwrap_or_else(|| "Presentation".into())
}

/// Not if it got a number behind its name, because there was one already. In a deep folder on Windows, a long name is cut off.
fn has_this_name(file: &Path, name: &str) -> bool {
    file_name(name).starts_with(&called(file))
}

/// Made anew from what the picture shows, so it is upright, and it says nothing about where and with what it was taken.
fn for_a_slide(picture: &Finished) -> Option<Vec<u8>> {
    /// In bytes. A photo with more takes long to load in the presentation, and nobody sees the difference.
    const LARGE: usize = 3_000_000;
    const QUALITY: u8 = 90;
    let (pixels, scale) = (&picture.picture, picture.scale);
    let png = file::png(pixels, scale)?;
    let hides_all = || pixels.pixels().iter().all(|it| it.alpha() == u8::MAX);
    if png.len() <= LARGE || !hides_all() {
        return Some(png);
    }
    let jpeg = file::jpeg(pixels, QUALITY, scale).filter(|it| it.len() < png.len());
    Some(jpeg.unwrap_or(png))
}

/// What the person calls it.
fn called(file: &Path) -> String {
    file.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into()
}

/// The system keeps openctrl out of this folder, or there is none. Another one may do.
fn is_shut(why: &io::Error) -> bool {
    use ErrorKind::*;
    matches!(
        why.kind(),
        PermissionDenied | NotFound | NotADirectory | ReadOnlyFilesystem
    )
}

/// Why it was not written, and what the person can do.
fn in_words(why: &io::Error) -> String {
    use ErrorKind::*;
    match why.kind() {
        StorageFull | QuotaExceeded => {
            "There is no room for the presentation on the disk.\nDelete something that you do not need, and say it again.".into()
        }
        _ if is_shut(why) && cfg!(windows) => {
            "The system does not let me write into your documents.\nIf “Controlled folder access” is on in Windows Security, allow openctrl \
             there, and say it again."
                .into()
        }
        _ if is_shut(why) => {
            "The system does not let me write into your documents.\nAllow openctrl to use them in the privacy settings of the system, and say \
             it again."
                .into()
        }
        AlreadyExists => "There are too many presentations with this name. Say another one.".into(),
        _ => format!("The presentation could not be written. The system says: {why}.\nSay it again to try once more."),
    }
}
