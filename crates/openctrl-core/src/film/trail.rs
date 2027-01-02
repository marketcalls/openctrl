//! Where the pointer was and what was clicked, in a small file beside the video. The pointer is drawn in only when the video is saved,
//! so it can still be changed or left out.
//!
//! The file only grows, and every entry has the same length and a sum of its own. So whatever a crash or a pulled plug leaves behind
//! can be read up to the last whole entry.

use super::Millis;
use crate::private_file::to_disk;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

/// Something the pointer did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub at: Millis,
    /// In pixels of the recorded picture, from its top left.
    pub x: f32,
    pub y: f32,
    pub what: Pointed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointed {
    /// It is here now and looks like this.
    Moved(Shape),
    Pressed(Button),
    Released(Button),
    /// It is not in the picture any more, or nobody sees it.
    Away,
}

/// What it looks like. openctrl draws it itself, so only what people tell apart counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    Arrow,
    /// Over something that can be pressed.
    Hand,
    /// Over text.
    Text,
    Cross,
    /// At the edge of something that can be made wider or higher.
    Across,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Other,
}

/// What a file begins with. The last sign is the version.
const FIRST: [u8; 8] = *b"ocpoint1";
/// 4 for the time, 4 each for the two places, 2 for what it is, and 2 for the sum.
const ENTRY: usize = 16;
/// Longer than an hour full of movement.
const LARGEST: u64 = 64 << 20;

/// Where the pointer was at every moment of a recording.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trail {
    /// In the order of time.
    events: Vec<Event>,
}

impl Trail {
    /// In any order.
    pub fn new(mut events: Vec<Event>) -> Trail {
        events.sort_by_key(|it| it.at);
        Trail { events }
    }

    /// Everything that can be read. Without a file nothing was recorded, so that is no error.
    pub fn read(file: &Path) -> Trail {
        let is_usual = std::fs::metadata(file).is_ok_and(|it| it.len() <= LARGEST);
        let bytes = match is_usual {
            true => std::fs::read(file).unwrap_or_default(),
            false => Vec::new(),
        };
        let entries = bytes.strip_prefix(&FIRST).unwrap_or_default();
        let entries = entries.as_chunks::<ENTRY>().0.iter();
        Trail::new(entries.map_while(read).collect())
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// How many events there are up to this moment, which also counts.
    fn until(&self, time: Millis) -> usize {
        self.events.partition_point(|it| it.at <= time)
    }

    /// Where the pointer is and what it looks like. Nothing if it is not in the picture.
    pub fn at(&self, time: Millis) -> Option<(f32, f32, Shape)> {
        let mut before = self.events[..self.until(time)].iter().rev();
        let last = before.next()?;
        let shape = match last.what {
            Pointed::Away => return None,
            Pointed::Moved(shape) => shape,
            _ => before
                .find_map(|it| match it.what {
                    Pointed::Moved(shape) => Some(shape),
                    _ => None,
                })
                .unwrap_or_default(),
        };
        Some((last.x, last.y, shape))
    }

    /// What happened after the first time and up to the second one. So nothing is there twice in two stretches that follow each other.
    pub fn between(&self, from: Millis, to: Millis) -> &[Event] {
        let last = self.until(to);
        &self.events[self.until(from).min(last)..last]
    }

    /// When something happens next. Nothing if the pointer stands still up to the end.
    pub fn next(&self, after: Millis) -> Option<Millis> {
        self.events.get(self.until(after)).map(|it| it.at)
    }
}

/// The file while it is written.
pub struct TrailFile(BufWriter<File>);

impl TrailFile {
    /// Nothing may have this name yet.
    pub fn create(file: &Path) -> io::Result<TrailFile> {
        let mut writer = BufWriter::new(File::create_new(file)?);
        writer.write_all(&FIRST)?;
        writer.flush()?;
        Ok(TrailFile(writer))
    }

    /// Later than everything before. It gets into the file with [`flush`](TrailFile::flush) at the latest.
    pub fn add(&mut self, event: &Event) -> io::Result<()> {
        self.0.write_all(&written(event))
    }

    /// What was added is safe now if openctrl ends in the middle.
    pub fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }

    /// The same, also if somebody pulls the plug. Takes a moment.
    pub fn to_disk(&mut self) -> io::Result<()> {
        self.0.flush()?;
        to_disk(self.0.get_ref())
    }
}

fn written(event: &Event) -> [u8; ENTRY] {
    let (kind, more) = match event.what {
        Pointed::Moved(shape) => (1, shape as u8),
        Pointed::Pressed(button) => (2, button as u8),
        Pointed::Released(button) => (3, button as u8),
        Pointed::Away => (4, 0),
    };
    // 49 days fit, and no recording is longer than an hour.
    let at = u32::try_from(event.at.0).unwrap_or(u32::MAX);
    let mut entry = [0; ENTRY];
    entry[..4].copy_from_slice(&at.to_le_bytes());
    entry[4..8].copy_from_slice(&event.x.to_le_bytes());
    entry[8..12].copy_from_slice(&event.y.to_le_bytes());
    (entry[12], entry[13]) = (kind, more);
    let sum = sum(&entry).to_le_bytes();
    entry[14..].copy_from_slice(&sum);
    entry
}

