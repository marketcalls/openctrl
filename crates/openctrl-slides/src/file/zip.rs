//! Packs the parts of a file into one, in the format that every system can unpack. Only what a presentation needs: a few hundred
//! small parts that are all in memory.

use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};
use std::io::Write;

/// The names are plain letters, and nothing is encrypted.
const FLAGS: u16 = 0;
/// What it takes to unpack it: version 2.0 of the format.
const VERSION: u16 = 20;
/// 1 January 1980, midnight, the first moment that the format knows. With the real time, the same slides would give another file
/// every time, and openctrl could not tell whether somebody changed it.
const DATE: u16 = (1 << 5) | 1;
const TIME: u16 = 0;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;

/// The format counts in 32 bits. What needs more is no presentation.
#[derive(Debug, PartialEq, Eq)]
pub struct TooLarge;

#[derive(Default)]
pub struct Zip {
    bytes: Vec<u8>,
    /// The list of all parts, which stands at the end of the file.
    list: Vec<u8>,
    count: u16,
}

impl Zip {
    /// Puts a part in. One that is packed already, such as a picture, can be stored as it is, and so is what would not get smaller.
    pub fn add(&mut self, name: &str, content: &[u8], is_packed: bool) -> Result<(), TooLarge> {
        let mut crc = Crc::new();
        crc.update(content);
        let smaller = if is_packed { None } else { packed(content) };
        let (method, data) = match &smaller {
            Some(smaller) if smaller.len() < content.len() => (DEFLATED, &smaller[..]),
            _ => (STORED, content),
        };
        // The same words stand before the part and in the list.
        let mut about = Vec::new();
        for short in [VERSION, FLAGS, method, TIME, DATE] {
            about.extend(short.to_le_bytes());
        }
        about.extend(crc.sum().to_le_bytes());
        about.extend(long(data.len())?);
        about.extend(long(content.len())?);
        about.extend(short(name.len())?);
        about.extend(0u16.to_le_bytes()); // nothing extra

        let begin = long(self.bytes.len())?;
        self.bytes.extend(b"PK\x03\x04");
        self.bytes.extend(&about);
        self.bytes.extend(name.as_bytes());
        self.bytes.extend(data);

        self.list.extend(b"PK\x01\x02");
        self.list.extend(VERSION.to_le_bytes());
        self.list.extend(&about);
        // No remark, on the first disk, and nothing to know about it inside or outside.
        self.list.extend([0; 2 + 2 + 2 + 4]);
        self.list.extend(begin);
        self.list.extend(name.as_bytes());
        self.count = self.count.checked_add(1).ok_or(TooLarge)?;
        Ok(())
    }

    pub fn finish(mut self) -> Result<Vec<u8>, TooLarge> {
        let (begin, size) = (long(self.bytes.len())?, long(self.list.len())?);
        self.bytes.append(&mut self.list);
        self.bytes.extend(b"PK\x05\x06");
        self.bytes.extend([0; 4]); // all of it on one disk
        self.bytes.extend(self.count.to_le_bytes());
        self.bytes.extend(self.count.to_le_bytes());
        self.bytes.extend(size);
        self.bytes.extend(begin);
        self.bytes.extend([0; 2]); // no remark
        long(self.bytes.len())?;
        Ok(self.bytes)
    }
}

/// Nothing if it did not work, which cannot happen in memory. Then the part is stored as it is.
fn packed(content: &[u8]) -> Option<Vec<u8>> {
    let mut packer = DeflateEncoder::new(Vec::new(), Compression::default());
    packer.write_all(content).ok()?;
    packer.finish().ok()
}

fn long(number: usize) -> Result<[u8; 4], TooLarge> {
    let number = u32::try_from(number).map_err(|_| TooLarge)?;
    Ok(number.to_le_bytes())
}

fn short(number: usize) -> Result<[u8; 2], TooLarge> {
    let number = u16::try_from(number).map_err(|_| TooLarge)?;
    Ok(number.to_le_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::reader::open;

    #[test]
    fn every_part_comes_out_as_it_went_in() {
        let words = "the same words again and again. ".repeat(500);
        let mixed: Vec<u8> = (0..5000_u32)
            .map(|it| (it.wrapping_mul(2_654_435_761) >> 13) as u8)
            .collect();
        let parts = [
            ("first.txt", words.as_bytes(), false),
            ("a folder/mixed", &mixed, false),
            ("packed already", words.as_bytes(), true),
            ("empty", b"", false),
        ];
        let mut zip = Zip::default();
        for (name, content, is_packed) in parts {
            zip.add(name, content, is_packed).unwrap();
        }
        let bytes = zip.finish().unwrap();
        // The words are packed once and stored once, and the rest is stored because it would not get smaller.
        assert!(bytes.len() < words.len() + mixed.len() + 1000);
        let opened = open(&bytes).unwrap();
        assert_eq!(opened.first, "first.txt");
        assert_eq!(opened.parts.len(), parts.len());
        for (name, content, _) in parts {
            assert_eq!(opened.parts[name], content, "{name}");
        }
    }

    #[test]
    fn what_the_format_cannot_count_is_refused() {
        let mut full = Zip {
            count: u16::MAX,
            ..Zip::default()
        };
        assert_eq!(full.add("one more", b"", true), Err(TooLarge));
        let long_name = "n".repeat(70_000);
        assert_eq!(Zip::default().add(&long_name, b"", true), Err(TooLarge));
    }
}
