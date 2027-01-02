//! A recording on the disk: a folder of its own with a small text file, the videos and the trail of the pointer.
//!
//! | File | What is in it |
//! |---|---|
//! | `recording.json` | [`Recorded`]: what was recorded, how large, the pauses, and whether it was ended properly |
//! | `screen.mp4` | The pictures of the screen, and up to two sounds: first my voice, then the computer |
//! | `camera.mp4` | The pictures of the camera, without a sound |
//! | `pointer.trail` | Where the pointer was, see [`super::Trail`] |
//! | `changes.json` | [`Changes`]: how the person cut it |
//! | `steps.json` | [`Steps`]: what "undo" goes back to |
//! | `saving-….json` | Only while a file is made of it: where the half of that one lies, see `unfinished.rs` |
//! | `made/strip.bin` | Small pictures and the loudness for the timeline, as they were recorded |
//! | `made/small.jpg` | One finished picture for the library, see `listed.rs` |
//! | `made/copy/` | The finished video that lies on the clipboard |
//!
//! Everything in `made/` can be made again at any time. What is finished in there, such as the small picture, goes with every change,
//! because it could show or say what is hidden since then. So nobody outside may keep anything that is finished in another place.
//!
//! All times in all of them are times of the recording, so they fit together without counting. `recording.json` is there before the
//! first picture, and is replaced as a whole each time. The others only grow. So a crash at any moment leaves something that can be
//! opened, and the first one who opens it writes down how long it is.
//!
//! Both text files have a number of their form, and what a newer openctrl added to them is kept, see `unknown.rs`.

use super::unknown::{List, left_over, put_back};
use super::{Changes, End, Kind, Millis, Part, Pause, Steps, Track, TrailFile, With};
use crate::private_file::{make_folder, remove_file, remove_folder, replace_there};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::{fmt, fs, io};

const RECORDED: &str = "recording.json";
const SCREEN: &str = "screen.mp4";
const CAMERA: &str = "camera.mp4";
const POINTER: &str = "pointer.trail";
const CHANGES: &str = "changes.json";
const STEPS: &str = "steps.json";
/// The folder of what can be made again.
const MADE: &str = "made";
const STRIP: &str = "strip.bin";
const COPY: &str = "copy";
/// How the names of those begin in there that show the recording itself. Whoever shows one of them covers what is hidden. All others
/// are finished, also those that only a newer openctrl makes.
const AS_RECORDED: [&str; 1] = ["strip."];
/// In bytes. No text file here is that large.
const LARGEST: u64 = 8 << 20;
/// Two recordings never begin in the same second. If a folder is there anyway, the next one gets a number.
const MOST_IN_A_SECOND: usize = 100;

/// What is known about a recording.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Recorded {
    pub kind: Kind,
    /// Of the window that was recorded. Empty if it was more than one.
    pub app: String,
    pub title: String,
    /// Year, month, day, hour, minute and second, as the clock of the computer showed them.
    pub began: [i32; 6],
    /// Of the pictures, in pixels. All places of the pointer and of hidden areas are in these.
    pub width: u32,
    pub height: u32,
    /// Pixels of the picture for one point of the screen, so that the pointer is drawn as large as it was.
    pub scale: f32,
    pub tracks: Tracks,
    /// 0 as long as nobody knows it.
    pub length: Millis,
    pub pauses: List<Pause>,
    /// The sentences to openctrl itself. They are cut out when the recording is opened for the first time.
    pub own_commands: List<Part>,
    /// Places that the person marked while it recorded.
    pub marks: List<Millis>,
    /// Where the camera gave no pictures, because it was pulled out or turned off. One sees nothing of it there.
    pub without_camera: List<Part>,
    /// Nothing if it was never ended, because openctrl or the computer ended first.
    pub end: Option<End>,
    /// What a newer version wrote, each with its whole way, such as "tracks.smell".
    #[serde(skip)]
    pub unknown: Map<String, Value>,
}

/// What exists besides the video of the screen. Without a picture of the screen, that one is black.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tracks {
    pub voice: bool,
    pub computer: bool,
    pub camera: bool,
    pub pointer: bool,
}

impl From<With> for Tracks {
    fn from(with: With) -> Tracks {
        Tracks {
            voice: with.my_voice,
            computer: with.computer,
            camera: with.camera,
            pointer: with.pointer,
        }
    }
}

