//! The folder with the test files. The runner makes it itself, and deletes nothing that it did not make.

use crate::task::{Holds, Item};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Error, ErrorKind, Read, Result};
use std::path::{Path, PathBuf};

/// Shows that a folder came from the runner. Only with this file in it, it may be emptied.
const MARK: &str = ".openctrl-bench";
/// No test file comes near it. Something larger is wrong anyway, and would only slow down the looking.
const LARGEST: u64 = 4 << 20;

/// What is in the folder: names with `/`, and nothing instead of the content for a folder.
pub type Tree = BTreeMap<String, Option<Vec<u8>>>;

pub struct Folder {
    base: PathBuf,
    /// Each task has a folder with its own name, so that no window of the task before shows it.
    task: PathBuf,
}

impl Folder {
    /// Makes the folder. If it is there already, it must be one that the runner left behind.
    pub fn make(base: &Path) -> Result<Folder> {
        match fs::create_dir(base) {
            Ok(()) => fs::write(base.join(MARK), "")?,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                if !base.join(MARK).is_file() {
                    return Err(Error::other(
                        "the folder for the test files exists already, and the benchmark did not make it",
                    ));
                }
            }
            Err(error) => return Err(error),
        }
        // Without links in it, because the browser and the text editor show the real place.
        let base = base.canonicalize()?;
        let folder = Folder {
            task: base.join("none"),
            base,
        };
        folder.clear()?;
        Ok(folder)
    }

    /// Throws away what the last task left and lays out these files.
    pub fn fill(&mut self, task: &str, items: &[Item]) -> Result<()> {
        self.clear()?;
        self.task = self.base.join(task);
        fs::create_dir(&self.task)?;
        for item in items {
            write(&self.task, item.name, item.holds)?;
        }
        Ok(())
    }

    pub fn clear(&self) -> Result<()> {
        for entry in fs::read_dir(&self.base)? {
            let entry = entry?;
            if entry.file_name() == MARK {
                continue;
            }
            if entry.file_type()?.is_dir() {
                fs::remove_dir_all(entry.path())?;
            } else {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }

    /// Of the task that is laid out now.
    pub fn path(&self) -> &Path {
        &self.task
    }

    pub fn tree(&self) -> Tree {
        let mut tree = Tree::new();
        read(&self.task, "", &mut tree);
        tree
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // What cannot be deleted stays, with its mark, for the next time.
        if self.clear().is_ok() {
            let _ = fs::remove_file(self.base.join(MARK));
            let _ = fs::remove_dir(&self.base);
        }
    }
}

pub fn write(folder: &Path, name: &str, holds: Holds) -> Result<()> {
    let path = folder.join(name);
    match holds {
        Holds::Folder => fs::create_dir(path),
        Holds::Text(text) => fs::write(path, text),
        Holds::Picture => fs::write(path, PICTURE),
        Holds::Pdf => fs::write(path, PDF),
    }
}

impl Holds {
    pub fn matches(self, found: Option<&[u8]>) -> bool {
        let Some(found) = found else {
            return self == Holds::Folder;
        };
        match self {
            Holds::Folder => false,
            Holds::Text(text) => {
                let plain = |bytes: &'_ [u8]| bytes.strip_suffix(b"\n").unwrap_or(bytes).to_vec();
                plain(found) == plain(text.as_bytes())
            }
            Holds::Picture => found == PICTURE,
            Holds::Pdf => {
                let end = &found[found.len().saturating_sub(1024)..];
                found.starts_with(b"%PDF-") && end.windows(5).any(|part| part == b"%%EOF")
            }
        }
    }
}

/// Whatever cannot be read at this moment, for example because it is just being replaced, is left out.
fn read(folder: &Path, above: &str, tree: &mut Tree) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // The file manager keeps its own notes in there.
        if name == ".DS_Store" {
            continue;
        }
        let name = format!("{above}{name}");
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            read(&entry.path(), &format!("{name}/"), tree);
            tree.insert(name, None);
        } else if kind.is_symlink() {
            tree.insert(name, Some(b"a link".to_vec()));
        } else {
            let mut content = Vec::new();
            let file = fs::File::open(entry.path());
            if file.is_ok_and(|file| file.take(LARGEST).read_to_end(&mut content).is_ok()) {
                tree.insert(name, Some(content));
            }
        }
    }
}

