//! Writes the MP4 on Windows. The part of Windows that does it takes only one track of sound, and a recording has two: a voice and
//! the computer. The encoders are still those of the system.
//!
//! While something is recorded, the file grows in pieces of a second, and each one says what is in it. So if openctrl ends in the
//! middle, everything up to the last piece can be read. In the end a list of everything is added, and a few bytes at the
//! beginning turn all pieces into plain data. What is left is an MP4 as every program knows it.

mod atoms;
mod units;

use super::Trouble;
use atoms::{atom, file_type, list, piece};
use std::io::{self, Seek, SeekFrom, Write};
use std::time::Duration;
pub(super) use units::Sets;

/// Times of pictures are counted in these parts of a second. Every usual number of pictures a second fits into it evenly.
const PARTS: u32 = 90_000;
/// The encoder puts so many samples into one packet.
pub(super) const PACKET: u64 = 1_024;
/// After this time a piece is complete.
const PIECE: u64 = PARTS as u64;
/// Windows reads a file in blocks of this length. If the head of a piece begins in one of them, and it or the name of the data behind it
/// ends in the next, Windows takes that for the end of an unfinished file, and the person loses all pieces from there on. Windows Server
/// 2022 and 2025 both do so, and both read on if only the last 0 to 7 bytes of a block are left, where not even a name has room.
const BLOCK: u64 = 512 * 1_024;
/// An atom that says "nothing is here", and has room for a large one that says "all of this is data".
const ROOM: usize = 16;

pub(super) struct Mp4<W> {
    out: W,
    /// How many bytes are written.
    length: u64,
    width: u32,
    height: u32,
    /// So many samples come out of the decoder before the sound begins. No player lets them be heard.
    before_sound: u32,
    /// The pictures first.
    tracks: Vec<Track>,
    /// The encoder says how its pictures are to be read. Nothing can be written before that is known.
    sets: Option<Sets>,
    has_begun: bool,
    pieces: u32,
}

struct Track {
    /// Its name in the file. The pictures have the first one.
    number: u32,
    /// Nothing for pictures.
    channels: Option<u16>,
    /// Since the last piece.
    waiting: Vec<Packet>,
    /// When the first one that waits begins.
    start: u64,
    /// Everything that is written, for the list at the end.
    written: Vec<Written>,
    /// Where packets lie that follow each other in the file, and how many.
    runs: Vec<(u64, u32)>,
}

struct Packet {
    data: Vec<u8>,
    time: u64,
    /// A player can begin here.
    is_key: bool,
}

struct Written {
    size: u32,
    length: u32,
    is_key: bool,
}

impl Track {
    fn new(number: u32, channels: Option<u16>) -> Track {
        Track {
            number,
            channels,
            waiting: Vec::new(),
            start: 0,
            written: Vec::new(),
            runs: Vec::new(),
        }
    }

    fn parts(&self) -> u32 {
        self.channels.map_or(PARTS, |_| super::RATE)
    }

    /// Of everything that is written.
    fn length(&self) -> u64 {
        self.start
    }

    /// The last packet is full, also if the sound ends in the middle of it. What is too much there is not heard.
    fn end_at(&mut self, end: u64) {
        if let Some(last) = self.written.last_mut() {
            let too_much = self.start.saturating_sub(end);
            let too_much = too_much.min(u64::from(last.length).saturating_sub(1));
            last.length -= too_much as u32;
            self.start -= too_much;
        }
    }
}

impl<W: Write + Seek> Mp4<W> {
    /// An empty file, pictures of this size, and the channels of each track of sound. The encoder decides how many samples come before
    /// the sound.
    pub fn new(out: W, (width, height): (u32, u32), sounds: &[u16], before_sound: u32) -> Mp4<W> {
        let sounds = (2..).zip(sounds);
        let sounds = sounds.map(|(number, it)| Track::new(number, Some(*it)));
        Mp4 {
            out,
            length: 0,
            width,
            height,
            before_sound,
            tracks: std::iter::once(Track::new(1, None)).chain(sounds).collect(),
            sets: None,
            has_begun: false,
            pieces: 0,
        }
    }

    /// If the encoder says it before the first picture. What the picture says itself counts more.
    pub fn set(&mut self, sets: Option<Sets>) {
        if !self.has_begun {
            self.sets = sets.or(self.sets.take());
        }
    }

