//! Files that are made of a video: one that the person saves, and one that they copy or that goes into another app.
//!
//! Both show the changes that were kept last when they begin. What is hidden afterwards must not get out with them:
//!
//! - **A copy** lies with its recording, in the folder that loses everything finished with every change. Nobody hands it out if something
//!   has changed meanwhile, and a change stops one that is still being made. The engine takes the same file for another app, and only the
//!   clipboard is left alone then. It asks once more right before the key that pastes it, because the AI can need a while until then.
//! - **A saved file** belongs to the person, and they said when. So it goes on, and they hear that it is from before. The library knows
//!   what each file shows, so none from before a change is ever taken for the video as it is now.

use super::{Kit, in_words, locked};
use crate::ending;
use crate::pictures::{Store, videos};
use openctrl_core::album::Id;
use openctrl_core::film::{Changes, Format, Part, Size, Steps};
use openctrl_desktop::film::{self, Job, Trouble};
use openctrl_desktop::keep::{Saved, Where};
use openctrl_picture::file;
use openctrl_ui::{Made, SaveFilm, Saving};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

const COPIED: &str = "Copied";
const OTHER_PLACE: &str = "The folder for videos did not take it.";
const IS_OLDER: &str =
    "It shows the video as it was when you said so. Say “save it” for one with your last changes.";
const CHANGED: &str =
    "You changed the video meanwhile, so I did not copy the old one.\nSay “copy it” again.";
const NOT_BEGUN: &str = "I could not begin, because the disk did not take the file.\nMake some room on it, and say it again.";
const FAULT: &str = "Something went wrong, and there is no file.\nSay it again.";
const TOO_BUSY: &str = "The computer is too busy now. Close something and say it again.";

/// One file, from the moment the person wants it. It can take a second try in another folder.
pub struct Work {
    /// The one that is written now.
    now: Mutex<Option<Arc<film::Saving>>>,
    is_stopped: AtomicBool,
    /// It was stopped because the video looks otherwise now.
    is_outdated: AtomicBool,
    /// What was written, as soon as it is whole.
    file: Mutex<Option<PathBuf>>,
    clipboard: Mutex<Clipboard>,
    made: Mutex<Option<Made>>,
    has_made: Condvar,
    /// Only if it is to show the video as it looks now.
    shows: Option<Shows>,
}

/// Which changes a file shows. They are compared with those that the album knows, because that hears of a change first.
struct Shows {
    id: Id,
    looks: Option<String>,
    store: Arc<Store>,
}

impl Shows {
    fn is_as_it_looks(&self) -> bool {
        let now = self.store.looks_of(&self.id);
        now.is_ok_and(|now| now == self.looks)
    }
}

/// Who wants the file as it looks now.
#[derive(Clone, Copy, PartialEq, Eq)]
enum For {
    Clipboard,
    App,
}

/// Whether it goes onto the clipboard. The person may say so while it is being made for an app.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Clipboard {
    #[default]
    LeftAlone,
    GetsIt,
    HasIt,
    /// Nobody looks any more whether it should get it.
    TooLate,
}

impl Work {
    fn new(shows: Option<Shows>) -> Arc<Work> {
        Arc::new(Work {
            now: Mutex::default(),
            is_stopped: AtomicBool::default(),
            is_outdated: AtomicBool::default(),
            file: Mutex::default(),
            clipboard: Mutex::default(),
            made: Mutex::default(),
            has_made: Condvar::new(),
            shows,
        })
    }

    /// For a file that is there already.
    fn done(kit: &Kit, file: PathBuf, shows: Shows, for_whom: For) -> Result<Arc<Work>, String> {
        if for_whom == For::Clipboard {
            hand_out(kit, &file)?;
        }
        let work = Work::new(Some(shows));
        *locked(&work.file) = Some(file);
        work.ends(Made::Done(Ok(COPIED.into())));
        Ok(work)
    }

    /// Whether it does this as well, because it is not over yet.
    fn is_also(&self, for_whom: For) -> bool {
        if !self.goes_on() {
            return false;
        }
        let mut clipboard = locked(&self.clipboard);
        match (for_whom, *clipboard) {
            (For::Clipboard, Clipboard::LeftAlone) => *clipboard = Clipboard::GetsIt,
            (For::Clipboard, Clipboard::TooLate) => return false,
            _ => {}
        }
        true
    }

