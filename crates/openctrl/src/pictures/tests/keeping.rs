use super::*;
use openctrl_core::taking::Taken;
use openctrl_picture::{Caption, Light, SharedPicture, Watermark, Whole, file};

#[track_caller]
fn same(one: &Sheet, other: &Sheet) {
    assert_eq!(one.ground.data(), other.ground.data());
    assert_eq!((one.scale, &one.things), (other.scale, &other.things));
    assert_eq!((&one.about, &one.marks), (&other.about, &other.marks));
}

#[test]
fn what_was_taken_is_there_at_once_and_after_a_start() {
    let room = Room::new("kept");
    let id = room.store().keep(&taken()).unwrap();
    let store = room.store();
    let cards = store.search(&Search::default()).unwrap();
    let card = Card {
        id: id.clone(),
        kind: Kind::Picture,
        name: "Our cabin".into(),
        app: "Browser".into(),
        taken: [2027, 1, 1, 10, 42, 7],
        own_words: Vec::new(),
        seconds: 0.0,
        is_saved: false,
        has_marks: true,
    };
    assert_eq!(cards, [card]);
    assert_eq!((found(&store, "4711"), found(&store, "cabin")), (1, 1));
    assert_eq!(found(&store, "invoice"), 0);
    same(&store.open(&id).unwrap(), &Sheet::of(&taken()).unwrap());
    let small = store.small(&id).unwrap();
    assert_eq!((small.width(), small.height()), (200, 100));
    assert!(is_pink(&small));
    assert!(!store.is_gone(&id), "it was never saved");
    let counts = store.counts().unwrap();
    assert_eq!((counts.pictures, counts.videos), (1, 0));
    assert_eq!(counts.apps, [("Browser".into(), 1)]);
}

#[test]
fn a_picture_that_is_none_is_said() {
    let room = Room::new("none");
    let odd = Taken {
        rgba: vec![1, 2, 3],
        ..taken()
    };
    is_plain(&room.store().keep(&odd).unwrap_err());
    assert_eq!(room.store().search(&Search::default()).unwrap(), []);
}

/// Also what the marks need: a part that was cut out, a watermark, a symbol of the person, and a picture that was cropped.
#[test]
fn every_mark_is_there_again_the_next_day() {
    let room = Room::new("marks");
    let store = room.store();
    let id = store.keep(&taken()).unwrap();
    let plain = |side: u32, color: [u8; 4]| {
        let mut picture = Pixmap::new(side, side).unwrap();
        for pixel in picture.data_mut().as_chunks_mut::<4>().0 {
            *pixel = color;
        }
        Arc::new(picture)
    };
    let logo = file::png(&plain(12, [0, 128, 0, 255]), 1.0).unwrap();
    let name = store
        .add_own_picture(&room.file("Our sign.png", &logo))
        .unwrap();
    assert_eq!(name, "Our sign");
    let mut sign = (*mark(4, Put::Symbol(area(5.0, 5.0, 24.0, 24.0)))).clone();
    sign.style.symbol = Symbol::Own(name.clone());
    let mut words = (*mark(
        3,
        Put::Text {
            at: Point { x: 60.0, y: 70.0 },
            width: None,
        },
    ))
    .clone();
    (words.style.words, words.group, words.fixed) = ("Here it is".into(), Some(2), true);
    let piece = Put::Piece {
        pixels: plain(9, [20, 30, 40, 90]),
        area: area(1.0, 2.0, 9.0, 9.0),
        things: None,
    };
    let mut sheet = store.open(&id).unwrap();
    let whole = Whole {
        light: Some(Light {
            contrast: 0.25,
            ..Light::default()
        }),
        caption: Some(Caption {
            words: "In June".into(),
            ..Caption::default()
        }),
        watermark: Some(Watermark {
            picture: Some(SharedPicture(plain(7, [90, 0, 0, 90]))),
            ..Watermark::default()
        }),
        ..Whole::default()
    };
    sheet.ground = plain(150, [1, 2, 3, 255]);
    sheet.marks = vec![arrow(2), mark(9, piece), Arc::new(words), Arc::new(sign)];
    sheet.whole = whole.clone();
    leave(&store, &id, sheet.clone());
    drop(store);

    let store = room.store();
    let again = store.open(&id).unwrap();
    same(&again, &sheet);
    let logo = |sheet: &Sheet| {
        let watermark = sheet.whole.watermark.as_ref().unwrap();
        watermark.picture.as_ref().unwrap().0.data().to_vec()
    };
    assert_eq!(logo(&again), logo(&sheet));
    assert_eq!(again.whole.light, whole.light);
    assert_eq!(again.whole.caption, whole.caption);
    for word in ["here", "june"] {
        assert_eq!(found(&store, word), 1, "what they wrote on it");
    }
    // The symbol comes with the picture, also if somebody cleaned up their own ones.
    let drawn = |store: &Store| store.finished(&id).unwrap().picture.data().to_vec();
    let before = drawn(&store);
    fs::remove_dir_all(room.folder.join("own-pictures")).unwrap();
    assert_eq!(drawn(&room.store()), before);
    assert!(store.own_picture("Our sign").is_some());
    // What was taken is still there, and nothing was written twice.
    let original = || store.original(&id).unwrap().unwrap();
    same(&original(), &Sheet::of(&taken()).unwrap());
    let files = room.kept().len();
    leave(&store, &id, store.open(&id).unwrap());
    assert_eq!(room.kept().len(), files);
    // And what no mark needs any more is gone.
    leave(&store, &id, original());
    assert!(room.kept().len() < files);
    same(
        &room.store().open(&id).unwrap(),
        &Sheet::of(&taken()).unwrap(),
    );
}

