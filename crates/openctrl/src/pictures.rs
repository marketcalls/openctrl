//! The pictures of the person: the library in the folder of openctrl, and everything that they do with one outside of the editor,
//! such as the clipboard, files and the printer.
//!
//! - `library` has the album, `marks` writes a sheet into it, and `small` holds the small pictures that are shown. What is large goes
//!   out of memory with `idle`.
//! - `saved` notes a screenshot that is a file already, `deleted` brings back what was deleted, and `forgets` lets an original go for
//!   good. `own` has the styles and the pictures of the person, `files` opens any picture, and `drafts` has what somebody does with one
//!   that is not in the library.
//! - `videos` is what the library knows of a video. Everything else about videos stands in `films/`.
//! - `desk` is the computer around it, and `disks` asks where a saved file is now.
//!
//! What this part may rely on:
//!
//! - The windows call it only in the background, and the engine on the thread of its task. So it may block, but two can call at the
//!   same time.
//! - [`RealTools`](crate::tools::RealTools) makes the one [`Store`] of the app. Making it is free: nothing is read before somebody
//!   asks for it.
//!
//! What the others rely on:
//!
//! - After [`Pictures::keep`] the picture survives everything, also a crash.
//! - What a mark hides is in no file, no small picture and no words of the library any more, as soon as [`Pictures::leave`] is back. Only
//!   the original still has it, so that the mark can be taken off, and that one never leaves the folder. `album/limit.rs` says for how
//!   long, and [`Pictures::forget_original`] ends it.
//! - Errors, also those of `openctrl_desktop` through [`ending::in_words`], are whole sentences that say what the person can do. They can
//!   come from a file of anybody, so none of them names more than its name.

mod behind;
mod deleted;
mod desk;
mod disks;
mod drafts;
mod files;
mod forgets;
pub(crate) mod idle;
mod library;
mod marks;
mod own;
mod saved;
mod small;
#[cfg(test)]
pub mod tests;
pub mod videos;

use crate::ending;
use crate::films::folders::Folders;
use behind::Behind;
use deleted::{Around, Deleted};
use desk::{Desk, System};
use disks::{Disks, FOR_A_CARD, FOR_THE_PERSON};
use drafts::Drafts;
use idle::{Idle, LONG};
use library::{FRESH, Library};
use marks::Names;
use openctrl_core::album::{
    Album, Changed, Entry, Id, Kind, NOT_THERE, SavedFile, Search, Time, Whereabouts,
};
use openctrl_core::editor::Format;
use openctrl_core::screen::Signal;
use openctrl_core::taking::{Shown, Taken};
use openctrl_desktop::keep;
use openctrl_picture::{Letters, Neighbor, NotRead, Pixmap, Sheet, Whole, file};
use openctrl_ui::{Back, Card, Counts, Deletion, Finished, Left, Pictures, SaveAs, Told};
use own::Own;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;
use std::time::Duration;

pub struct Store {
    desk: Arc<dyn Desk>,
    library: Arc<Library>,
    /// What the videos in it are made of.
    recordings: Folders,
    names: Names,
    small: small::Shown,
    deleted: Deleted,
    disks: Arc<Disks>,
    own: Own,
    drafts: Drafts,
    /// Loading them takes a second, so they stay until all windows are closed.
    letters: Idle<Letters>,
    /// Counts the calls of [`Pictures::leave`]. Two can come at the same time, and the last one has to win.
    left: AtomicU64,
    /// The last call that is on the disk, of each picture. Whoever makes a small picture holds it as well: one from before the last call
    /// could show what is hidden now.
    written: Mutex<HashMap<Id, u64>>,
    /// What the editor has not kept yet.
    behind: Behind,
    /// The person knows that the marks of these are damaged.
    told: Mutex<HashSet<Id>>,
    /// Whoever makes the small picture of a video holds this. It takes a while, and nobody needs it twice.
    drawing: Mutex<()>,
}

const NO_PICTURE: &str =
    "This did not become a picture. Say it again, or choose a smaller part of the screen.";
const NO_ROOM: &str =
    "This picture is too large to write it into a file.\nSay “crop it” to make it smaller.";
