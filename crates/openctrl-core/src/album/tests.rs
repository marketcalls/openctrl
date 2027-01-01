use super::*;
use std::fs;
use std::time::{Duration, Instant, SystemTime};

/// A Friday.
const NOW: Time = [2027, 1, 1, 15, 30, 0];

/// A folder that is gone at the end of the test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let name = format!("openctrl-test-{}-album-{name}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }

    fn album(&self) -> Album {
        Album::open(&self.0.join("album"))
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let file = self.0.join(name);
        fs::write(&file, bytes).unwrap();
        file
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn entry(taken: Time, app: &str, words: &str) -> Entry {
    Entry {
        taken,
        app: app.into(),
        title: "Untitled".into(),
        words: words.into(),
        width: 800,
        height: 600,
        ..Entry::default()
    }
}

fn original(picture: &[u8]) -> Original {
    Original {
        picture: picture.into(),
        marks: "{\"marks\":[]}".into(),
    }
}

/// One of each that the tests look for.
fn some(folder: &Folder) -> Album {
    let mut album = folder.album();
    let video = Entry {
        kind: Kind::Video,
        seconds: 12.5,
        ..entry([2026, 12, 30, 9, 0, 0], "Calendar", "")
    };
    let report = Entry {
        own_words: vec!["Report for Sam".into(), "tax".into()],
        ..entry([2026, 3, 14, 9, 0, 0], "Tables", "Total 4200")
    };
    for entry in [
        report,
        entry(
            [2026, 12, 23, 8, 0, 0],
            "Mail",
            "Invoice number 2281 is due",
        ),
        video,
        entry([2026, 12, 31, 10, 0, 0], "Mail", "Lunch at noon?"),
        entry(
            [2027, 1, 1, 9, 0, 0],
            "Web Browser",
            "Die Straße nach Köln, பில்",
        ),
    ] {
        album.add(entry, None).unwrap();
    }
    album
}

fn days(found: &[(&Id, &Entry)]) -> Vec<String> {
    let day = |(_, entry): &(&Id, &Entry)| format!("{}-{}", entry.taken[1], entry.taken[2]);
    found.iter().map(day).collect()
}

/// What is found if somebody says it.
fn finds(album: &Album, said: &str) -> Vec<String> {
    match read(said).map(|find| find.does) {
        Some(Does::Show(search) | Does::Narrow(search) | Does::Open(Which::Found(search))) => {
            days(&album.search(&search, NOW))
        }
        other => panic!("{said}: {other:?}"),
    }
}

#[test]
fn what_was_taken_is_still_there_after_a_start() {
    let folder = Folder::new("start");
    let mut album = some(&folder);
    assert_eq!(
        days(&album.entries().collect::<Vec<_>>()),
        ["1-1", "12-31", "12-30", "12-23", "3-14"]
    );
    let kept = original(b"a picture");
    let mut last = entry([2027, 1, 1, 9, 0, 0], "Notes", "\"quotes\" \\ and\nlines");
    last.unknown.insert("from_later".into(), 7.into());
    let id = album.add(last, Some(&kept)).unwrap();
    let again = folder.album();
    let same: Vec<_> = album.entries().collect();
    assert_eq!(again.entries().collect::<Vec<_>>(), same);
    assert_eq!(again.original(&id), Some(kept));
    assert_eq!(again.get(&id).unwrap().unknown["from_later"], 7);
    assert_eq!(again.unreadable(), 0);
}

#[test]
fn two_in_the_same_second_are_two() {
    let folder = Folder::new("same-second");
    let (mut one, mut other) = (folder.album(), folder.album());
    let first = one.add(entry(NOW, "Mail", "one"), None).unwrap();
    let second = other.add(entry(NOW, "Mail", "two"), None).unwrap();
    assert_ne!(first, second);
    assert_eq!(folder.album().entries().len(), 2);
}

#[test]
fn a_broken_file_costs_one_entry_and_is_not_deleted() {
    let folder = Folder::new("broken");
    drop(some(&folder));
    let broken = [
        ("half.json", &b"{\"taken\":[2026,1,1,0"[..]),
        ("empty.json", b""),
        ("list.json", b"[]"),
        ("nothing.json", b"{}"),
        ("other.json", b"{\"taken\":\"yesterday\"}"),
        ("bytes.json", &[0xff, 0xfe, 0x00]),
    ];
    for (name, bytes) in broken {
        fs::write(folder.0.join("album").join(name), bytes).unwrap();
    }
    fs::write(folder.0.join("album").join("notes.txt"), "mine").unwrap();
    fs::create_dir(folder.0.join("album").join("folder.json")).unwrap();
    let mut album = folder.album();
    assert_eq!(album.entries().len(), 5);
    assert_eq!(album.unreadable(), broken.len());
    album.tidy(NOW);
    for (name, _) in broken {
        assert!(folder.0.join("album").join(name).exists(), "{name}");
    }
}

#[test]
fn no_folder_is_an_empty_album() {
    let folder = Folder::new("none");
    let mut album = Album::open(&folder.0.join("not").join("there"));
    assert_eq!(album.entries().len(), 0);
    assert!(album.search(&Search::default(), NOW).is_empty());
    assert_eq!(album.tidy(NOW), Tidied::default());
    // Looking at it does not make one.
    assert!(!folder.0.join("not").exists());
}

#[test]
fn a_place_where_nothing_can_be_written_is_told_without_the_path() {
    let folder = Folder::new("no-place");
    let file = folder.file("album", b"a file is in the way");
    let why = Album::open(&file)
        .add(entry(NOW, "", ""), None)
        .unwrap_err();
    assert!(why.ends_with('.') && !why.contains("album"), "{why}");
}

#[test]
fn two_starts_see_what_the_other_one_did() {
    let folder = Folder::new("two-starts");
    let mut one = some(&folder);
    let mut other = folder.album();
    let (id, _) = one.entries().next().unwrap();
    let id = id.clone();
    other.add_words(&id, &["holiday".into()]).unwrap();
    // This one does not know of the word yet, and does not lose it either.
    one.add_words(&id, &["summer".into()]).unwrap();
    assert_eq!(one.get(&id).unwrap().own_words, ["holiday", "summer"]);
    other.refresh();
    assert_eq!(other.get(&id).unwrap().own_words, ["holiday", "summer"]);
    one.remove(&id).unwrap();
    other.refresh();
    assert_eq!(other.entries().len(), 4);
    assert!(other.add_words(&id, &["late".into()]).is_err());
}

#[test]
fn what_the_other_start_deleted_does_not_come_back() {
    let folder = Folder::new("deleted-there");
    let mut one = some(&folder);
    let mut other = folder.album();
    let id = one.entries().next().unwrap().0.clone();
    other.remove(&id).unwrap();
    assert_eq!(one.add_words(&id, &["tax".into()]), Err(NOT_THERE.into()));
    let late = one.keep_original(&id, &original(b"late"), NOW);
    assert_eq!(late, Err(NOT_THERE.into()));
    assert_eq!(one.get(&id), None);
    let after = folder.album();
    assert_eq!((after.entries().len(), after.unreadable()), (4, 0));
    assert_eq!(after.original(&id), None);
}

#[test]
fn numbers_that_are_none_do_not_cost_the_entry() {
    let folder = Folder::new("numbers");
    let mut album = folder.album();
    for seconds in [f32::NAN, f32::INFINITY, -1.0] {
        let video = Entry {
            kind: Kind::Video,
            seconds,
            ..entry([0; 6], "", "")
        };
        album.add(video, None).unwrap();
    }
    let again = folder.album();
    assert_eq!((again.entries().len(), again.unreadable()), (3, 0));
    assert!(again.entries().all(|(_, it)| it.seconds == 0.0));
}

#[test]
fn own_words_come_and_go() {
    let folder = Folder::new("own-words");
    let mut album = some(&folder);
    let id = album.entries().next().unwrap().0.clone();
    let words = ["tax", " Tax ", "", "  ", "My Car"].map(String::from);
    album.add_words(&id, &words).unwrap();
    assert_eq!(album.get(&id).unwrap().own_words, ["tax", "My Car"]);
    assert_eq!(album.own_words()[0], ("tax".into(), 2));
    album.take_words_off(&id, &["my car".into()]).unwrap();
    assert_eq!(folder.album().get(&id).unwrap().own_words, ["tax"]);
}

#[test]
fn what_was_taken_out_can_come_back_with_everything() {
    let folder = Folder::new("undo");
    let mut album = some(&folder);
    let kept = original(b"before");
    let id = album
        .add(entry(NOW, "Mail", "gone soon"), Some(&kept))
        .unwrap();
    let before = album.get(&id).unwrap().clone();
    let removed = album.remove(&id).unwrap();
    assert_eq!(album.get(&id), None);
    assert_eq!(folder.album().original(&id), None);
    assert!(album.remove(&id).is_err());
    assert_eq!(album.put_back(&removed).unwrap(), id);
    assert_eq!(album.get(&id), Some(&before));
    assert_eq!(folder.album().original(&id), Some(kept));
    // Once more, and somebody else has the name now.
    let second = album.put_back(&removed).unwrap();
    assert_ne!(second, id);
}

#[test]
fn a_file_with_another_name_is_found_again() {
    let folder = Folder::new("renamed");
    let file = folder.file("one.png", b"1234");
    folder.file("other.png", b"12345");
    let mut saved = entry(NOW, "Mail", "");
    saved.saved_as(file.clone());
    let mut album = folder.album();
    let id = album.add(saved, None).unwrap();
    assert_eq!(album.whereabouts(&id), Whereabouts::There(file.clone()));
    let renamed = folder.0.join("holiday.png");
    fs::rename(&file, &renamed).unwrap();
    assert_eq!(
        album.whereabouts(&id),
        Whereabouts::Renamed(renamed.clone())
    );
    assert_eq!(album.whereabouts(&id), Whereabouts::There(renamed.clone()));
    let holiday = Search {
        words: vec!["holiday".into()],
        ..Search::default()
    };
    assert_eq!(album.search(&holiday, NOW).len(), 1);
    fs::remove_file(&renamed).unwrap();
    assert_eq!(album.whereabouts(&id), Whereabouts::Gone);
    let never = album.add(entry(NOW, "", ""), None).unwrap();
    assert_eq!(album.whereabouts(&never), Whereabouts::Never);
}

#[test]
fn a_sentence_finds_the_right_ones() {
    let folder = Folder::new("sentences");
    let album = some(&folder);
    for (said, found) in [
        ("show my pictures from today", &["1-1"][..]),
        ("show my pictures from yesterday", &["12-31"]),
        (
            "show the picture with the invoice from last week",
            &["12-23"],
        ),
        ("find the picture with the invoice", &["12-23"]),
        ("find the picture with the invoise", &["12-23"]),
        ("find the picture with 2281", &["12-23"]),
        ("find the picture with 2282", &[]),
        ("show my videos", &["12-30"]),
        ("show only videos", &["12-30"]),
        ("show my screenshots from mail", &["12-31", "12-23"]),
        ("show my screenshots from the web browser", &["1-1"]),
        ("show my pictures in march", &["3-14"]),
        ("show my pictures tagged tax", &["3-14"]),
        ("show my pictures called report for Sam", &["3-14"]),
        ("show my last two pictures", &["1-1", "12-31"]),
        ("find my picture with straße", &["1-1"]),
        ("find my picture with பில்", &["1-1"]),
        ("show my pictures about golf", &[]),
    ] {
        assert_eq!(finds(&album, said), found, "{said}");
    }
}

#[test]
fn typing_narrows_with_every_letter() {
    let folder = Folder::new("typing");
    let album = some(&folder);
    let count = |text: &str| album.search(&typed(text), NOW).len();
    assert_eq!(count(""), 5);
    assert_eq!(count("  \t"), 5);
    for text in [
        "i",
        "inv",
        "invoice",
        "INVOICE!",
        "mail inv",
        "invoice last week",
    ] {
        assert!(count(text) >= 1, "{text}");
    }
    assert_eq!(count("video"), 1);
    assert_eq!(count("mail"), 2);
    assert_eq!(count("zzzz"), 0);
    assert_eq!(count(&"long ".repeat(500)), 0);
}

#[test]
fn a_mistake_never_pushes_aside_what_was_meant() {
    let folder = Folder::new("mistakes");
    let mut album = folder.album();
    for words in ["the invoice", "an invoize", "voices"] {
        album.add(entry(NOW, "", words), None).unwrap();
    }
    let count = |word: &str| {
        let words = vec![word.into()];
        let search = Search {
            words,
            ..Search::default()
        };
        album.search(&search, NOW).len()
    };
    assert_eq!(count("invoice"), 1);
    assert_eq!(count("invoyce"), 2);
}

#[test]
fn old_originals_go_and_saved_files_stay() {
    let folder = Folder::new("tidy");
    let file = folder.file("saved.png", b"saved");
    let mut album = folder.album();
    let mut add = |taken: Time, is_saved: bool| {
        let mut entry = entry(taken, "", "");
        if is_saved {
            entry.saved_as(file.clone());
        }
        album.add(entry, Some(&original(b"0123456789"))).unwrap()
    };
    let old = add([2026, 9, 1, 0, 0, 0], true);
    let young = add([2026, 11, 1, 0, 0, 0], true);
    let old_and_never_saved = add([2026, 9, 1, 0, 0, 1], false);
    let old_but_used = add([2026, 9, 1, 0, 0, 2], true);
    album
        .keep_original(&old_but_used, &original(b"0123456789"), NOW)
        .unwrap();
    let tidied = album.tidy(NOW);
    assert_eq!(
        tidied,
        Tidied {
            originals: 1,
            entries: 0
        }
    );
    assert_eq!(album.original(&old), None);
    assert_eq!(album.get(&old).unwrap().original, None);
    for id in [&young, &old_and_never_saved, &old_but_used] {
        assert!(album.original(id).is_some());
    }
    // Room for two of the three. What was never saved goes last.
    let each = album.get(&young).unwrap().original.unwrap().bytes;
    assert_eq!(album.tidy_to(NOW, each * 2, 100).originals, 1);
    assert_eq!(album.original(&young), None);
    assert_eq!(album.tidy_to(NOW, each, 100).originals, 1);
    assert!(album.original(&old_and_never_saved).is_some());
    // Only one entry is left, and the one that would be lost altogether.
    assert_eq!(album.tidy_to(NOW, u64::MAX, 1).entries, 2);
    assert_eq!(album.entries().len(), 2);
    assert_eq!(fs::read(&file).unwrap(), b"saved");
}

/// The video lies in a folder of its own, which nobody would find any more.
#[test]
fn a_recording_that_was_never_saved_stays_in_the_list() {
    let folder = Folder::new("recording");
    let mut album = folder.album();
    let recording = Entry {
        kind: Kind::Video,
        recording: Some("20260101-000000".into()),
        ..entry([2026, 1, 1, 0, 0, 0], "", "")
    };
    let id = album.add(recording, None).unwrap();
    for _ in 0..3 {
        album.add(entry(NOW, "", ""), None).unwrap();
    }
    assert_eq!(album.tidy_to(NOW, u64::MAX, 1).entries, 2);
    assert!(album.get(&id).is_some());
    let file = folder.0.join("saved.mp4");
    fs::write(&file, b"saved").unwrap();
    album.change(&id, |it| it.saved_as(file.clone())).unwrap();
    assert_eq!(album.tidy_to(NOW, u64::MAX, 1).entries, 1);
    assert!(album.get(&id).is_none() && file.exists());
}

#[test]
fn what_was_left_behind_is_swept_after_a_day() {
    let folder = Folder::new("sweep");
    let mut album = folder.album();
    let id = album
        .add(entry(NOW, "", ""), Some(&original(b"kept")))
        .unwrap();
    let inside = folder.0.join("album");
    let lost = [
        inside.join("20260101-000000.77-0.new"),
        inside.join("20260101-000000.json"),
        inside.join("originals").join("20260101-000000.picture"),
        inside.join("originals").join("20260101-000000-2.marks"),
    ];
    for file in &lost {
        fs::write(file, b"").unwrap();
    }
    fs::write(inside.join("mine.txt"), b"").unwrap();
    fs::remove_file(&lost[1]).unwrap();
    album.tidy(NOW);
    assert!(lost[0].exists() && lost[2].exists());
    fs::write(&lost[1], b"").unwrap();
    let later = SystemTime::now() + Duration::from_secs(2 * 24 * 60 * 60);
    album.disk.sweep(later);
    // The name that was taken goes in this pass, and its originals with it or in the next one.
    album.disk.sweep(later);
    for file in &lost {
        assert!(!file.exists(), "{}", file.display());
    }
    assert!(inside.join("mine.txt").exists());
    assert!(album.original(&id).is_some());
}

#[test]
fn a_very_long_page_does_not_make_the_start_slow() {
    let folder = Folder::new("long");
    let mut album = folder.album();
    let id = album
        .add(entry(NOW, "a", &"wörter ".repeat(100_000)), None)
        .unwrap();
    assert!(album.get(&id).unwrap().words.chars().count() <= 20_000);
    assert_eq!(folder.album().entries().len(), 1);
}

#[cfg(unix)]
#[test]
fn nobody_else_can_read_it() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("rights");
    let mut album = folder.album();
    album
        .add(entry(NOW, "", "secret"), Some(&original(b"1")))
        .unwrap();
    let rights = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o077;
    let inside = folder.0.join("album");
    for folder in [inside.clone(), inside.join("originals")] {
        assert_eq!(rights(&folder), 0);
        for file in fs::read_dir(&folder).unwrap().flatten() {
            assert_eq!(rights(&file.path()), 0, "{:?}", file.file_name());
        }
    }
}

