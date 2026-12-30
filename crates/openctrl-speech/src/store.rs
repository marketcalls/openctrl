//! The models on this computer: load, check, unpack, delete. What came with the app is only read.

use crate::archive::unpack;
use crate::cancel::Cancel;
use crate::engine_files::{ENGINE_FILES, EngineFiles, is, wrong};
use crate::language::Language;
use crate::model::{Kind, Model, Package, Packed, all, wanted_first};
use crate::part::Part;
use crate::small::{DETECTOR, SMALL, UNPACKED_SHA256};
use crate::{space, web};
use std::path::{Path, PathBuf};
use std::{fs, io};

/// Says which archive the files are from, and how long each of them is. Written last, so with it everything is there.
const RECORD: &str = "openctrl.txt";
/// The folder of what every small model needs besides itself.
const DETECTOR_NAME: &str = "detector";
/// Where the libraries for a build are published.
const ENGINE: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4";
/// So that the rest of the computer still works when the model is there.
const LEFT_OVER: u64 = 150_000_000;

/// Why there is no model now. What was loaded before a break stays, and the next time goes on from there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    Offline,
    /// In bytes.
    NoSpace {
        needed: u64,
        free: u64,
    },
    /// Not the file that was expected. It is deleted.
    Damaged,
    CannotWrite,
    Cancelled,
    /// It is being loaded already.
    Busy,
}

impl From<io::Error> for Trouble {
    fn from(error: io::Error) -> Trouble {
        match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => {
                Trouble::NoSpace { needed: 0, free: 0 }
            }
            _ => Trouble::CannotWrite,
        }
    }
}

/// In bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Loading {
        done: u64,
        of: u64,
    },
    /// Takes some seconds, and needs no connection any more.
    Unpacking {
        done: u64,
        of: u64,
    },
}

/// A model that was checked and is complete. Only the store hands one out.
#[derive(Clone, Debug)]
pub struct Installed {
    model: &'static Model,
    folder: PathBuf,
    /// The folder of the detector, for a small model.
    detector: Option<PathBuf>,
    came_with_the_app: bool,
}

impl Installed {
    pub fn model(&self) -> &'static Model {
        self.model
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// It is part of the app, so it cannot be deleted and does not have to be loaded.
    pub fn came_with_the_app(&self) -> bool {
        self.came_with_the_app
    }

    /// What a small model is loaded from: the recognizer and the detector.
    pub(crate) fn files(&self) -> Option<[PathBuf; 2]> {
        let detector = self.detector.as_ref()?.join(DETECTOR.files[0]);
        Some([self.folder.join(self.model.package.files[0]), detector])
    }
}

pub struct Store {
    folder: PathBuf,
    /// What came with the app, in the same order as in the own folder.
    packed: Option<PathBuf>,
    /// Instead of the addresses of the packages.
    address: Option<String>,
    /// This build has an engine for the large models.
    large: bool,
    free: fn(&Path) -> io::Result<u64>,
}

impl Store {
    /// `folder` belongs to the store alone.
    pub fn new(folder: impl Into<PathBuf>) -> Store {
        Store {
            folder: folder.into(),
            packed: None,
            address: None,
            large: cfg!(feature = "engine"),
            free: space::free,
        }
    }

    /// With what came with the app. This folder is only read, and it may be missing.
    pub fn with_packed(self, folder: impl Into<PathBuf>) -> Store {
        let packed = Some(folder.into());
        Store { packed, ..self }
    }

    /// Loads everything from another place, for tests.
    pub fn with_address(self, address: impl Into<String>) -> Store {
        let address = Some(address.into());
        Store { address, ..self }
    }

    /// The model, if it is here and complete.
    pub fn installed(&self, model: &'static Model) -> Option<Installed> {
        let (folder, came_with_the_app) = self.place(model.id, &model.package)?;
        let detector = match model.kind {
            Kind::Small => Some(self.place(DETECTOR_NAME, &DETECTOR)?.0),
            Kind::Large => None,
        };
        Some(Installed {
            model,
            folder,
            detector,
            came_with_the_app,
        })
    }

    /// What listens in this language. Whoever loaded a large model wants that one.
    pub fn ready_for(&self, language: &Language) -> Option<Installed> {
        let known = wanted_first().filter(|model| self.can_use(model) && model.knows(language));
        known.filter_map(|model| self.installed(model)).next()
    }