/// The most important one. What is hidden may only be in the original, and that one never leaves the folder.
#[test]
fn what_is_hidden_is_nowhere_else() {
    let room = Room::new("hidden");
    let store = room.store();
    let secret = Taken {
        title: "Code 4711 for Mara".into(),
        ..taken()
    };
    let id = store.keep(&secret).unwrap();
    assert!(is_pink(&store.small(&id).unwrap()));
    let mut sheet = store.open(&id).unwrap();
    sheet.marks = vec![cover(1)];
    leave(&store, &id, sheet);
    for store in [&store, &room.store()] {
        for word in ["4711", "code", "mara"] {
            assert_eq!(found(store, word), 0, "{word}");
        }
        assert_eq!(found(store, "save"), 1);
        assert!(!is_pink(&store.small(&id).unwrap()));
        assert!(!is_pink(&store.finished(&id).unwrap().picture));
        assert_eq!(store.search(&Search::default()).unwrap()[0].name, "Browser");
    }
    let words = store.words(&id).unwrap();
    assert!(words.contains("Save") && !words.contains("4711"), "{words}");
    let finished = store.finished(&id).unwrap();
    store
        .save(Some(&id), &finished, &SaveAs::default())
        .unwrap();
    store.copy(&finished).unwrap();
    assert!(!is_pink(
        &file::read(&room.desk.last.lock().unwrap()).unwrap()
    ));
    store.print(&finished, &Signal::default()).unwrap();
    assert!(!room.desk.did().concat().contains("4711"));
    let saved = room
        .desk
        .place("Screenshots")
        .join(&room.desk.screenshots()[0]);
    assert!(!is_pink(&file::read(&fs::read(saved).unwrap()).unwrap()));
    for (name, bytes) in room.kept() {
        let text = String::from_utf8_lossy(&bytes);
        let is_original = name.contains("/originals/");
        assert!(is_original || !text.contains("4711"), "{name}");
        let picture = file::read(&bytes);
        assert!(
            is_original || !picture.is_some_and(|it| is_pink(&it)),
            "{name}"
        );
    }
    // The mark can still be taken off, until they want nothing of it to be left.
    assert!(is_pink(&store.original(&id).unwrap().unwrap().ground));
    store.forget_original(std::slice::from_ref(&id)).unwrap();
    for (name, bytes) in room.kept() {
        assert!(!String::from_utf8_lossy(&bytes).contains("4711"), "{name}");
        assert!(!name.contains("/originals/"), "{name}");
    }
    let store = room.store();
    assert!(!is_pink(&store.open(&id).unwrap().ground));
    assert!(store.original(&id).unwrap().is_none());
    assert!(!store.search(&Search::default()).unwrap()[0].has_marks);
}