    /// Whether the clipboard has to get it now. Asked again after that, until it is not.
    fn is_for_the_clipboard(&self) -> bool {
        let mut clipboard = locked(&self.clipboard);
        let gets_it = *clipboard == Clipboard::GetsIt;
        *clipboard = match gets_it {
            true => Clipboard::HasIt,
            false => Clipboard::TooLate,
        };
        gets_it
    }

    /// On a thread of its own. It ends with what `makes` gives back.
    fn begin(
        self: Arc<Work>,
        kit: &Arc<Kit>,
        makes: impl FnOnce(&Kit, &Work) -> Result<String, Failed> + Send + 'static,
    ) -> Result<Arc<Work>, String> {
        let work = self;
        let (own, kit) = (work.clone(), kit.clone());
        let makes = move || {
            let ends = Ends(own);
            let made = match makes(&kit, &ends.0) {
                Ok(told) => Made::Done(Ok(told)),
                Err(Failed::Stopped) => Made::Stopped,
                Err(Failed::Why(why)) => Made::Done(Err(why)),
            };
            ends.0.ends(made);
        };
        let thread = thread::Builder::new().name("making a file".into());
        thread.spawn(makes).map_err(|_| TOO_BUSY)?;
        Ok(work)
    }

    fn ends(&self, made: Made) {
        locked(&self.made).get_or_insert(made);
        self.has_made.notify_all();
    }

    fn goes_on(&self) -> bool {
        locked(&self.made).is_none()
    }

    /// Until it is over. It looks after every picture whether somebody stopped it.
    fn wait(&self, at_most: Duration) {
        let goes_on = |made: &mut Option<Made>| made.is_none();
        let made = locked(&self.made);
        drop(self.has_made.wait_timeout_while(made, at_most, goes_on));
    }

    fn write(&self, job: Job) -> Result<Saved, (Trouble, bool)> {
        let saving = film::Saving::start(job).map_err(|why| (why, false))?;
        let saving = Arc::new(saving);
        *locked(&self.now) = Some(saving.clone());
        // Whoever stopped it a moment ago did not know this one yet.
        if self.is_stopped.load(Ordering::SeqCst) {
            saving.stop();
        }
        let written = saving.wait();
        written.map_err(|why| (why, saving.progress() > 0.0))
    }

    /// Into the first of these places that takes it. What goes wrong in the middle would do so in every other one, too.
    fn write_in_first(&self, job: &Job, places: Vec<Where>) -> Result<Saved, Trouble> {
        let mut first = None;
        for place in places {
            let job = Job {
                place,
                ..job.clone()
            };
            match (self.write(job), &first) {
                (Ok(saved), None) => return Ok(saved),
                (Ok(mut saved), Some(_)) => {
                    saved.told += &format!("\n{OTHER_PLACE}");
                    return Ok(saved);
                }
                (Err((why @ Trouble::Failed(_), false)), None) => first = Some(why),
                (Err((Trouble::Failed(_), false)), Some(_)) => {}
                (Err((why, _)), _) => return Err(why),
            }
        }
        Err(first.unwrap_or_else(|| Trouble::Failed(NOT_BEGUN.into())))
    }
}

/// Why there is no file.
enum Failed {
    Stopped,
    Why(String),
}

impl From<Trouble> for Failed {
    fn from(why: Trouble) -> Failed {
        match why {
            Trouble::Stopped => Failed::Stopped,
            why => Failed::Why(in_words(&why)),
        }
    }
}

impl From<&str> for Failed {
    fn from(why: &str) -> Failed {
        Failed::Why(why.into())
    }
}

/// If a mistake in the code ends the thread, the person still hears of it.
struct Ends(Arc<Work>);

impl Drop for Ends {
    fn drop(&mut self) {
        self.0.ends(Made::Done(Err(FAULT.into())));
    }
}

impl Saving for Work {
    fn progress(&self) -> f32 {
        if !self.goes_on() {
            return 1.0;
        }
        locked(&self.now).as_ref().map_or(0.0, |it| it.progress())
    }

    fn stop(&self) {
        self.is_stopped.store(true, Ordering::SeqCst);
        if let Some(saving) = &*locked(&self.now) {
            saving.stop();
        }
    }

    fn result(&self) -> Option<Made> {
        locked(&self.made).clone()
    }