const NOT_READABLE: &str = "These marks cannot be kept. Say “undo”, and try it in another way.";
const NEWER: &str = "A newer openctrl worked on this picture, and this one does not understand its marks.\nSay “update openctrl”, and open \
                     it then.";
const DAMAGED: &str = "The marks on this picture are damaged, so I cannot show them.\nOpen it once more to get it as it was taken. Nothing \
                       is hidden in it then.";
const OUT_OF_REACH: &str =
    "So I cannot use it now.\nIf its disk is not connected, connect it, and say it again.";
/// The next two are said of videos as well.
const IS_GONE: &str = "The file is not where it was saved. Somebody moved or deleted it.\nIf it is in the trash, say “open \
                       the trash”.";
const NOTHING_LEFT: &str =
    "Nothing of this picture is left. Say “delete it” to take it out of your pictures.";
const NOT_SAVED: &str = "You have not saved it yet, so it has no file.\nSay “save it” first.";
const OTHER_FILE: &str = "The file that you saved may be from before your last changes, so I do not use it. What came after it is not there \
                          any more.\nSay “show it in its folder” to look at the file.";
const NO_VIDEO: &str =
    "This is a video, and the editor is only for pictures.\nSay “open it” to play and cut it.";
const NOT_LOOKED: &str =
    "I have not looked for words in this picture yet.\nSay “open it”, and then “copy the words”.";
const NOT_READ: &str = "I could not read the words in this picture.";
const NO_WORDS_OF_VIDEO: &str = "I do not read the words in a video.\nOpen it, say “take this moment as a picture”, and then “copy the words”.";
const NO_WORDS: &str = "There are no words in it that I could copy.";

