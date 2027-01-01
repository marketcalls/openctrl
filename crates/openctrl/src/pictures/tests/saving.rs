use super::*;
use crate::pictures::desk::in_first;
use openctrl_core::editor::{Cover, Format};
use openctrl_core::private_file::rename;
use openctrl_core::screen::Trouble;
use openctrl_desktop::keep::{Saved, Where};
use openctrl_picture::file;

fn picture() -> Arc<Pixmap> {
    Sheet::of(&taken()).unwrap().ground
}

fn how(name: Option<&str>, format: Option<Format>) -> SaveAs {
    SaveAs {
        name: name.map(Into::into),
        format,
    }
}

#[test]
fn every_format_gets_its_file_and_its_size_in_points() {
    let room = Room::new("formats");
    let store = room.store();
    let id = store.keep(&taken()).unwrap();
    let one = finished(&picture());
    let told = store.save(Some(&id), &one, &how(None, None)).unwrap();
    assert!(
        told.starts_with("Saved as “Browser 2027-01-01 at 10.42.07” in "),
        "{told}"
    );
    for (format, name) in [
        (Format::Jpeg, "Our cabin.jpg"),
        (Format::Pdf, "Our cabin.pdf"),
    ] {
        store
            .save(Some(&id), &one, &how(Some("our cabin"), Some(format)))
            .unwrap();
        let names = room.desk.screenshots();
        assert!(
            names.iter().any(|it| it.eq_ignore_ascii_case(name)),
            "{names:?}"
        );
    }
    let bytes = |ending: &str| {
        let names = room.desk.screenshots();
        let name = names.iter().find(|it| it.ends_with(ending)).unwrap();
        fs::read(room.desk.place("Screenshots").join(name)).unwrap()
    };
    assert_eq!(file::scale(&bytes("png")), 2.0);
    assert_eq!(file::scale(&bytes("jpg")), 2.0);
    assert_eq!(
        file::read(&bytes("png")).unwrap().data(),
        one.picture.data()
    );
    assert!(bytes("pdf").starts_with(b"%PDF"));
    // A PDF cannot be opened in the editor, so the library goes on knowing the picture.
    let card = &store.search(&Search::default()).unwrap()[0];
    assert!(card.is_saved && card.name.eq_ignore_ascii_case("our cabin"));
    store.show_in_folder(&id).unwrap();
    assert!(room.desk.did()[0].ends_with(".jpg"));
}

#[test]
fn the_same_picture_twice_is_two_files_and_the_person_hears_it() {
    let room = Room::new("twice");
    let store = room.store();
    let id = store.keep(&taken()).unwrap();
    let one = finished(&picture());
    store.save(Some(&id), &one, &SaveAs::default()).unwrap();
    let told = store.save(Some(&id), &one, &SaveAs::default()).unwrap();
    assert!(told.contains("was there already"), "{told}");
    assert_eq!(room.desk.screenshots().len(), 2);
    assert!(
        store.search(&Search::default()).unwrap()[0]
            .name
            .ends_with("(2)")
    );
    // One that is not in the library is saved all the same.
    store.save(None, &one, &how(Some("other"), None)).unwrap();
    assert_eq!(room.desk.screenshots().len(), 3);
}

#[test]
fn a_picture_with_another_name_is_found_again() {
    let room = Room::new("renamed");
    let store = room.store();
    let id = store.keep(&taken()).unwrap();
    store
        .save(Some(&id), &finished(&picture()), &how(Some("one"), None))
        .unwrap();
    let place = room.desk.place("Screenshots");
    let old = place.join(&room.desk.screenshots()[0]);
    rename(&old, &place.join("Trip.png")).unwrap();
    assert!(!store.is_gone(&id));
    store.show_in_folder(&id).unwrap();
    assert_eq!(room.desk.did(), ["show Trip.png"]);
}

#[test]
fn nothing_is_lost_if_it_cannot_be_saved() {
    let room = Room::new("unsaved");
    let store = room.store();
    let id = store.keep(&taken()).unwrap();
    is_plain(&store.show_in_folder(&id).unwrap_err());
    fs::remove_dir_all(room.desk.place("Screenshots")).unwrap();
    let why = store.save(Some(&id), &finished(&picture()), &SaveAs::default());
    assert!(why.unwrap_err().contains("still here"));
    assert!(!store.search(&Search::default()).unwrap()[0].is_saved);
    assert!(store.open(&id).is_ok());
}

