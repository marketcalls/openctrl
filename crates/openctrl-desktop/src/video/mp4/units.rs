//! The units of H.264. An encoder puts a mark before each of them, and in a file their length stands there instead.

/// How pictures are to be read: two small units that the file keeps in its list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sets {
    pub sequence: Vec<u8>,
    pub picture: Vec<u8>,
}

impl Sets {
    /// From what the encoder says about its pictures, or from a picture itself.
    pub fn of(data: &[u8]) -> Option<Sets> {
        sorted(data).sets
    }
}

pub(super) struct Picture {
    pub sets: Option<Sets>,
    /// Without the sets, as it stands in the file.
    pub data: Vec<u8>,
    pub is_key: bool,
}

const KEY: u8 = 5;
const SEQUENCE: u8 = 7;
const PICTURE: u8 = 8;
/// Only says where a picture begins, which the file knows.
const BORDER: u8 = 9;

pub(super) fn sorted(data: &[u8]) -> Picture {
    let (mut sequence, mut picture) = (None, None);
    let mut all = Picture {
        sets: None,
        data: Vec::with_capacity(data.len() + 16),
        is_key: false,
    };
    for unit in units(data) {
        match unit[0] & 0x1f {
            // One that is too short says nothing.
            SEQUENCE if unit.len() > 4 => sequence = sequence.or(Some(unit)),
            PICTURE => picture = picture.or(Some(unit)),
            SEQUENCE | BORDER => {}
            kind => {
                all.is_key |= kind == KEY;
                all.data.extend((unit.len() as u32).to_be_bytes());
                all.data.extend(unit);
            }
        }
    }
    all.sets = sequence.zip(picture).map(|(sequence, picture)| Sets {
        sequence: sequence.to_vec(),
        picture: picture.to_vec(),
    });
    all
}

/// What lies between the marks, which are two or three zeros and a one. Never empty.
fn units(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = after_mark(data);
    std::iter::from_fn(move || {
        let data = rest?;
        let end = data.windows(3).position(|it| it == [0, 0, 1]);
        rest = end.and_then(|end| data.get(end + 3..));
        let unit = &data[..end.unwrap_or(data.len())];
        // A unit never ends with a zero, so these belong to the next mark.
        let length = unit.iter().rposition(|it| *it != 0).map_or(0, |it| it + 1);
        Some(&unit[..length])
    })
    .filter(|it| !it.is_empty())
}

fn after_mark(data: &[u8]) -> Option<&[u8]> {
    let mark = data.windows(3).position(|it| it == [0, 0, 1])?;
    data.get(mark + 3..)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_become_lengths_and_the_sets_are_taken_out() {
        let mut data = vec![0, 0, 0, 1, 9, 0x10];
        data.extend([0, 0, 0, 1, 0x67, 100, 0, 40, 1, 2]);
        data.extend([0, 0, 0, 1, 0x68, 7]);
        data.extend([0, 0, 1, 0x65, 1, 0, 0, 3, 1, 0, 0]);
        data.extend([0, 0, 1, 0x65, 4]);
        let picture = sorted(&data);
        assert!(picture.is_key);
        // The zeros at its end belong to the next mark, and those inside of it do not.
        assert_eq!(picture.data[..10], [0, 0, 0, 6, 0x65, 1, 0, 0, 3, 1]);
        assert_eq!(picture.data[10..], [0, 0, 0, 2, 0x65, 4]);
        let sets = picture.sets.unwrap();
        assert_eq!(sets.sequence, [0x67, 100, 0, 40, 1, 2]);
        assert_eq!(sets.picture, [0x68, 7]);
        assert_eq!(Sets::of(&data), Some(sets));
    }

    #[test]
    fn nonsense_is_no_picture() {
        for data in [
            &[][..],
            &[0, 0, 1],
            &[0, 0],
            &[1, 2, 3, 4],
            &[0; 50],
            &[0, 0, 0, 1, 0, 0, 0, 1],
        ] {
            let picture = sorted(data);
            assert!(
                picture.data.is_empty() && !picture.is_key && picture.sets.is_none(),
                "{data:?}"
            );
        }
        // A set that is cut off
        assert_eq!(Sets::of(&[0, 0, 1, 0x67, 1, 0, 0, 1, 0x68, 2]), None);
    }
}