/// The marks could not be written, for example because another program has the file open.
#[test]
fn what_is_hidden_is_gone_even_if_only_half_of_it_works() {
    let room = Room::new("half");
    let store = room.store();
    let id = store.keep(&taken()).unwrap();
    let sheet = store.open(&id).unwrap();
    let marks = marks_file(&room, &id);
    fs::remove_file(&marks).unwrap();
    fs::create_dir_all(marks.join("in the way")).unwrap();
    let covered = Sheet {
        marks: vec![cover(1)],
        ..sheet
    };
    let left = Left::drawn(covered, &letters(), |_| None);
    is_plain(&store.leave(&id, &left).unwrap_err());
    for store in [&store, &room.store()] {
        assert_eq!(found(store, "4711"), 0);
        assert!(!is_pink(&store.small(&id).unwrap()));
    }
    // Nothing of it was lost, and it works as soon as nothing is in the way.
    fs::remove_dir_all(&marks).unwrap();
    store.leave(&id, &left).unwrap();
    assert_eq!(room.store().open(&id).unwrap().marks.len(), 1);
}

/// The library shows a picture in the moment in which something in it is hidden.
#[test]
fn a_small_picture_never_shows_what_was_hidden_meanwhile() {
    let room = Room::new("meanwhile");
    let store = room.store();
    for round in 0..40 {
        let id = store.keep(&taken()).unwrap();
        if round % 2 == 0 {
            // It has to be made first, which takes longer.
            store.library.with(|it| it.keep_small(&id, None)).unwrap();
        }
        let sheet = store.open(&id).unwrap();
        let covered = Sheet {
            marks: vec![cover(1)],
            ..sheet
        };
        let left = Left::drawn(covered, &letters(), |_| None);
        let begin = std::sync::Barrier::new(2);
        std::thread::scope(|at_once| {
            at_once.spawn(|| {
                begin.wait();
                store.small(&id)
            });
            begin.wait();
            store.leave(&id, &left).unwrap();
        });
        assert!(!is_pink(&store.small(&id).unwrap()), "in round {round}");
        store.small.let_go();
        assert!(!is_pink(&store.small(&id).unwrap()), "on the disk");
    }
}

/// The editor keeps the picture after a pause and when it closes. Both can be on their way at the same time.
#[test]
fn an_older_state_never_takes_the_place_of_a_newer_one() {
    let room = Room::new("older");
    let store = room.store();
    let id = store.keep(&taken()).unwrap();
    let plain = store.open(&id).unwrap();
    let with = |marks| Sheet {
        marks,
        ..plain.clone()
    };
    leave(&store, &id, with(vec![arrow(1)]));
    leave(&store, &id, with(vec![arrow(1), cover(2)]));
    // This one was called before the last one, and its turn comes only now.
    store.left.store(0, Ordering::Relaxed);
    leave(&store, &id, with(vec![arrow(1)]));
    assert_eq!(store.open(&id).unwrap().marks.len(), 2);
    assert_eq!(found(&store, "4711"), 0);
}

/// Somebody takes the cover off again, and then they find it again, too.
#[test]
fn what_can_be_seen_again_is_found_again() {
    let room = Room::new("again");
    let store = room.store();
    let id = store.keep(&taken()).unwrap();
    let plain = store.open(&id).unwrap();
    let covered = Sheet {
        marks: vec![cover(1)],
        ..plain.clone()
    };
    leave(&store, &id, covered);
    assert_eq!(found(&store, "4711"), 0);
    leave(&store, &id, plain);
    assert_eq!((found(&store, "4711"), found(&store, "cabin")), (1, 1));
    assert!(is_pink(&store.small(&id).unwrap()));
}

fn marks_file(room: &Room, id: &Id) -> std::path::PathBuf {
    let originals = room.folder.join("pictures").join("originals");
    originals.join(id.to_string()).join("marks")
}

/// Nobody may believe that something is still hidden when it is not.
#[test]
fn damaged_marks_are_said_before_the_picture_comes_without_them() {
    let room = Room::new("damaged");
    let id = {
        let store = room.store();
        let id = store.keep(&taken()).unwrap();
        let sheet = store.open(&id).unwrap();
        let marks = vec![cover(1)];
        leave(&store, &id, Sheet { marks, ..sheet });
        id
    };
    let text = fs::read_to_string(marks_file(&room, &id)).unwrap();
    for broken in [&text[..text.len() / 2], ""] {
        fs::write(marks_file(&room, &id), broken).unwrap();
        let store = room.store();
        is_plain(&store.finished(&id).unwrap_err());
        is_plain(&store.open(&id).unwrap_err());
        let sheet = store.open(&id).unwrap();
        assert_eq!((sheet.marks.len(), sheet.things.len()), (0, 3));
    }
    // Without the file that tells what was in the picture, too.
    fs::remove_file(marks_file(&room, &id).with_file_name("first.part")).unwrap();
    let store = room.store();
    assert!(store.open(&id).is_err());
    let sheet = store.open(&id).unwrap();
    assert_eq!((sheet.ground.width(), sheet.scale), (200, 2.0));
    assert_eq!(sheet.about.app, "Browser");
}