/// A small picture, 48 by 32 points: sky above water.
const PICTURE: &[u8] = include_bytes!("harbour.png");

/// The smallest PDF with one empty page.
const PDF: &[u8] = b"%PDF-1.3
1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj
2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj
3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 48 32]>>endobj
trailer<</Root 1 0 R>>
%%EOF
";

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A place for a folder that no other test uses.
    pub fn somewhere() -> PathBuf {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("openctrl-bench-test-{}-{number}", std::process::id());
        std::env::temp_dir().join(name)
    }

    #[test]
    fn a_folder_that_someone_else_made_is_never_touched() {
        let place = somewhere();
        fs::create_dir(&place).unwrap();
        fs::write(place.join("diary.txt"), "mine").unwrap();
        assert!(Folder::make(&place).is_err());
        assert_eq!(fs::read(place.join("diary.txt")).unwrap(), b"mine");
        fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn what_an_earlier_run_left_is_thrown_away() {
        let place = somewhere();
        let mut first = Folder::make(&place).unwrap();
        first
            .fill(
                "one",
                &[Item {
                    name: "a.txt",
                    holds: Holds::Text("a"),
                }],
            )
            .unwrap();
        std::mem::forget(first); // as after a crash
        let second = Folder::make(&place).unwrap();
        assert!(!place.join("one").exists());
        drop(second);
        assert!(!place.exists(), "nothing stays at the end");
    }

    #[test]
    fn a_link_out_of_the_folder_is_not_followed() {
        let outside = somewhere();
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("diary.txt"), "mine").unwrap();
        let place = somewhere();
        let mut folder = Folder::make(&place).unwrap();
        folder.fill("one", &[]).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, folder.path().join("link")).unwrap();
        #[cfg(unix)]
        assert_eq!(folder.tree().keys().collect::<Vec<_>>(), ["link"]);
        drop(folder);
        assert!(outside.join("diary.txt").exists());
        fs::remove_dir_all(outside).unwrap();
    }

    #[test]
    fn the_tree_shows_everything_but_the_notes_of_the_file_manager() {
        let mut folder = Folder::make(&somewhere()).unwrap();
        let items = [
            Item {
                name: "Box",
                holds: Holds::Folder,
            },
            Item {
                name: "Box/a.txt",
                holds: Holds::Text("a"),
            },
        ];
        folder.fill("one", &items).unwrap();
        fs::write(folder.path().join(".DS_Store"), "x").unwrap();
        fs::write(folder.path().join(".hidden"), "x").unwrap();
        let names: Vec<_> = folder.tree().into_keys().collect();
        assert_eq!(names, [".hidden", "Box", "Box/a.txt"]);
    }

    #[test]
    fn content_counts_exactly_but_for_a_last_line_break() {
        let text = Holds::Text("one\ntwo\n");
        assert!(text.matches(Some(b"one\ntwo\n")) && text.matches(Some(b"one\ntwo")));
        for wrong in ["one\ntwo\n\n", "one two", "One\ntwo", "", "one\ntwo "] {
            assert!(!text.matches(Some(wrong.as_bytes())), "{wrong:?}");
        }
        assert!(!text.matches(None), "a folder with that name");
        assert!(!Holds::Folder.matches(Some(b"")), "a file with that name");
    }

    #[test]
    fn a_pdf_counts_only_when_it_is_complete() {
        assert!(Holds::Pdf.matches(Some(PDF)));
        assert!(!Holds::Pdf.matches(Some(&PDF[..PDF.len() / 2])));
        assert!(!Holds::Pdf.matches(Some(PICTURE)));
        assert!(!Holds::Pdf.matches(Some(b"")));
    }
}
