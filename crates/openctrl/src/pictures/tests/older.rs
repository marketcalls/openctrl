//! A file that was saved before something was hidden. It belongs to the person and stays as it is, but openctrl never uses it in place
//! of the picture that they see.

use super::*;

const NEVER_OPENED: [i32; 6] = [2027, 7, 1, 8, 0, 0];

fn save(store: &Store, id: &Id, format: Format) {
    let how = SaveAs {
        name: None,
        format: Some(format),
    };
    store
        .save(Some(id), &store.finished(id).unwrap(), &how)
        .unwrap();
}

fn hide(store: &Store, id: &Id) {
    let sheet = store.open(id).unwrap();
    let marks = vec![cover(1)];
    leave(store, id, Sheet { marks, ..sheet });
}

/// Taken with "take a picture" and saved, or with "take a screenshot". Then something in it was hidden.
fn hidden_after_saving(room: &Room, is_screenshot: bool) -> Id {
    let store = room.store();
    let id = if is_screenshot {
        let bytes = file::png(&Sheet::of(&taken()).unwrap().ground, 2.0).unwrap();
        let file = room.file("Screenshot.png", &bytes);
        store.keep_saved(&file, taken().time).unwrap()
    } else {
        let id = store.keep(&taken()).unwrap();
        save(&store, &id, Format::Png);
        id
    };
    hide(&store, &id);
    id
}

fn half_a_year_later(room: &Room) -> Store {
    *room.desk.now.lock().unwrap() = NEVER_OPENED;
    let store = room.store();
    store.rests();
    store
}

fn original(room: &Room, id: &Id) -> std::path::PathBuf {
    let originals = room.folder.join("pictures").join("originals");
    originals.join(id.to_string())
}

#[test]
fn what_was_hidden_after_saving_stays_hidden_when_it_tidies_up() {
    for is_screenshot in [false, true] {
        let room = Room::new(&format!("older-{is_screenshot}"));
        let id = hidden_after_saving(&room, is_screenshot);
        let store = half_a_year_later(&room);
        assert!(!is_pink(&store.finished(&id).unwrap().picture));
        assert_eq!(store.open(&id).unwrap().marks.len(), 1);
        // Once the file shows it as well, the original goes after its time.
        save(&store, &id, Format::Png);
        room.store().rests();
        *room.desk.now.lock().unwrap() = [2028, 2, 1, 8, 0, 0];
        let store = room.store();
        store.rests();
        assert!(!original(&room, &id).exists());
        assert!(!is_pink(&store.finished(&id).unwrap().picture));
        assert!(store.open(&id).unwrap().marks.is_empty());
    }
}

/// The time of an original is over if the file shows the same, whatever came before, and in every format that openctrl can open.
#[test]
fn a_file_that_shows_the_same_is_enough() {
    for (number, format) in [(1, Format::Png), (2, Format::Jpeg)] {
        let room = Room::new(&format!("same-{number}"));
        let store = room.store();
        let id = store.keep(&taken()).unwrap();
        hide(&store, &id);
        save(&store, &id, format);
        // Somebody tries something, and takes it back.
        let covered = store.open(&id).unwrap();
        let mut more = covered.clone();
        more.marks.push(arrow(2));
        leave(&store, &id, more);
        leave(&store, &id, covered);
        let store = half_a_year_later(&room);
        assert!(!original(&room, &id).exists(), "{format:?}");
        assert!(!is_pink(&store.finished(&id).unwrap().picture));
    }
    // A screenshot that was only looked at, or changed and changed back.
    let room = Room::new("same-screenshot");
    let store = room.store();
    let bytes = file::png(&Sheet::of(&taken()).unwrap().ground, 2.0).unwrap();
    let file = room.file("Screenshot.png", &bytes);
    let id = store.keep_saved(&file, taken().time).unwrap();
    let plain = store.open(&id).unwrap();
    let mut more = plain.clone();
    more.marks.push(arrow(2));
    leave(&store, &id, more);
    leave(&store, &id, plain);
    let store = half_a_year_later(&room);
    assert!(!original(&room, &id).exists());
    assert!(is_pink(&store.finished(&id).unwrap().picture));
}

/// It has no original, and its second file shows the same as its first.
#[test]
fn a_screenshot_can_be_saved_once_more() {
    let room = Room::new("twice");
    let store = room.store();
    let bytes = file::png(&Sheet::of(&taken()).unwrap().ground, 2.0).unwrap();
    let file = room.file("Screenshot.png", &bytes);
    let id = store.keep_saved(&file, taken().time).unwrap();
    for format in [Format::Pdf, Format::Jpeg, Format::Png] {
        save(&store, &id, format);
        assert!(is_pink(&store.finished(&id).unwrap().picture), "{format:?}");
    }
    assert!(store.open(&id).unwrap().marks.is_empty());
}

/// Somebody cleaned up in the folder of openctrl, or all originals together needed too much room.
#[test]
fn without_the_original_an_older_file_is_not_handed_out() {
    let room = Room::new("older-gone");
    let id = hidden_after_saving(&room, false);
    fs::remove_dir_all(original(&room, &id)).unwrap();
    let store = room.store();
    for why in [store.finished(&id).err(), store.open(&id).err()] {
        let why = why.expect("the file shows what is hidden");
        is_plain(&why);
        assert!(why.contains("show it in its folder"), "{why}");
    }
    assert!(!is_pink(&store.small(&id).unwrap()));
    store
        .library
        .with(|album| album.keep_small(&id, None))
        .unwrap();
    assert!(room.store().small(&id).is_none());
}

#[test]
fn damaged_or_newer_marks_never_lead_to_an_older_file() {
    let room = Room::new("older-damaged");
    let id = hidden_after_saving(&room, false);
    let marks = original(&room, &id).join("marks");
    let text = fs::read_to_string(&marks).unwrap();
    let newer = text.replacen("\"openctrl_picture\":2", "\"openctrl_picture\":3", 1);
    for (broken, has) in [
        (&text[..text.len() / 2], "damaged"),
        (&newer, "newer openctrl"),
    ] {
        fs::write(&marks, broken).unwrap();
        let why = room.store().finished(&id).expect_err("it shows the code");
        is_plain(&why);
        assert!(why.contains(has), "{why}");
    }
}

/// Another program holds the original for a moment. A folder in its place cannot be read on any system.
#[test]
fn an_original_that_cannot_be_read_now_is_not_one_that_is_gone() {
    for name in ["picture", "marks"] {
        let room = Room::new(&format!("older-held-{name}"));
        let id = hidden_after_saving(&room, false);
        let file = original(&room, &id).join(name);
        let bytes = fs::read(&file).unwrap();
        fs::remove_file(&file).unwrap();
        fs::create_dir(&file).unwrap();
        let store = room.store();
        for why in [
            store.finished(&id).err(),
            store.open(&id).err(),
            store.forget_original(std::slice::from_ref(&id)).err(),
        ] {
            let why = why.expect("nobody knows what is hidden in it");
            is_plain(&why);
            assert!(why.contains("again in a moment"), "{name}: {why}");
        }
        // And as soon as it can be read, it is all there.
        fs::remove_dir(&file).unwrap();
        fs::write(&file, bytes).unwrap();
        assert!(!is_pink(&store.finished(&id).unwrap().picture));
        assert_eq!(store.open(&id).unwrap().marks.len(), 1);
    }
}
