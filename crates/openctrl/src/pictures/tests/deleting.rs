use super::super::deleted::MOST;
use super::*;
use openctrl_core::private_file::rename;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const A_LONG_TIME: Duration = Duration::from_secs(60);

/// The newest first, each with its file.
fn three(store: &Store) -> Vec<Id> {
    let ids = [3, 2, 1].map(|minute| {
        let id = store.keep(&taken_at(minute, "one")).unwrap();
        let name = Some(format!("picture {minute}"));
        let how = SaveAs { name, format: None };
        let finished = store.finished(&id).unwrap();
        store.save(Some(&id), &finished, &how).unwrap();
        id
    });
    ids.into()
}

fn shown(store: &Store) -> Vec<Id> {
    let cards = store.search(&Search::default()).unwrap();
    cards.into_iter().map(|card| card.id).collect()
}

#[test]
fn several_go_at_once_and_come_back_at_once() {
    for is_closed in [false, true] {
        let room = Room::new(&format!("delete-{is_closed}"));
        *room.desk.trash_is_closed.lock().unwrap() = is_closed;
        let store = room.store();
        let ids = three(&store);
        let sheet = store.open(&ids[1]).unwrap();
        let marks = vec![arrow(1)];
        leave(&store, &ids[1], Sheet { marks, ..sheet });
        store.add_words(&ids[..1], &["cabin".into()]).unwrap();
        let before = (
            store.search(&Search::default()).unwrap(),
            room.desk.screenshots(),
        );
        let two = store.delete(&ids[..2]).unwrap();
        assert!(two.told.starts_with("2 pictures"), "{}", two.told);
        assert_eq!(shown(&store), ids[2..]);
        assert_eq!(room.desk.screenshots().len(), 1);
        assert_eq!(names(&room.desk.place("Trash")).len(), 2);
        assert!(store.small(&ids[0]).is_none());
        let one = store.delete(&ids[2..]).unwrap();
        assert!(one.told.starts_with("The picture"), "{}", one.told);
        // In any order, and only what belongs to it.
        comes_back(&store, two.number);
        assert_eq!(shown(&store), ids[..2]);
        comes_back(&store, one.number);
        let after = (
            store.search(&Search::default()).unwrap(),
            room.desk.screenshots(),
        );
        assert_eq!(after, before);
        for store in [&store, &room.store()] {
            assert_eq!(store.open(&ids[1]).unwrap().marks.len(), 1);
            assert!(
                ids.iter()
                    .all(|id| store.small(id).is_some() && !store.is_gone(id))
            );
        }
        is_too_late(&store, one.number);
        assert!(names(&room.folder.join("pictures").join("deleted")).is_empty());
    }
}

/// Everything of it, and there is nothing left to do.
#[track_caller]
fn comes_back(store: &Store, number: u64) -> String {
    let back = store.bring_back(number);
    assert!(!back.is_left, "{back:?}");
    back.told.unwrap()
}

#[track_caller]
fn is_too_late(store: &Store, number: u64) {
    let back = store.bring_back(number);
    assert!(!back.is_left, "nobody has to try it again");
    is_plain(&back.told.unwrap_err());
}

/// Whoever still has the number of an old one may ask for it, and gets no other in its place.
#[test]
fn what_was_deleted_long_ago_is_told_and_takes_nothing_with_it() {
    let room = Room::new("long-ago");
    let store = room.store();
    let keep = || store.keep(&taken()).unwrap();
    let numbers: Vec<_> = (0..=MOST)
        .map(|_| store.delete(&[keep()]).unwrap().number)
        .collect();
    is_too_late(&store, numbers[0]);
    assert!(shown(&store).is_empty());
    for number in &numbers[1..] {
        comes_back(&store, *number);
    }
    assert_eq!(shown(&store).len(), MOST);
}

/// "Picture 2" is open in another app on Windows.
#[test]
fn what_the_trash_does_not_take_stays_as_a_whole() {
    let room = Room::new("stays");
    let store = room.store();
    let ids = three(&store);
    *room.desk.stays.lock().unwrap() = Some("2");
    let Deletion { number, told } = store.delete(&ids).unwrap();
    assert!(told.starts_with("2 pictures"), "{told}");
    assert!(
        told.contains("open") && told.contains("say it again"),
        "{told}"
    );
    assert_eq!(shown(&store), [ids[1].clone()]);
    assert!(store.open(&ids[1]).is_ok() && store.small(&ids[1]).is_some());
    is_plain(&store.delete(&ids[1..2]).unwrap_err());
    comes_back(&store, number);
    assert_eq!(shown(&store), ids, "the one that stayed was no step");
}

#[test]
fn a_file_that_is_gone_or_never_was_is_no_trouble() {
    let room = Room::new("gone-file");
    let store = room.store();
    let ids = three(&store);
    let never = store.keep(&taken_at(9, "nine")).unwrap();
    for name in room.desk.screenshots() {
        fs::remove_file(room.desk.place("Screenshots").join(name)).unwrap();
    }
    let all = [&ids[..], std::slice::from_ref(&never)].concat();
    let number = store.delete(&all).unwrap().number;
    assert!(shown(&store).is_empty());
    comes_back(&store, number);
    assert_eq!(shown(&store).len(), 4);
    assert!(
        store
            .show_in_folder(&ids[0])
            .unwrap_err()
            .contains("moved or deleted")
    );
    assert!(
        !store.is_gone(&ids[0]) && !store.is_gone(&never),
        "the original is here"
    );
    assert!(store.open(&never).is_ok());
}