/// Prints how long it takes with 10,000 entries: `cargo test --release -p openctrl-core album::tests::speed -- --ignored --nocapture`
#[test]
#[ignore = "measures, and proves nothing"]
fn speed() {
    const WORDS: [&str; 12] = [
        "invoice", "total", "meeting", "report", "budget", "travel", "ticket", "garden", "window",
        "contract", "holiday", "number",
    ];
    let folder = Folder::new("speed");
    let inside = folder.0.join("album");
    fs::create_dir_all(&inside).unwrap();
    for number in 0..10_000_usize {
        let words: Vec<_> = (0..60)
            .map(|at| WORDS[(number * 7 + at * 5) % 12])
            .collect();
        let day = (number % 28 + 1) as i32;
        let entry = entry(
            [2026, (number % 12 + 1) as i32, day, 9, 0, 0],
            "Mail",
            &words.join(" "),
        );
        let text = serde_json::to_string(&entry).unwrap();
        fs::write(inside.join(format!("{number:05}.json")), text).unwrap();
    }
    let time = |what: &str, run: &mut dyn FnMut() -> usize| {
        let mut times: Vec<_> = (0..11)
            .map(|_| {
                let start = Instant::now();
                let count = run();
                (start.elapsed(), count)
            })
            .collect();
        let first = times[0].0;
        times.sort();
        let (middle, count) = times[5];
        println!(
            "{what}: first {first:?}, middle {middle:?}, slowest {:?}, {count}",
            times[10].0
        );
    };
    time("open", &mut || folder.album().entries().len());
    let mut album = folder.album();
    time("refresh", &mut || {
        album.refresh();
        album.entries().len()
    });
    for text in [
        "i",
        "invoice",
        "invoice total last month",
        "invoyce",
        "zzzzzz",
        "gardening window",
    ] {
        time(text, &mut || album.search(&typed(text), NOW).len());
    }
}
