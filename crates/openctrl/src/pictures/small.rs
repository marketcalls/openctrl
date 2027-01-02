//! Small pictures for the library and for the row in the editor. Each is made once, when somebody leaves the picture, and lies on the
//! disk. Only those that were shown last are in memory.

use super::locked;
use openctrl_core::album::Id;
use openctrl_picture::{Pixmap, file};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const WIDTH: u32 = 400;
const HEIGHT: u32 = 224;
/// In bytes. About 90 of them, which is more than a large window shows.
const MOST: usize = 32 << 20;
/// Of each one, also if there is no picture.
const ENTRY: usize = 128;

/// As it is shown, and the bytes of its file.
pub fn of(picture: &Pixmap) -> Option<(Arc<Pixmap>, Vec<u8>)> {
    const QUALITY: u8 = 85;
    let small = file::small(picture, WIDTH, HEIGHT)?;
    let is_full = small.pixels().iter().all(|it| it.alpha() == 255);
    let bytes = match is_full {
        true => file::jpeg(&small, QUALITY, 1.0),
        false => file::png(&small, 1.0),
    };
    Some((Arc::new(small), bytes?))
}

#[derive(Default)]
pub struct Shown(Mutex<Kept>);

#[derive(Default)]
struct Kept {
    /// Nothing for one that could not be made, so that nobody tries it again with every look.
    all: HashMap<Id, (Option<Arc<Pixmap>>, u64)>,
    /// Counts the looks. Whoever was not looked at for the longest time goes first.
    looks: u64,
    bytes: usize,
}

impl Shown {
    pub fn get(&self, id: &Id) -> Option<Option<Arc<Pixmap>>> {
        let mut kept = locked(&self.0);
        kept.looks += 1;
        let looks = kept.looks;
        let (picture, looked) = kept.all.get_mut(id)?;
        *looked = looks;
        Some(picture.clone())
    }

    pub fn put(&self, id: &Id, picture: Option<Arc<Pixmap>>) {
        let mut kept = locked(&self.0);
        kept.take(id);
        kept.looks += 1;
        kept.bytes += size(&picture);
        let looks = kept.looks;
        kept.all.insert(id.clone(), (picture, looks));
        while kept.bytes > MOST {
            let oldest = kept.all.iter().min_by_key(|(_, (_, looked))| *looked);
            let Some(oldest) = oldest.map(|(id, _)| id.clone()) else {
                break;
            };
            kept.take(&oldest);
        }
    }

    pub fn forget(&self, id: &Id) {
        locked(&self.0).take(id);
    }

    pub fn let_go(&self) {
        *locked(&self.0) = Kept::default();
    }
}

impl Kept {
    fn take(&mut self, id: &Id) {
        if let Some((picture, _)) = self.all.remove(id) {
            self.bytes -= size(&picture);
        }
    }
}

fn size(picture: &Option<Arc<Pixmap>>) -> usize {
    ENTRY + picture.as_ref().map_or(0, |it| it.data().len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(number: usize) -> Id {
        Id::read(&format!("20270101-104207-{number}")).unwrap()
    }

    #[test]
    fn only_those_that_were_looked_at_last_stay_in_memory() {
        let shown = Shown::default();
        let picture = Arc::new(Pixmap::new(WIDTH, HEIGHT).unwrap());
        shown.put(&id(0), Some(picture.clone()));
        for number in 1..300 {
            shown.put(&id(number), Some(picture.clone()));
            assert!(shown.get(&id(0)).is_some(), "somebody looks at it");
        }
        assert!(shown.get(&id(1)).is_none());
        assert!(shown.get(&id(299)).is_some());
        let kept = locked(&shown.0);
        assert!(kept.bytes <= MOST && kept.all.len() > 50);
        drop(kept);
        for number in 0..300 {
            shown.forget(&id(number));
        }
        assert_eq!(locked(&shown.0).bytes, 0);
    }

    #[test]
    fn one_that_cannot_be_made_is_known_to_be_none() {
        let shown = Shown::default();
        assert_eq!(shown.get(&id(1)), None);
        shown.put(&id(1), None);
        assert_eq!(shown.get(&id(1)), Some(None));
        shown.let_go();
        assert_eq!(shown.get(&id(1)), None);
    }

    #[test]
    fn what_one_can_see_through_stays_so() {
        let mut picture = Pixmap::new(800, 300).unwrap();
        let (small, bytes) = of(&picture).unwrap();
        assert_eq!((small.width(), small.height()), (400, 150));
        assert_eq!(file::read(&bytes).unwrap().data(), small.data());
        picture.data_mut().fill(255);
        let (_, bytes) = of(&picture).unwrap();
        assert!(bytes.starts_with(b"\xff\xd8\xff"), "a JPEG is smaller");
    }
}
