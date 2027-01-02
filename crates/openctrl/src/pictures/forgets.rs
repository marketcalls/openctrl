//! Forgetting an original, which nobody can take back. The picture stays as it looks now, and nothing is behind it any more.
//!
//! If a saved file looks the same, that one is left, as after the 90 days. If not, or if there is none, the finished picture takes the
//! place of the original. Until the last moment the picture looks the same whatever fails, and only then somebody hears that it is done.

use super::{FOR_THE_PERSON, NO_PICTURE, NOT_READABLE, Store, files, locked, marks};
use openctrl_core::album::{Changed, Id, Whereabouts};
use openctrl_picture::{About, Sheet, file};
use openctrl_ui::{Finished, Pictures, Told};

const DONE: &str = "The original is gone for good. The picture stays as it looks now.";
const SEVERAL_DONE: &str = "The originals are gone for good. The pictures stay as they look now.";
/// It was forgotten already, or nobody has changed the picture.
const HAS_NONE: &str = "There is nothing behind this picture. It stays as it looks now.";
/// It belongs to the person, and may show what was hidden only after that.
const FILE_STAYS: &str =
    "The file that you saved before is still as it was then. Say “save it” for a new one.";

/// What the person has to know besides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Forgotten {
    had_one: bool,
    file_differs: bool,
}

impl Store {
    pub(super) fn forgets(&self, ids: &[Id]) -> Told {
        // What the editor leaves meanwhile comes before or after, and never in the middle.
        let _nobody_changes_it = locked(&self.written);
        let results: Vec<_> = ids.iter().map(|id| self.forgets_one(id)).collect();
        let why = super::first_reason(&results)?;
        let done: Vec<_> = results.iter().flatten().collect();
        let words = match &done[..] {
            [one] if !one.had_one => HAS_NONE,
            [_] => DONE,
            _ => SEVERAL_DONE,
        };
        let mut told = super::told(words.trim_end_matches('.').into(), why);
        if !told.ends_with('.') {
            told.push('.');
        }
        if done.iter().any(|it| it.file_differs) {
            told += &format!("\n{FILE_STAYS}");
        }
        Ok(told)
    }

    fn forgets_one(&self, id: &Id) -> Result<Forgotten, String> {
        let entry = self.entry(id)?;
        let found = self.look(id, FOR_THE_PERSON).map(|(_, found)| found);
        // One that is out of reach may still show what was hidden later, so they have to know.
        let has_file = found.is_some_and(|it| it != Whereabouts::Gone);
        let Some(original) = self.library.with(|album| album.original(id))? else {
            return Ok(Forgotten::default());
        };
        let finished = self.finished(id)?;
        let is_saved = has_file && self.is_saved_like(id, &finished);
        if is_saved {
            self.library.with(|album| album.forget_original(id))?;
            return Ok(Forgotten {
                had_one: true,
                file_differs: false,
            });
        }
        let is_untouched = marks::is_untouched(&original);
        if !is_untouched {
            self.becomes(id, &finished, &marks::about(&entry))?;
        }
        Ok(Forgotten {
            had_one: !is_untouched,
            file_differs: has_file && !is_untouched,
        })
    }

    /// Every pixel of it. A file that only looks almost the same does not count, because the finer picture would be lost.
    fn is_saved_like(&self, id: &Id, now: &Finished) -> bool {
        self.saved(id).is_ok_and(|(saved, scale)| {
            (saved.width(), saved.height()) == (now.picture.width(), now.picture.height())
                && scale == now.scale
                && saved.data() == now.picture.data()
        })
    }

    /// The finished picture is the original from now on. First only the marks change, which then need nothing of the old one any more,
    /// and after that the old one goes.
    fn becomes(&self, id: &Id, finished: &Finished, about: &About) -> Result<(), String> {
        let (picture, scale) = (&finished.picture, finished.scale);
        let sheet = files::sheet(picture, scale, about, &*self.desk).ok_or(NO_PICTURE)?;
        let sheet = Sheet {
            ground: picture.clone(), // exactly this one
            ..sheet
        };
        let now = self.now();
        let flat = self.names.write(id, &sheet, &self.library, |_| None);
        let flat = flat.ok_or(NOT_READABLE)?;
        let changed = Changed {
            picture: flat.picture.as_deref(),
            marks: &flat.text,
            parts: &flat.parts,
        };
        // The words that somebody finds it by stay as they are. Those that are hidden are not among them.
        self.library
            .with(|album| album.keep_marks(id, &changed, now, |_| {}))?;
        let bytes = file::quick_png(&sheet.ground, sheet.scale).ok_or(NOT_READABLE)?;
        let original = marks::first(&sheet, bytes);
        self.names.was_taken(id, &sheet.ground);
        self.library
            .with(|album| album.replace_original(id, &original, now))
    }
}