/// What a mutex holds here is whole after every single change, so a fault elsewhere does not matter.
fn locked<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Store {
    /// `folder` is one of openctrl on this computer. The library gets a folder of its own in it.
    pub fn new(folder: &Path) -> Store {
        Store::with(folder, Arc::new(System))
    }

    fn with(folder: &Path, desk: Arc<dyn Desk>) -> Store {
        Store {
            desk,
            library: Arc::new(Library::new(folder.join("pictures"), FRESH)),
            recordings: Folders::below(folder),
            names: Names::default(),
            small: small::Shown::default(),
            deleted: Deleted::default(),
            disks: Arc::default(),
            own: Own::new(folder),
            drafts: Drafts::new(folder),
            letters: Idle::new(LONG),
            left: AtomicU64::default(),
            written: Mutex::default(),
            behind: Behind::default(),
            told: Mutex::default(),
            drawing: Mutex::default(),
        }
    }

    fn entry(&self, id: &Id) -> Result<Entry, String> {
        let entry = self.library.with(|album| album.get(id).cloned());
        entry.ok_or_else(|| NOT_THERE.into())
    }

    /// With all its marks. Nothing if there is no original, and then only its file is left.
    fn marked(&self, id: &Id) -> Result<Option<Result<Sheet, NotRead>>, String> {
        let original = self.library.with(|album| album.original(id))?;
        Ok(original.map(|original| self.names.read(id, &original)))
    }

    /// Where its file is now, or why there is none.
    fn saved_file(&self, id: &Id) -> Result<PathBuf, String> {
        self.entry(id)?;
        let (saved, found) = self.look(id, FOR_THE_PERSON).ok_or(NOT_SAVED)?;
        match found {
            Whereabouts::There(file) | Whereabouts::Renamed(file) => Ok(file),
            Whereabouts::Gone => Err(IS_GONE.into()),
            Whereabouts::OutOfReach => {
                let folder = files::folder_of(&saved.file);
                Err(format!(
                    "It is in {folder}, and that is not there. {OUT_OF_REACH}"
                ))
            }
        }
    }

    /// Its file, and where that is now. Nothing if it was never saved. Everybody else can use the library meanwhile.
    fn look(&self, id: &Id, at_most: Duration) -> Option<(SavedFile, Whereabouts)> {
        let saved = self.library.with(|album| album.saved_file(id))?;
        let found = self.disks.look(&saved, &self.desk, at_most);
        if let Whereabouts::Renamed(now) = &found {
            self.library
                .with(|album| album.was_renamed(id, &saved, now));
        }
        Some((saved, found))
    }

    /// Its file as a picture.
    fn saved(&self, id: &Id) -> Result<(Pixmap, f32), String> {
        let file = self.saved_file(id).map_err(|why| match why == NOT_SAVED {
            true => NOTHING_LEFT.into(),
            false => why,
        })?;
        files::picture(&file)
    }

    /// The same in place of an original that is gone. Nothing in it may be open that was hidden later.
    fn saved_as_it_looks(&self, id: &Id, entry: &Entry) -> Result<(Pixmap, f32), String> {
        let saved = self.saved(id)?;
        match entry.file_is_as_it_looks() {
            true => Ok(saved),
            false => Err(OTHER_FILE.into()),
        }
    }

    /// Its original is gone, or it never had one.
    fn open_saved(&self, id: &Id, entry: &Entry) -> Result<Sheet, String> {
        let (picture, scale) = self.saved_as_it_looks(id, entry)?;
        let sheet = files::sheet(&picture, scale, &marks::about(entry), &*self.desk);
        let sheet = sheet.ok_or(NO_PICTURE)?;
        let looks = Some(self.names.of(&sheet.ground));
        let note = |it: &mut Entry| {
            // Otherwise somebody has changed it in this moment.
            if it.original.is_none() {
                (it.looks, it.file_looks) = (looks.clone(), looks);
            }
        };
        // If this cannot be noted, an original of it stays longer than it has to.
        let _ = self.library.with(|album| album.change(id, note));
        Ok(sheet)
    }

    /// So that everybody knows later what this file shows. The picture may be one that nobody has left yet.
    fn note_file(
        &self,
        id: &Id,
        file: PathBuf,
        picture: &Finished,
        can_be_opened: bool,
    ) -> Result<(), String> {
        let looks = can_be_opened.then(|| self.names.of(&picture.picture));
        let is_untouched = self.entry(id)?.looks.is_none();
        let now = match self.library.with(|album| album.has_original(id)) {
            true if is_untouched => self.names.name_of_taken(id, &self.library),
            true => None,
            false => looks.clone(), // it came out of its file before
        };
        let note = |entry: &mut Entry| {
            entry.looks = now.or(entry.looks.take());
            // Another file is worth more than one that cannot be opened.
            if can_be_opened || entry.file.is_none() {
                entry.saved_as(file, looks);
            }
        };
        self.library.with(|album| album.change(id, note))
    }

    fn with_everything(&self, id: &Id, sheet: Sheet) -> Finished {
        if sheet.marks.is_empty() && sheet.whole == Whole::default() {
            return Finished::of(&sheet, sheet.ground.clone());
        }
        let own = |name: &str| self.own_symbol(id, name);
        Left::drawn(sheet, &self.letters(), own).finished
    }

    /// Of the person, or as it was when it was put on this picture.
    fn own_symbol(&self, id: &Id, name: &str) -> Option<Arc<Pixmap>> {
        self.own.picture(name).or_else(|| {
            let part = marks::symbol(name);
            let bytes = self.library.with(|album| album.part(id, &part))?;
            file::read(&bytes).map(Arc::new)
        })
    }

    /// First what others could see, then the marks. If only half of it works, nothing is left outside of the original that is hidden now.
    fn write(&self, id: &Id, left: &Left) -> Result<(), String> {
        let (sheet, finished) = (&left.sheet, &left.finished.picture);
        let small = small::of(finished);
        self.small.forget(id);
        let bytes = small.as_ref().map(|(_, bytes)| &bytes[..]);
        let shown = self.library.with(|album| {
            let kept = album.keep_small(id, bytes);
            kept.or_else(|_| album.keep_small(id, None))
        });
        if let (Some((picture, _)), Ok(())) = (small, &shown) {
            self.small.put(id, Some(picture));
        }
        let looks = self.names.of(finished);
        let change = |entry: &mut Entry| {
            entry.looks = Some(looks.clone());
            entry.words = sheet.words();
            entry.title = sheet.title().into();
            (entry.width, entry.height) = (finished.width(), finished.height());
        };
        let own = |name: &str| self.own_symbol(id, name);
        let new = self.names.write(id, sheet, &self.library, own);
        let now = self.now();
        let kept = new.ok_or_else(|| NOT_READABLE.into()).and_then(|new| {
            let changed = Changed {
                picture: new.picture.as_deref(),
                marks: &new.text,
                parts: &new.parts,
            };
            let keep = |album: &mut Album| album.keep_marks(id, &changed, now, change);
            self.library.with(keep)
        });
        if kept.is_err() {
            // The words need next to no room, so this can work where the rest did not.
            let _ = self.library.with(|album| album.change(id, change));
        }
        kept.and(shown)
    }

    /// Nobody waits for it.
    fn tidies_aside(&self) {
        self.desk.aside(Box::new(self.tidies()));
    }

    fn tidies(&self) -> impl FnOnce() + Send + 'static {
        let (library, recordings) = (self.library.clone(), self.recordings.clone());
        let (disks, desk, now) = (self.disks.clone(), self.desk.clone(), self.now());
        move || {
            let looks = |saved: &SavedFile| disks.look(saved, &desk, FOR_THE_PERSON);
            library.tidy(&recordings, now, &looks);
        }
    }

    /// For several at once. Each works by itself, and the first reason is told.
    fn each(
        &self,
        ids: &[Id],
        work: impl Fn(&mut Album, &Id) -> Result<(), String>,
    ) -> Result<Option<String>, String> {
        let results = ids
            .iter()
            .map(|id| self.library.with(|album| work(album, id)));
        first_reason(&results.collect::<Vec<_>>())
    }
}