#[test]
fn another_folder_takes_it_if_the_first_one_does_not() {
    let places = [Where::Screenshots, Where::Path("other".into())];
    let saved = || Saved {
        file: "one.png".into(),
        told: "Saved as “one” in Pictures".into(),
    };
    assert_eq!(in_first(&places, |_| Ok(saved())), Ok(saved()));
    let second = in_first(&places, |place| match place {
        Where::Screenshots => Err(Trouble::Failed("It is closed.".into())),
        _ => Ok(saved()),
    });
    let told = second.unwrap().told;
    assert!(told.starts_with("Saved as “one” in Pictures\n"), "{told}");
    let mut tries = 0;
    let none = in_first(&places, |_| {
        tries += 1;
        Err(Trouble::Failed(format!("Try {tries}.")))
    });
    assert_eq!((none, tries), (Err(Trouble::Failed("Try 1.".into())), 2));
}

#[test]
fn a_copy_and_a_sheet_of_paper_are_the_finished_picture() {
    let room = Room::new("copy");
    let store = room.store();
    let one = finished(&picture());
    assert_eq!(store.copy(&one), Ok("Copied".into()));
    let copied = room.desk.last.lock().unwrap().clone();
    assert_eq!(file::read(&copied).unwrap().data(), one.picture.data());
    assert_eq!(file::scale(&copied), 2.0);
    assert_eq!(store.copy_words("Code 4711"), Ok("Copied".into()));
    is_plain(&store.copy_words(" \n").unwrap_err());
    assert!(store.print(&one, &Signal::default()).is_ok());
    let print = "print Browser 2027-01-01 at 10.42.07";
    assert_eq!(room.desk.did(), ["copy", "copy words Code 4711", print]);
}

#[test]
fn a_file_of_the_person_opens_with_its_words() {
    let room = Room::new("open");
    let store = room.store();
    room.desk.words.lock().unwrap().extend(["Dear", "Mara"]);
    let png = file::png(&picture(), 2.0).unwrap();
    let sheet = store.open_file(&room.file("The lake.png", &png)).unwrap();
    assert_eq!(sheet.ground.data(), picture().data());
    assert_eq!((sheet.scale, sheet.words().as_str()), (2.0, "Dear\nMara"));
    assert_eq!(sheet.about.title, "The lake");
    assert!(sheet.about.taken[0] >= 2026, "when the file was written");
    let jpeg = file::jpeg(&picture(), 90, 1.0).unwrap();
    let sheet = store.open_file(&room.file("lake.JPG", &jpeg)).unwrap();
    assert_eq!((sheet.ground.width(), sheet.scale), (200, 1.0));
    // It is no picture that openctrl took.
    assert_eq!(store.search(&Search::default()).unwrap(), []);
    assert!(!room.folder.exists());
}

/// What was read is not the same as what nobody could read: then openctrl never says that it has hidden all of it.
#[test]
fn a_picture_beside_another_one_brings_the_words_that_can_be_seen() {
    let room = Room::new("neighbor");
    let store = room.store();
    room.desk.words.lock().unwrap().extend(["Dear", "Mara"]);
    let names = |it: Neighbor| -> Option<Vec<String>> {
        let things = it.things?;
        Some(things.iter().map(|thing| thing.name.clone()).collect())
    };
    let png = file::png(&picture(), 2.0).unwrap();
    let file = room.file("The lake.png", &png);
    let one = finished(&picture());
    let both = || {
        [
            store.neighbor(&one),
            store.neighbor_from_file(&file).unwrap(),
        ]
    };
    for other in both() {
        assert_eq!((other.scale, other.picture.width()), (2.0, 200));
        assert_eq!(names(other).unwrap(), ["Dear", "Mara"]);
    }
    // The system could read a word through a weak blur, but the person has hidden it.
    let id = store.keep(&taken()).unwrap();
    let mut blurred = Mark::clone(&mark(1, Put::Hide(vec![area(2.0, 22.0, 44.0, 20.0)])));
    (blurred.style.cover, blurred.style.strength) = (Cover::Blur, 1.0);
    let mut sheet = store.open(&id).unwrap();
    sheet.marks = vec![Arc::new(blurred)];
    leave(&store, &id, sheet);
    let other = store.neighbor(&store.finished(&id).unwrap());
    assert_eq!(names(other).unwrap(), ["Dear"]);
    *room.desk.cannot_read.lock().unwrap() = true;
    for other in both() {
        assert_eq!(names(other), None);
    }
    let none = room.file("empty.png", b"");
    is_plain(&store.neighbor_from_file(&none).err().unwrap());
}

