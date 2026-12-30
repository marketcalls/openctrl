//! Takes the expected files out of a loaded archive.

use crate::model::{Package, Packed};
use crate::store::Trouble;
use bzip2::read::MultiBzDecoder;
use flate2::read::MultiGzDecoder;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use tar::{Archive, EntryType};

/// Everything that is not in the list of the package stays in the archive. Asks after every part whether to go on. After an
/// error, what is in the folder is worth nothing.
pub fn unpack(
    packed: impl Read,
    package: &Package,
    folder: &Path,
    go_on: &mut dyn FnMut(u64) -> Result<(), Trouble>,
) -> Result<(), Trouble> {
    match package.packed {
        Packed::Folder(inside) => from_folder(packed, inside, package, folder, go_on),
        Packed::Alone => alone(packed, package, folder, go_on),
    }
}

/// The name in the archive does not matter, because there is only one file.
fn alone(
    packed: impl Read,
    package: &Package,
    folder: &Path,
    go_on: &mut dyn FnMut(u64) -> Result<(), Trouble>,
) -> Result<(), Trouble> {
    let &[name] = package.files else {
        return Err(Trouble::Damaged);
    };
    let mut archive = MultiGzDecoder::new(packed);
    let mut file = File::create_new(folder.join(name))?;
    let mut done = 0;
    let mut some = vec![0; 256 * 1024];
    loop {
        let count = archive.read(&mut some).map_err(damaged)?;
        if count == 0 {
            break;
        }
        done += count as u64;
        if done > package.unpacked {
            return Err(Trouble::Damaged);
        }
        file.write_all(&some[..count])?;
        go_on(done)?;
    }
    if done == 0 {
        return Err(Trouble::Damaged);
    }
    Ok(file.sync_all()?)
}

fn from_folder(
    packed: impl Read,
    inside: &str,
    package: &Package,
    folder: &Path,
    go_on: &mut dyn FnMut(u64) -> Result<(), Trouble>,
) -> Result<(), Trouble> {
    let mut archive = Archive::new(MultiBzDecoder::new(packed));
    let mut missing = package.files.to_vec();
    let mut done = 0;
    let mut some = vec![0; 256 * 1024];
    for entry in archive.entries().map_err(damaged)? {
        let mut entry = entry.map_err(damaged)?;
        let Some(place) = place(&entry.path_bytes(), inside, &missing) else {
            continue;
        };
        let name = missing.swap_remove(place);
        if entry.header().entry_type() != EntryType::Regular {
            return Err(Trouble::Damaged);
        }
        let end = done + entry.size();
        if end > package.unpacked {
            return Err(Trouble::Damaged);
        }
        let mut file = File::create_new(folder.join(name))?;
        while done < end {
            let count = entry.read(&mut some).map_err(damaged)?;
            if count == 0 {
                return Err(Trouble::Damaged);
            }
            file.write_all(&some[..count])?;
            done += count as u64;
            go_on(done)?;
        }
        file.sync_all()?;
        if missing.is_empty() {
            return Ok(());
        }
    }
    Err(Trouble::Damaged)
}

/// Compares whole names, so nothing can point to another place.
fn place(path: &[u8], inside: &str, missing: &[&str]) -> Option<usize> {
    let name = path.strip_prefix(inside.as_bytes())?.strip_prefix(b"/")?;
    missing.iter().position(|file| file.as_bytes() == name)
}

