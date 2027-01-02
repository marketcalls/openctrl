//! A desk in a folder of its own, so that a test touches nothing of whoever runs it.

use crate::pictures::Store;
use crate::pictures::desk::Desk;
use openctrl_core::album::{SavedFile, Time, Whereabouts};
use openctrl_core::private_file::rename;
use openctrl_core::screen::{Picture, Place, Role, Signal, Trouble, Word};
use openctrl_core::taking::{Display, Seen, Shown, Taken};
use openctrl_desktop::film;
use openctrl_desktop::keep::{self, NotTrashed, Saved, Trashed, Where};
use openctrl_picture::{Pixmap, file};
use openctrl_ui::Finished;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub struct TestDesk {
    folder: PathBuf,
    /// Such as "copy" and "print Browser 2027-01-01 at 10.42.07".
    pub did: Mutex<Vec<String>>,
    /// What was copied or printed last.
    pub last: Mutex<Vec<u8>>,
    pub now: Mutex<Time>,
    /// The words that the system finds in every picture, one below the other.
    pub words: Mutex<Vec<&'static str>>,
    /// Those that it only finds where the ground under them has this color. So it does not read what something covers.
    pub on_a_ground: Mutex<Vec<(&'static str, Place, [u8; 3])>>,
    /// This computer has nothing that reads pictures.
    pub cannot_read: Mutex<bool>,
    /// Why the trash does not take a file with this in its name.
    pub stays: Mutex<Option<&'static str>>,
    /// The disk has no trash.
    pub no_trash: Mutex<bool>,
    /// As long as somebody holds it, the disk does not answer.
    pub disk: Mutex<()>,
    /// What happens right after somebody has looked for a file.
    pub after_a_look: Mutex<Option<AfterALook>>,
    /// The trash is closed to openctrl, as on a Mac.
    pub trash_is_closed: Mutex<bool>,
}

type AfterALook = Box<dyn Fn(&SavedFile) + Send>;

impl TestDesk {
    fn does(&self, what: impl Into<String>) {
        self.did.lock().unwrap().push(what.into());
    }

    pub fn did(&self) -> Vec<String> {
        std::mem::take(&mut *self.did.lock().unwrap())
    }

    /// The names of what is there now, sorted.
    pub fn screenshots(&self) -> Vec<String> {
        names(&self.place("Screenshots"))
    }

    pub fn place(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }
}

pub fn names(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut names: Vec<_> = files
        .map(|it| it.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

impl Desk for TestDesk {
    fn now(&self) -> Time {
        *self.now.lock().unwrap()
    }

    fn copy(&self, png: &[u8]) -> Result<(), Trouble> {
        self.does("copy");
        *self.last.lock().unwrap() = png.into();
        Ok(())
    }

    fn copy_words(&self, words: &str) -> Result<(), Trouble> {
        self.does(format!("copy words {words}"));
        Ok(())
    }

    fn save(&self, bytes: &[u8], name: &str, ending: &str) -> Result<Saved, Trouble> {
        let place = Where::Path(self.place("Screenshots"));
        keep::save(bytes, name, ending, &place, false)
    }

    fn print(&self, png: &[u8], title: &str, _: &Signal) -> Result<String, Trouble> {
        self.does(format!("print {title}"));
        *self.last.lock().unwrap() = png.into();
        Ok("Sent to the printer".into())
    }

    fn look(&self, saved: &SavedFile) -> Whereabouts {
        let found = saved.look();
        // Whoever holds this is a disk that does not answer.
        drop(self.disk.lock().unwrap());
        if let Some(happens) = &*self.after_a_look.lock().unwrap() {
            happens(saved);
        }
        found
    }

    fn to_trash(&self, file: &Path, beside: &Path) -> Result<Trashed, NotTrashed> {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        if *self.no_trash.lock().unwrap() {
            return Trashed::put(file, beside, |_| Err(NotTrashed::NoTrash));
        }
        if self
            .stays
            .lock()
            .unwrap()
            .is_some_and(|it| name.contains(it))
        {
            let why = "Another app has this file open.\nClose it there, and say it again.";
            return Trashed::put(file, beside, |_| Err(why.into()));
        }
        let is_closed = *self.trash_is_closed.lock().unwrap();
        Trashed::put(file, beside, |file| {
            let now = self.place("Trash").join(name);
            rename(file, &now).unwrap();
            Ok((!is_closed).then_some(now))
        })
    }

    fn recording_to_trash(&self, folder: &Path) -> Result<(), film::Trouble> {
        let name = folder.file_name().unwrap().to_string_lossy().into_owned();
        // As the system does: two recordings of the same second have the same name once the first one has gone.
        let trash = self.place("Trash");
        let names = (1..).map(|number| match number {
            1 => name.clone(),
            _ => format!("{name} {number}"),
        });
        let free = names.map(|name| trash.join(name)).find(|it| !it.exists());
        let put = |folder: &Path| {
            rename(folder, &free.unwrap()).unwrap();
            Ok(None)
        };
        film::to_this_trash(folder, put).map(drop)
    }

    fn show_in_folder(&self, file: &Path) -> Result<(), Trouble> {
        let name = file.file_name().unwrap().to_string_lossy();
        self.does(format!("show {name}"));
        Ok(())
    }

    /// The same display as that of [`openctrl_ui::Stage`], and no window.
    fn shown(&self) -> Result<Shown, Trouble> {
        let place = Place {
            x: 0.0,
            y: 0.0,
            width: 1440.0,
            height: 900.0,
        };
        Ok(Shown {
            displays: vec![Display { place, scale: 1.0 }],
            ..Shown::default()
        })
    }

    fn words(&self, picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
        if *self.cannot_read.lock().unwrap() {
            return Err(Trouble::Failed("Nobody can read here.".into()));
        }
        let on_a_ground = self.on_a_ground.lock().unwrap();
        let seen = on_a_ground
            .iter()
            .filter(|(_, place, color)| has_color(picture, *place, *color));
        let seen = seen.map(|(text, place, _)| {
            vec![Word {
                text: (*text).into(),
                place: *place,
            }]
        });
        let words = self.words.lock().unwrap();
        let lines = words.iter().enumerate().map(|(line, text)| {
            let place = Place {
                x: picture.place.x + 2.0,
                y: picture.place.y + 2.0 + 10.0 * line as f32,
                width: 20.0,
                height: 8.0,
            };
            vec![Word {
                text: (*text).into(),
                place,
            }]
        });
        Ok(lines.chain(seen).collect())
    }

    fn cannot_read(&self) -> Option<&'static str> {
        None
    }

    fn give_back_now(&self) {
        self.does("give back");
    }

    /// At once, so that nothing still runs when a test is over.
    fn aside(&self, work: Box<dyn FnOnce() + Send>) {
        work();
    }
}

/// Whether the middle of this place has the color.
fn has_color(picture: &Picture, place: Place, color: [u8; 3]) -> bool {
    let pixels = file::read(&picture.png).unwrap();
    let scale = pixels.width() as f32 / picture.place.width;
    let x = (place.x + place.width / 2.0 - picture.place.x) * scale;
    let y = (place.y + place.height / 2.0 - picture.place.y) * scale;
    if x < 0.0 || y < 0.0 {
        return false;
    }
    let pixel = pixels.pixel(x as u32, y as u32);
    pixel.is_some_and(|it| is_near([it.red(), it.green(), it.blue()], color))
}

/// The same color, also if it is a little different in a JPEG.
pub fn is_near(one: [u8; 3], other: [u8; 3]) -> bool {
    one.iter()
        .zip(other)
        .all(|(one, other)| one.abs_diff(other) < 24)
}

/// A folder of openctrl and a desk, which are gone afterwards.
pub struct Room {
    pub folder: PathBuf,
    pub desk: Arc<TestDesk>,
}

impl Room {
    pub fn new(name: &str) -> Room {
        let name = format!("openctrl-test-{}-store-{name}", std::process::id());
        let all = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&all);
        for inside in ["Screenshots", "Trash", "Others"] {
            fs::create_dir_all(all.join(inside)).unwrap();
        }
        let desk = TestDesk {
            folder: all.clone(),
            did: Mutex::default(),
            last: Mutex::default(),
            now: Mutex::new([2027, 1, 1, 11, 0, 0]),
            words: Mutex::default(),
            on_a_ground: Mutex::default(),
            cannot_read: Mutex::default(),
            stays: Mutex::default(),
            no_trash: Mutex::default(),
            disk: Mutex::default(),
            after_a_look: Mutex::default(),
            trash_is_closed: Mutex::default(),
        };
        Room {
            folder: all.join("openctrl"),
            desk: Arc::new(desk),
        }
    }

    /// Another start of openctrl.
    pub fn store(&self) -> Store {
        Store::with(&self.folder, self.desk.clone())
    }

    /// A file of the person that openctrl did not make.
    pub fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let file = self.desk.place("Others").join(name);
        fs::write(&file, bytes).unwrap();
        file
    }

    /// Everything below the folder of openctrl, as a path from there and the bytes.
    pub fn kept(&self) -> Vec<(String, Vec<u8>)> {
        below(&self.folder)
    }

    /// The same with the screenshots, the trash and the other files of the person.
    pub fn everything(&self) -> Vec<(String, Vec<u8>)> {
        below(&self.desk.folder)
    }
}

