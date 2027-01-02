//! The boxes of an MP4, which are called atoms here. Each has its length, a name of four letters, and what is in it, often more
//! atoms. ISO/IEC 14496-12 says what they mean, and part 14 and 15 what is special for sound and pictures.

use super::units::Sets;
use super::{BLOCK, Mp4, PACKET, PARTS, Track, Written, lengths};
use crate::video::RATE;

/// Times of the whole video are counted in these parts of a second.
const MOMENTS: u64 = 1_000;
/// Nothing is turned or stretched.
const AS_IT_IS: [u32; 9] = [0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000];
/// What a player is told about a packet: whether it can begin there.
const KEY: u32 = 0x0200_0000;
const NO_KEY: u32 = 0x0101_0000;

/// An atom begins with its length and its name, which take so many bytes.
const NAME: usize = 8;

pub fn atom(into: &mut Vec<u8>, name: &[u8; 4], content: impl FnOnce(&mut Vec<u8>)) {
    let start = into.len();
    into.extend([0; 4]);
    into.extend(name);
    content(into);
    let length = (into.len() - start) as u32;
    into[start..start + 4].copy_from_slice(&length.to_be_bytes());
}

/// Most of them have a version and some flags first.
fn full(
    into: &mut Vec<u8>,
    name: &[u8; 4],
    (version, flags): (u32, u32),
    content: impl FnOnce(&mut Vec<u8>),
) {
    atom(into, name, |it| {
        put(it, [version << 24 | flags]);
        content(it);
    });
}

fn put<const N: usize>(into: &mut Vec<u8>, numbers: [u32; N]) {
    into.extend(numbers.iter().flat_map(|it| it.to_be_bytes()));
}

fn put_short<const N: usize>(into: &mut Vec<u8>, numbers: [u16; N]) {
    into.extend(numbers.iter().flat_map(|it| it.to_be_bytes()));
}

fn put_long(into: &mut Vec<u8>, number: u64) {
    into.extend(number.to_be_bytes());
}

pub fn file_type() -> Vec<u8> {
    let mut all = Vec::new();
    atom(&mut all, b"ftyp", |it| {
        it.extend(b"isom");
        put(it, [0x200]);
        it.extend(b"isomiso5avc1mp41");
    });
    all
}

/// The list of everything. At the beginning nothing is in it, and it only says that pieces will come.
pub fn list<W>(all: &Mp4<W>, is_beginning: bool, into: &mut Vec<u8>) {
    let moments = |track: &Track| track.length() * MOMENTS / u64::from(track.parts());
    let length = all.tracks.iter().map(moments).max().unwrap_or(0) as u32;
    let next = all.tracks.len() as u32 + 1;
    atom(into, b"moov", |it| {
        full(it, b"mvhd", (0, 0), |it| {
            put(it, [0, 0, MOMENTS as u32, length]);
            put(it, [0x1_0000, 0x0100_0000, 0, 0]); // as fast and as loud as it is
            put(it, AS_IT_IS);
            put(it, [0; 6]);
            put(it, [next]);
        });
        for track in &all.tracks {
            atom(it, b"trak", |it| {
                let length = moments(track) as u32;
                track_header(it, all, track, length);
                // Said also if nothing comes before the sound.
                atom(it, b"edts", |it| {
                    let from = track.channels.map_or(0, |_| all.before_sound);
                    full(it, b"elst", (0, 0), |it| {
                        put(it, [1, length, from, 0x1_0000])
                    });
                });
                atom(it, b"mdia", |it| media(it, all, track, is_beginning));
            });
        }
        if is_beginning {
            atom(it, b"mvex", |it| {
                for track in &all.tracks {
                    let about = [track.number, 1, 0, 0, 0];
                    full(it, b"trex", (0, 0), |it| put(it, about));
                }
            });
        }
    });
}

fn track_header<W>(into: &mut Vec<u8>, all: &Mp4<W>, track: &Track, length: u32) {
    full(into, b"tkhd", (0, 3), |it| {
        put(it, [0, 0, track.number, 0, length, 0, 0, 0]);
        put_short(it, [if track.channels.is_some() { 0x100 } else { 0 }, 0]);
        put(it, AS_IT_IS);
        match track.channels {
            Some(_) => put(it, [0, 0]),
            None => put(it, [all.width << 16, all.height << 16]),
        }
    });
}