fn damaged(_: io::Error) -> Trouble {
    Trouble::Damaged
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use bzip2::Compression;
    use bzip2::write::BzEncoder;
    use flate2::write::GzEncoder;
    use std::fs;
    use tar::{Builder, Header};

    /// Names that the library itself refuses to write have to be put in by hand.
    pub(crate) fn pack(entries: &[(&str, EntryType, &[u8])]) -> Vec<u8> {
        let mut builder = Builder::new(BzEncoder::new(Vec::new(), Compression::fast()));
        for (name, kind, text) in entries {
            let mut header = Header::new_ustar();
            header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
            header.set_entry_type(*kind);
            if matches!(kind, EntryType::Symlink | EntryType::Link) {
                header.set_link_name("/etc/passwd").unwrap();
            }
            header.set_mode(0o644);
            header.set_size(text.len() as u64);
            header.set_cksum();
            builder.append(&header, *text).unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap()
    }

    pub(crate) fn zip(text: &[u8]) -> Vec<u8> {
        let mut file = GzEncoder::new(Vec::new(), flate2::Compression::fast());
        file.write_all(text).unwrap();
        file.finish().unwrap()
    }

    pub(crate) const PACKAGE: Package = Package {
        from: "",
        archive: "model.tar.bz2",
        size: 0,
        sha256: "",
        packed: Packed::Folder("model"),
        files: &["words.onnx", "tokens.txt"],
        unpacked: 200_000,
        texts: &[("LICENSE", "the license")],
    };

    fn unpacked(entries: &[(&str, EntryType, &[u8])]) -> (Result<(), Trouble>, Vec<String>) {
        let outside = tempfile::tempdir().unwrap();
        let folder = outside.path().join("inside");
        fs::create_dir(&folder).unwrap();
        let result = unpack(&pack(entries)[..], &PACKAGE, &folder, &mut |_| Ok(()));
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 1);
        let names = fs::read_dir(&folder).unwrap();
        let names = names.map(|file| file.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<String> = names.collect();
        names.sort();
        (result, names)
    }

    const WORDS: (&str, EntryType, &[u8]) = ("model/words.onnx", EntryType::Regular, b"numbers");
    const TOKENS: (&str, EntryType, &[u8]) = ("model/tokens.txt", EntryType::Regular, b"a b");

    #[test]
    fn only_the_expected_files_come_out() {
        let (result, names) = unpacked(&[
            ("model/", EntryType::Directory, b""),
            ("model/run.sh", EntryType::Regular, b"a program"),
            ("words.onnx", EntryType::Regular, b"in another place"),
            ("model/more/words.onnx", EntryType::Regular, b"too deep"),
            WORDS,
            ("../outside", EntryType::Regular, b"outside"),
            ("model/../../outside", EntryType::Regular, b"outside"),
            TOKENS,
        ]);
        assert_eq!(result, Ok(()));
        assert_eq!(names, ["tokens.txt", "words.onnx"]);
    }

    #[test]
    fn the_files_come_out_as_they_went_in() {
        let folder = tempfile::tempdir().unwrap();
        // The bytes that Windows changes when it takes a file for a text.
        let long: Vec<u8> = b"\r\n\x1a\0"
            .iter()
            .copied()
            .cycle()
            .take(150_000)
            .collect();
        let packed = pack(&[("model/words.onnx", EntryType::Regular, &long), TOKENS]);
        let mut told = Vec::new();
        let result = unpack(&packed[..], &PACKAGE, folder.path(), &mut |bytes| {
            told.push(bytes);
            Ok(())
        });
        assert_eq!(result, Ok(()));
        assert!(fs::read(folder.path().join("words.onnx")).unwrap() == long);
        assert!(told.is_sorted() && told.last() == Some(&150_003));
    }

    #[test]
    fn a_link_in_the_place_of_a_file_is_refused() {
        for kind in [EntryType::Symlink, EntryType::Link, EntryType::Directory] {
            let (result, names) = unpacked(&[("model/words.onnx", kind, b""), TOKENS]);
            assert_eq!(result, Err(Trouble::Damaged));
            assert!(names.is_empty(), "{names:?}");
        }
    }

    #[test]
    fn a_missing_file_or_a_broken_archive_is_an_error() {
        assert_eq!(unpacked(&[WORDS]).0, Err(Trouble::Damaged));
        assert_eq!(unpacked(&[WORDS, WORDS]).0, Err(Trouble::Damaged));
        let folder = tempfile::tempdir().unwrap();
        let packed = pack(&[
            ("model/words.onnx", EntryType::Regular, &[7; 150_000]),
            TOKENS,
        ]);
        for damaged in [&packed[..packed.len() / 2], b"no archive"] {
            let result = unpack(damaged, &PACKAGE, folder.path(), &mut |_| Ok(()));
            assert_eq!(result, Err(Trouble::Damaged));
            let _ = fs::remove_file(folder.path().join("words.onnx"));
        }
    }

    #[test]
    fn an_archive_cannot_fill_the_disk() {
        let (result, _) = unpacked(&[
            ("model/words.onnx", EntryType::Regular, &[0; 900_000]),
            TOKENS,
        ]);
        assert_eq!(result, Err(Trouble::Damaged));
    }

    fn alone(zipped: &[u8]) -> (Result<(), Trouble>, Vec<u8>) {
        let package = Package {
            packed: Packed::Alone,
            files: &["words.tzf"],
            ..PACKAGE
        };
        let folder = tempfile::tempdir().unwrap();
        let result = unpack(zipped, &package, folder.path(), &mut |_| Ok(()));
        let file = fs::read(folder.path().join("words.tzf"));
        (result, file.unwrap_or_default())
    }

    #[test]
    fn a_single_file_comes_out_as_it_went_in() {
        let long = b"\r\n\x1a\0".repeat(40_000);
        let (result, file) = alone(&zip(&long));
        assert_eq!(result, Ok(()));
        assert!(file == long);
    }

    #[test]
    fn a_single_file_that_is_broken_or_too_long_is_an_error() {
        let zipped = zip(&[7; 150_000]);
        for damaged in [&zipped[..zipped.len() / 2], b"no archive", b""] {
            assert_eq!(alone(damaged).0, Err(Trouble::Damaged));
        }
        let (result, file) = alone(&zip(&[0; 900_000]));
        assert_eq!(result, Err(Trouble::Damaged));
        assert!(file.len() <= 200_000, "{}", file.len());
    }

    #[test]
    fn stops_when_asked_to() {
        let folder = tempfile::tempdir().unwrap();
        let packed = pack(&[
            ("model/words.onnx", EntryType::Regular, &[0; 200_000]),
            TOKENS,
        ]);
        let mut asked = 0;
        let result = unpack(&packed[..], &PACKAGE, folder.path(), &mut |_| {
            asked += 1;
            Err(Trouble::Cancelled)
        });
        assert_eq!(result, Err(Trouble::Cancelled));
        assert_eq!(asked, 1);
    }
}