fn below(all: &Path) -> Vec<(String, Vec<u8>)> {
    let mut folders = vec![all.to_owned()];
    let mut kept = Vec::new();
    while let Some(folder) = folders.pop() {
        for file in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = file.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let name = path.strip_prefix(all).unwrap();
            let name = name.to_string_lossy().replace('\\', "/");
            kept.push((name, fs::read(&path).unwrap()));
        }
    }
    kept.sort();
    kept
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.desk.folder);
    }
}

pub const GRAY: [u8; 4] = [200, 210, 220, 255];
pub const PINK: [u8; 4] = [255, 0, 200, 255];

/// A gray window with a button "Save", and the words "Code 4711" on a pink ground.
pub fn taken() -> Taken {
    const WIDTH: u32 = 200;
    const HEIGHT: u32 = 100;
    let place = |x, y, width, height| Place {
        x,
        y,
        width,
        height,
    };
    let is_pink = |x: u32, y: u32| (100..180).contains(&x) && (40..60).contains(&y);
    let pixels = (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
    let seen = |name: &str, role, x, y, begins_line| Seen {
        name: name.into(),
        role,
        place: place(x, y, 18.0, 8.0),
        begins_line,
    };
    Taken {
        width: WIDTH,
        height: HEIGHT,
        rgba: pixels
            .flat_map(|(x, y)| if is_pink(x, y) { PINK } else { GRAY })
            .collect(),
        scale: 2.0,
        place: place(0.0, 0.0, 100.0, 50.0),
        seen: vec![
            seen("Save", Role::Button, 10.0, 5.0, None),
            seen("Code", Role::Text, 50.0, 21.0, Some(true)),
            seen("4711", Role::Text, 70.0, 21.0, Some(false)),
        ],
        app: "Browser".into(),
        title: "Our cabin".into(),
        time: [2027, 1, 1, 10, 42, 7],
        incomplete: None,
        unread: None,
        secrets: Vec::new(),
    }
}

/// Another one, taken later.
pub fn taken_at(minute: i32, title: &str) -> Taken {
    Taken {
        time: [2027, 1, 1, 10, minute, 0],
        title: title.into(),
        ..taken()
    }
}

/// Whether one can see the pink ground somewhere, also if it is a little paler in a JPEG.
pub fn is_pink(picture: &Pixmap) -> bool {
    let mut pixels = picture.pixels().iter();
    pixels.any(|it| it.red() > 200 && it.green() < 100 && it.blue() > 120)
}

pub fn finished(picture: &Arc<Pixmap>) -> Finished {
    Finished {
        picture: picture.clone(),
        scale: 2.0,
        about: Arc::new(openctrl_picture::About {
            app: "Browser".into(),
            title: "Our cabin".into(),
            taken: [2027, 1, 1, 10, 42, 7],
            unread: None,
        }),
        hidden: Vec::new(),
    }
}