/// Somebody went back to an older openctrl.
#[test]
fn what_a_newer_openctrl_wrote_stays_as_it_is() {
    let room = Room::new("newer");
    let id = room.store().keep(&taken()).unwrap();
    let text = fs::read_to_string(marks_file(&room, &id)).unwrap();
    let newer = text.replacen("\"openctrl_picture\":2", "\"openctrl_picture\":3", 1);
    fs::write(marks_file(&room, &id), &newer).unwrap();
    let store = room.store();
    for _ in 0..2 {
        let why = store.open(&id).unwrap_err();
        is_plain(&why);
        assert!(why.contains("pdate openctrl"), "{why}");
    }
    assert_eq!(fs::read_to_string(marks_file(&room, &id)).unwrap(), newer);
}

/// The original went after its 90 days.
#[test]
fn without_an_original_the_saved_file_opens() {
    let room = Room::new("file");
    let store = room.store();
    let id = store.keep(&taken()).unwrap();
    let plain = store.finished(&id).unwrap();
    store.save(Some(&id), &plain, &SaveAs::default()).unwrap();
    store.forget_original(std::slice::from_ref(&id)).unwrap();
    room.desk.words.lock().unwrap().push("Code");
    let sheet = store.open(&id).unwrap();
    assert_eq!(sheet.ground.data(), plain.picture.data());
    assert_eq!((sheet.scale, sheet.things.len()), (2.0, 1));
    assert_eq!(sheet.about, plain.about);
    assert_eq!(
        store.finished(&id).unwrap().picture.data(),
        plain.picture.data()
    );
    // And from then on it has marks again.
    let marks = vec![arrow(5)];
    leave(&store, &id, Sheet { marks, ..sheet });
    let sheet = room.store().open(&id).unwrap();
    assert_eq!((sheet.marks.len(), sheet.ground.width()), (1, 200));
    // Without a file there is nothing any more, and that is said.
    let now = store.finished(&id).unwrap();
    store.save(Some(&id), &now, &SaveAs::default()).unwrap();
    store.forget_original(std::slice::from_ref(&id)).unwrap();
    assert!(!store.is_gone(&id));
    for file in room.desk.screenshots() {
        fs::remove_file(room.desk.place("Screenshots").join(file)).unwrap();
    }
    assert!(store.is_gone(&id));
    is_plain(&store.open(&id).unwrap_err());
    is_plain(&store.finished(&id).unwrap_err());
    is_plain(&store.show_in_folder(&id).unwrap_err());
    assert!(store.small(&id).is_some(), "one can still see what it was");
}

/// Whether it was never saved, before something was hidden, or in a way that openctrl cannot open. Nobody can take it back, so the
/// picture that is left has to be the one that they see.
#[test]
fn without_its_original_a_picture_stays_as_it_looks_now() {
    let saves = |format| SaveAs {
        name: None,
        format: Some(format),
    };
    for (number, before, after) in [
        (1, None, None),
        (2, Some(saves(Format::Png)), None),
        (3, None, Some(saves(Format::Pdf))),
        (4, None, Some(saves(Format::Jpeg))),
    ] {
        let room = Room::new(&format!("flat-{number}"));
        let store = room.store();
        let id = store.keep(&taken()).unwrap();
        let save = |how: &Option<SaveAs>| {
            if let Some(how) = how {
                let now = store.finished(&id).unwrap();
                store.save(Some(&id), &now, how).unwrap();
            }
        };
        save(&before);
        let sheet = store.open(&id).unwrap();
        let marks = vec![cover(1), arrow(2)];
        leave(&store, &id, Sheet { marks, ..sheet });
        save(&after);
        let look = store.finished(&id).unwrap();
        let has = |store: &Store| (found(store, "save"), found(store, "4711"));
        assert_eq!(has(&store), (1, 0));

        let told = store.forget_original(std::slice::from_ref(&id)).unwrap();
        assert!(told.contains("gone for good"), "{number}: {told}");
        assert!(told.contains("stays as it looks now"), "{number}: {told}");
        let has_file = before.is_some() || after.is_some();
        assert_eq!(told.contains("still as it was"), has_file, "{number}");
        for store in [&store, &room.store()] {
            let now = store.finished(&id).unwrap();
            assert_eq!(now.picture.data(), look.picture.data(), "{number}");
            assert_eq!(has(store), (1, 0), "{number}");
            assert!(!is_pink(&store.small(&id).unwrap()), "{number}");
            let opened = store.open(&id).unwrap();
            assert!(
                opened.marks.is_empty(),
                "{number}: they are in the picture now"
            );
            let first = store.original(&id).unwrap().unwrap();
            assert_eq!(first.ground.data(), look.picture.data(), "{number}");
        }
        for (name, bytes) in room.kept() {
            let text = String::from_utf8_lossy(&bytes);
            assert!(!text.contains("4711"), "{number}: {name}");
            let picture = file::read(&bytes);
            assert!(!picture.is_some_and(|it| is_pink(&it)), "{number}: {name}");
        }
        // It can be worked on as always, and a second time there is nothing to forget.
        let told = store.forget_original(std::slice::from_ref(&id)).unwrap();
        assert!(told.contains("nothing behind"), "{number}: {told}");
        let sheet = store.open(&id).unwrap();
        let marks = vec![arrow(5)];
        leave(&store, &id, Sheet { marks, ..sheet });
        assert_eq!(room.store().open(&id).unwrap().marks.len(), 1);
    }
}