    /// A picture as the encoder gives it, with start codes. They come in the order in which they are seen, and another order is an error:
    /// then nobody here knows when each of them is seen.
    pub fn add_picture(&mut self, time: Duration, data: &[u8]) -> Result<(), Trouble> {
        let unit = units::sorted(data);
        self.set(unit.sets);
        let is_first = !self.has_begun && self.tracks[0].waiting.is_empty();
        if unit.data.is_empty() || (is_first && !unit.is_key) {
            return Ok(()); // nobody could read it
        }
        let parts = u128::from(PARTS);
        let time = (time.as_nanos() * parts + 500_000_000) / 1_000_000_000;
        let time = if is_first { 0 } else { time as u64 };
        let track = &self.tracks[0];
        let last = track.waiting.last().map(|it| it.time);
        if last.is_some_and(|last| time < last) {
            return Err(Trouble::Broken(NOT_IN_ORDER.into()));
        }
        // Two at the same moment are so close together only because times are rounded.
        let time = time.max(last.map_or(track.start, |it| it + 1));
        if time - track.start >= PIECE && !track.waiting.is_empty() {
            self.write_piece(time)?;
        }
        self.tracks[0].waiting.push(Packet {
            data: unit.data,
            time,
            is_key: unit.is_key,
        });
        Ok(())
    }

    /// The next packet of this track. They follow each other without a gap.
    pub fn add_sound(&mut self, track: usize, data: Vec<u8>) {
        if let Some(track) = self.tracks.get_mut(track + 1) {
            let time = track.start + track.waiting.len() as u64 * PACKET;
            track.waiting.push(Packet {
                data,
                time,
                is_key: true,
            });
        }
    }

    /// The last picture is seen until `end`.
    pub fn finish(&mut self, end: Duration) -> Result<(), Trouble> {
        let end = (end.as_secs_f64() * f64::from(PARTS)).round() as u64;
        let last = self.tracks[0].waiting.last();
        let last = last.map_or(self.tracks[0].start, |it| it.time + 1);
        self.write_piece(end.max(last))?;
        if !self.has_begun {
            return Err(Trouble::Empty);
        }
        let end = self.tracks[0].length() * u64::from(super::RATE) / u64::from(PARTS);
        for sound in &mut self.tracks[1..] {
            sound.end_at(end + u64::from(self.before_sound));
        }
        let (all, mut bytes) = (self.length, Vec::new());
        list(self, false, &mut bytes);
        self.write(&bytes)?;
        // First all of that has to be there, and then everything before it becomes data.
        let begin = file_type().len() as u64;
        let mut bytes = Vec::with_capacity(ROOM);
        bytes.extend(1_u32.to_be_bytes());
        bytes.extend(b"mdat");
        bytes.extend((all - begin).to_be_bytes());
        self.out.flush().map_err(failed)?;
        self.out.seek(SeekFrom::Start(begin)).map_err(failed)?;
        self.out.write_all(&bytes).map_err(failed)?;
        self.out.flush().map_err(failed)
    }

    /// Everything that waits. `end` is where the last picture of it ends.
    fn write_piece(&mut self, end: u64) -> Result<(), Trouble> {
        if self.tracks[0].waiting.is_empty() && !self.has_begun {
            return Ok(());
        }
        if !self.has_begun {
            if self.sets.is_none() {
                return Err(Trouble::Broken(NO_SETS.into())); // nobody could read the file
            }
            let mut begin = file_type();
            atom(&mut begin, b"free", |it| it.extend([0; ROOM - 8]));
            list(self, true, &mut begin);
            self.write(&begin)?;
            self.has_begun = true;
        }
        self.pieces += 1;
        let place = self.length;
        let (bytes, runs) = piece(&self.tracks, self.pieces, end, place);
        for (track, run) in self.tracks.iter_mut().zip(runs) {
            let count = track.waiting.len() as u32;
            if count > 0 {
                track.runs.push((place + run as u64, count));
            }
            let length = track.channels.map(|_| PACKET);
            let written = lengths(&track.waiting, length, end);
            track.written.extend(written);
            track.start = match length {
                Some(length) => track.start + u64::from(count) * length,
                None => end,
            };
            track.waiting.clear();
        }
        self.write(&bytes)
    }

    /// In one go, so that an app that ends leaves all of a piece or nothing.
    fn write(&mut self, bytes: &[u8]) -> Result<(), Trouble> {
        self.out.write_all(bytes).map_err(failed)?;
        self.length += bytes.len() as u64;
        Ok(())
    }
}

const NO_SETS: &str = "the encoder does not say how its pictures are to be read";
const NOT_IN_ORDER: &str = "the encoder gives its pictures in another order than they are seen";

/// A picture is seen until the next one, and a packet of sound always has the same length.
fn lengths(packets: &[Packet], same: Option<u64>, end: u64) -> impl Iterator<Item = Written> {
    packets.iter().enumerate().map(move |(index, packet)| {
        let next = packets.get(index + 1).map_or(end, |it| it.time);
        Written {
            size: packet.data.len() as u32,
            length: same.unwrap_or(next.saturating_sub(packet.time)) as u32,
            is_key: packet.is_key,
        }
    })
}

pub(super) fn failed(error: io::Error) -> Trouble {
    match error.kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Trouble::NoSpace,
        io::ErrorKind::AlreadyExists => Trouble::Exists,
        _ => Trouble::Broken(error.to_string()),
    }
}

#[cfg(test)]
mod tests;