    /// This build can use the model, once it is here.
    pub fn can_use(&self, model: &Model) -> bool {
        model.kind == Kind::Small || self.large
    }

    /// The folder of a complete package, and whether it is part of the app.
    fn place(&self, name: &str, package: &Package) -> Option<(PathBuf, bool)> {
        let packed = self.packed.iter().map(|folder| (folder, true));
        let mut folders = packed.chain([(&self.folder, false)]);
        folders.find_map(|(folder, packed)| {
            let place = folder.join(name);
            is_complete(&place, package).then_some((place, packed))
        })
    }

    /// How many bytes a download that ended early has left here.
    pub fn already_loaded(&self, model: &Model) -> u64 {
        self.part_of(model.id)
    }

    /// Loads, checks and unpacks. Blocks for minutes, so it belongs on a thread of its own.
    pub fn load(
        &self,
        model: &'static Model,
        cancel: &Cancel,
        so_far: &mut dyn FnMut(Progress),
    ) -> Result<Installed, Trouble> {
        // Only a build that nobody packed has to load it. It is small, so it is not counted.
        if model.kind == Kind::Small && self.place(DETECTOR_NAME, &DETECTOR).is_none() {
            self.fetch(DETECTOR_NAME, &DETECTOR, cancel, &mut |_| {})?;
        }
        if self.place(model.id, &model.package).is_none() {
            self.fetch(model.id, &model.package, cancel, so_far)?;
        }
        self.installed(model).ok_or(Trouble::CannotWrite)
    }

    /// Everything that was loaded, and what downloads that ended early have left. Not what came with the app.
    pub fn delete(&self) -> Result<(), Trouble> {
        let mut names = all().map(|model| model.id).chain([DETECTOR_NAME]);
        names.try_for_each(|name| self.remove(name))
    }

    fn fetch(
        &self,
        name: &str,
        package: &Package,
        cancel: &Cancel,
        so_far: &mut dyn FnMut(Progress),
    ) -> Result<PathBuf, Trouble> {
        fs::create_dir_all(&self.folder)?;
        let path = self.part(name);
        let mut part = Part::open(&path, package.size)?;
        self.room(package, part.have())?;
        let result = self.put_in(name, package, &mut part, cancel, so_far);
        match result {
            Ok(_) | Err(Trouble::Damaged) => {
                // Gives the room back even if something else still holds the file.
                let _ = part.restart();
                drop(part);
                let _ = fs::remove_file(&path);
            }
            // It fills up by other programs too.
            Err(Trouble::NoSpace { .. }) => return Err(self.no_space(package, part.have())),
            Err(_) => {}
        }
        result
    }

    /// The files get their name only when everything is there and right.
    fn put_in(
        &self,
        name: &str,
        package: &Package,
        part: &mut Part,
        cancel: &Cancel,
        so_far: &mut dyn FnMut(Progress),
    ) -> Result<PathBuf, Trouble> {
        let from = self.address.as_deref().unwrap_or(package.from);
        let address = format!("{from}/{}", package.archive);
        let of = package.size;
        web::load(&address, of, part, cancel, &mut |done| {
            so_far(Progress::Loading { done, of });
        })?;
        if !part.is(package.sha256)? {
            return Err(Trouble::Damaged);
        }
        let (new, place) = (self.new_folder(name), self.folder.join(name));
        remove_folder(&new)?;
        fs::create_dir(&new)?;
        let of = package.unpacked;
        let unpacked = unpack(part.reader(), package, &new, &mut |done| {
            so_far(Progress::Unpacking { done, of });
            match cancel.is_set() {
                true => Err(Trouble::Cancelled),
                false => Ok(()),
            }
        });
        let result = unpacked.and_then(|()| {
            for (name, text) in package.texts {
                fs::write(new.join(name), text)?;
            }
            self.note(&new, package)?;
            remove_folder(&place)?;
            Ok(fs::rename(&new, &place)?)
        });
        if result.is_err() {
            let _ = remove_folder(&new);
        }
        result.map(|()| place)
    }

    fn room(&self, package: &Package, have: u64) -> Result<(), Trouble> {
        // Some disks do not say. Then a full one is noticed while writing.
        match (self.free)(&self.folder) {
            Ok(free) if free < needed(package, have) => Err(self.no_space(package, have)),
            _ => Ok(()),
        }
    }