/// Nothing if it is none, such as the zeros that a disk leaves where something was not written any more.
fn read(entry: &[u8; ENTRY]) -> Option<Event> {
    let four = |from: usize| [0, 1, 2, 3].map(|it| entry[from + it]);
    let button = || {
        let all = [Button::Left, Button::Right, Button::Other];
        all.into_iter().find(|it| *it as u8 == entry[13])
    };
    let shape = || {
        let all = [
            Shape::Arrow,
            Shape::Hand,
            Shape::Text,
            Shape::Cross,
            Shape::Across,
            Shape::Down,
        ];
        all.into_iter().find(|it| *it as u8 == entry[13])
    };
    if u16::from_le_bytes([entry[14], entry[15]]) != sum(entry) {
        return None;
    }
    let event = Event {
        at: Millis(u32::from_le_bytes(four(0)).into()),
        x: f32::from_le_bytes(four(4)),
        y: f32::from_le_bytes(four(8)),
        what: match entry[12] {
            1 => Pointed::Moved(shape().unwrap_or_default()),
            2 => Pointed::Pressed(button()?),
            3 => Pointed::Released(button()?),
            4 => Pointed::Away,
            _ => return None,
        },
    };
    (event.x.is_finite() && event.y.is_finite()).then_some(event)
}

/// Of everything but the sum itself. Never 0, so that zeros are no entry.
fn sum(entry: &[u8; ENTRY]) -> u16 {
    let mut sum: u16 = 0x5a5a;
    for byte in &entry[..ENTRY - 2] {
        sum = sum.rotate_left(3) ^ u16::from(*byte);
    }
    sum.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::folder::tests::Place;

    fn event(at: u64, x: f32, what: Pointed) -> Event {
        Event {
            at: Millis(at),
            x,
            y: 2.5,
            what,
        }
    }

    fn some() -> Vec<Event> {
        vec![
            event(0, 1.0, Pointed::Moved(Shape::Arrow)),
            event(40, 2.0, Pointed::Moved(Shape::Hand)),
            event(50, 2.0, Pointed::Pressed(Button::Left)),
            event(90, 3.0, Pointed::Released(Button::Left)),
            event(3_599_999, 3.0, Pointed::Away),
        ]
    }

    #[test]
    fn it_comes_back_as_it_was_written() {
        let place = Place::new();
        let file = place.0.join("pointer");
        let mut writer = TrailFile::create(&file).unwrap();
        for event in some() {
            writer.add(&event).unwrap();
        }
        writer.to_disk().unwrap();
        assert!(TrailFile::create(&file).is_err(), "nobody writes over it");
        assert_eq!(Trail::read(&file), Trail::new(some()));
        assert_eq!(Trail::read(&place.0.join("none")), Trail::default());
    }

    /// Cut off at every single byte, and with what a disk leaves behind.
    #[test]
    fn whatever_a_crash_leaves_can_be_read_up_to_there() {
        let place = Place::new();
        let file = place.0.join("pointer");
        let whole: Vec<u8> = some().iter().flat_map(written).collect();
        for length in 0..whole.len() {
            let mut bytes = FIRST.to_vec();
            bytes.extend(&whole[..length]);
            for rest in [vec![], vec![0; 100], vec![0xff; 100]] {
                bytes.extend(rest);
                std::fs::write(&file, &bytes).unwrap();
                let read = Trail::read(&file);
                let complete = length / ENTRY;
                assert_eq!(read.events(), &some()[..complete], "{length}");
                bytes.truncate(FIRST.len() + length);
            }
        }
        std::fs::write(&file, b"something else entirely").unwrap();
        assert_eq!(Trail::read(&file), Trail::default());
    }

    #[test]
    fn it_knows_where_the_pointer_is_at_every_moment() {
        let trail = Trail::new(some());
        assert_eq!(trail.at(Millis(39)), Some((1.0, 2.5, Shape::Arrow)));
        assert_eq!(trail.at(Millis(60)), Some((2.0, 2.5, Shape::Hand)));
        assert_eq!(trail.at(Millis(5_000_000)), None);
        assert_eq!(Trail::default().at(Millis(0)), None);
        let clicks = trail.between(Millis(40), Millis(90));
        assert_eq!(clicks, &some()[2..4]);
        assert!(trail.between(Millis(90), Millis(40)).is_empty());
        assert_eq!(trail.next(Millis(40)), Some(Millis(50)));
        assert_eq!(trail.next(Millis(4_000_000)), None);
    }
}