/// Why one of several did not work, and an error if none did.
fn first_reason<T>(results: &[Result<T, String>]) -> Result<Option<String>, String> {
    let why = results.iter().find_map(|it| it.as_ref().err()).cloned();
    match results.iter().any(Result::is_ok) {
        true => Ok(why),
        false => Err(why.unwrap_or_else(|| NOT_THERE.into())),
    }
}

/// What the person hears if not all of it worked.
fn told(done: String, but: Option<String>) -> String {
    match but {
        Some(why) => format!("{done}, but not for all. {why}"),
        None => done,
    }
}

fn named(words: &[String]) -> Result<String, String> {
    let words = words.iter().map(|it| it.trim()).filter(|it| !it.is_empty());
    let words: Vec<_> = words.map(|it| format!("“{it}”")).collect();
    match words.is_empty() {
        true => Err("I did not get the word. Say it again, such as “add the word holiday”.".into()),
        false => Ok(words.join(", ")),
    }
}

/// How the library calls it: like its file, or like the window in it.
pub fn name_of(entry: &Entry) -> String {
    let file = entry.file.as_ref().and_then(|it| it.file_stem());
    let file = file.map(|it| it.to_string_lossy().into_owned());
    let others = [&entry.title, &entry.app].into_iter().cloned();
    let mut names = file.into_iter().chain(others);
    let name = names.find(|it| !it.trim().is_empty());
    name.unwrap_or_else(|| match entry.kind {
        Kind::Picture => "Picture".into(),
        Kind::Video | Kind::Moving => videos::usual_name(entry),
    })
}

fn card((id, entry): (&Id, &Entry)) -> Card {
    Card {
        id: id.clone(),
        kind: entry.kind,
        name: name_of(entry),
        app: entry.app.clone(),
        taken: entry.taken,
        own_words: entry.own_words.clone(),
        seconds: entry.seconds,
        is_saved: entry.file.is_some(),
        has_marks: entry.original.is_some(),
    }
}

/// When openctrl breaks, nobody calls [`Pictures::ends`] any more, and what the person had copied would be lost. This can be called in
/// the middle of anything, so it works on a thread of its own and does not wait for long.
pub fn give_back_in_time() {
    const LONGEST: Duration = Duration::from_secs(1);
    let (send, done) = mpsc::channel();
    let give_back = move || {
        keep::give_back_now();
        let _ = send.send(()); // nobody waits any more
    };
    if thread::Builder::new().spawn(give_back).is_ok() {
        let _ = done.recv_timeout(LONGEST);
    }
}

impl Pictures for Store {
    fn shown(&self) -> Result<Shown, String> {
        self.desk.shown().map_err(ending::in_words)
    }

    fn now(&self) -> Time {
        self.desk.now()
    }

