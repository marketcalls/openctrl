//! How a sheet lies in the album: what was taken as a picture of its own, the marks as a text, and each picture that the marks need
//! beside it.

use super::library::Library;
use super::locked;
use openctrl_core::album::{Entry, Id, Original};
use openctrl_picture::{About, NotRead, Pixmap, Sheet, Whole, file};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};

/// What the marks call the picture that was taken.
const TAKEN: &str = "picture";
/// The sheet before anybody put a mark on it. It has the names of everything that was in the window.
const FIRST: &str = "first";

/// What goes into the album.
pub struct Written {
    pub text: String,
    /// What counts as the original from now on, because there is none any more.
    pub picture: Option<Vec<u8>>,
    pub parts: Vec<(String, Option<Vec<u8>>)>,
}

/// What was just taken, and nobody has changed.
pub fn first(sheet: &Sheet, picture: Vec<u8>) -> Original {
    let marks = sheet.as_text(&mut |_| TAKEN.into());
    Original {
        picture,
        parts: vec![(FIRST.into(), marks.clone().into_bytes())],
        marks,
    }
}

/// Whether nothing was done with it, or nothing of that is left. Then there is nothing behind the picture.
pub fn is_untouched(original: &Original) -> bool {
    let first = [(FIRST.to_owned(), original.marks.clone().into_bytes())];
    original.parts == first
}

/// Each picture gets its name from its pixels, so the same one is never written twice. Finding the name of a large one takes a moment,
/// so it is known as long as somebody holds the picture.
#[derive(Default)]
pub struct Names {
    known: Mutex<Vec<(Weak<Pixmap>, String)>>,
    /// The names of what was taken.
    taken: Mutex<HashMap<Id, String>>,
}

impl Names {
    pub fn of(&self, picture: &Arc<Pixmap>) -> String {
        let is_it = |(known, _): &&(Weak<Pixmap>, String)| known.as_ptr() == Arc::as_ptr(picture);
        if let Some((_, name)) = locked(&self.known).iter().find(is_it) {
            return name.clone();
        }
        let name = name_of(picture);
        let mut known = locked(&self.known);
        known.retain(|(picture, _)| picture.strong_count() > 0);
        known.push((Arc::downgrade(picture), name.clone()));
        name
    }

    pub fn was_taken(&self, id: &Id, picture: &Arc<Pixmap>) {
        let name = self.of(picture);
        locked(&self.taken).insert(id.clone(), name);
    }

    /// One that somebody still holds, so that it is not in memory twice.
    fn held(&self, name: &str) -> Option<Arc<Pixmap>> {
        let known = locked(&self.known);
        let mut same = known.iter().filter(|(_, it)| it == name);
        same.find_map(|(picture, _)| picture.upgrade())
    }

    pub fn let_go(&self) {
        locked(&self.known).clear();
        locked(&self.taken).clear();
    }

    /// The picture of this entry as it was taken.
    fn taken(&self, id: &Id, bytes: &[u8]) -> Option<Arc<Pixmap>> {
        let name = locked(&self.taken).get(id).cloned();
        if let Some(picture) = name.and_then(|it| self.held(&it)) {
            return Some(picture);
        }
        let picture = Arc::new(file::read(bytes)?);
        self.was_taken(id, &picture);
        Some(picture)
    }

    /// What was taken is called so, whether or not somebody holds it. Nothing if there is no original, or if it is damaged.
    pub fn name_of_taken(&self, id: &Id, library: &Library) -> Option<String> {
        let known = locked(&self.taken).get(id).cloned();
        known.or_else(|| {
            let original = library.with(|album| album.original(id)).ok()??;
            self.taken(id, &original.picture).map(|it| self.of(&it))
        })
    }

    /// `own` brings a symbol of the person. Nothing if one of the pictures cannot be written.
    pub fn write(
        &self,
        id: &Id,
        sheet: &Sheet,
        library: &Library,
        own: impl Fn(&str) -> Option<Arc<Pixmap>>,
    ) -> Option<Written> {
        let has = |name: &str| library.with(|album| album.has_part(id, name));
        let picture = match library.with(|album| album.has_original(id)) {
            true => None,
            false => {
                self.was_taken(id, &sheet.ground);
                Some(file::quick_png(&sheet.ground, sheet.scale)?)
            }
        };
        let taken = self.name_of_taken(id, library);
        let mut parts: Vec<(String, Option<Vec<u8>>)> = Vec::new();
        if has(FIRST) {
            parts.push((FIRST.into(), None));
        }
        let mut is_whole = true;
        let mut keep = |name: &str, picture: &Pixmap| {
            if parts.iter().any(|(it, _)| it == name) {
                return;
            }
            let bytes = (!has(name)).then(|| file::quick_png(picture, sheet.scale));
            is_whole &= bytes != Some(None);
            parts.push((name.into(), bytes.flatten()));
        };
        for name in sheet.own_symbols() {
            if let Some(picture) = own(name) {
                keep(&symbol(name), &picture);
            }
        }
        let text = sheet.as_text(&mut |picture| {
            let name = self.of(picture);
            if taken.as_ref() == Some(&name) {
                return TAKEN.into();
            }
            keep(&name, picture);
            name
        });
        is_whole.then_some(Written {
            text,
            picture,
            parts,
        })
    }

    pub fn read(&self, id: &Id, original: &Original) -> Result<Sheet, NotRead> {
        self.read_text(id, original, &original.marks)
    }

    /// Without any mark. If nothing tells what was in the window, it is still the picture.
    pub fn read_first(&self, id: &Id, entry: &Entry, original: &Original) -> Option<Sheet> {
        let text = original.parts.iter().find(|(name, _)| name == FIRST);
        let text = text.and_then(|(_, bytes)| str::from_utf8(bytes).ok());
        let sheet = text.and_then(|text| self.read_text(id, original, text).ok());
        sheet.or_else(|| {
            Some(Sheet {
                ground: self.taken(id, &original.picture)?,
                scale: file::scale(&original.picture),
                things: Arc::new([]),
                marks: Vec::new(),
                whole: Whole::default(),
                about: Arc::new(About {
                    unread: Some("What was in the window got lost with the marks.".into()),
                    ..about(entry)
                }),
            })
        })
    }

    fn read_text(&self, id: &Id, original: &Original, text: &str) -> Result<Sheet, NotRead> {
        Sheet::read(text, &mut |name| {
            if name == TAKEN {
                return self.taken(id, &original.picture);
            }
            self.held(name).or_else(|| {
                let (_, bytes) = original.parts.iter().find(|(it, _)| it == name)?;
                let picture = Arc::new(file::read(bytes)?);
                locked(&self.known).push((Arc::downgrade(&picture), name.into()));
                Some(picture)
            })
        })
    }
}

pub fn about(entry: &Entry) -> About {
    About {
        app: entry.app.clone(),
        title: entry.title.clone(),
        taken: entry.taken,
        unread: None,
    }
}

/// What a symbol of the person is called beside the marks. They can be anything, and this is a name for a file.
pub fn symbol(name: &str) -> String {
    format!("s{}", hex(&Sha256::digest(name.as_bytes())))
}

fn name_of(picture: &Pixmap) -> String {
    let mut all = Sha256::new();
    all.update(picture.width().to_le_bytes());
    all.update(picture.data());
    hex(&all.finalize())
}

/// Half of it is more than enough to tell two pictures apart.
fn hex(hash: &[u8]) -> String {
    hash.iter().take(16).map(|it| format!("{it:02x}")).collect()
}
