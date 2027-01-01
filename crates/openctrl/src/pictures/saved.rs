//! A screenshot that is saved already. The library only notes where it is.

use openctrl_core::album::{Album, Entry, Id, Kind, Time};
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Without the words in it: nobody has looked where the fields for passwords are, so they could be among them.
pub fn add(album: &mut Album, file: &Path, taken: Time) -> Result<Id, String> {
    let (width, height) = size(file).ok_or("This screenshot is not there any more.")?;
    let mut entry = Entry {
        kind: Kind::Picture,
        taken,
        width,
        height,
        ..Entry::default()
    };
    entry.saved_as(file.into(), None); // as nobody has changed it, it looks like its file
    album.add(entry, None)
}

/// In pixels, from the first bytes. To read all of it would take a while, and nobody needs it here.
fn size(file: &Path) -> Option<(u32, u32)> {
    let mut start = [0; 24];
    File::open(file).ok()?.read_exact(&mut start).ok()?;
    let rest = start.strip_prefix(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")?;
    let (width, height) = rest.split_first_chunk()?;
    let height = height.first_chunk()?;
    Some((u32::from_be_bytes(*width), u32::from_be_bytes(*height)))
}