/// Otherwise "hide everything private" says that there is nothing, and somebody believes it.
#[test]
fn a_picture_that_nobody_could_read_says_so_for_good() {
    let room = Room::new("unread");
    let store = room.store();
    *room.desk.cannot_read.lock().unwrap() = true;
    let png = file::png(&picture(), 2.0).unwrap();
    let sheet = store.open_file(&room.file("offer.png", &png)).unwrap();
    assert!(sheet.about.unread.is_some());
    let unread = Taken {
        unread: Some("Nobody can read here.".into()),
        seen: Vec::new(),
        ..taken()
    };
    let id = store.keep(&unread).unwrap();
    *room.desk.cannot_read.lock().unwrap() = false;
    let store = room.store();
    assert_eq!(store.open(&id).unwrap().about.unread, unread.unread);
    let why = store.words(&id).unwrap_err();
    assert!(why.contains("could not read"), "{why}");
}

#[test]
fn what_is_no_picture_is_said_plainly() {
    let room = Room::new("no-picture");
    let store = room.store();
    let png = file::png(&picture(), 2.0).unwrap();
    let huge = room.file("huge.png", b"");
    let file = fs::File::options().write(true).open(&huge).unwrap();
    file.set_len(200_000_001).unwrap();
    drop(file);
    for file in [
        room.file("notes.txt", b"Dear Mara"),
        room.file("empty.png", b""),
        room.file("half.png", &png[..png.len() / 2]),
        room.file("old.gif", b"GIF89a"),
        room.desk.place("Others"),
        room.desk.place("nowhere.png"),
        huge,
    ] {
        is_plain(&store.open_file(&file).unwrap_err());
        is_plain(&store.add_own_picture(&file).unwrap_err());
    }
}

/// "Take a screenshot" saves it at once, and only then the library hears of it.
#[test]
fn a_screenshot_is_in_the_library_as_the_file_that_it_is() {
    let room = Room::new("screenshot");
    let store = room.store();
    let png = file::png(&picture(), 2.0).unwrap();
    let file = room.file("Screenshot 2027-01-01 at 10.42.07.png", &png);
    let time = [2027, 1, 1, 10, 42, 7];
    let id = store.keep_saved(&file, time).unwrap();
    let entry = store.entry(&id).unwrap();
    assert_eq!(entry.file.as_ref(), Some(&file));
    assert_eq!((entry.width, entry.height), (200, 100));
    assert_eq!(entry.taken, time);
    assert!(entry.bytes > 0 && entry.original.is_none());
    // Nobody has looked where a password is, and the person hears how to get the words.
    assert!(entry.words.is_empty());
    is_plain(&store.words(&id).unwrap_err());

    // Everything else works with it as with any other.
    let card = &store.search(&Search::default()).unwrap()[0];
    assert!(card.is_saved && !card.has_marks);
    assert!(is_pink(&store.small(&id).unwrap()));
    assert_eq!(store.finished(&id).unwrap().scale, 2.0);
    let mut sheet = store.open(&id).unwrap();
    sheet.marks = vec![cover(1)];
    leave(&store, &id, sheet);
    assert!(!is_pink(&store.finished(&id).unwrap().picture));
    let deletion = store.delete(std::slice::from_ref(&id)).unwrap();
    assert!(!file.exists());
    store.bring_back(deletion.number).told.unwrap();
    assert!(file.exists());

    // It went away in the meantime, or is no picture.
    fs::write(&file, "GIF").unwrap();
    assert!(store.keep_saved(&file, time).is_err());
    fs::remove_file(&file).unwrap();
    is_plain(&store.keep_saved(&file, time).unwrap_err());
}