    fn keep(&self, taken: &Taken) -> Result<Id, String> {
        let sheet = Sheet::of(taken).ok_or(NO_PICTURE)?;
        let picture = file::quick_png(&sheet.ground, sheet.scale).ok_or(NO_PICTURE)?;
        let original = marks::first(&sheet, picture);
        let small = small::of(&sheet.ground);
        let entry = Entry {
            kind: Kind::Picture,
            taken: taken.time,
            app: taken.app.clone(),
            title: taken.title.clone(),
            words: sheet.words(),
            width: taken.width,
            height: taken.height,
            ..Entry::default()
        };
        let id = self.library.with(|album| {
            let id = album.add(entry, Some(&original))?;
            if let Some((_, bytes)) = &small {
                // Without it, somebody makes one when it is shown.
                let _ = album.keep_small(&id, Some(bytes));
            }
            Ok::<Id, String>(id)
        })?;
        self.library.uses(&id);
        self.tidies_aside();
        Ok(id)
    }

    fn keep_saved(&self, file: &Path, taken: Time) -> Result<Id, String> {
        self.library.with(|album| saved::add(album, file, taken))
    }

    fn open(&self, id: &Id) -> Result<Sheet, String> {
        let entry = self.entry(id)?;
        if entry.kind != Kind::Picture {
            return Err(NO_VIDEO.into());
        }
        self.library.uses(id);
        let sheet = match self.marked(id)? {
            Some(Ok(sheet)) => sheet,
            Some(Err(NotRead::Newer)) => return Err(NEWER.into()),
            // First they have to know that nothing is hidden any more.
            Some(Err(NotRead::Broken)) if locked(&self.told).insert(id.clone()) => {
                return Err(DAMAGED.into());
            }
            Some(Err(NotRead::Broken)) => {
                return self.original(id)?.ok_or_else(|| NOTHING_LEFT.into());
            }
            None => return self.open_saved(id, &entry),
        };
        let now = self.now();
        // If that cannot be noted, its original goes a little earlier.
        let _ = self.library.with(|album| {
            album.change(id, |entry| {
                if let Some(kept) = &mut entry.original {
                    kept.used = now;
                }
            })
        });
        Ok(sheet)
    }

    fn original(&self, id: &Id) -> Result<Option<Sheet>, String> {
        let entry = self.entry(id)?;
        let Some(original) = self.library.with(|album| album.original(id))? else {
            return Ok(None);
        };
        let first = self.names.read_first(id, &entry, &original);
        first.map(Some).ok_or_else(|| NOTHING_LEFT.into())
    }

    fn forget_original(&self, ids: &[Id]) -> Told {
        self.forgets(ids)
    }

    fn open_file(&self, file: &Path) -> Result<Sheet, String> {
        let (picture, scale) = files::picture(file)?;
        let about = files::about(file, self.now());
        let sheet = files::sheet(&picture, scale, &about, &*self.desk);
        sheet.ok_or_else(|| NO_PICTURE.into())
    }

    fn neighbor(&self, picture: &Finished) -> Neighbor {
        files::neighbor(picture, &*self.desk)
    }

    fn neighbor_from_file(&self, file: &Path) -> Result<Neighbor, String> {
        let (picture, scale) = files::picture(file)?;
        Ok(self.neighbor(&Finished {
            picture: Arc::new(picture),
            scale,
            about: Arc::new(files::about(file, self.now())),
            hidden: Vec::new(),
        }))
    }

    fn leave(&self, id: &Id, left: &Left) -> Result<(), String> {
        let call = self.left.fetch_add(1, Ordering::Relaxed) + 1;
        let mut written = locked(&self.written);
        if written.get(id).is_some_and(|last| *last > call) {
            return Ok(()); // a later one is on the disk already
        }
        self.library.uses(id);
        self.write(id, left)?;
        written.insert(id.clone(), call);
        locked(&self.told).remove(id);
        Ok(())
    }

    fn letters(&self) -> Letters {
        self.letters.with(Letters::new, |it| it.clone())
    }

    fn own_styles(&self) -> Result<String, String> {
        self.own.styles()
    }

    fn keep_own_styles(&self, text: &str) -> Result<Option<String>, String> {
        self.own.keep_styles(text)
    }

