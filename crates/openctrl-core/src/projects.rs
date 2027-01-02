//! The folder in which openctrl writes software for the person, with one folder for each project. Only names inside it are
//! possible, nothing in it can start by itself, and openctrl never runs any of it.

mod kinds;
mod shown;
#[cfg(test)]
mod tests;

use crate::private_file;
use crate::screen::{Running, Signal, Trouble, visible};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::SystemTime;

pub use kinds::check_file;
pub(crate) use shown::{changed, leads_to, piece};

/// The folder for all of them, in the home folder of the person.
pub const FOLDER: &str = "openctrl-projects";
/// Of one file. A person writes far less.
const MOST_BYTES: usize = 1_000_000;
/// In one project.
const MOST_FILES: usize = 500;
/// Folders inside each other.
const MOST_FOLDERS: usize = 6;
/// Letters of one name.
const LONGEST: usize = 100;
/// Letters that the AI gets of a file in one piece.
const MOST_AT_ONCE: usize = 20_000;

/// Editors that show a whole folder, by the id that the system knows them by. An earlier one is taken first. The safety rules know
/// all of them as editors.
pub const EDITORS_ON_A_MAC: [&str; 24] = [
    "com.microsoft.vscode",
    "com.todesktop.230313mzl4w4u92",
    "com.exafunction.windsurf",
    "dev.zed.zed",
    "com.vscodium",
    "com.google.antigravity",
    "dev.kiro.desktop",
    "com.microsoft.vscodeinsiders",
    "com.visualstudio.code.oss",
    "com.sublimetext.4",
    "com.jetbrains.webstorm",
    "com.jetbrains.intellij",
    "com.jetbrains.intellij.ce",
    "com.jetbrains.pycharm",
    "com.jetbrains.pycharm.ce",
    "com.jetbrains.phpstorm",
    "com.jetbrains.rubymine",
    "com.jetbrains.goland",
    "com.jetbrains.clion",
    "com.jetbrains.rider",
    "com.jetbrains.rustrover",
    "com.panic.nova",
    "co.posit.positron",
    "com.barebones.bbedit",
];
pub const EDITORS_ON_WINDOWS: [&str; 20] = [
    "code.exe",
    "cursor.exe",
    "windsurf.exe",
    "zed.exe",
    "vscodium.exe",
    "antigravity ide.exe",
    "kiro.exe",
    "trae.exe",
    "code - insiders.exe",
    "sublime_text.exe",
    "webstorm64.exe",
    "idea64.exe",
    "pycharm64.exe",
    "phpstorm64.exe",
    "rubymine64.exe",
    "goland64.exe",
    "clion64.exe",
    "rider64.exe",
    "rustrover64.exe",
    "positron.exe",
];

/// A file, as the AI names it. The parts of its path stand between slashes on every system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct At {
    pub project: String,
    pub file: String,
}

/// What the AI can do with a project.
#[derive(Clone, PartialEq)]
pub enum Work {
    Write(At, String),
    /// One passage takes the place of another.
    Change {
        at: At,
        old: String,
        new: String,
    },
    /// From this line on. The first one is 1.
    Read(At, usize),
    /// The files of this project, or all projects.
    List(Option<String>),
    /// The folder in an editor, or this page of it in the browser.
    Open(String, Option<String>),
    /// A part of the picture that the AI sees, from one corner to the other.
    Picture {
        at: At,
        from: (f32, f32),
        to: (f32, f32),
    },
}

/// Without what is in the file.
impl std::fmt::Debug for Work {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Work::Write(..) => "Write",
            Work::Change { .. } => "Change",
            Work::Read(..) => "Read",
            Work::List(_) => "List",
            Work::Open(..) => "Open",
            Work::Picture { .. } => "Picture",
        })
    }
}

/// What the person sees a project in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// In a code editor, or in the file manager if there is none.
    Folder,
    /// In the browser.
    Page,
}

/// The computer on which the projects are.
pub trait Workshop {
    fn projects(&self) -> Projects;

    /// The app that would show it. Nothing if there is none.
    fn app_for(&self, what: Shown) -> Option<Running>;

    /// Opens a folder or a page of a project in this app, and starts nothing else. Blocks until the system has done it.
    fn open(&self, what: &Path, app: &Running, signal: &Signal) -> Result<(), Trouble>;
}

/// Why something cannot be done, for the AI.
type Done<T> = Result<T, String>;

pub struct Projects {
    root: PathBuf,
}

impl Projects {
    pub fn new(root: PathBuf) -> Projects {
        Projects { root }
    }

    /// The names of all projects, with the one that was worked on last at the beginning.
    pub(crate) fn all(&self) -> Vec<String> {
        let folders = entries(&self.root).filter(|it| it.file_type().is_ok_and(|it| it.is_dir()));
        let mut all: Vec<_> = folders
            .filter_map(|it| {
                let name = it.file_name().into_string().ok()?;
                let changed = it.metadata().and_then(|it| it.modified());
                kinds::check_name(&name).ok()?;
                Some((changed.unwrap_or(SystemTime::UNIX_EPOCH), name))
            })
            .collect();
        all.sort_by(|one, other| other.cmp(one));
        all.into_iter().map(|(_, name)| name).collect()
    }

