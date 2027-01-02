//! Puts the list of a finished MP4 before its data. Whoever makes one only knows at the end what has to be in the list, so it stands
//! there. But a browser or a chat app that loads the file over the net can begin to play only when it has the list.
//!
//! It happens inside of the file: everything between moves back by the length of the list, piece by piece from the end. So it needs
//! neither more room on the disk nor more memory, however long the video is. ISO/IEC 14496-12 says what the parts of a file mean.

use super::Trouble;
use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::Path;

/// So much is moved at once.
const PIECE: u64 = 4 << 20;
/// A list is never that large: a whole day with 30 pictures a second and a sound needs about 30 MB.
pub(super) const LARGEST: u64 = 256 << 20;

/// `goes_on` hears how much is done, from 0 to 1, and its error ends the work. Then the file is broken, as after every other error,
/// so this is only for one that has no name yet. A file that begins with its list stays as it is, and so does one in which the
/// places are written so small that they would not fit any more. Those can be played, too.
pub(crate) fn list_first<E: From<Trouble>>(
    file: &Path,
    mut goes_on: impl FnMut(f32) -> Result<(), E>,
) -> Result<(), E> {
    let failed = |why: io::Error| E::from(trouble(&why));
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(file)
        .map_err(failed)?;
    let Some((data, mut list)) = find(&mut file).map_err(failed)? else {
        return Ok(());
    };
    let by = list.len() as u64;
    if !(8 < by && moved(&mut list[8..], &data, by)) {
        return Ok(());
    }
    let mut piece = vec![0; PIECE.min(data.end - data.start) as usize];
    let mut end = data.end;
    while end > data.start {
        let start = end.saturating_sub(PIECE).max(data.start);
        let piece = &mut piece[..(end - start) as usize];
        move_piece(&mut file, start, by, piece).map_err(failed)?;
        end = start;
        goes_on((data.end - end) as f32 / (data.end - data.start) as f32)?;
    }
    file.seek(SeekFrom::Start(data.start)).map_err(failed)?;
    file.write_all(&list).map_err(failed)
}

fn move_piece(file: &mut File, start: u64, by: u64, piece: &mut [u8]) -> io::Result<()> {
    file.seek(SeekFrom::Start(start))?;
    file.read_exact(piece)?;
    file.seek(SeekFrom::Start(start + by))?;
    file.write_all(piece)
}

/// What stands between the kind of the file and its list, and the list itself. Nothing if there is nothing to do.
fn find(file: &mut File) -> io::Result<Option<(Range<u64>, Vec<u8>)>> {
    let length = file.metadata()?.len();
    let (mut place, mut begin) = (0, 0);
    while let Some((name, size)) = atom_at(file, place, length)? {
        match &name {
            b"ftyp" => begin = place + size,
            // Nothing may come after it, because that would be written over.
            b"moov" if place == begin || place + size != length || size > LARGEST => {
                return Ok(None);
            }
            b"moov" => return Ok(Some((begin..place, read(file, place, size)?))),
            _ => {}
        }
        place += size;
    }
    Ok(None)
}