    fn own_pictures(&self) -> Vec<String> {
        self.own.names()
    }

    /// Also one that is only left in a picture that somebody works on.
    fn own_picture(&self, name: &str) -> Option<Arc<Pixmap>> {
        self.own.picture(name).or_else(|| {
            let mut open = self.library.in_use().into_iter();
            open.find_map(|id| self.own_symbol(&id, name))
        })
    }

    fn add_own_picture(&self, file: &Path) -> Result<String, String> {
        self.own.add(file)
    }

    fn copy(&self, picture: &Finished) -> Told {
        let png = file::png(&picture.picture, picture.scale).ok_or(NO_ROOM)?;
        self.desk.copy(&png).map_err(ending::in_words)?;
        Ok("Copied".into())
    }

    fn copy_words(&self, words: &str) -> Told {
        if words.trim().is_empty() {
            return Err(NO_WORDS.into());
        }
        self.desk.copy_words(words).map_err(ending::in_words)?;
        Ok("Copied".into())
    }

    fn save(&self, id: Option<&Id>, picture: &Finished, how: &SaveAs) -> Told {
        const QUALITY: u8 = 90;
        let (pixels, scale) = (&picture.picture, picture.scale);
        let (bytes, ending) = match how.format.unwrap_or_default() {
            Format::Png => (file::png(pixels, scale), "png"),
            Format::Jpeg => (file::jpeg(pixels, QUALITY, scale), "jpg"),
            Format::Pdf => (file::pdf(pixels, scale), "pdf"),
        };
        let bytes = bytes.ok_or(NO_ROOM)?;
        let name = how.name.as_deref().and_then(file::name);
        let name = name.unwrap_or_else(|| files::usual_name(&picture.about));
        let saved = self.desk.save(&bytes, &name, ending);
        let mut saved = saved.map_err(ending::in_words)?;
        let Some(id) = id else {
            return Ok(saved.told);
        };
        let can_be_opened = ending != "pdf";
        if let Err(why) = self.note_file(id, saved.file, picture, can_be_opened) {
            saved.told += &format!("\n{why}");
        }
        Ok(saved.told)
    }

    fn keep_draft(&self, number: u64, picture: &Finished) -> Result<(), String> {
        self.drafts.keep(number, picture)
    }

    fn let_draft_go(&self, number: u64) {
        self.drafts.let_go(number);
    }

    fn save_drafts(&self) -> Option<Told> {
        self.drafts
            .save_all(|bytes, name, ending| self.desk.save(bytes, name, ending))
    }

    fn print(&self, picture: &Finished, signal: &Signal) -> Told {
        let png = file::png(&picture.picture, picture.scale).ok_or(NO_ROOM)?;
        let title = files::usual_name(&picture.about);
        let printed = self.desk.print(&png, &title, signal);
        printed.map_err(ending::in_words)
    }

    fn search(&self, search: &Search) -> Result<Vec<Card>, String> {
        let now = self.now();
        let find = |album: &mut Album| album.search(search, now).into_iter().map(card).collect();
        Ok(self.library.with(find))
    }

    fn counts(&self) -> Result<Counts, String> {
        Ok(self.library.with(|album| {
            let of = |kind| album.entries().filter(|(_, it)| it.kind == kind).count();
            Counts {
                pictures: of(Kind::Picture),
                videos: of(Kind::Video),
                moving: of(Kind::Moving),
                apps: album.apps(),
                own_words: album.own_words(),
            }
        }))
    }

    fn cannot_read(&self) -> Option<String> {
        self.desk.cannot_read().map(Into::into)
    }

    fn small(&self, id: &Id) -> Option<Arc<Pixmap>> {
        if let Some(known) = self.small.get(id) {
            return known;
        }
        let entry = self.entry(id).ok()?;
        if entry.kind == Kind::Video {
            return self.small_of_video(id, &entry);
        }
        let _nobody_changes_it = locked(&self.written);
        if let Some(known) = self.small.get(id) {
            return known;
        }
        let bytes = self.library.with(|album| album.small(id));
        let small = bytes.and_then(|it| file::read(&it)).map(Arc::new);
        let small = small.or_else(|| {
            let finished = self.finished(id).ok()?;
            let (small, bytes) = small::of(&finished.picture)?;
            // If it cannot be kept, somebody makes it once more after the next start.
            let _ = self
                .library
                .with(|album| album.keep_small(id, Some(&bytes)));
            Some(small)
        });
        self.small.put(id, small.clone());
        small
    }

