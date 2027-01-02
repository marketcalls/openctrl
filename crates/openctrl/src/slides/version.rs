//! What openctrl knows of a file that it has written: what stands in it, and how to tell whether it is still the same one.

use openctrl_core::slides::{MOST_SLIDES, Picture, Presentation};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Of one of them, in bytes. Two hundred slides that are as full as they can be stay below that in every language.
pub(super) const LARGEST: u64 = 16_000_000;
/// Of these texts. One with another number is left alone.
const VERSION: u64 = 1;

/// A presentation as openctrl wrote it.
#[derive(Clone)]
pub struct Version {
    pub file: PathBuf,
    pub presentation: Presentation,
    /// More slides were announced.
    pub goes_on: bool,
    /// Since when its file is not where it was.
    pub(super) missing: Option<SystemTime>,
    print: Print,
    /// How the file looked the last time, and whether it was still the same. As long as it looks like that, nobody reads it again.
    looked: Arc<Mutex<Option<(Look, bool)>>>,
}

/// Its size and its time, in milliseconds since 1970.
type Look = (u64, u64);

/// Tells whether a file is still the same one.
#[derive(Clone, PartialEq)]
struct Print {
    /// With the same time and the same size, nobody has to read the file, which may be in the cloud.
    look: Look,
    sum: String,
    /// The sum of what it shows. An app can save the file once more in its own way, and then only this is the same.
    shown: String,
}

impl Version {
    /// `bytes` is what was written there a moment ago.
    pub fn new(file: PathBuf, bytes: &[u8], presentation: Presentation, goes_on: bool) -> Version {
        let written = fs::metadata(&file).ok().and_then(|it| written(&it));
        let print = Print {
            look: (bytes.len() as u64, written.unwrap_or_default()),
            sum: sum(bytes),
            shown: shown(bytes),
        };
        Version {
            file,
            presentation,
            goes_on,
            missing: None,
            print,
            looked: Arc::default(),
        }
    }

    /// The same one at another place.
    pub fn at(self, file: PathBuf) -> Version {
        Version { file, ..self }
    }

    /// As far as one can see it without reading the file more often than it changes.
    pub fn seems_untouched(&self) -> bool {
        let look = || {
            let about = fs::metadata(&self.file).ok()?;
            Some((about.len(), written(&about)?))
        };
        let Some(look) = look() else {
            return self.is_untouched();
        };
        let mut looked = self.looked.lock().unwrap_or_else(PoisonError::into_inner);
        match *looked {
            _ if look == self.print.look => true,
            Some((before, is_untouched)) if before == look => is_untouched,
            _ => {
                let is_untouched = self.is_untouched();
                *looked = Some((look, is_untouched));
                is_untouched
            }
        }
    }

    /// Whether it still shows what openctrl wrote, also if an app has saved it once more. Before something takes the place of the file,
    /// only this counts.
    pub fn is_untouched(&self) -> bool {
        fs::read(&self.file).is_ok_and(|bytes| {
            let shows_it = || !self.print.shown.is_empty() && self.print.shown == shown(&bytes);
            sum(&bytes) == self.print.sum || shows_it()
        })
    }

    /// Whether this is the same file with another name. Only if every byte is the same.
    pub(super) fn is_in(&self, file: &Path) -> bool {
        let is_as_long =
            fs::metadata(file).is_ok_and(|it| it.is_file() && it.len() == self.print.look.0);
        is_as_long && fs::read(file).is_ok_and(|bytes| sum(&bytes) == self.print.sum)
    }

    pub(super) fn pictures(&self) -> impl Iterator<Item = &str> {
        let pictures = self.presentation.slides.iter();
        pictures.filter_map(|slide| match &slide.picture {
            Some(Picture::Kept(name)) => Some(name.as_str()),
            _ => None,
        })
    }

    /// For the folder of openctrl. Nothing if it is too large for that.
    pub(super) fn as_text(&self) -> Option<Vec<u8>> {
        let all = json!({
            "version": VERSION,
            "file": self.file.to_str()?,
            "bytes": self.print.look.0,
            "written": self.print.look.1,
            "sum": self.print.sum,
            "shown": self.print.shown,
            "goes_on": self.goes_on,
            "missing": self.missing.and_then(in_milliseconds),
            "presentation": self.presentation,
        });
        let text = serde_json::to_vec(&all).ok()?;
        (text.len() as u64 <= LARGEST).then_some(text)
    }

    /// Nothing if a newer openctrl has written it, or if it is damaged.
    pub(super) fn from_text(text: &[u8]) -> Option<Version> {
        let mut all: Value = serde_json::from_slice(text).ok()?;
        if all["version"] != VERSION {
            return None;
        }
        let presentation: Presentation = serde_json::from_value(all["presentation"].take()).ok()?;
        let file = PathBuf::from(all["file"].as_str()?);
        let can_be = (1..=MOST_SLIDES).contains(&presentation.slides.len()) && file.is_absolute();
        can_be.then_some(Version {
            file,
            presentation,
            goes_on: all["goes_on"].as_bool()?,
            missing: all["missing"]
                .as_u64()
                .map(|it| UNIX_EPOCH + Duration::from_millis(it)),
            print: Print {
                look: (all["bytes"].as_u64()?, all["written"].as_u64()?),
                sum: all["sum"].as_str()?.into(),
                shown: all["shown"].as_str()?.into(),
            },
            looked: Arc::default(),
        })
    }
}

/// The same content has the same one.
pub(super) fn sum(bytes: &[u8]) -> String {
    let sum = Sha256::digest(bytes);
    sum.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Nothing if only its app can read it.
fn shown(bytes: &[u8]) -> String {
    let shown = openctrl_slides::what_shows(bytes);
    shown.map_or_else(String::new, |it| sum(it.as_bytes()))
}

fn written(about: &Metadata) -> Option<u64> {
    in_milliseconds(about.modified().ok()?)
}

fn in_milliseconds(time: SystemTime) -> Option<u64> {
    let since = time.duration_since(UNIX_EPOCH).ok()?;
    since.as_millis().try_into().ok()
}