/// The name and the size of what begins at this place of a file with this length. Nothing at the end.
pub(super) fn atom_at(
    file: &mut File,
    place: u64,
    length: u64,
) -> io::Result<Option<([u8; 4], u64)>> {
    if place + 8 > length {
        return Ok(None);
    }
    // The last one may be shorter than this.
    let known = (length - place).min(16);
    let mut head = read(file, place, known)?;
    head.resize(16, 0);
    let size = match four(&head) {
        Some(0) => length - place, // up to the end of the file
        Some(1) => eight(&head[8..]).unwrap_or_default(),
        size => u64::from(size.unwrap_or_default()),
    };
    if size < 8 || size > length - place {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(Some(([head[4], head[5], head[6], head[7]], size)))
}

pub(super) fn read(file: &mut File, place: u64, size: u64) -> io::Result<Vec<u8>> {
    let mut bytes = vec![0; size as usize];
    file.seek(SeekFrom::Start(place))?;
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

/// The list says where everything is. All of that will be further back. `false` if a place does not fit any more or if something is
/// strange about the list, and then nobody may use it.
fn moved(mut inside: &mut [u8], data: &Range<u64>, by: u64) -> bool {
    let further = |place: u64| match data.contains(&place) {
        true => place.checked_add(by),
        false => Some(place),
    };
    while inside.len() >= 8 {
        let size = four(inside).unwrap_or_default() as usize;
        if size < 8 || size > inside.len() {
            return false;
        }
        let (atom, rest) = inside.split_at_mut(size);
        let (head, content) = atom.split_at_mut(8);
        let is_fine = match &head[4..] {
            b"trak" | b"mdia" | b"minf" | b"stbl" => moved(content, data, by),
            // After its version and the number of places
            b"stco" => places(content).is_some_and(|all| {
                all.as_chunks_mut::<4>().0.iter_mut().all(|it| {
                    let place = further(u32::from_be_bytes(*it).into());
                    let place = place.and_then(|it| u32::try_from(it).ok());
                    place.map(|new| *it = new.to_be_bytes()).is_some()
                })
            }),
            b"co64" => places(content).is_some_and(|all| {
                all.as_chunks_mut::<8>().0.iter_mut().all(|it| {
                    let place = further(u64::from_be_bytes(*it));
                    place.map(|new| *it = new.to_be_bytes()).is_some()
                })
            }),
            _ => true,
        };
        if !is_fine {
            return false;
        }
        inside = rest;
    }
    inside.is_empty()
}

fn places(content: &mut [u8]) -> Option<&mut [u8]> {
    content.get_mut(8..)
}

pub(super) fn four(bytes: &[u8]) -> Option<u32> {
    bytes.first_chunk().map(|it| u32::from_be_bytes(*it))
}

fn eight(bytes: &[u8]) -> Option<u64> {
    bytes.first_chunk().map(|it| u64::from_be_bytes(*it))
}

fn trouble(error: &io::Error) -> Trouble {
    match error.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Trouble::NoSpace,
        ErrorKind::InvalidData | ErrorKind::UnexpectedEof => Trouble::Unreadable,
        _ => Trouble::Broken(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::tests::{Folder, SIZE, number, strength, time_of, write};
    use crate::video::{Pace, Reader};
    use std::fs;
    use std::time::Duration;

    fn atom(name: &[u8; 4], content: &[u8]) -> Vec<u8> {
        let size = content.len() as u32 + 8;
        [&size.to_be_bytes(), name.as_slice(), content].concat()
    }

    /// A list with one track, whose data lies at these places.
    fn list(places: &[u8], name: &[u8; 4]) -> Vec<u8> {
        let content = [&[0; 4], &2_u32.to_be_bytes(), places].concat();
        let inside = [atom(b"stsd", &[9; 5]), atom(name, &content)].concat();
        let track = ["stbl", "minf", "mdia", "trak"]
            .iter()
            .fold(inside, |it, name| {
                atom(name.as_bytes().first_chunk().unwrap(), &it)
            });
        atom(b"moov", &[atom(b"mvhd", &[7; 100]), track].concat())
    }

    fn done(file: &Path) -> Result<(), Trouble> {
        list_first(file, |_| Ok(()))
    }

    #[test]
    fn the_list_comes_first_and_knows_where_everything_is() {
        let folder = Folder::new();
        let file = folder.file("made.mp4");
        let kind = atom(b"ftyp", b"isom");
        // Longer than several pieces, and every byte says where it is.
        let data: Vec<u8> = (0..PIECE as u32 * 2 + 12_345)
            .map(|it| (it / 7) as u8)
            .collect();
        let data = atom(b"mdat", &data);
        let begin = kind.len() as u32;
        let (one, two) = (begin + 8, begin + 8 + 5_000_000);
        for name in [b"stco", b"co64"] {
            let places: Vec<u8> = match name {
                b"stco" => [one, two].iter().flat_map(|it| it.to_be_bytes()).collect(),
                _ => {
                    let places = [one, two].map(u64::from);
                    places.iter().flat_map(|it| it.to_be_bytes()).collect()
                }
            };
            let list = list(&places, name);
            let before = [kind.as_slice(), &data, &list].concat();
            fs::write(&file, &before).unwrap();
            let mut told = Vec::new();
            let all = |done: f32| {
                told.push(done);
                Ok::<_, Trouble>(())
            };
            list_first(&file, all).unwrap();
            assert!(told.is_sorted() && told.last() == Some(&1.0), "{told:?}");
            let after = fs::read(&file).unwrap();
            assert_eq!(after.len(), before.len());
            assert_eq!(after[..kind.len()], kind);
            assert_eq!(after[kind.len() + 4..][..4], *b"moov");
            assert!(after.ends_with(&data), "the data stays as it was");
            let new = &after[kind.len()..][..list.len()];
            let size = places.len() / 2;
            let places: Vec<usize> = new[new.len() - places.len()..]
                .chunks(size)
                .map(|it| it.iter().fold(0, |all, it| all << 8 | usize::from(*it)))
                .collect();
            for (place, was) in places.iter().zip([one, two]) {
                let (place, was) = (*place, was as usize);
                assert_eq!(after[place..place + 99], before[was..was + 99]);
            }
            done(&file).unwrap();
            assert_eq!(fs::read(&file).unwrap(), after, "once is enough");
        }
    }

    #[test]
    fn what_cannot_be_moved_stays_as_it_is() {
        let folder = Folder::new();
        let file = folder.file("made.mp4");
        let (kind, data) = (atom(b"ftyp", b"isom"), atom(b"mdat", &[5; 300]));
        let last = |place: u32| [20_u32, place].map(u32::to_be_bytes).concat();
        let usual = list(&last(20), b"stco");
        let broken = [&usual[..usual.len() - 2], &[0, 0]].concat();
        for all in [
            // Something comes after the list.
            [
                kind.clone(),
                data.clone(),
                usual.clone(),
                atom(b"free", &[]),
            ]
            .concat(),
            // There is none.
            [kind.clone(), data.clone()].concat(),
            [kind.clone(), data.clone(), atom(b"moov", &broken[9..])].concat(),
        ] {
            fs::write(&file, &all).unwrap();
            done(&file).unwrap();
            assert_eq!(fs::read(&file).unwrap(), all);
        }
        for all in [&b"only words, and not a video"[..], &kind[..kind.len() - 1]] {
            fs::write(&file, all).unwrap();
            assert_eq!(done(&file), Err(Trouble::Unreadable));
        }
        // A place at the very end of what 32 bits can say
        let data = 20..u64::from(u32::MAX);
        let mut list = list(&last(u32::MAX - 9), b"stco");
        assert!(!moved(&mut list[8..], &data, 100));
    }

    #[test]
    fn whoever_stops_it_is_heard() {
        let folder = Folder::new();
        let file = folder.file("made.mp4");
        let data = atom(b"mdat", &vec![5; PIECE as usize * 3]);
        let list = list(&[0, 0, 0, 20, 0, 0, 0, 20], b"stco");
        fs::write(&file, [atom(b"ftyp", b"isom"), data, list].concat()).unwrap();
        let mut count = 0;
        let stop = |_| {
            count += 1;
            if count == 2 {
                Err(Trouble::Empty)
            } else {
                Ok(())
            }
        };
        assert_eq!(list_first(&file, stop), Err(Trouble::Empty));
        assert_eq!(count, 2);
    }

    /// As the system wrote it, with pictures and two sounds.
    #[test]
    fn a_real_video_can_still_be_read() {
        let folder = Folder::new();
        let file = folder.file("real.mp4");
        if write(&file, Pace::Patient, 3).is_none() {
            return;
        }
        done(&file).unwrap();
        let bytes = fs::read(&file).unwrap();
        let place = |name: &[u8]| bytes.windows(4).position(|it| it == name).unwrap();
        assert!(place(b"moov") < place(b"mdat"));
        let reader = Reader::open(&file).unwrap();
        for index in [0, 41, 89] {
            let picture = reader.picture_at(time_of(index) + Duration::from_millis(3));
            assert_eq!(number(&picture.unwrap(), SIZE), index);
        }
        for (track, hertz) in [(0, 440.0), (1, 1_000.0)] {
            let pieces = reader.sound_from(track, Duration::ZERO).unwrap();
            let all: Vec<f32> = pieces.flat_map(|it| it.unwrap().samples).collect();
            let middle = &all[all.len() / 4..all.len() / 2];
            assert!(strength(middle, reader.about().sounds[track], hertz) > 0.4);
        }
    }
}