    fn is_gone(&self, id: &Id) -> bool {
        // With its original or its recording, nobody misses the file.
        let is_all = |it: Entry| it.original.is_none() && it.recording.is_none();
        let is_all = self.entry(id).is_ok_and(is_all);
        is_all && matches!(self.look(id, FOR_A_CARD), Some((_, Whereabouts::Gone)))
    }

    fn words(&self, id: &Id) -> Result<String, String> {
        let entry = self.entry(id)?;
        if !entry.words.is_empty() {
            return Ok(entry.words);
        }
        if entry.kind != Kind::Picture {
            return Err(NO_WORDS_OF_VIDEO.into());
        }
        // None at all can also mean that nobody could read it.
        match self.marked(id)? {
            None => Err(NOT_LOOKED.into()),
            Some(Ok(sheet)) => match &sheet.about.unread {
                Some(why) => Err(format!("{NOT_READ}\n{why}")),
                None => Ok(String::new()),
            },
            Some(Err(_)) => Ok(String::new()),
        }
    }

    fn finished(&self, id: &Id) -> Result<Finished, String> {
        let entry = self.entry(id)?;
        if entry.kind != Kind::Picture {
            return Err(NO_VIDEO.into());
        }
        // Never the original or its file instead: nobody would see that something in it was hidden.
        let (picture, scale) = match self.marked(id)? {
            Some(Ok(sheet)) => return Ok(self.with_everything(id, sheet)),
            Some(Err(NotRead::Newer)) => return Err(NEWER.into()),
            Some(Err(NotRead::Broken)) => return Err(DAMAGED.into()),
            None => self.saved_as_it_looks(id, &entry)?,
        };
        Ok(Finished {
            picture: Arc::new(picture),
            scale,
            about: Arc::new(marks::about(&entry)),
            hidden: Vec::new(),
        })
    }

    fn are_behind(&self, ids: Vec<Id>) {
        self.behind.are(ids);
    }

    fn as_left(&self, id: &Id) -> Result<Finished, String> {
        self.behind.waits_for(id)?;
        self.finished(id)
    }

    fn add_words(&self, ids: &[Id], words: &[String]) -> Told {
        let names = named(words)?;
        let why = self.each(ids, |album, id| album.add_words(id, words))?;
        Ok(told(format!("Added {names}"), why))
    }

    fn take_words_off(&self, ids: &[Id], words: &[String]) -> Told {
        let names = named(words)?;
        let why = self.each(ids, |album, id| album.take_words_off(id, words))?;
        Ok(told(format!("Took {names} off"), why))
    }

    fn delete(&self, ids: &[Id]) -> Result<Deletion, String> {
        let look = |id: &Id| self.look(id, FOR_THE_PERSON);
        let around = Around {
            library: &self.library,
            recordings: &self.recordings,
            desk: &*self.desk,
            look: &look,
        };
        let deletion = self.deleted.delete(ids, &around);
        ids.iter().for_each(|id| self.small.forget(id));
        deletion
    }

    fn bring_back(&self, number: u64) -> Back {
        let back = self.deleted.bring_back(number, &self.library);
        // Somebody may have looked for them meanwhile, and there was nothing.
        self.small.let_go();
        back
    }

    fn show_in_folder(&self, id: &Id) -> Told {
        self.entry(id)?;
        let shown = self.desk.show_in_folder(&self.saved_file(id)?);
        shown.map_err(ending::in_words)?;
        Ok(String::new())
    }

    fn rests(&self) {
        self.library.is_left_alone();
        self.tidies()();
        self.library.let_go();
        self.small.let_go();
        self.names.let_go();
        self.letters.let_go();
    }

    /// The clipboard of the person comes first, because there is next to no time.
    fn ends(&self) {
        self.desk.give_back_now();
        self.deleted.let_go(&self.library, &*self.desk);
    }
}