/// Somebody emptied the trash, and it takes no copy.
#[test]
fn a_file_that_cannot_come_back_is_said_and_the_picture_comes_back() {
    let room = Room::new("no-file");
    let store = room.store();
    let ids = three(&store);
    let number = store.delete(&ids[..1]).unwrap().number;
    for place in [
        room.desk.place("Trash"),
        room.folder.join("pictures").join("deleted"),
    ] {
        for name in names(&place) {
            let file = place.join(name);
            let _ = fs::remove_file(&file);
            let _ = fs::remove_file(file.join("file"));
        }
    }
    let told = comes_back(&store, number);
    assert!(told.contains("its file is not"), "{told}");
    assert_eq!(shown(&store), ids);
    assert!(store.open(&ids[0]).is_ok());
}

#[test]
fn what_cannot_come_back_now_can_be_tried_again() {
    let room = Room::new("try-again");
    let store = room.store();
    let ids = three(&store);
    let number = store.delete(&ids).unwrap().number;
    // Nothing can be written there for a moment.
    let album = room.folder.join("pictures");
    let aside = room.folder.join("aside");
    rename(&album.join("originals"), &aside).unwrap();
    fs::write(album.join("originals"), b"").unwrap();
    let back = store.bring_back(number);
    assert!(back.is_left);
    is_plain(&back.told.unwrap_err());
    fs::remove_file(album.join("originals")).unwrap();
    rename(&aside, &album.join("originals")).unwrap();
    comes_back(&store, number);
    assert_eq!(shown(&store), ids);
    assert_eq!(room.desk.screenshots().len(), 3);
}

#[test]
fn nothing_of_it_is_left_when_openctrl_ends() {
    let room = Room::new("ends");
    let store = room.store();
    let ids = three(&store);
    let number = store.delete(&ids).unwrap().number;
    store.ends();
    assert_eq!(room.desk.did(), ["give back"]);
    assert!(names(&room.folder.join("pictures").join("deleted")).is_empty());
    assert!(
        !room
            .kept()
            .iter()
            .any(|(name, _)| name.contains("original"))
    );
    assert_eq!(
        names(&room.desk.place("Trash")).len(),
        3,
        "that is the person's"
    );
    is_too_late(&store, number);
    is_plain(&store.delete(&ids).unwrap_err());
    is_plain(&store.delete(&[]).unwrap_err());
}

/// Such as a disk that is not connected now. Nobody may believe that the file is deleted.
#[test]
fn a_file_out_of_reach_is_not_said_to_be_deleted() {
    let room = Room::new("out-of-reach");
    let store = room.store();
    let ids = three(&store);
    let (folder, elsewhere) = (
        room.desk.place("Screenshots"),
        room.folder.join("unplugged"),
    );
    rename(&folder, &elsewhere).unwrap();
    assert!(!store.is_gone(&ids[0]), "nobody knows that");
    let why = store.show_in_folder(&ids[0]).unwrap_err();
    assert!(
        why.contains("“Screenshots”") && why.contains("disk"),
        "{why}"
    );

    let Deletion { number, told } = store.delete(&ids[..1]).unwrap();
    assert!(
        told.starts_with("It is out of") && told.contains("“picture 3.png” is not deleted"),
        "{told}"
    );
    assert_eq!(shown(&store).len(), 2, "it is out of the pictures");
    rename(&elsewhere, &folder).unwrap();
    comes_back(&store, number);
    assert_eq!(shown(&store), ids);
    assert!(store.show_in_folder(&ids[0]).is_ok());

    rename(&folder, &elsewhere).unwrap();
    let told = store.delete(&ids).unwrap().told;
    assert!(
        told.contains("picture 3.png") && told.contains("2 more"),
        "{told}"
    );
}

/// Such as a stick, or a folder on the network. It would stand in the library for ever.
#[test]
fn a_picture_on_a_disk_without_a_trash_leaves_the_library() {
    let room = Room::new("no-trash");
    let store = room.store();
    let ids = three(&store);
    *room.desk.no_trash.lock().unwrap() = true;
    let Deletion { number, told } = store.delete(&ids[..1]).unwrap();
    assert!(
        told.contains("still in the folder “Screenshots”") && !told.contains("deleted"),
        "{told}"
    );
    assert_eq!(shown(&store).len(), 2);
    assert_eq!(
        room.desk.screenshots().len(),
        3,
        "nobody deletes it for good"
    );
    comes_back(&store, number);
    assert_eq!(shown(&store), ids);
    assert!(store.show_in_folder(&ids[0]).is_ok());
}

/// A folder on the network can take for ever. Nobody waits for it who does not need it, and the person not for ever either.
#[test]
fn a_disk_that_does_not_answer_stops_nobody() {
    let room = Room::new("no-answer");
    let store = Arc::new(room.store());
    let ids = three(&store);
    store.forget_original(&ids[..1]).unwrap();
    let hangs = room.desk.disk.lock().unwrap();
    let (send, done) = mpsc::channel();
    let (other, id) = (store.clone(), ids[0].clone());
    let asks = thread::spawn(move || {
        let _ = send.send(other.is_gone(&id));
    });
    assert_eq!(shown(&store), ids, "others go on meanwhile");
    store.keep(&taken_at(9, "nine")).unwrap();
    assert_eq!(
        done.recv_timeout(A_LONG_TIME),
        Ok(false),
        "nobody knows that"
    );
    asks.join().unwrap();
    is_plain(&store.show_in_folder(&ids[1]).unwrap_err());
    drop(hangs);
    let until = Instant::now() + A_LONG_TIME;
    while store.show_in_folder(&ids[1]).is_err() {
        assert!(Instant::now() < until, "it answers again");
        thread::sleep(Duration::from_millis(5));
    }
}