impl Tracks {
    /// Which track of `screen.mp4` has this sound. Nothing if it was not recorded.
    pub fn number(self, track: Track) -> Option<usize> {
        match track {
            Track::Voice => self.voice.then_some(0),
            Track::Computer => self.computer.then(|| usize::from(self.voice)),
        }
    }

    /// How many channels each track of sound has, in their order. A voice has one, and the computer has two.
    pub fn channels(self) -> Vec<u16> {
        let all = [(self.voice, 1), (self.computer, 2)];
        all.iter().filter(|it| it.0).map(|it| it.1).collect()
    }
}

impl Default for Recorded {
    fn default() -> Recorded {
        Recorded {
            kind: Kind::default(),
            app: String::new(),
            title: String::new(),
            began: [0; 6],
            width: 0,
            height: 0,
            scale: 1.0,
            tracks: Tracks::default(),
            length: Millis(0),
            pauses: List::default(),
            own_commands: List::default(),
            marks: List::default(),
            without_camera: List::default(),
            end: None,
            unknown: Map::new(),
        }
    }
}

/// Why a folder is no recording that can be opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotOpened {
    NotThere,
    /// A newer openctrl recorded or cut it.
    Newer,
    /// The recording is good, but not the file with the changes. Nobody may pass over that: an area that was hidden would be seen
    /// again without a word.
    ChangesLost,
}

impl fmt::Display for NotOpened {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            NotOpened::NotThere => "This recording is not there any more",
            NotOpened::Newer => {
                "A newer openctrl made this recording. Update openctrl to open it"
            }
            NotOpened::ChangesLost => {
                "What you changed in this video cannot be read any more. The recording itself is complete"
            }
        })
    }
}

impl std::error::Error for NotOpened {}

/// The folder of a recording. Only this person can look into it.
#[derive(Clone, Debug, PartialEq)]
pub struct Recording {
    folder: PathBuf,
    pub recorded: Recorded,
}