fn media<W>(into: &mut Vec<u8>, all: &Mp4<W>, track: &Track, is_beginning: bool) {
    const NO_LANGUAGE: u16 = 0x55c4;
    full(into, b"mdhd", (1, 0), |it| {
        put_long(it, 0);
        put_long(it, 0);
        put(it, [track.parts()]);
        put_long(it, track.length());
        put_short(it, [NO_LANGUAGE, 0]);
    });
    let is_sound = track.channels.is_some();
    full(into, b"hdlr", (0, 0), |it| {
        put(it, [0]);
        it.extend(if is_sound { b"soun" } else { b"vide" });
        put(it, [0; 3]);
        it.push(0);
    });
    atom(into, b"minf", |it| {
        match is_sound {
            true => full(it, b"smhd", (0, 0), |it| put(it, [0])),
            false => full(it, b"vmhd", (0, 1), |it| put(it, [0, 0])),
        }
        atom(it, b"dinf", |it| {
            full(it, b"dref", (0, 0), |it| {
                put(it, [1]);
                full(it, b"url ", (0, 1), |_| {}); // in this file
            });
        });
        atom(it, b"stbl", |it| table(it, all, track, is_beginning));
    });
}

/// How long and how large everything is, and where it lies.
fn table<W>(into: &mut Vec<u8>, all: &Mp4<W>, track: &Track, is_beginning: bool) {
    full(into, b"stsd", (0, 0), |it| {
        put(it, [1]);
        match (track.channels, &all.sets) {
            (Some(channels), _) => sound(it, channels, track.number),
            (None, Some(sets)) => picture(it, all, sets),
            (None, None) => {}
        }
    });
    let counted = |it: &mut Vec<u8>, all: Vec<[u32; 2]>| {
        put(it, [all.len() as u32]);
        all.into_iter().for_each(|two| put(it, two));
    };
    full(into, b"stts", (0, 0), |it| {
        let mut all: Vec<[u32; 2]> = Vec::new();
        for length in track.written.iter().map(|it| it.length) {
            match all.last_mut() {
                Some(last) if last[1] == length => last[0] += 1,
                _ => all.push([1, length]),
            }
        }
        counted(it, all);
    });
    // An empty one would say that a player can begin nowhere.
    if track.channels.is_none() && !is_beginning {
        full(into, b"stss", (0, 0), |it| {
            let numbers = track.written.iter().zip(1_u32..);
            let keys: Vec<u32> = numbers.filter(|it| it.0.is_key).map(|it| it.1).collect();
            put(it, [keys.len() as u32]);
            keys.into_iter().for_each(|key| put(it, [key]));
        });
    }
    full(into, b"stsc", (0, 0), |it| {
        let mut all: Vec<[u32; 3]> = Vec::new();
        for ((_, count), number) in track.runs.iter().zip(1_u32..) {
            if all.last().is_none_or(|it| it[1] != *count) {
                all.push([number, *count, 1]);
            }
        }
        put(it, [all.len() as u32]);
        all.into_iter().for_each(|three| put(it, three));
    });
    full(into, b"stsz", (0, 0), |it| {
        put(it, [0, track.written.len() as u32]);
        track.written.iter().for_each(|one| put(it, [one.size]));
    });
    // A Mac cannot read the pieces if the list at the beginning has places with 64 bits, even without any.
    let places = if is_beginning { b"stco" } else { b"co64" };
    full(into, places, (0, 0), |it| {
        put(it, [track.runs.len() as u32]);
        track.runs.iter().for_each(|run| put_long(it, run.0));
    });
    if track.channels.is_some() {
        full(into, b"sgpd", (1, 0), |it| {
            it.extend(ROLL);
            put(it, [2, 1]);
            it.extend((-1_i16).to_be_bytes());
        });
        rolls(into, track.written.len());
    }
}

/// The decoder needs the packet before, to begin with one. Without this a Mac takes the sound for one that its own encoder made,
/// which has 2,112 samples before it, and plays everything that much too early.
const ROLL: &[u8; 4] = b"roll";

fn rolls(into: &mut Vec<u8>, packets: usize) {
    full(into, b"sbgp", (0, 0), |it| {
        it.extend(ROLL);
        match packets {
            0 => put(it, [0]),
            packets => put(it, [1, packets as u32, 1]),
        }
    });
}

fn picture<W>(into: &mut Vec<u8>, all: &Mp4<W>, sets: &Sets) {
    atom(into, b"avc1", |it| {
        put_short(it, [0, 0, 0, 1]);
        put(it, [0; 4]);
        put_short(it, [all.width as u16, all.height as u16]);
        put(it, [0x48_0000, 0x48_0000, 0]);
        put_short(it, [1]);
        it.extend([0; 32]); // the encoder has no name
        put_short(it, [0x18, 0xffff]);
        atom(it, b"avcC", |it| {
            let sequence = &sets.sequence;
            // Lengths have four bytes, and there is one set of each kind.
            it.extend([1, sequence[1], sequence[2], sequence[3], 0xff, 0xe1]);
            put_short(it, [sequence.len() as u16]);
            it.extend(sequence);
            it.push(1);
            put_short(it, [sets.picture.len() as u16]);
            it.extend(&sets.picture);
            const HIGH: u8 = 100;
            if sequence[1] >= HIGH {
                it.extend([0xfd, 0xf8, 0xf8, 0]); // two pixels share a color, and each number has eight bits
            }
        });
        atom(it, b"colr", |it| {
            it.extend(b"nclx");
            put_short(it, [1, 1, 1]); // BT.709
            it.push(0);
        });
    });
}

