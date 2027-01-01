//! How long the library takes. These tests only measure, and the numbers say something on the computer where they ran.

use super::*;
use openctrl_core::taking::Taken;
use std::time::{Duration, Instant};

/// A page with many edges and soft places, because one color alone packs much too well.
fn display() -> Taken {
    let (width, height) = (3840, 2160);
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let is_letter = (x / 3 + y / 5) * 7 % 11 < 4 && y / 24 % 2 == 0 && x % 1200 > 300;
            let soft = (x * 90 / width) as u8;
            let gray = if is_letter { 40 } else { 250 - soft / 3 };
            rgba.extend([gray, gray.saturating_sub(soft / 9), gray, 255]);
        }
    }
    Taken {
        width,
        height,
        rgba,
        ..taken()
    }
}

/// The middle one of five.
fn time<T>(name: &str, mut work: impl FnMut() -> T) -> T {
    let mut times = Vec::new();
    let mut last = None;
    for _ in 0..5 {
        let start = Instant::now();
        last = Some(work());
        times.push(start.elapsed());
    }
    times.sort();
    println!("{name:<44} {:>7.1} ms", times[2].as_secs_f64() * 1000.0);
    last.unwrap()
}

#[test]
#[ignore = "measures, and proves nothing"]
fn a_whole_display() {
    let room = Room::new("speed");
    let store = room.store();
    let taken = display();
    let id = time("keep 3840 x 2160", || store.keep(&taken).unwrap());
    let sheet = time("open it after a start", || room.store().open(&id).unwrap());
    time("open it while it is known", || store.open(&id).unwrap());
    let marked = Sheet {
        marks: vec![arrow(1), cover(2)],
        ..sheet.clone()
    };
    let left = Left::drawn(marked, &letters(), |_| None);
    time("leave it with two marks", || {
        store.leave(&id, &left).unwrap()
    });
    time("the finished one with them", || {
        store.finished(&id).unwrap()
    });
    let cropped = || {
        let mut ground = (*sheet.ground).clone();
        let changed = Instant::now().elapsed().subsec_nanos() as u8;
        ground.data_mut()[0] = changed;
        let ground = Arc::new(ground);
        store.leave(
            &id,
            &Left {
                sheet: Sheet {
                    ground,
                    ..sheet.clone()
                },
                ..left.clone()
            },
        )
    };
    time("leave it with a changed ground", cropped).unwrap();
    time("save it as a PNG", || {
        store
            .save(Some(&id), &left.finished, &SaveAs::default())
            .unwrap()
    });
    let bytes: usize = room.kept().iter().map(|(_, bytes)| bytes.len()).sum();
    println!("the folder has {} KB", bytes / 1000);
}

#[test]
#[ignore = "measures, and proves nothing"]
fn ten_thousand() {
    let room = Room::new("speed-many");
    let mut store = room.store();
    // As it is for people.
    store.library = Arc::new(Library::new(
        room.folder.join("pictures"),
        Duration::from_secs(2),
    ));
    let first = store.keep(&taken()).unwrap().to_string();
    let album = room.folder.join("pictures");
    let entry = fs::read(album.join(format!("{first}.json"))).unwrap();
    let small = fs::read(album.join("small").join(&first)).unwrap();
    let mut ids = Vec::new();
    for number in 0..10_000 {
        let id = Id::read(&format!("20270101-104207-{}", number + 2)).unwrap();
        fs::write(album.join(format!("{id}.json")), &entry).unwrap();
        fs::write(album.join("small").join(id.to_string()), &small).unwrap();
        ids.push(id);
    }
    let all = time("find all after a start", || {
        room.store().search(&Search::default()).unwrap().len()
    });
    assert_eq!(all, 10_001);
    time("find all once more", || {
        store.search(&Search::default()).unwrap()
    });
    time("count them", || store.counts().unwrap());
    let mut from = 0;
    time("60 small pictures", || {
        from += 60;
        ids[from..from + 60]
            .iter()
            .filter_map(|id| store.small(id))
            .count()
    });
    time("the same 60 once more", || {
        ids[from..from + 60]
            .iter()
            .filter_map(|id| store.small(id))
            .count()
    });
}
