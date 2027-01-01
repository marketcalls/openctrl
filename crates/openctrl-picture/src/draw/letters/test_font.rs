//! A font for tests, made here so that they do not depend on the fonts of a computer. Every letter is a box, 600 wide with its free
//! side, of 1000, which reaches from its line 700 up. So the width of words can be counted in the head.

use super::Letters;

/// How wide a letter is, as a part of its size.
pub const WIDE: f32 = 0.6;
/// The box of a letter in it.
pub const BOX: f32 = 0.5;
pub const TALL: f32 = 0.7;

const FIRST: u16 = 0x20;
const LAST: u16 = 0x7e;

/// "Plain" has only usual letters, and "Strong" also has bold ones.
pub fn letters() -> Letters {
    Letters::only(vec![
        font("Plain", 400),
        font("Strong", 400),
        font("Strong", 700),
    ])
}

pub fn font(family: &str, weight: u16) -> Vec<u8> {
    let signs = LAST - FIRST + 2;
    // One contour with four corners, and one without any for the blank and for what is missing.
    let sign = Bytes::default()
        .shorts(&[1, 0, 0, 500, 700])
        .shorts(&[3, 0])
        .bytes(&[1, 1, 1, 1])
        .shorts(&[0, 0, 500, 0, 0, 700, 0, -700])
        .0;
    let (mut places, mut shapes) = (Bytes::default(), Vec::new());
    for at in 0..signs {
        places = places.longs(&[shapes.len() as u32]);
        if at > 1 {
            shapes.extend(&sign);
        }
    }
    places = places.longs(&[shapes.len() as u32]);
    let widths: Vec<i16> = (0..signs).flat_map(|_| [600, 0]).collect();
    let head = Bytes::default()
        .longs(&[0x0001_0000, 0x0001_0000, 0, 0x5f0f_3cf5])
        .shorts(&[0, 1000])
        .longs(&[0; 4])
        .shorts(&[0, 0, 500, 700, 0, 8, 2, 1, 0]);
    let lines = Bytes::default()
        .longs(&[0x0001_0000])
        .shorts(&[800, -200, 0, 600, 0, 0, 500, 1, 0, 0, 0, 0, 0, 0, 0])
        .shorts(&[signs as i16]);
    let most = Bytes::default().longs(&[0x0001_0000]).shorts(&[
        signs as i16,
        4,
        1,
        0,
        0,
        1,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
    ]);
    let codes = Bytes::default().shorts(&[0, 1, 3, 10]).longs(&[
        12,
        0x000c_0000,
        28,
        0,
        1,
        u32::from(FIRST),
        u32::from(LAST),
        1,
    ]);
    let mut system = Bytes::default()
        .shorts(&[4, 600, weight as i16, 5, 0])
        .shorts(&[0; 11]);
    system = system.shorts(&[0; 5]).longs(&[1, 0, 0, 0, 0]);
    system = system.shorts(&[0, 0, 0x40, FIRST as i16, LAST as i16]);
    system = system.shorts(&[800, -200, 0, 800, 200]).longs(&[1, 0]);
    system = system.shorts(&[500, 700, 0, 32, 1]);
    let post = Bytes::default()
        .longs(&[0x0003_0000, 0])
        .shorts(&[-100, 50])
        .longs(&[0; 5]);
    assemble(&[
        (*b"OS/2", system.0),
        (*b"cmap", codes.0),
        (*b"glyf", shapes),
        (*b"head", head.0),
        (*b"hhea", lines.0),
        (*b"hmtx", Bytes::default().shorts(&widths).0),
        (*b"loca", places.0),
        (*b"maxp", most.0),
        (*b"name", names(family)),
        (*b"post", post.0),
    ])
}

fn names(family: &str) -> Vec<u8> {
    let words: Vec<u8> = family.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let length = words.len() as i16;
    let mut table = Bytes::default().shorts(&[0, 4, 6 + 4 * 12]);
    for id in [1, 2, 4, 6] {
        table = table.shorts(&[3, 1, 0x409, id, length, 0]);
    }
    table.bytes(&words).0
}

/// The list of the tables and then each of them, beginning at every fourth byte.
fn assemble(tables: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let count = tables.len();
    let mut file = Bytes::default()
        .longs(&[0x0001_0000])
        .shorts(&[count as i16, 128, 3, 32]);
    let mut at = 12 + 16 * count;
    for (name, table) in tables {
        file = file.bytes(name);
        file = file.longs(&[0, at as u32, table.len() as u32]);
        at += table.len().next_multiple_of(4);
    }
    for (_, table) in tables {
        file = file.bytes(table);
        file.0.resize(file.0.len().next_multiple_of(4), 0);
    }
    file.0
}

#[derive(Default)]
struct Bytes(Vec<u8>);

impl Bytes {
    fn bytes(mut self, bytes: &[u8]) -> Bytes {
        self.0.extend(bytes);
        self
    }

    fn shorts(mut self, numbers: &[i16]) -> Bytes {
        self.0
            .extend(numbers.iter().flat_map(|one| one.to_be_bytes()));
        self
    }

    fn longs(mut self, numbers: &[u32]) -> Bytes {
        self.0
            .extend(numbers.iter().flat_map(|one| one.to_be_bytes()));
        self
    }
}