/// Several at once, and one of them is gone.
#[test]
fn what_could_not_be_forgotten_is_said() {
    let room = Room::new("only");
    let store = room.store();
    let ids = [taken_at(1, "one"), taken_at(2, "two")].map(|it| store.keep(&it).unwrap());
    for id in &ids {
        let sheet = store.open(id).unwrap();
        let marks = vec![cover(1)];
        leave(&store, id, Sheet { marks, ..sheet });
    }
    let deletion = store.delete(&ids[1..]).unwrap();
    let told = store.forget_original(&ids).unwrap();
    assert!(told.contains("but not for all"), "{told}");
    assert!(!is_pink(&store.original(&ids[0]).unwrap().unwrap().ground));
    is_plain(&store.forget_original(&ids[1..]).unwrap_err());
    // What is damaged hides nothing, so it may not become the only one that is left.
    store.bring_back(deletion.number).told.unwrap();
    fs::write(marks_file(&room, &ids[1]), "").unwrap();
    is_plain(&store.forget_original(&ids[1..]).unwrap_err());
    assert!(store.original(&ids[1]).unwrap().is_some());
}

#[test]
fn a_picture_that_is_gone_is_said_everywhere() {
    let room = Room::new("gone");
    let store = room.store();
    let id = store.keep(&taken()).unwrap();
    let left = Left::drawn(store.open(&id).unwrap(), &letters(), |_| None);
    // Another start of openctrl deletes it.
    room.store().delete(std::slice::from_ref(&id)).unwrap();
    for why in [
        store.open(&id).err(),
        store.original(&id).err(),
        store.leave(&id, &left).err(),
        store.words(&id).err(),
        store.finished(&id).err(),
        store.show_in_folder(&id).err(),
        store
            .add_words(std::slice::from_ref(&id), &["x".into()])
            .err(),
    ] {
        is_plain(&why.unwrap());
    }
    assert!(store.small(&id).is_none() && !store.is_gone(&id));
    assert_eq!(store.search(&Search::default()).unwrap(), []);
}

/// Two starts of openctrl, and several windows of each.
#[test]
fn many_at_the_same_time_lose_nothing() {
    let room = Room::new("many");
    let (one, other) = (room.store(), room.store());
    std::thread::scope(|scope| {
        for number in 0..8 {
            let store = if number % 2 == 0 { &one } else { &other };
            scope.spawn(move || {
                let id = store.keep(&taken_at(number, "one")).unwrap();
                let sheet = store.open(&id).unwrap();
                let marks = vec![arrow(number as u32)];
                leave(store, &id, Sheet { marks, ..sheet });
                assert!(store.small(&id).is_some());
                store.add_words(&[id], &["cabin".into()]).unwrap();
            });
        }
    });
    for store in [one, other, room.store()] {
        let cards = store.search(&Search::default()).unwrap();
        assert_eq!(cards.len(), 8);
        for card in cards {
            assert_eq!(card.own_words, ["cabin"]);
            let marks = store.open(&card.id).unwrap().marks;
            assert_eq!(marks[0].id.0, card.taken[4] as u32);
        }
    }
}