    fn no_space(&self, package: &Package, have: u64) -> Trouble {
        Trouble::NoSpace {
            needed: needed(package, have),
            free: (self.free)(&self.folder).unwrap_or(0),
        }
    }

    fn note(&self, folder: &Path, package: &Package) -> io::Result<()> {
        let mut record = format!("{}\n", package.sha256);
        for file in package.files {
            let size = fs::metadata(folder.join(file))?.len();
            record += &format!("{size} {file}\n");
        }
        fs::write(folder.join(RECORD), record)
    }

    fn part_of(&self, name: &str) -> u64 {
        fs::metadata(self.part(name)).map_or(0, |part| part.len())
    }

    fn remove(&self, name: &str) -> Result<(), Trouble> {
        let path = self.part(name);
        if path.exists() {
            Part::hold(&path)?;
            fs::remove_file(&path)?;
        }
        remove_folder(&self.new_folder(name))?;
        Ok(remove_folder(&self.folder.join(name))?)
    }

    fn part(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{name}.part"))
    }

    fn new_folder(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{name}.new"))
    }
}

/// Room for the rest of the archive and for what comes out of it. Both are there for a moment.
fn needed(package: &Package, have: u64) -> u64 {
    package.size.saturating_sub(have) + package.unpacked + LEFT_OVER
}

fn is_complete(folder: &Path, package: &Package) -> bool {
    let record = fs::read_to_string(folder.join(RECORD)).unwrap_or_default();
    let mut lines = record.lines();
    if lines.next() != Some(package.sha256) {
        return false;
    }
    let files: Option<Vec<&str>> = lines.map(|line| whole(folder, line)).collect();
    files.is_some_and(|files| files == package.files)
}

/// The file of one line of the record, if it still has its length.
fn whole<'a>(folder: &Path, line: &'a str) -> Option<&'a str> {
    let (size, file) = line.split_once(' ')?;
    let there = fs::metadata(folder.join(file)).ok()?;
    (there.is_file() && size.parse() == Ok(there.len())).then_some(file)
}

