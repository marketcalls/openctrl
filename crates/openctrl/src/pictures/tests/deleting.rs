use super::*;
use openctrl_core::private_file::rename;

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
        let told = store.delete(&ids[..2]).unwrap();
        assert!(told.starts_with("2 pictures"), "{told}");
        assert_eq!(shown(&store), ids[2..]);
        assert_eq!(room.desk.screenshots().len(), 1);
        assert_eq!(names(&room.desk.place("Trash")).len(), 2);
        assert!(store.small(&ids[0]).is_none());
        assert!(store.delete(&ids[2..]).unwrap().starts_with("The picture"));
        // The last step first.
        store.bring_back().unwrap();
        assert_eq!(shown(&store), ids[2..]);
        store.bring_back().unwrap();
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
        is_plain(&store.bring_back().unwrap_err());
        assert!(names(&room.folder.join("pictures").join("deleted")).is_empty());
    }
}

/// "Picture 2" is open in another app on Windows.
#[test]
fn what_the_trash_does_not_take_stays_as_a_whole() {
    let room = Room::new("stays");
    let store = room.store();
    let ids = three(&store);
    *room.desk.stays.lock().unwrap() = Some("2");
    let told = store.delete(&ids).unwrap();
    assert!(told.starts_with("2 pictures"), "{told}");
    assert!(
        told.contains("open") && told.contains("say it again"),
        "{told}"
    );
    assert_eq!(shown(&store), [ids[1].clone()]);
    assert!(store.open(&ids[1]).is_ok() && store.small(&ids[1]).is_some());
    is_plain(&store.delete(&ids[1..2]).unwrap_err());
    store.bring_back().unwrap();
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
    store.delete(&all).unwrap();
    assert!(shown(&store).is_empty());
    store.bring_back().unwrap();
    assert_eq!(shown(&store).len(), 4);
    assert!(store.is_gone(&ids[0]) && !store.is_gone(&never));
    assert!(store.open(&never).is_ok());
}

/// Somebody emptied the trash, and it takes no copy.
#[test]
fn a_file_that_cannot_come_back_is_said_and_the_picture_comes_back() {
    let room = Room::new("no-file");
    let store = room.store();
    let ids = three(&store);
    store.delete(&ids[..1]).unwrap();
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
    let told = store.bring_back().unwrap();
    assert!(told.contains("its file is not"), "{told}");
    assert_eq!(shown(&store), ids);
    assert!(store.open(&ids[0]).is_ok());
}

#[test]
fn what_cannot_come_back_now_can_be_tried_again() {
    let room = Room::new("try-again");
    let store = room.store();
    let ids = three(&store);
    store.delete(&ids).unwrap();
    // Nothing can be written there for a moment.
    let album = room.folder.join("pictures");
    let aside = room.folder.join("aside");
    rename(&album.join("originals"), &aside).unwrap();
    fs::write(album.join("originals"), b"").unwrap();
    is_plain(&store.bring_back().unwrap_err());
    fs::remove_file(album.join("originals")).unwrap();
    rename(&aside, &album.join("originals")).unwrap();
    store.bring_back().unwrap();
    assert_eq!(shown(&store), ids);
    assert_eq!(room.desk.screenshots().len(), 3);
}

#[test]
fn nothing_of_it_is_left_when_openctrl_ends() {
    let room = Room::new("ends");
    let store = room.store();
    let ids = three(&store);
    store.delete(&ids).unwrap();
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
    is_plain(&store.bring_back().unwrap_err());
    is_plain(&store.delete(&ids).unwrap_err());
    is_plain(&store.delete(&[]).unwrap_err());
}