/// The folder of openctrl is not one, which is the same everywhere. Nothing ends, and the person hears what is wrong.
#[test]
fn a_folder_that_takes_nothing_is_said() {
    let room = Room::new("closed");
    fs::write(&room.folder, b"a file").unwrap();
    let store = room.store();
    is_plain(&store.keep(&taken()).unwrap_err());
    is_plain(&store.keep_own_styles("openctrl styles 1").unwrap_err());
    let sign = file::png(&Pixmap::new(2, 2).unwrap(), 1.0).unwrap();
    let sign = room.file("sign.png", &sign);
    is_plain(&store.add_own_picture(&sign).unwrap_err());
    assert_eq!(store.search(&Search::default()), Ok(Vec::new()));
    store.rests();
    store.ends();
}

#[cfg(unix)]
#[test]
fn a_folder_without_rights_is_said() {
    use std::os::unix::fs::PermissionsExt;
    let room = Room::new("rights");
    let store = room.store();
    let id = store.keep(&taken()).unwrap();
    let sheet = store.open(&id).unwrap();
    let marks = vec![cover(1)];
    let left = Left::drawn(Sheet { marks, ..sheet }, &letters(), |_| None);
    let rights = |mode| {
        for folder in ["pictures", "pictures/small"] {
            let folder = room.folder.join(folder);
            fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
        }
    };
    rights(0o500);
    // openctrl gives its own folders the rights back that they need, if they are its own.
    let done = store.leave(&id, &left);
    rights(0o700);
    if let Err(why) = done {
        is_plain(&why);
    }
    store.leave(&id, &left).unwrap();
    assert_eq!(found(&room.store(), "4711"), 0);
}

/// Once a day, and never what somebody works on.
#[test]
fn it_tidies_up_once_a_day() {
    let room = Room::new("tidy");
    let store = room.store();
    let ids = [taken_at(1, "one"), taken_at(2, "two")].map(|it| store.keep(&it).unwrap());
    for id in &ids {
        let finished = store.finished(id).unwrap();
        store.save(Some(id), &finished, &SaveAs::default()).unwrap();
    }
    store.rests();
    let has_marks = |store: &Store| {
        let cards = store.search(&Search::default()).unwrap();
        cards.iter().map(|it| it.has_marks).collect::<Vec<_>>()
    };
    // Half a year later, and one of them is open when another picture is taken.
    *room.desk.now.lock().unwrap() = [2027, 7, 1, 8, 0, 0];
    store.open(&ids[0]).unwrap();
    store.keep(&taken_at(3, "three")).unwrap();
    assert_eq!(has_marks(&store), [true, false, true]);
    assert!(store.open(&ids[1]).is_ok(), "the saved file is still there");
    // Nothing more on this day, also not by another start.
    *room.desk.now.lock().unwrap() = [2027, 7, 1, 23, 0, 0];
    let file = room.folder.join("pictures").join("tidied");
    let before = fs::metadata(&file).unwrap().modified().unwrap();
    room.store().rests();
    store.rests();
    assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), before);
}

#[test]
fn own_words_and_all_that_one_can_look_for() {
    let room = Room::new("search");
    let store = room.store();
    let ids = [1, 2, 3].map(|it| store.keep(&taken_at(it, "one")).unwrap());
    let words = ["Lake ".to_owned(), "cabin".into()];
    assert!(store.add_words(&ids[..2], &words).is_ok());
    let own = |word: &str| Search {
        own_word: Some(word.into()),
        ..Search::default()
    };
    assert_eq!(store.search(&own("lake")).unwrap().len(), 2);
    assert!(store.take_words_off(&ids[..1], &words[..1]).is_ok());
    assert_eq!(store.search(&own("lake")).unwrap()[0].id, ids[1]);
    assert_eq!(
        store.counts().unwrap().own_words,
        [("cabin".into(), 2), ("Lake".into(), 1)]
    );
    let newest = Search {
        most: Some(1),
        ..openctrl_core::album::typed("today")
    };
    assert!(newest.when.is_some());
    assert_eq!(store.search(&newest).unwrap()[0].id, ids[2]);
    is_plain(&store.add_words(&[], &words).unwrap_err());
    is_plain(&store.add_words(&ids, &[" ".into()]).unwrap_err());
}