/// No player needs the number. It is there so that no two tracks say the same about themselves, because on Windows they can only be
/// told apart by that.
fn sound(into: &mut Vec<u8>, channels: u16, number: u32) {
    /// 48,000 samples a second and the simple kind of AAC that every player knows.
    const KIND: u16 = 2 << 11 | 3 << 7;
    let bits = 96_000 * u32::from(channels);
    atom(into, b"mp4a", |it| {
        put_short(it, [0, 0, 0, 1]);
        put(it, [0, 0]);
        put_short(it, [channels, 16, 0, 0]);
        put(it, [RATE << 16]);
        full(it, b"esds", (0, 0), |it| {
            it.extend([3, 25]);
            put_short(it, [number as u16]);
            it.push(0);
            it.extend([4, 17, 0x40, 0x15, 0, 0, 0]);
            put(it, [bits, bits]);
            it.extend([5, 2]);
            put_short(it, [KIND | channels << 3]);
            it.extend([6, 1, 2]);
        });
    });
}

/// Everything that waits, and where the data of each track begins in it. `end` is where the last picture ends, and `place` is where it
/// will lie in the file. See [`BLOCK`] for why something empty can lie before it and after it.
pub fn piece(tracks: &[Track], number: u32, end: u64, place: u64) -> (Vec<u8>, Vec<usize>) {
    let mut head = Vec::new();
    let mut places = vec![0; tracks.len()];
    atom(&mut head, b"moof", |it| {
        full(it, b"mfhd", (0, 0), |it| put(it, [number]));
        for (index, track) in tracks.iter().enumerate() {
            if !track.waiting.is_empty() {
                atom(it, b"traf", |it| {
                    places[index] = fragment(it, track, end);
                });
            }
        }
    });
    let size: usize = tracks
        .iter()
        .flat_map(|it| &it.waiting)
        .map(|it| it.data.len())
        .sum();
    let mut all = Vec::with_capacity(head.len() + size + 2 * NAME);
    let left = left_in_block(place);
    if left < head.len() + NAME {
        atom(&mut all, b"free", |it| it.resize(left, 0));
    }
    let begin = all.len();
    let mut runs = vec![0; tracks.len()];
    let mut data = begin + head.len() + NAME;
    for (index, track) in tracks.iter().enumerate() {
        runs[index] = data;
        if !track.waiting.is_empty() {
            let from_here = (data - begin) as u32;
            head[places[index]..][..4].copy_from_slice(&from_here.to_be_bytes());
        }
        data += track.waiting.iter().map(|it| it.data.len()).sum::<usize>();
    }
    all.extend(head);
    atom(&mut all, b"mdat", |it| {
        let packets = tracks.iter().flat_map(|it| &it.waiting);
        packets.for_each(|packet| it.extend(&packet.data));
        // Whatever comes next begins with its length and its name.
        let left = left_in_block(place + it.len() as u64);
        if left < NAME {
            it.resize(it.len() + left, 0);
        }
    });
    (all, runs)
}

/// So many bytes from this place on lie in the same block of the file.
fn left_in_block(place: u64) -> usize {
    (BLOCK - place % BLOCK) as usize
}

/// Returns where it has to be said where the data begins, which nobody knows yet.
fn fragment(into: &mut Vec<u8>, track: &Track, end: u64) -> usize {
    const FROM_HERE: u32 = 0x2_0000;
    const ALL_FOUR: u32 = 0x701;
    full(into, b"tfhd", (0, FROM_HERE), |it| put(it, [track.number]));
    full(into, b"tfdt", (1, 0), |it| put_long(it, track.start));
    let mut place = 0;
    full(into, b"trun", (0, ALL_FOUR), |it| {
        put(it, [track.waiting.len() as u32]);
        place = it.len();
        put(it, [0]);
        for Written {
            size,
            length,
            is_key,
        } in lengths(&track.waiting, track.channels.map(|_| PACKET), end)
        {
            put(it, [length, size, if is_key { KEY } else { NO_KEY }]);
        }
    });
    if track.channels.is_some() {
        rolls(into, track.waiting.len());
    }
    place
}

const _: () = assert!(PARTS == 90_000 && RATE < 1 << 16);
