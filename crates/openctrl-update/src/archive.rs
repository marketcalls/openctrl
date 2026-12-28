//! Unpacks the file of a new version.

use flate2::read::GzDecoder;
use std::fs::{self, OpenOptions};
use std::io::{self, Read};
use std::path::{Component, Path};
use tar::{Archive, EntryType};

/// Everything in one of our files is smaller than this.
const LARGEST: u64 = 1024 * 1024 * 1024;

/// Only plain files and folders, and only inside `folder`. After an error, what is there so far is worth nothing.
pub fn unpack(packed: &[u8], folder: &Path) -> io::Result<()> {
    let mut archive = Archive::new(GzDecoder::new(packed).take(LARGEST));
    let mut any = false;
    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        let plain = |part| matches!(part, Component::Normal(_));
        if path.as_os_str().is_empty() || !path.components().all(plain) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let place = folder.join(path);
        match entry.header().entry_type() {
            EntryType::Directory => fs::create_dir_all(place)?,
            EntryType::Regular => {
                if let Some(parent) = place.parent() {
                    fs::create_dir_all(parent)?;
                }
                let mut options = OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    let starts = entry.header().mode()? & 0o100 != 0;
                    options.mode(if starts { 0o755 } else { 0o644 });
                }
                let size = entry.size();
                let mut file = options.open(place)?;
                if io::copy(&mut entry, &mut file)? != size {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                // The old version is deleted soon, and a power cut must not leave a file without its content.
                file.sync_all()?;
            }
            _ => return Err(io::ErrorKind::InvalidData.into()),
        }
        any = true;
    }
    // Reads on to the checksum at the end.
    io::copy(&mut archive.into_inner(), &mut io::sink())?;
    if any {
        Ok(())
    } else {
        Err(io::ErrorKind::InvalidData.into())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use tar::{Builder, Header};

    /// Names that the library itself refuses to write have to be put in by hand.
    fn entry(
        builder: &mut Builder<GzEncoder<Vec<u8>>>,
        name: &str,
        kind: EntryType,
        mode: u32,
        text: &[u8],
    ) {
        let mut header = Header::new_ustar();
        header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
        header.set_entry_type(kind);
        if matches!(kind, EntryType::Symlink | EntryType::Link) {
            header.set_link_name("/etc/passwd").unwrap();
        }
        header.set_mode(mode);
        header.set_size(text.len() as u64);
        header.set_cksum();
        builder.append(&header, text).unwrap();
    }

    pub(crate) fn pack(entries: &[(&str, EntryType, u32, &[u8])]) -> Vec<u8> {
        let mut builder = Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        for (name, kind, mode, text) in entries {
            entry(&mut builder, name, *kind, *mode, text);
        }
        builder.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn unpacks_files_and_folders() {
        let folder = tempfile::tempdir().unwrap();
        let packed = pack(&[
            ("openctrl.app/", EntryType::Directory, 0o755, b""),
            ("openctrl.app/run", EntryType::Regular, 0o4755, b"program"),
            ("openctrl.app/deep/text", EntryType::Regular, 0o644, b"text"),
        ]);
        unpack(&packed, folder.path()).unwrap();
        let run = folder.path().join("openctrl.app/run");
        assert_eq!(fs::read(&run).unwrap(), b"program");
        assert_eq!(
            fs::read(folder.path().join("openctrl.app/deep/text")).unwrap(),
            b"text"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // It can be started, but it never runs with the rights of somebody else.
            assert_eq!(
                fs::metadata(&run).unwrap().permissions().mode() & 0o7777,
                0o755
            );
        }
    }

    #[test]
    fn never_writes_outside_or_through_a_link() {
        for (name, kind) in [
            ("../outside", EntryType::Regular),
            ("a/../../outside", EntryType::Regular),
            ("/tmp/openctrl-outside", EntryType::Regular),
            ("link", EntryType::Symlink),
            ("link", EntryType::Link),
            ("pipe", EntryType::Fifo),
        ] {
            let folder = tempfile::tempdir().unwrap();
            let inside = folder.path().join("inside");
            fs::create_dir(&inside).unwrap();
            assert!(
                unpack(&pack(&[(name, kind, 0o644, b"")]), &inside).is_err(),
                "{name}"
            );
            assert_eq!(fs::read_dir(&inside).unwrap().count(), 0, "{name}");
            assert!(!folder.path().join("outside").exists());
        }
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        let folder = tempfile::tempdir().unwrap();
        let packed = pack(&[("a", EntryType::Regular, 0o644, &[1; 100_000])]);
        assert!(unpack(&packed[..packed.len() / 2], folder.path()).is_err());
        assert!(unpack(b"no archive", folder.path()).is_err());
        assert!(unpack(&pack(&[]), folder.path()).is_err());
    }
}