    fn file(&self) -> Option<PathBuf> {
        locked(&self.file).clone()
    }

    fn is_outdated(&self) -> bool {
        self.shows.as_ref().is_some_and(|it| !it.is_as_it_looks())
    }
}

/// The last copy of each video, as long as it shows what the video looks like.
#[derive(Default)]
pub struct Copies(Mutex<HashMap<Id, Arc<Work>>>);

/// The MP4 or the GIF as the person wants it. Goes on by itself.
pub fn save(kit: &Arc<Kit>, id: &Id, how: &SaveFilm) -> Result<Arc<Work>, String> {
    let job = job(kit, id, how)?;
    kit.store.uses_video(id);
    let id = id.clone();
    Work::new(None).begin(kit, move |kit, work| {
        let saved = work.write_in_first(&job, kit.desk.places())?;
        let mut told = saved.told;
        if job.recording.changes().ok().as_ref() != Some(&job.changes) {
            told += &format!("\n{IS_OLDER}");
        }
        let has_everything = job.format == Format::Mp4 && job.size == Size::default();
        let looks = has_everything.then(|| videos::looks(&job.changes));
        // The file is there, and that is what they wanted. If the library does not take the note, it makes a new one the next time.
        let _ = kit.store.video_is_saved(&id, &saved.file, looks);
        Ok(told)
    })
}

pub fn copy(kit: &Arc<Kit>, id: &Id) -> Result<Arc<Work>, String> {
    as_it_looks(kit, id, For::Clipboard)
}

pub fn for_an_app(kit: &Arc<Kit>, id: &Id) -> Result<Arc<Work>, String> {
    as_it_looks(kit, id, For::App)
}

/// The file that is there, or a new one that goes with the next change.
fn as_it_looks(kit: &Arc<Kit>, id: &Id, for_whom: For) -> Result<Arc<Work>, String> {
    // Whoever keeps changes waits for this as well. So nobody changes the video between the first look at it and the new copy, which would
    // be from before then, and would be taken for the one that shows everything.
    let mut copies = locked(&kit.copies.0);
    let shows = |looks| Shows {
        id: id.clone(),
        looks,
        store: kit.store.clone(),
    };
    if let Some(file) = kit.store.file_as_it_looks(id) {
        let looks = kit.store.looks_of(id)?;
        return Work::done(kit, file, shows(looks), for_whom);
    }
    let job = job(kit, id, &SaveFilm::default())?;
    kit.store.uses_video(id);
    let shows = shows(Some(videos::looks(&job.changes)));
    if let Some(last) = copies.get(id) {
        if last.is_also(for_whom) {
            return Ok(last.clone());
        }
        if let Some(file) = last.file().filter(|it| it.is_file()) {
            return Work::done(kit, file, shows, for_whom);
        }
    }
    let folder = job.recording.room_for_copy().map_err(|_| NOT_BEGUN)?;
    let job = Job {
        place: Where::Path(folder),
        ..job
    };
    let work = Work::new(Some(shows));
    work.is_also(for_whom);
    let work = work.begin(kit, move |kit, work| {
        let is_outdated = || work.is_outdated.load(Ordering::SeqCst);
        let saved = work.write(job).map_err(|(why, _)| match why {
            Trouble::Stopped if is_outdated() => CHANGED.into(),
            why => Failed::from(why),
        })?;
        *locked(&work.file) = Some(saved.file.clone());
        while work.is_for_the_clipboard() {
            if is_outdated() {
                return Err(CHANGED.into());
            }
            hand_out(kit, &saved.file).map_err(Failed::Why)?;
        }
        Ok(COPIED.into())
    })?;
    copies.insert(id.clone(), work.clone());
    Ok(work)
}

fn hand_out(kit: &Kit, file: &Path) -> Result<(), String> {
    kit.desk.copy_file(file).map_err(ending::in_words)
}

/// A copy that is being made would be from before, and on Windows its open file would be in the way. So it ends first, and nobody begins
/// another one meanwhile.
pub fn keep_changes(kit: &Kit, id: &Id, changes: &Changes, steps: &Steps) -> Result<(), String> {
    /// It looks after every picture whether somebody stopped it.
    const AT_MOST: Duration = Duration::from_secs(5);
    let mut copies = locked(&kit.copies.0);
    if let Some(last) = copies.remove(id).filter(|it| it.goes_on()) {
        last.is_outdated.store(true, Ordering::SeqCst);
        last.stop();
        last.wait(AT_MOST);
    }
    kit.store.keep_changes(id, changes, steps)
}