fn remove_folder(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Loads and checks the libraries that a build with the feature "engine" needs, and says where they are. The target is what
/// Cargo calls the system and the processor.
pub fn load_engine_files(folder: &Path, target: (&str, &str)) -> Result<PathBuf, Trouble> {
    let mut known = ENGINE_FILES.iter().filter(|files| files.target == target);
    let files: &EngineFiles = known.next().ok_or(Trouble::Offline)?;
    let names: Vec<&'static str> = files.files.iter().map(|(name, _)| *name).collect();
    let package = Package {
        from: ENGINE,
        archive: files.archive,
        size: files.size,
        sha256: files.sha256,
        packed: Packed::Folder(files.inside),
        files: names.leak(),
        unpacked: files.unpacked,
        texts: &[],
    };
    let name = format!("{}-{}", files.target.0, files.target.1);
    let store = Store::new(folder);
    let place = match is_complete(&folder.join(&name), &package) {
        true => folder.join(name),
        false => store.fetch(&name, &package, &Cancel::default(), &mut |_| {})?,
    };
    match wrong(files, &place) {
        Some(_) => Err(Trouble::Damaged),
        None => Ok(place),
    }
}

/// Loads and checks what the app brings along, for whoever packs it. The folder is for [`Store::with_packed`] then.
pub fn load_packed_files(folder: &Path) -> Result<(), Trouble> {
    let store = Store::new(folder);
    let files = [(&SMALL[0].package, SMALL[0].id), (&DETECTOR, DETECTOR_NAME)];
    // The hash of the archive was right when it was loaded. That may be long ago, and on another computer.
    let right = |(package, name): (&Package, &str), sha256| {
        is(&folder.join(name).join(package.files[0]), sha256).unwrap_or(false)
    };
    for _ in 0..2 {
        store.load(&SMALL[0], &Cancel::default(), &mut |_| {})?;
        let mut wrong = files.into_iter().zip(UNPACKED_SHA256);
        match wrong.find(|(file, sha256)| !right(*file, sha256)) {
            Some(((_, name), _)) => store.remove(name)?,
            None => return Ok(()),
        }
    }
    Err(Trouble::Damaged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::tests::{PACKAGE, pack, zip};
    use crate::engine_files::hex;
    use crate::web::tests::{Reply, Service};
    use sha2::{Digest, Sha256};
    use std::cell::RefCell;
    use tar::EntryType;

    const NAME: &str = "test-1";

    fn archive() -> Vec<u8> {
        // Numbers that cannot be packed well, so the archive is long enough to be cut.
        let mut number = 1_u32;
        let numbers = std::iter::repeat_with(|| {
            number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (number >> 24) as u8
        });
        let words: Vec<u8> = numbers.take(150_000).collect();
        pack(&[
            ("model/", EntryType::Directory, b""),
            ("model/words.onnx", EntryType::Regular, &words),
            ("model/start.sh", EntryType::Regular, b"a program"),
            ("model/tokens.txt", EntryType::Regular, b"a b"),
        ])
    }

    fn package(archive: &[u8]) -> Package {
        Package {
            size: archive.len() as u64,
            sha256: hex(&Sha256::digest(archive)).leak(),
            ..PACKAGE
        }
    }

    struct Try {
        /// With a name that is no English word, like the folder of many people.
        folder: tempfile::TempDir,
        store: Store,
        package: Package,
        service: Service,
    }

    impl Try {
        fn new(expected: &[u8], sent: &[u8], replies: &[Reply]) -> Try {
            let folder = tempfile::Builder::new();
            let folder = { folder }.prefix("Größe हिंदी ").tempdir().unwrap();
            let service = Service::new(sent, replies);
            Try {
                store: Store::new(folder.path().join("speech")).with_address(&service.address),
                folder,
                package: package(expected),
                service,
            }
        }

        fn load(&self) -> Result<PathBuf, Trouble> {
            self.load_with(&Cancel::default(), &mut |_| {})
        }

        fn load_with(
            &self,
            cancel: &Cancel,
            so_far: &mut dyn FnMut(Progress),
        ) -> Result<PathBuf, Trouble> {
            self.store.fetch(NAME, &self.package, cancel, so_far)
        }

        fn is_complete(&self) -> bool {
            is_complete(&self.store.folder.join(NAME), &self.package)
        }

        /// Everything that is on the disk now.
        fn names(&self) -> Vec<String> {
            fn collect(folder: &Path, before: &str, names: &mut Vec<String>) {
                for entry in fs::read_dir(folder).unwrap().map(Result::unwrap) {
                    let name = format!("{before}{}", entry.file_name().to_str().unwrap());
                    match entry.file_type().unwrap().is_dir() {
                        true => collect(&entry.path(), &format!("{name}/"), names),
                        false => names.push(name),
                    }
                }
            }
            let mut names = Vec::new();
            collect(&self.folder.path().join("speech"), "", &mut names);
            names.sort();
            names
        }
    }

    const COMPLETE: [&str; 4] = [
        "test-1/LICENSE",
        "test-1/openctrl.txt",
        "test-1/tokens.txt",
        "test-1/words.onnx",
    ];

    #[test]
    fn loads_checks_and_unpacks_only_what_is_expected() {
        let archive = archive();
        let test = Try::new(&archive, &archive, &[Reply::Good]);
        let seen = RefCell::new(Vec::new());
        let folder = test
            .load_with(&Cancel::default(), &mut |progress| {
                seen.borrow_mut().push(progress)
            })
            .unwrap();
        assert_eq!(test.names(), COMPLETE);
        assert_eq!(fs::read(folder.join("tokens.txt")).unwrap(), b"a b");
        let license = fs::read_to_string(folder.join("LICENSE")).unwrap();
        assert_eq!(license, "the license");
        assert!(test.is_complete());
        let size = archive.len() as u64;
        let loaded = Progress::Loading {
            done: size,
            of: size,
        };
        let seen = seen.into_inner();
        assert!(seen.contains(&loaded), "{seen:?}");
        assert!(matches!(seen.last(), Some(Progress::Unpacking { .. })));
    }

    /// Like the small models: one file, and the name of the archive is not in it.
    #[test]
    fn a_single_file_is_loaded_checked_and_unpacked_as_well() {
        let words = b"numbers".repeat(20_000);
        let archive = zip(&words);
        let single = |test: &mut Try| {
            test.package.packed = Packed::Alone;
            test.package.files = &["words.tzf"];
        };
        let mut test = Try::new(&archive, &archive, &[Reply::Good]);
        single(&mut test);
        let folder = test.load().unwrap();
        assert!(fs::read(folder.join("words.tzf")).unwrap() == words);
        let complete = ["LICENSE", "openctrl.txt", "words.tzf"].map(|it| format!("test-1/{it}"));
        assert_eq!(test.names(), complete);
        let mut wrong = archive.clone();
        wrong[archive.len() / 2] ^= 1;
        let mut test = Try::new(&archive, &wrong, &[Reply::Good]);
        single(&mut test);
        assert_eq!(test.load(), Err(Trouble::Damaged));
        assert!(test.names().is_empty(), "{:?}", test.names());
    }

    #[test]
    fn one_wrong_byte_is_deleted_and_never_unpacked() {
        let archive = archive();
        let mut wrong = archive.clone();
        wrong[archive.len() / 2] ^= 1;
        let test = Try::new(&archive, &wrong, &[Reply::Good]);
        assert_eq!(test.load(), Err(Trouble::Damaged));
        assert!(test.names().is_empty(), "{:?}", test.names());
        assert!(!test.is_complete());
    }

    #[test]
    fn a_wrong_beginning_from_the_last_time_does_not_stay_forever() {
        let archive = archive();
        let test = Try::new(&archive, &archive, &[Reply::Good]);
        let part = test.folder.path().join("speech/test-1.part");
        fs::create_dir_all(part.parent().unwrap()).unwrap();
        fs::write(&part, b"something else").unwrap();
        assert_eq!(test.load(), Err(Trouble::Damaged));
        assert!(test.load().is_ok());
        assert_eq!(test.service.starts(), [Some(14), None]);
    }

    #[test]
    fn a_download_that_was_cut_off_goes_on_the_next_time() {
        let archive = archive();
        let replies = [Reply::CutAfter(60_000), Reply::CutAfter(0), Reply::Good];
        let test = Try::new(&archive, &archive, &replies);
        assert_eq!(test.load(), Err(Trouble::Offline));
        assert_eq!(test.names(), ["test-1.part"]);
        assert_eq!(test.store.part_of(NAME), 60_000);
        assert!(!test.is_complete());
        assert!(test.load().is_ok());
        assert_eq!(
            test.service.starts(),
            [None, Some(60_000), Some(60_000)],
            "the first part was loaded again"
        );
        assert_eq!(test.names(), COMPLETE);
    }

    #[test]
    fn a_cancelled_download_goes_on_the_next_time() {
        let archive = archive();
        let replies = [Reply::StallAfter(60_000), Reply::Good];
        let test = Try::new(&archive, &archive, &replies);
        let cancel = Cancel::default();
        let result = test.load_with(&cancel, &mut |progress| {
            if matches!(progress, Progress::Loading { done: 60_000, .. }) {
                cancel.now();
            }
        });
        assert_eq!(result, Err(Trouble::Cancelled));
        assert_eq!(test.names(), ["test-1.part"]);
        assert!(test.load().is_ok());
        assert_eq!(test.service.starts(), [None, Some(60_000)]);
    }

    #[test]
    fn cancelling_while_it_unpacks_leaves_nothing_half_done() {
        let archive = archive();
        let test = Try::new(&archive, &archive, &[Reply::Good]);
        let cancel = Cancel::default();
        let result = test.load_with(&cancel, &mut |progress| {
            if matches!(progress, Progress::Unpacking { .. }) {
                cancel.now();
            }
        });
        assert_eq!(result, Err(Trouble::Cancelled));
        assert_eq!(test.names(), ["test-1.part"]);
        assert!(test.load().is_ok());
        assert_eq!(test.service.asked().len(), 1, "it was loaded twice");
    }

    #[test]
    fn a_disk_that_is_too_full_is_noticed_before_anything_is_loaded() {
        let archive = archive();
        let mut test = Try::new(&archive, &archive, &[Reply::Good]);
        test.store.free = |_| Ok(150_100_000);
        let needed = archive.len() as u64 + 200_000 + LEFT_OVER;
        let free = 150_100_000;
        assert_eq!(test.load(), Err(Trouble::NoSpace { needed, free }));
        assert!(test.service.asked().is_empty());
    }

    #[test]
    fn what_is_already_here_does_not_need_room_again() {
        let package = package(&archive());
        assert_eq!(needed(&package, 0) - needed(&package, 60_000), 60_000);
    }

    #[test]
    fn a_model_that_lost_a_file_or_a_part_of_it_is_not_complete() {
        let archive = archive();
        let test = Try::new(&archive, &archive, &[Reply::Good]);
        let folder = test.load().unwrap();
        let complete = || test.is_complete();
        fs::write(folder.join("words.onnx"), b"short").unwrap();
        assert!(!complete());
        test.load().unwrap();
        assert!(complete());
        fs::remove_file(folder.join("tokens.txt")).unwrap();
        assert!(!complete());
        test.load().unwrap();
        fs::remove_file(folder.join(RECORD)).unwrap();
        assert!(!complete());
    }

    #[test]
    fn a_model_from_another_archive_is_loaded_again() {
        let archive = archive();
        let test = Try::new(&archive, &archive, &[Reply::Good]);
        test.load().unwrap();
        let newer = Package {
            sha256: "0123",
            ..package(&archive)
        };
        assert!(!is_complete(&test.store.folder.join(NAME), &newer));
    }

    #[test]
    fn deleting_leaves_nothing_behind() {
        let archive = archive();
        let test = Try::new(&archive, &archive, &[Reply::Good]);
        let folder = test.load().unwrap();
        fs::write(folder.with_extension("part"), b"left over").unwrap();
        test.store.remove(NAME).unwrap();
        assert!(test.names().is_empty(), "{:?}", test.names());
        assert_eq!(test.store.remove(NAME), Ok(()));
    }

    #[test]
    fn a_model_is_not_loaded_twice_at_once_and_not_deleted_meanwhile() {
        let archive = archive();
        let test = Try::new(&archive, &archive, &[Reply::Good]);
        let mut second = None;
        let result = test.load_with(&Cancel::default(), &mut |progress| {
            if second.is_none() && matches!(progress, Progress::Loading { .. }) {
                second = Some((test.load(), test.store.remove(NAME)));
            }
        });
        assert!(result.is_ok());
        assert_eq!(second, Some((Err(Trouble::Busy), Err(Trouble::Busy))));
    }

    /// Files that look like something that was loaded.
    fn put(store: &Store, folder: &Path, name: &str, package: &Package) {
        let place = folder.join(name);
        fs::create_dir_all(&place).unwrap();
        for file in package.files {
            fs::write(place.join(file), b"12345").unwrap();
        }
        store.note(&place, package).unwrap();
    }

    /// The app brought along `packed`, and `own` was loaded.
    struct Shelf {
        folder: tempfile::TempDir,
        store: Store,
    }

    impl Shelf {
        fn new(packed: &[&str], own: &[&str]) -> Shelf {
            let folder = tempfile::tempdir().unwrap();
            let place = |name| folder.path().join(name);
            let mut store = Store::new(place("own")).with_packed(place("packed"));
            store.large = true;
            for (names, place) in [(packed, place("packed")), (own, place("own"))] {
                for name in names {
                    let package = match *name {
                        DETECTOR_NAME => &DETECTOR,
                        id => &Model::from_id(id).unwrap().package,
                    };
                    put(&store, &place, name, package);
                }
            }
            Shelf { folder, store }
        }

        fn ready(&self, code: &str) -> Option<(&'static str, bool)> {
            let ready = self.store.ready_for(Language::read(code).unwrap())?;
            Some((ready.model().id, ready.came_with_the_app()))
        }
    }

    const ENGLISH: &str = "small-en-es-it-pt";
    const PACKED: &[&str] = &[ENGLISH, DETECTOR_NAME];

    #[test]
    fn a_fresh_install_understands_english_at_once() {
        let shelf = Shelf::new(PACKED, &[]);
        for code in ["en-US", "en-IN", "en-GB", "es-ES"] {
            assert_eq!(shelf.ready(code), Some((ENGLISH, true)), "{code}");
        }
        assert_eq!(shelf.ready("hi-IN"), None);
        let ready = shelf.store.ready_for(Language::read("en-IN").unwrap());
        let packed = shelf.folder.path().join("packed");
        let recognizer = packed.join(ENGLISH).join("en-es-it-pt.tzf");
        let detector = packed.join("detector").join("silero_vad.onnx");
        assert_eq!(ready.unwrap().files(), Some([recognizer, detector]));
    }

    #[test]
    fn whoever_loaded_a_large_model_keeps_it() {
        let shelf = Shelf::new(PACKED, &["english-1"]);
        assert_eq!(shelf.ready("en-IN"), Some(("english-1", false)));
        assert_eq!(shelf.ready("es-ES"), Some((ENGLISH, true)));
        let shelf = Shelf::new(PACKED, &["languages-1", "small-hi-mr-ur"]);
        assert_eq!(shelf.ready("en-US"), Some(("languages-1", false)));
        assert_eq!(shelf.ready("hi-IN"), Some(("languages-1", false)));
        assert_eq!(shelf.ready("mr-IN"), Some(("small-hi-mr-ur", false)));
        let both = Shelf::new(PACKED, &["languages-1", "english-1"]);
        assert_eq!(both.ready("en-US"), Some(("english-1", false)));
    }

    /// Otherwise it would answer that it cannot load, although a small model is there.
    #[test]
    fn a_build_without_the_large_engine_does_not_choose_a_large_model() {
        let mut shelf = Shelf::new(PACKED, &["english-1", "languages-1"]);
        shelf.store.large = false;
        assert_eq!(shelf.ready("en-US"), Some((ENGLISH, true)));
        assert_eq!(shelf.ready("pl-PL"), None);
    }

    #[test]
    fn a_small_model_is_ready_only_with_the_detector() {
        let shelf = Shelf::new(&[], &["small-hi-mr-ur"]);
        assert_eq!(shelf.ready("hi-IN"), None);
        let shelf = Shelf::new(&[], &["small-hi-mr-ur", DETECTOR_NAME]);
        assert_eq!(shelf.ready("ur-IN"), Some(("small-hi-mr-ur", false)));
        let shelf = Shelf::new(&[DETECTOR_NAME], &["small-hi-mr-ur"]);
        assert_eq!(shelf.ready("ur-IN"), Some(("small-hi-mr-ur", false)));
    }

    /// Only in a build that nobody packed. Without it, the model would be there and never ready.
    #[test]
    fn a_missing_detector_is_loaded_along_with_a_model() {
        let load = |packed: &[&str]| {
            let Shelf { folder, store } = Shelf::new(packed, &["small-hi-mr-ur"]);
            let service = Service::new(b"not the detector", &[Reply::Good]);
            let store = store.with_address(&service.address);
            let hindi = Model::from_id("small-hi-mr-ur").unwrap();
            let result = store.load(hindi, &Cancel::default(), &mut |_| {});
            drop(folder);
            (result.map(|_| ()), service.starts().len())
        };
        // Not the file that was expected, so it is asked for and not taken.
        assert_eq!(load(&[]), (Err(Trouble::Offline), 1));
        assert_eq!(load(&[DETECTOR_NAME]), (Ok(()), 0));
    }

    #[test]
    fn a_damaged_file_of_the_app_is_not_used() {
        let shelf = Shelf::new(PACKED, &[]);
        let place = shelf.folder.path().join("packed").join(ENGLISH);
        fs::write(place.join("en-es-it-pt.tzf"), b"cut").unwrap();
        assert_eq!(shelf.ready("en-US"), None);
    }

    #[test]
    fn what_came_with_the_app_is_never_deleted() {
        let shelf = Shelf::new(PACKED, &["small-hi-mr-ur"]);
        shelf.store.delete().unwrap();
        assert_eq!(shelf.ready("en-US"), Some((ENGLISH, true)));
        assert_eq!(shelf.ready("hi-IN"), None);
    }

    /// The detector as well, or two megabytes would stay that nobody can get rid of.
    #[test]
    fn deleting_takes_everything_that_was_loaded() {
        let shelf = Shelf::new(&[], &["small-hi-mr-ur", "english-1", DETECTOR_NAME]);
        let own = shelf.folder.path().join("own");
        fs::write(own.join("languages-1.part"), b"left over").unwrap();
        shelf.store.delete().unwrap();
        assert_eq!(fs::read_dir(&own).unwrap().count(), 0);
    }

    #[test]
    fn a_full_disk_is_not_taken_for_a_broken_one() {
        let full = io::Error::from(io::ErrorKind::StorageFull);
        assert!(matches!(Trouble::from(full), Trouble::NoSpace { .. }));
        let locked = io::Error::from(io::ErrorKind::PermissionDenied);
        assert_eq!(Trouble::from(locked), Trouble::CannotWrite);
    }
}