impl Recording {
    /// A new folder in this one, named after the time. Writes down what is known already, so it can be opened from now on.
    pub fn create(among: &Path, recorded: Recorded) -> io::Result<Recording> {
        make_folder(among)?;
        let [year, month, day, hour, minute, second] = recorded.began;
        let name = format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}");
        for number in 1..=MOST_IN_A_SECOND {
            let folder = among.join(match number {
                1 => name.clone(),
                number => format!("{name}-{number}"),
            });
            match fs::create_dir(&folder) {
                Ok(()) => {
                    make_folder(&folder)?; // closes it to everybody else
                    let recording = Recording { folder, recorded };
                    recording.write()?;
                    return Ok(recording);
                }
                Err(why) if why.kind() == io::ErrorKind::AlreadyExists => {}
                Err(why) => return Err(why),
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }

    /// Without looking into the videos. If [`Recorded::end`] is nothing, somebody who can read them has to say how long it is. If
    /// the text file is damaged, the videos are still good, and then nearly nothing is known about them.
    pub fn open(folder: &Path) -> Result<Recording, NotOpened> {
        let recorded = match read(&folder.join(RECORDED)) {
            Ok(recorded) => recorded,
            Err(Unread::Newer) => return Err(NotOpened::Newer),
            Err(Unread::Damaged) if folder.join(SCREEN).is_file() => Recorded::default(),
            Err(Unread::Damaged) => return Err(NotOpened::NotThere),
        };
        Ok(Recording {
            folder: folder.into(),
            recorded,
        })
    }

    /// Replaces the text file. Whoever reads meanwhile finds the old one or the new one.
    pub fn write(&self) -> io::Result<()> {
        write(&self.folder.join(RECORDED), &self.recorded)
    }

    /// How the person cut it, or [`Changes::first`] if they never did. After an error, whoever opens it says so and begins with the
    /// first ones.
    pub fn changes(&self) -> Result<Changes, NotOpened> {
        let file = self.folder.join(CHANGES);
        if !file.exists() {
            return Ok(Changes::first(&self.recorded));
        }
        read(&file).map_err(|why| match why {
            Unread::Newer => NotOpened::Newer,
            Unread::Damaged => NotOpened::ChangesLost,
        })
    }

    /// Whether the person has worked on it. Otherwise its changes are the first ones.
    pub fn was_changed(&self) -> bool {
        self.folder.join(CHANGES).exists()
    }

    /// What one can go back to from these changes. Nothing if nobody can read it any more, because then only "undo" is lost.
    pub fn steps(&self, now: &Changes) -> Steps {
        Steps::read(&self.folder.join(STEPS), now, &self.recorded)
    }

    /// What was finished before goes, because it may show something that is hidden now.
    pub fn keep_changes(&self, changes: &Changes, steps: &Steps) -> io::Result<()> {
        // Before as well, in case the computer stops between the two. If it does not work, the second time says so.
        let _ = self.forget_finished();
        // First, or a crash in between would leave an "original" that nobody can take back. The changes count even if this fails.
        let steps = steps.to_bytes();
        let steps = steps.and_then(|it| replace_there(&self.folder.join(STEPS), &it));
        write(&self.folder.join(CHANGES), changes)?;
        self.forget_finished()?;
        steps
    }

    /// An empty folder for a finished file that another app gets, such as by the clipboard. It goes with the next change, with everything
    /// that is in it then.
    pub fn room_for_copy(&self) -> io::Result<PathBuf> {
        if !self.is_there() {
            return Err(io::ErrorKind::NotFound.into());
        }
        let folder = self.made(COPY);
        // One that another app still has open may stay. The new one gets another name then.
        let _ = remove_folder(&folder);
        make_folder(&folder)?;
        Ok(folder)
    }

    fn forget_finished(&self) -> io::Result<()> {
        let all = match fs::read_dir(self.folder.join(MADE)) {
            Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(()),
            all => all?,
        };
        for entry in all {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if AS_RECORDED.iter().any(|it| name.starts_with(it)) {
                continue;
            }
            match entry.file_type()?.is_dir() {
                true => remove_folder(&entry.path())?,
                false => remove(&entry.path())?,
            }
        }
        Ok(())
    }

    /// Where something lies that can be made again.
    pub(super) fn made(&self, name: &str) -> PathBuf {
        self.folder.join(MADE).join(name)
    }

    /// Puts it there. Never makes the folder of the recording itself: if that one is gone, the person has deleted the recording.
    pub(super) fn put_made(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        match fs::create_dir(self.folder.join(MADE)) {
            Err(why) if why.kind() != io::ErrorKind::AlreadyExists => return Err(why),
            _ => {}
        }
        replace_there(&self.made(name), bytes)
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Nobody has thrown it away since it was opened.
    pub(super) fn is_there(&self) -> bool {
        self.folder.join(RECORDED).is_file()
    }

    /// Nobody ended it: openctrl or the computer did in the middle, or it still records. Then nobody knows yet how long it is.
    pub fn was_cut_short(&self) -> bool {
        self.recorded.end.is_none()
    }

    pub fn screen(&self) -> PathBuf {
        self.folder.join(SCREEN)
    }

    pub fn camera(&self) -> PathBuf {
        self.folder.join(CAMERA)
    }

    pub fn pointer(&self) -> PathBuf {
        self.folder.join(POINTER)
    }

    /// What its timeline shows. Only the part that makes it knows what is in it.
    pub fn strip(&self) -> PathBuf {
        self.made(STRIP)
    }

    pub fn keep_strip(&self, bytes: &[u8]) -> io::Result<()> {
        self.put_made(STRIP, bytes)
    }

    pub fn new_trail(&self) -> io::Result<TrailFile> {
        TrailFile::create(&self.pointer())
    }

    /// How many bytes it takes, with everything in its folders.
    pub fn bytes(&self) -> u64 {
        bytes_in(&self.folder)
    }

    /// Whether this is the folder of a recording, as far as its name tells. Everything in such a folder belongs to openctrl, so only
    /// such a one may be deleted or go to the trash as a whole.
    pub fn is_one(folder: &Path) -> bool {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let parts: Vec<&str> = name.split('-').collect();
        let is_number = |it: &&str| !it.is_empty() && it.bytes().all(|it| it.is_ascii_digit());
        // The third part is there if two began in the same second.
        let is_time = match parts[..] {
            [day, time] | [day, time, _] => day.len() == 8 && time.len() == 6,
            _ => false,
        };
        is_time && parts.iter().all(is_number) && folder.is_dir()
    }

    /// For one that never really began. It is gone for good, with everything that is in its folder.
    pub fn take_back(self) -> io::Result<()> {
        if !self.folder.exists() {
            return Ok(());
        }
        if !Recording::is_one(&self.folder) {
            return Err(io::ErrorKind::InvalidFilename.into());
        }
        // First everything that shows something. If a file cannot be deleted, what is hidden in it is still written beside it.
        for name in [SCREEN, CAMERA, POINTER] {
            remove(&self.folder.join(name))?;
        }
        let made = self.folder.join(MADE);
        if made.exists() {
            remove_folder(&made)?;
        }
        remove_folder(&self.folder)
    }
}

fn bytes_in(folder: &Path) -> u64 {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let sizes = entries.filter_map(|it| {
        // Of a link, this is the link itself. What it points to belongs to somebody else.
        let about = it.metadata().ok()?;
        Some(match about.is_dir() {
            true => bytes_in(&it.path()),
            false => about.len(),
        })
    });
    sizes.sum()
}

/// If it is there.
pub(super) fn remove(file: &Path) -> io::Result<()> {
    match remove_file(file) {
        Err(why) if why.kind() != io::ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

/// What one of the text files holds.
pub(super) trait TextFile: Serialize + DeserializeOwned {
    /// Goes up when an older openctrl would read the file wrongly. What is only new does not count.
    const VERSION: u32;

    /// What stood in the file and is not known here.
    fn unknown(&self) -> &Map<String, Value>;

    fn keep_unknown(&mut self, unknown: Map<String, Value>);

    /// Right after it was read.
    fn put_right(&mut self) {}
}

impl TextFile for Recorded {
    const VERSION: u32 = 1;

    fn unknown(&self) -> &Map<String, Value> {
        &self.unknown
    }

    fn keep_unknown(&mut self, unknown: Map<String, Value>) {
        self.unknown = unknown;
    }
}

pub(super) enum Unread {
    /// What is in it may have no name here yet, so nobody may take it for damaged and write over it.
    Newer,
    /// Or not there at all.
    Damaged,
}

const VERSION: &str = "version";

fn read<T: TextFile>(file: &Path) -> Result<T, Unread> {
    let is_usual = fs::metadata(file).is_ok_and(|it| it.len() <= LARGEST);
    let bytes = is_usual.then(|| fs::read(file).ok()).flatten();
    let all: Option<Value> = bytes.and_then(|it| serde_json::from_slice(&it).ok());
    match all {
        Some(Value::Object(all)) => from_text(all),
        _ => Err(Unread::Damaged),
    }
}

pub(super) fn from_text<T: TextFile>(mut all: Map<String, Value>) -> Result<T, Unread> {
    let version = all.remove(VERSION).map_or(Some(0), |it| it.as_u64());
    if version.is_none_or(|it| it > T::VERSION.into()) {
        return Err(Unread::Newer);
    }
    // The file is always replaced as a whole. So if it can be read and something in it means nothing here, nothing is damaged.
    let all = Value::Object(all);
    let mut what = T::deserialize(&all).map_err(|_| Unread::Newer)?;
    if let (Value::Object(all), Ok(Value::Object(known))) = (&all, serde_json::to_value(&what)) {
        what.keep_unknown(left_over(all, &known));
    }
    what.put_right();
    Ok(what)
}

fn write<T: TextFile>(file: &Path, what: &T) -> io::Result<()> {
    let text = serde_json::to_vec_pretty(&into_text(what)?).map_err(io::Error::other)?;
    replace_there(file, &text)
}

pub(super) fn into_text<T: TextFile>(what: &T) -> io::Result<Map<String, Value>> {
    let mut all = Map::new();
    all.insert(VERSION.into(), T::VERSION.into());
    if let Value::Object(known) = serde_json::to_value(what).map_err(io::Error::other)? {
        all.extend(known);
    }
    put_back(&mut all, what.unknown());
    Ok(all)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::editor::Area;
    use crate::private_file::replace;
    use serde_json::json;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A folder that vanishes again.
    pub struct Place(pub PathBuf);

    impl Place {
        pub fn new() -> Place {
            static COUNT: AtomicU32 = AtomicU32::new(0);
            let count = COUNT.fetch_add(1, Ordering::Relaxed);
            let name = format!("openctrl film {} {count}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            fs::create_dir_all(&folder).unwrap();
            Place(folder)
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn recorded() -> Recorded {
        Recorded {
            kind: Kind::Window,
            app: "Notes".into(),
            title: "Plan".into(),
            began: [2027, 1, 2, 9, 5, 7],
            width: 1_280,
            height: 720,
            scale: 1.25,
            tracks: Tracks {
                computer: true,
                pointer: true,
                ..Tracks::default()
            },
            own_commands: vec![Part::between(Millis(4), Millis(9))].into(),
            ..Recorded::default()
        }
    }

    #[test]
    fn a_recording_comes_back_as_it_was_written() {
        let place = Place::new();
        let mut recording = Recording::create(&place.0.join("new"), recorded()).unwrap();
        assert!(recording.folder().ends_with("20270102-090507"));
        assert_eq!(
            Recording::open(recording.folder()).unwrap(),
            recording,
            "from the first moment on"
        );
        recording.recorded.end = Some(End::NoRoom);
        recording.recorded.pauses = vec![Pause {
            at: Millis(7),
            length: Millis(900),
        }]
        .into();
        recording.write().unwrap();
        assert_eq!(Recording::open(recording.folder()).unwrap(), recording);
        let second = Recording::create(&place.0.join("new"), recorded()).unwrap();
        assert!(second.folder().ends_with("20270102-090507-2"));
        assert!(recording.bytes() > 100);
    }

    #[cfg(unix)]
    #[test]
    fn nobody_else_may_look_into_it() {
        use std::os::unix::fs::PermissionsExt;
        let place = Place::new();
        let recording = Recording::create(&place.0, recorded()).unwrap();
        let rights = fs::metadata(recording.folder()).unwrap().permissions();
        assert_eq!(rights.mode() & 0o777, 0o700);
    }

    #[test]
    fn what_is_damaged_or_newer_is_told_apart() {
        let place = Place::new();
        let open = || Recording::open(&place.0);
        assert_eq!(open(), Err(NotOpened::NotThere));
        fs::write(place.0.join(SCREEN), "a video").unwrap();
        assert_eq!(open().unwrap().recorded, Recorded::default());
        fs::write(place.0.join(RECORDED), "{ \"version\": 1, \"wid").unwrap();
        assert_eq!(open().unwrap().recorded.end, None);
        fs::write(place.0.join(RECORDED), "{ \"version\": 2 }").unwrap();
        assert_eq!(open(), Err(NotOpened::Newer));
        // A time that nobody here understands is no reason to take the whole file for lost.
        for text in ["{ \"version\": \"b\" }", "{ \"length\": \"two songs\" }"] {
            fs::write(place.0.join(RECORDED), text).unwrap();
            assert_eq!(open(), Err(NotOpened::Newer), "{text}");
        }
    }

    /// An older openctrl writes the file again and again, and a newer one finds everything that it put there.
    #[test]
    fn what_a_newer_openctrl_wrote_is_kept_as_it_is() {
        let place = Place::new();
        let newer = json!({
            "version": 1,
            "width": 8,
            "smell": "of rain",
            "tracks": { "voice": true, "robot": { "channels": 6 } },
            "marks": [3, { "at": 5, "name": "the price" }, 7],
            "pauses": [{ "at": 2, "length": 1, "why": "a call" }],
        });
        fs::write(place.0.join(RECORDED), newer.to_string()).unwrap();
        for _ in 0..2 {
            let recording = Recording::open(&place.0).unwrap();
            assert_eq!(recording.recorded.width, 8);
            assert_eq!(*recording.recorded.marks, [Millis(3), Millis(7)]);
            assert!(recording.recorded.tracks.voice);
            recording.write().unwrap();
        }
        let text = fs::read(place.0.join(RECORDED)).unwrap();
        let text: Value = serde_json::from_slice(&text).unwrap();
        for name in ["version", "smell", "pauses"] {
            assert_eq!(text[name], newer[name]);
        }
        assert_eq!(text["tracks"]["robot"], newer["tracks"]["robot"]);
        assert_eq!(
            text["marks"],
            json!([3, 7, { "at": 5, "name": "the price" }])
        );

        let recording = Recording::open(&place.0).unwrap();
        let newer = json!({
            "version": 1,
            "start": 2,
            "cuts": [
                { "id": 1, "part": { "from": 5, "to": 9 }, "state": "out", "by": "a robot", "kind": "pause", "why": "silence" },
                { "id": 2, "part": { "from": 1, "to": 2 }, "state": "only its sound", "by": "ai", "kind": "said" },
            ],
            "camera": { "is_on": false, "turned": 90 },
            "hidden": [{ "id": 3, "during": { "from": 1, "to": 2 }, "follows": "Price", "places": [] }, { "id": 4 }],
            "next_id": 5,
            "words": { "1:20": "twenty" },
        });
        fs::write(place.0.join(CHANGES), newer.to_string()).unwrap();
        let mut changes = recording.changes().unwrap();
        assert!(changes.understood(&recording.recorded).is_err());
        changes.cut_out(Part::between(Millis(20), Millis(30)));
        changes.camera.is_on = true;
        recording.keep_changes(&changes, &Steps::default()).unwrap();
        assert_eq!(recording.changes(), Ok(changes));
        let text = fs::read(place.0.join(CHANGES)).unwrap();
        let text: Value = serde_json::from_slice(&text).unwrap();
        let names: Vec<&String> = text.as_object().unwrap().keys().collect();
        assert_eq!(*names[0], "version", "whoever looks into it sees it first");
        for name in ["version", "start", "hidden", "words"] {
            assert_eq!(text[name], newer[name]);
        }
        assert_eq!(text["camera"]["turned"], 90);
        assert_eq!(text["camera"]["is_on"], true);
        assert_eq!(text["cuts"][0], newer["cuts"][0]);
        assert_eq!(text["cuts"][1]["id"], 5);
        assert_eq!(text["cuts"][2], newer["cuts"][1]);
        assert_eq!(text["next_id"], 6);
    }

    /// As 0.4.0 writes them. People have recordings with these files, so if this fails, the code is wrong and not the test: a field
    /// keeps its name, and a new one is added here and can be missing.
    #[test]
    fn both_files_stay_readable_for_all_time() {
        let place = Place::new();
        let recorded = json!({
            "version": 1,
            "kind": "screen",
            "app": "Notes",
            "title": "Shopping",
            "began": [2030, 1, 2, 3, 4, 5],
            "width": 1920,
            "height": 1080,
            "scale": 2.0,
            "tracks": { "voice": true, "computer": true, "camera": false, "pointer": true },
            "length": 60_000,
            "pauses": [{ "at": 4_000, "length": 900 }],
            "own_commands": [{ "from": 58_000, "to": 60_000 }],
            "marks": [12_000],
            "without_camera": [{ "from": 30_000, "to": 31_000 }],
            "end": "stopped",
        });
        let changes = json!({
            "version": 1,
            "start": 500,
            "end": null,
            "cuts": [
                { "id": 2, "part": { "from": 5_000, "to": 9_000 }, "state": "back", "by": "person", "kind": "said" },
                { "id": 4, "part": { "from": 20_000, "to": 21_000 }, "state": "out", "by": "ai", "kind": "said" },
                { "id": 1, "part": { "from": 58_000, "to": 60_000 }, "state": "out", "by": "openctrl", "kind": "own_command" },
            ],
            "voice": { "percent": 100, "is_on": true },
            "computer": { "percent": 50, "is_on": false },
            "camera": { "is_on": true, "corner": "top_right", "size": "small", "form": "round" },
            "pointer": true,
            "hidden": [{
                "id": 3,
                "during": { "from": 1_000, "to": 2_000 },
                "places": [{ "at": 1_000, "area": { "x": 1.5, "y": 2.0, "width": 30.0, "height": 4.0 } }],
            }],
            "next_id": 5,
        });
        fs::write(place.0.join(RECORDED), recorded.to_string()).unwrap();
        fs::write(place.0.join(CHANGES), changes.to_string()).unwrap();
        let recording = Recording::open(&place.0).unwrap();
        let now = recording.changes().unwrap();
        assert_eq!(now.understood(&recording.recorded), Ok(()));
        assert_eq!(recording.recorded.marks[0], Millis(12_000));
        assert_eq!(now.cuts.out().count(), 2);
        assert_eq!(now.hidden_at(Millis(1_500)).count(), 1);
        recording.write().unwrap();
        recording.keep_changes(&now, &Steps::default()).unwrap();
        for (name, before) in [(RECORDED, recorded), (CHANGES, changes)] {
            let text = fs::read(place.0.join(name)).unwrap();
            assert_eq!(serde_json::from_slice::<Value>(&text).unwrap(), before);
        }
    }

    /// Or an area that was hidden would be seen again without a word.
    #[test]
    fn changes_that_cannot_be_read_are_not_passed_over() {
        let place = Place::new();
        let recording = Recording::create(&place.0, recorded()).unwrap();
        let mut changes = recording.changes().unwrap();
        assert_eq!(changes.cuts[0].part, recorded().own_commands[0]);
        let area = Area {
            x: 1.5,
            y: 2.0,
            width: 30.0,
            height: 4.0,
        };
        changes.hide(area, Part::between(Millis(3), Millis(8)));
        recording.keep_changes(&changes, &Steps::default()).unwrap();
        assert_eq!(recording.changes(), Ok(changes));
        let file = recording.folder().join(CHANGES);
        for (text, why) in [
            ("", NotOpened::ChangesLost),
            ("7", NotOpened::ChangesLost),
            ("{ \"camera\": { \"corner\": \"Roof\" } }", NotOpened::Newer),
        ] {
            fs::write(&file, text).unwrap();
            assert_eq!(recording.changes(), Err(why), "{text}");
        }
        fs::write(&file, "{ \"hidden\": [7] }").unwrap();
        let changes = recording.changes().unwrap();
        assert!(changes.understood(&recording.recorded).is_err());
    }

    /// Small pictures, half of a file that a crash left, and what the system puts beside them: each could show what was recorded.
    #[test]
    fn taking_it_back_leaves_nothing_of_it() {
        let place = Place::new();
        let other = Recording::create(&place.0, recorded()).unwrap();
        let recording = Recording::create(&place.0, recorded()).unwrap();
        let folder = recording.folder().to_owned();
        fs::write(recording.screen(), "pictures").unwrap();
        recording.keep_strip(b"pictures").unwrap();
        let changes = recording.changes().unwrap();
        assert!(recording.keep_small(b"a picture", &changes).unwrap());
        for name in ["made/strip.77-0.new", ".of the system"] {
            fs::write(folder.join(name), "pictures").unwrap();
        }
        fs::create_dir(folder.join("more")).unwrap();
        fs::write(folder.join("more").join("screen.mp4"), "pictures").unwrap();
        recording.clone().take_back().unwrap();
        assert!(!folder.exists());
        assert!(recording.take_back().is_ok(), "it is gone already");
        assert!(other.folder().exists());
    }

    /// Also what only a newer openctrl makes. But nobody waits again for the timeline, which covers what is hidden by itself.
    #[test]
    fn a_change_takes_away_everything_that_was_finished() {
        let place = Place::new();
        let recording = Recording::create(&place.0, recorded()).unwrap();
        let changes = recording.changes().unwrap();
        recording.keep_changes(&changes, &Steps::default()).unwrap();
        let before = recording.bytes();
        let made = |name: &str| recording.folder().join("made").join(name);
        for name in ["strip.bin", "strip.77-0.new", "small.jpg", "words.json"] {
            replace(&made(name), b"12345").unwrap();
        }
        replace(&made("faces").join("1.jpg"), b"1234567").unwrap();
        assert_eq!(recording.strip(), made("strip.bin"));
        assert_eq!(recording.bytes(), before + 4 * 5 + 7);
        recording.keep_changes(&changes, &Steps::default()).unwrap();
        let left = fs::read_dir(recording.folder().join("made")).unwrap();
        let mut left: Vec<_> = left.map(|it| it.unwrap().file_name()).collect();
        left.sort();
        assert_eq!(left, ["strip.77-0.new", "strip.bin"]);
        assert_eq!(recording.bytes(), before + 2 * 5);
        recording.clone().take_back().unwrap();
        assert_eq!(recording.bytes(), 0);
    }

    #[test]
    fn a_copy_for_another_app_goes_with_the_next_change() {
        let place = Place::new();
        let recording = Recording::create(&place.0, recorded()).unwrap();
        let changes = recording.changes().unwrap();
        let file = recording.room_for_copy().unwrap().join("Notes.mp4");
        fs::write(&file, b"a video").unwrap();
        let again = recording.room_for_copy().unwrap();
        assert!(again.is_dir() && !file.exists(), "there is only one");
        fs::write(&file, b"a video").unwrap();
        recording.keep_changes(&changes, &Steps::default()).unwrap();
        assert!(!file.exists());
        fs::rename(recording.folder(), place.0.join("trash")).unwrap();
        assert!(recording.room_for_copy().is_err() && !recording.folder().exists());
    }

    /// The last cut is still written down while somebody already deletes the video. If its folder came back with one file in it, the
    /// recording could not come back from the trash, and nobody would see what is in its way.
    #[test]
    fn nothing_is_written_for_a_recording_that_is_in_the_trash() {
        let place = Place::new();
        let recording = Recording::create(&place.0, recorded()).unwrap();
        let changes = recording.changes().unwrap();
        let trash = place.0.join("trash");
        fs::rename(recording.folder(), &trash).unwrap();
        let steps = Steps::default();
        assert!(recording.keep_changes(&changes, &steps).is_err());
        assert!(!recording.folder().exists(), "after the changes");
        assert!(!recording.keep_small(b"a picture", &changes).unwrap());
        assert!(!recording.folder().exists(), "after the small picture");
        assert!(recording.keep_strip(b"pictures").is_err());
        assert!(!recording.folder().exists(), "after the timeline");
        assert!(recording.write().is_err());
        assert!(!recording.folder().exists(), "after the recording");
        fs::rename(&trash, recording.folder()).unwrap();
        recording.keep_changes(&changes, &steps).unwrap();
        recording.keep_strip(b"pictures").unwrap();
        assert!(recording.keep_small(b"a picture", &changes).unwrap());
    }

    /// Whoever opens a folder by its name may have opened any, and everything in it would be lost.
    #[test]
    fn only_a_folder_that_openctrl_has_named_is_taken_back() {
        let place = Place::new();
        for name in [
            "Holidays",
            "20270102",
            "20270102-0905",
            "20270102-090507-",
            "20270102-090507-x",
        ] {
            let folder = place.0.join(name);
            fs::create_dir(&folder).unwrap();
            fs::write(folder.join(SCREEN), "a video").unwrap();
            let recording = Recording::open(&folder).unwrap();
            assert!(recording.take_back().is_err(), "{name}");
            assert!(folder.join(SCREEN).exists(), "{name}");
            assert!(!Recording::is_one(&folder));
        }
        assert!(
            !Recording::is_one(&place.0.join("20270102-090507")),
            "nothing is there"
        );
        for _ in 0..2 {
            let recording = Recording::create(&place.0, recorded()).unwrap();
            assert!(Recording::is_one(recording.folder()), "{recording:?}");
        }
    }

    #[test]
    fn the_sounds_have_their_places() {
        let both = Tracks {
            voice: true,
            computer: true,
            ..Tracks::default()
        };
        assert_eq!(both.number(Track::Voice), Some(0));
        assert_eq!(both.number(Track::Computer), Some(1));
        assert_eq!(both.channels(), [1, 2]);
        let one = recorded().tracks;
        assert_eq!(one.number(Track::Voice), None);
        assert_eq!(one.number(Track::Computer), Some(0));
        assert_eq!(one.channels(), [2]);
    }

    /// A newer openctrl may record things that have no name here yet. Whoever takes such a file for a damaged one writes over it.
    #[test]
    fn what_only_a_newer_openctrl_understands_is_no_damaged_file() {
        let place = Place::new();
        let recording = Recording::create(&place.0, recorded()).unwrap();
        let file = recording.folder().join(RECORDED);
        fs::write(recording.screen(), "a video").unwrap();
        let newer = "{ \"version\": 2, \"kind\": \"hologram\", \"end\": \"faded\" }";
        fs::write(&file, newer).unwrap();
        assert_eq!(Recording::open(recording.folder()), Err(NotOpened::Newer));
        recording.write().unwrap();
        let changes = "{ \"version\": 2, \"cuts\": \"everywhere\" }";
        fs::write(recording.folder().join(CHANGES), changes).unwrap();
        assert_eq!(recording.changes(), Err(NotOpened::Newer));
    }

    /// Cut off at every single byte, as a computer leaves it that was switched off while it wrote.
    #[test]
    fn whatever_a_crash_leaves_of_the_text_files_is_told_as_what_it_is() {
        let place = Place::new();
        let mut recording = Recording::create(&place.0, recorded()).unwrap();
        recording.recorded.end = Some(End::Stopped);
        recording.recorded.marks = vec![Millis(3)].into();
        recording.write().unwrap();
        let changes = Changes::first(&recording.recorded);
        recording.keep_changes(&changes, &Steps::default()).unwrap();
        let (one, other) = (
            recording.folder().join(RECORDED),
            recording.folder().join(CHANGES),
        );
        let (whole, whole_changes) = (fs::read(&one).unwrap(), fs::read(&other).unwrap());
        for length in 0..whole.len() {
            fs::write(&one, &whole[..length]).unwrap();
            let open = Recording::open(recording.folder());
            assert_eq!(open, Err(NotOpened::NotThere), "no video either, {length}");
        }
        fs::write(recording.screen(), "a video").unwrap();
        for length in 0..whole.len() {
            fs::write(&one, &whole[..length]).unwrap();
            let open = Recording::open(recording.folder()).unwrap();
            assert_eq!(open.recorded, Recorded::default(), "{length}");
            assert!(open.was_cut_short());
        }
        fs::write(&one, &whole).unwrap();
        assert_eq!(Recording::open(recording.folder()).unwrap(), recording);
        assert!(!recording.was_cut_short());
        for length in 0..whole_changes.len() {
            fs::write(&other, &whole_changes[..length]).unwrap();
            let lost = Err(NotOpened::ChangesLost);
            assert_eq!(recording.changes(), lost, "{length}");
        }
        fs::write(&other, &whole_changes).unwrap();
        assert_eq!(recording.changes(), Ok(changes));
    }
}