/// See [`Store::cuts_out_late`]. A copy that is made already has them in it, and the person waits for that one.
pub fn cuts_out_late(kit: &Kit, id: &Id, commands: &[Part]) -> Result<(), String> {
    let copies = locked(&kit.copies.0);
    match copies.contains_key(id) {
        true => Ok(()),
        false => kit.store.cuts_out_late(id, commands),
    }
}

/// Such as "about 14 MB".
pub fn how_large(kit: &Kit, id: &Id, how: &SaveFilm) -> Result<String, String> {
    let job = job(kit, id, how)?;
    let bytes = film::about_how_large(&job).map_err(|why| in_words(&why))?;
    Ok(size_in_words(bytes))
}

fn size_in_words(bytes: u64) -> String {
    const MEGA: f64 = 1_000_000.0;
    let megabytes = bytes as f64 / MEGA;
    match megabytes {
        ..1.0 => "less than 1 MB".into(),
        1.0..10.0 => format!("about {megabytes:.1} MB"),
        10.0..999.5 => format!("about {megabytes:.0} MB"),
        _ => format!("about {:.1} GB", megabytes / 1_000.0),
    }
}

fn job(kit: &Kit, id: &Id, how: &SaveFilm) -> Result<Job, String> {
    let (entry, recording) = kit.store.video(id)?;
    let changes = recording.changes().map_err(|why| in_words(&why.into()))?;
    let name = how.name.as_deref().and_then(file::name);
    Ok(Job {
        name: name.unwrap_or_else(|| videos::usual_name(&entry)),
        recording,
        changes,
        format: how.format,
        size: how.size,
        place: Where::Screenshots, // whoever makes the file says where
        replaces: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::films::tests::desk::{Studio, has_videos, made, picture_of};
    use crate::pictures::tests::desk::is_near;
    use openctrl_core::editor::Area;
    use openctrl_core::film::Millis;
    use openctrl_picture::Pixmap;

    /// The change comes at the worst moment: a copy has begun, and does not know the changes yet.
    #[test]
    fn a_copy_shows_a_change_that_comes_while_it_begins() {
        if !has_videos() {
            return;
        }
        let studio = Studio::new("meanwhile");
        let id = studio.video();
        let kit = studio.films.kit.clone();
        let changing = locked(&kit.copies.0); // as `keep_changes` holds it
        let mut changes = kit.store.video(&id).unwrap().1.changes().unwrap();
        let begins = thread::spawn({
            let (kit, id) = (kit.clone(), id.clone());
            move || as_it_looks(&kit, &id, For::Clipboard)
        });
        // On a slow computer it may not have begun by then, and that is good as well.
        thread::sleep(Duration::from_millis(300));
        let all = Area {
            x: 0.0,
            y: 0.0,
            width: 10_000.0,
            height: 10_000.0,
        };
        changes.hide(all, Part::between(Millis(0), Millis(600_000)));
        let steps = Steps::default();
        kit.store.keep_changes(&id, &changes, &steps).unwrap();
        drop(changing);
        let copy = begins.join().unwrap().unwrap();
        assert!(matches!(made(&*copy), Made::Done(Ok(_))));
        let recording = kit.store.video(&id).unwrap().1;
        let now = film::picture_at(&recording, &changes, Millis(200)).unwrap();
        let now = videos::pixmap(&now).unwrap();
        let copied = picture_of(&copy.file().unwrap());
        let middle = |it: &Pixmap| {
            let pixel = it.pixel(it.width() / 2, it.height() / 2).unwrap();
            [pixel.red(), pixel.green(), pixel.blue()]
        };
        assert!(is_near(middle(&now), middle(&copied)));
    }

    #[test]
    fn a_size_is_said_so_that_somebody_understands_it() {
        for (bytes, words) in [
            (0, "less than 1 MB"),
            (999_999, "less than 1 MB"),
            (1_440_000, "about 1.4 MB"),
            (14_200_000, "about 14 MB"),
            (999_900_000, "about 1.0 GB"),
            (2_340_000_000, "about 2.3 GB"),
        ] {
            assert_eq!(size_in_words(bytes), words);
        }
    }
}
