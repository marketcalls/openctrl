//! What an MP4 says about each of its tracks, in the order in which they stand in it. Windows lists them in an order of its own, and
//! nobody may take the voice of a person for the computer.
//!
//! ISO/IEC 14496-12 says what the parts of a file mean.

use super::front::{LARGEST, atom_at, four, read};
use std::fs::File;
use std::io;
use std::path::Path;

/// The atoms with the name `stsd` as they are: how a track is encoded, and what its encoder said about it. Nothing if the file is
/// of another kind.
pub(super) fn kinds(file: &Path) -> io::Result<Vec<Vec<u8>>> {
    let mut file = File::open(file)?;
    let length = file.metadata()?.len();
    let mut place = 0;
    while let Some((name, size)) = atom_at(&mut file, place, length)? {
        if &name == b"moov" && size <= LARGEST {
            return Ok(of_tracks(&read(&mut file, place, size)?));
        }
        place += size;
    }
    Ok(Vec::new())
}

fn of_tracks(list: &[u8]) -> Vec<Vec<u8>> {
    let down = [b"mdia", b"minf", b"stbl", b"stsd"];
    atoms_in(list)
        .filter(|it| it[4..8] == *b"trak")
        .filter_map(|track| {
            let mut ways = down.iter();
            ways.try_fold(track, |atom, name| {
                atoms_in(atom).find(|it| it[4..8] == **name)
            })
        })
        .map(<[u8]>::to_vec)
        .collect()
}

/// What is in an atom, one after the other, up to something that makes no sense. Each has at least its eight bytes of size and name.
fn atoms_in(atom: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = atom.get(8..).unwrap_or_default();
    std::iter::from_fn(move || {
        let size = four(rest)? as usize;
        let (first, others) = rest.split_at_checked(size).filter(|it| it.0.len() >= 8)?;
        rest = others;
        Some(first)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::tests::Folder;
    use std::fs;

    fn atom(name: &[u8; 4], content: &[u8]) -> Vec<u8> {
        let size = content.len() as u32 + 8;
        [&size.to_be_bytes(), name.as_slice(), content].concat()
    }

    fn track(about: &[u8]) -> Vec<u8> {
        let about = [atom(b"stts", &[1; 4]), atom(b"stsd", about)].concat();
        let inside = [b"stbl", b"minf", b"mdia"].iter();
        let inside = inside.fold(about, |inside, name| atom(name, &inside));
        atom(b"trak", &[atom(b"tkhd", &[0; 3]), inside].concat())
    }

    #[test]
    fn what_each_track_says_comes_in_the_order_of_the_file() {
        let folder = Folder::new();
        let file = folder.file("made.mp4");
        let empty = atom(b"trak", &[]);
        let list = [atom(b"mvhd", &[7; 9]), track(b"one"), empty, track(b"two")];
        let list = atom(b"moov", &list.concat());
        let data = atom(b"mdat", &[5; 99]);
        let wanted = [atom(b"stsd", b"one"), atom(b"stsd", b"two")];
        for all in [[data.clone(), list.clone()], [list.clone(), data.clone()]] {
            fs::write(&file, all.concat()).unwrap();
            assert_eq!(kinds(&file).unwrap(), wanted);
        }
        // What was cut off in the middle, and what is none at all.
        for end in 8..list.len() {
            let mut broken = list[..end].to_vec();
            broken[..4].copy_from_slice(&(end as u32).to_be_bytes());
            fs::write(&file, &broken).unwrap();
            assert!(wanted.starts_with(&kinds(&file).unwrap()));
        }
        fs::write(&file, &data).unwrap();
        assert_eq!(kinds(&file).unwrap(), [[0_u8; 0]; 0]);
        fs::write(&file, "These are only words.").unwrap();
        assert!(kinds(&file).is_err());
    }
}
