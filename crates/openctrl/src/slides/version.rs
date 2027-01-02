//! What openctrl knows of a file that it has written: what stands in it, and how to tell whether it is still the same one.

use openctrl_core::slides::{MOST_SLIDES, Picture, Presentation};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::{self, Metadata};
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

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
    print: Print,
}

/// Tells whether a file is still the same one.
#[derive(Clone, PartialEq)]
struct Print {
    bytes: u64,
    /// In milliseconds since 1970. With the same time and the same size, nobody has to read the file, which may be in the cloud.
    written: u64,
    sum: String,
}

impl Version {
    /// `bytes` is what was written there a moment ago.
    pub fn new(file: PathBuf, bytes: &[u8], presentation: Presentation, goes_on: bool) -> Version {
        let written = fs::metadata(&file).ok().and_then(|it| written(&it));
        let print = Print {
            bytes: bytes.len() as u64,
            written: written.unwrap_or_default(),
            sum: sum(bytes),
        };
        Version {
            file,
            presentation,
            goes_on,
            print,
        }
    }

    /// The same one at another place.
    pub fn at(self, file: PathBuf) -> Version {
        Version { file, ..self }
    }

    /// As far as one can see it without reading the file.
    pub fn seems_untouched(&self) -> bool {
        let about = fs::metadata(&self.file).ok();
        let is_same_size = about
            .as_ref()
            .is_some_and(|it| it.len() == self.print.bytes);
        let is_same_time = || about.as_ref().and_then(written) == Some(self.print.written);
        is_same_size && (is_same_time() || self.is_untouched())
    }

    /// Whether every byte is still what openctrl wrote. Before something takes the place of the file, only this counts.
    pub fn is_untouched(&self) -> bool {
        fs::read(&self.file).is_ok_and(|bytes| sum(&bytes) == self.print.sum)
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
            "bytes": self.print.bytes,
            "written": self.print.written,
            "sum": self.print.sum,
            "goes_on": self.goes_on,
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
            print: Print {
                bytes: all["bytes"].as_u64()?,
                written: all["written"].as_u64()?,
                sum: all["sum"].as_str()?.into(),
            },
        })
    }
}

/// The same content has the same one.
pub(super) fn sum(bytes: &[u8]) -> String {
    let sum = Sha256::digest(bytes);
    sum.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn written(about: &Metadata) -> Option<u64> {
    let since = about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    since.as_millis().try_into().ok()
}