    /// The path of every file in it, and how many bytes it has. What is hidden or a link is left out.
    pub(crate) fn files(&self, project: &str) -> Done<Vec<(String, u64)>> {
        let mut files = Vec::new();
        let mut folders = vec![(self.folder(project)?, String::new())];
        while let Some((folder, before)) = folders.pop() {
            for entry in entries(&folder) {
                let (Ok(name), Ok(about)) = (entry.file_name().into_string(), entry.metadata())
                else {
                    continue;
                };
                let path = format!("{before}{name}");
                if name.starts_with('.') && name != kinds::LEFT_OUT {
                    continue;
                }
                let is_deep = path.matches('/').count() >= MOST_FOLDERS;
                if about.is_dir() && !is_deep {
                    folders.push((entry.path(), path + "/"));
                } else if about.is_file() {
                    files.push((path, about.len()));
                }
                if files.len() >= MOST_FILES {
                    folders.clear();
                    break;
                }
            }
        }
        files.sort();
        Ok(files)
    }

    pub(crate) fn is_there(&self, project: &str) -> bool {
        fs::symlink_metadata(self.root.join(project)).is_ok()
    }

    /// Where the project is.
    pub(crate) fn folder(&self, project: &str) -> Done<PathBuf> {
        kinds::check_name(project)?;
        let folder = self.inside(&[project])?;
        match folder.is_dir() {
            true => Ok(folder),
            false => Err("There is no project with this name.".into()),
        }
    }

    /// Where this page is, if a browser can show it.
    pub(crate) fn page(&self, project: &str, file: &str) -> Done<PathBuf> {
        if !kinds::is_page(file) {
            return Err("Only a page can be opened, such as index.html.".into());
        }
        let path = self.path(project, file)?;
        match fs::symlink_metadata(&path) {
            Ok(about) if about.is_file() => Ok(path),
            _ => Err(NOT_THERE.into()),
        }
    }

    /// Nothing if there is no such file yet.
    pub(crate) fn bytes(&self, at: &At) -> Done<Option<Vec<u8>>> {
        let path = self.path(&at.project, &at.file)?;
        let about = match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(reason(&error)),
            Ok(about) => about,
        };
        // Whoever opens a pipe waits for ever.
        if !about.is_file() {
            return Err("Something else than a file has this name.".into());
        }
        if about.len() > MOST_BYTES as u64 {
            return Err("There is such a file, and it is too large to be read.".into());
        }
        let mut bytes = Vec::new();
        let read = File::open(&path).and_then(|file| {
            // It can have grown since.
            file.take(MOST_BYTES as u64 + 1).read_to_end(&mut bytes)
        });
        read.map_err(|error| reason(&error))?;
        Ok(Some(bytes))
    }

    pub(crate) fn read(&self, at: &At) -> Done<String> {
        let bytes = self.bytes(at)?.ok_or(NOT_THERE)?;
        String::from_utf8(bytes).map_err(|_| "This file holds no text.".into())
    }

    /// All of it or nothing: whoever reads the file meanwhile finds the old text or the new one.
    pub(crate) fn write(&self, at: &At, bytes: &[u8]) -> Done<()> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        if bytes.len() > MOST_BYTES {
            return Err(
                "This is too much for one file. At most 1 MB fits, so divide it into several."
                    .into(),
            );
        }
        kinds::check_is_text(&at.file)?;
        let path = self.path(&at.project, &at.file)?;
        match fs::symlink_metadata(&path) {
            Ok(about) if !about.is_file() => return Err("There is a folder with this name.".into()),
            Err(_)
                if self.is_there(&at.project) && self.files(&at.project)?.len() >= MOST_FILES =>
            {
                return Err("The project has too many files already.".into());
            }
            _ => {}
        }
        let folder = path.parent().ok_or(NOT_THERE)?;
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let beside = folder.join(format!(".openctrl-{}-{number}", std::process::id()));
        let put = || {
            fs::create_dir_all(folder)?;
            // A new file, so nobody may run it, whatever was allowed for the one before.
            let mut file = File::options().write(true).create_new(true).open(&beside)?;
            file.write_all(bytes)?;
            private_file::to_disk(&file)?;
            drop(file);
            fs::rename(&beside, &path)
        };
        put().map_err(|error| {
            let _ = fs::remove_file(&beside);
            reason(&error)
        })
    }

    fn path(&self, project: &str, file: &str) -> Done<PathBuf> {
        kinds::check_name(project)?;
        check_file(file)?;
        let parts: Vec<_> = [project].into_iter().chain(file.split('/')).collect();
        self.inside(&parts)
    }

    /// No part of the way may be a link, because it could lead anywhere. The folder for all projects may be one: the person made it.
    fn inside(&self, parts: &[&str]) -> Done<PathBuf> {
        let mut path = self.root.clone();
        for part in parts {
            path.push(part);
            match fs::symlink_metadata(&path) {
                Ok(about) if about.file_type().is_symlink() => {
                    return Err(
                        "This leads out of the project, so openctrl leaves it alone.".into(),
                    );
                }
                _ => {}
            }
        }
        Ok(path)
    }
}

const NOT_THERE: &str = "There is no such file. List the files of the project to see their names.";

fn entries(folder: &Path) -> impl Iterator<Item = fs::DirEntry> {
    fs::read_dir(folder).into_iter().flatten().flatten()
}

/// Without the path that some systems put into it, because it has the name of the person in it.
fn reason(error: &io::Error) -> String {
    let why = match error.kind() {
        io::ErrorKind::PermissionDenied => "the system does not allow it",
        io::ErrorKind::StorageFull => "there is no room left on the disk",
        io::ErrorKind::NotFound => "it is not there",
        io::ErrorKind::NotADirectory | io::ErrorKind::AlreadyExists => {
            "there is a file where a folder has to be"
        }
        _ => "the system gave no reason that helps",
    };
    format!("The file could not be read or written: {why}.")
}

/// Whether a person sees all of this name, and nothing in it turns the letters around.
fn is_plain(name: &str) -> bool {
    visible(name) == name
}
