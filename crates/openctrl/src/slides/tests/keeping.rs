//! What openctrl still knows later.

use super::*;
use crate::slides::kept::{Kept as Store, MOST};
use crate::slides::version::Version;
use openctrl_core::slides::{Closed, Column};
use openctrl_picture::Letters;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// In the folder of openctrl.
fn kept(computer: &Computer) -> Vec<String> {
    let mut files = computer.files("openctrl/slides");
    files.retain(|it| it != "pictures");
    files
}

#[test]
fn a_presentation_can_be_changed_tomorrow_too() {
    let computer = Computer::default();
    let slides = computer.slides();
    for name in ["Water", "Air"] {
        write(&slides.begins(None), &about(name, 2));
    }
    let known = slides.begins(None).kept();
    let tomorrow = computer.slides();
    assert!(tomorrow.begins(None).kept() == known && known.len() == 2);
    assert_eq!(known[0].presentation.name, "Air");
    assert!(known[0].is_untouched);

    // The one that was changed last is the newest.
    let command = tomorrow.begins(None);
    let changed = command.write(
        &about("Water", 3),
        Some(&known[1]),
        false,
        &Signal::default(),
    );
    assert!(!changed.unwrap().is_beside);
    assert_eq!(newest(&command).presentation.name, "Water");
    assert_eq!(command.kept().len(), 2);
    assert_eq!(kept(&computer).len(), 2);
}

/// Opening a file in another app, or bringing it into the cloud, can change its time and nothing else.
#[test]
fn what_stands_in_the_file_counts_and_not_its_time() {
    let computer = Computer::default();
    let slides = computer.slides();
    let written = write(&slides.begins(None), &about("Water", 1));
    let file = fs::File::options().write(true).open(&written.file).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(90))
        .unwrap();
    assert!(newest(&slides.begins(None)).is_untouched);
    // As long as before, and something else.
    let mut bytes = fs::read(&written.file).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    fs::write(&written.file, bytes).unwrap();
    file.set_modified(SystemTime::now() + Duration::from_secs(90))
        .unwrap();
    assert!(!newest(&slides.begins(None)).is_untouched);
}

/// A part of openctrl on its own, so that a test can say what time it is.
fn store(computer: &Computer) -> Store {
    Store::new(computer.0.root.join("openctrl/slides"))
}

fn names(all: &[Version]) -> Vec<&str> {
    all.iter().map(|it| &*it.presentation.name).collect()
}

/// As if so long had passed.
fn after(time: Duration) -> SystemTime {
    SystemTime::now() + time
}

const A_MOMENT: Duration = Duration::from_secs(60);
const HOURS: Duration = Duration::from_secs(2 * 3_600);
const WEEKS: Duration = Duration::from_secs(60 * 24 * 3_600);

/// Whoever deletes it does not want that it stays anywhere, and neither do its pictures.
#[test]
fn the_content_goes_with_the_file() {
    let computer = Computer::default();
    let command = computer.slides().begins(None);
    let put = |seed: u32| {
        *computer.0.newest.lock().unwrap() = Some(picture(4, |it| sand(it + seed)));
        Some(Picture::Kept(command.newest_picture().unwrap().unwrap()))
    };
    let (own, shared) = (put(1), put(2));
    let (mut water, mut air) = (about("Water", 2), about("Air", 1));
    water.slides[0].picture = own;
    water.slides[1].picture = shared.clone();
    air.slides[0].picture = shared;
    let written = write(&command, &water);
    write(&computer.slides().begins(None), &air);
    fs::remove_file(written.file).unwrap();
    // It is not offered any more, and can still come back for a while, as it does when somebody puts it back from the trash.
    let store = store(&computer);
    assert_eq!(names(&store.all()), ["Air"]);
    store.looks_around(after(A_MOMENT));
    assert_eq!(kept(&computer).len(), 2);
    // Also if openctrl was started again meanwhile.
    let store = crate::slides::tests::keeping::store(&computer);
    store.looks_around(after(HOURS));
    assert_eq!(kept(&computer).len(), 1);
    assert_eq!(computer.files("openctrl/slides/pictures").len(), 1);
    assert_eq!(names(&store.all()), ["Air"]);
}

/// Also if the person never asks for a presentation again.
#[test]
fn it_goes_by_itself_after_the_start() {
    let computer = Computer::default();
    let written = write(&computer.slides().begins(None), &about("Water", 1));
    fs::remove_file(written.file).unwrap();
    store(&computer).looks_around(SystemTime::now() - HOURS);
    assert_eq!(kept(&computer).len(), 1);
    let slides = computer.slides();
    slides.keeps_tidy();
    let end = Instant::now() + Duration::from_secs(60);
    while !kept(&computer).is_empty() {
        assert!(Instant::now() < end, "it is still there");
        thread::sleep(Duration::from_millis(5));
    }
}

/// A drive in the network, a stick, or a cloud that is still starting.
#[test]
fn a_folder_that_is_away_for_a_while_loses_nothing() {
    let computer = Computer::default();
    let slides = computer.slides();
    write(&slides.begins(None), &about("Water", 1));
    let away = computer.0.root.join("away");
    fs::rename(computer.documents(), &away).unwrap();
    assert!(slides.begins(None).kept().is_empty());
    let store = store(&computer);
    store.looks_around(after(A_MOMENT));
    store.looks_around(after(HOURS));
    fs::rename(&away, computer.documents()).unwrap();
    assert_eq!(names(&store.all()), ["Water"]);
    assert!(newest(&slides.begins(None)).is_untouched);
    // But not for ever, because then the person has thrown the folder away.
    fs::rename(computer.documents(), &away).unwrap();
    store.looks_around(after(A_MOMENT));
    store.looks_around(after(WEEKS));
    assert!(kept(&computer).is_empty());
}

/// It is still the same presentation, and the person may not even remember its first name.
#[test]
fn a_file_with_another_name_can_still_be_changed() {
    let computer = Computer::default();
    let slides = computer.slides();
    let written = write(&slides.begins(None), &about("Water", 1));
    write(&slides.begins(None), &about("Air", 1));
    let new = computer.documents().join("Water for school.pptx");
    fs::rename(&written.file, &new).unwrap();
    let all = slides.begins(None).kept();
    assert_eq!(all.len(), 2);
    assert!(all[1].file == new && all[1].is_untouched);
    // Also tomorrow.
    assert!(computer.slides().begins(None).kept() == all);
    let command = slides.begins(None);
    let changed = command.write(&about("Water", 2), Some(&all[1]), false, &Signal::default());
    assert_eq!(changed.unwrap().file, new);
    assert_eq!(
        computer.files("documents"),
        ["Air.pptx", "Water for school.pptx"]
    );
}

/// A cloud, or an app that saves by itself, writes the same slides in its own way. Every change would leave one more file otherwise.
#[test]
fn a_file_that_was_only_saved_once_more_is_still_ours() {
    let computer = Computer::default();
    let slides = computer.slides();
    let written = write(&slides.begins(None), &about("Water", 1));
    // At the very end of the format there is room for a remark.
    let saved_again = || {
        let mut bytes = fs::read(&written.file).unwrap();
        let length = bytes.len();
        bytes[length - 2] = 5;
        bytes.extend(b"cloud");
        fs::write(&written.file, bytes).unwrap();
    };
    for many in 2..=4 {
        saved_again();
        assert!(newest(&slides.begins(None)).is_untouched);
        let (changed, command) = change(&slides, many);
        assert!(!changed.is_beside, "{many}");
        saved_again();
        let signal = Signal::default();
        let mut close = |_: &Path| Ok(Closed::NotOpen);
        let back = slides.take_back(&command.did().unwrap(), &mut close, &signal);
        assert_eq!(back.ok().unwrap(), ["“Water” is as it was before"]);
        slides
            .do_again(&command.did().unwrap(), &mut close, &signal)
            .ok()
            .unwrap();
    }
    assert_eq!(computer.files("documents"), ["Water.pptx"]);
    // Somebody has worked on it.
    let other = openctrl_slides::make(
        &about("Water", 5),
        &Letters::none(),
        &|_| None,
        &Signal::default(),
    );
    fs::write(&written.file, other.unwrap().bytes).unwrap();
    assert!(!newest(&slides.begins(None)).is_untouched);
    assert!(change(&slides, 2).0.is_beside);
}

/// The disk is full, or somebody else holds the folder. It is known until openctrl ends, and the person hears that it is not after that.
#[test]
fn what_cannot_be_kept_loses_nothing_that_was_kept_before() {
    let computer = Computer::default();
    let slides = computer.slides();
    let first = write(&slides.begins(None), &about("Water", 1));
    assert!(first.is_kept);
    let before = kept(&computer);
    // Nobody can write into a folder where a file has its name.
    let folder = computer.0.root.join("openctrl/slides");
    let aside = computer.0.root.join("aside");
    fs::rename(&folder, &aside).unwrap();
    fs::write(&folder, "in the way").unwrap();
    let (second, _) = change(&slides, 2);
    assert!(!second.is_kept);
    assert_eq!(newest(&slides.begins(None)).presentation.slides.len(), 2);
    fs::remove_file(&folder).unwrap();
    fs::rename(&aside, &folder).unwrap();
    assert_eq!(kept(&computer), before);
    let tomorrow = computer.slides().begins(None).kept();
    assert_eq!(tomorrow[0].presentation.slides.len(), 1);
    assert!(!tomorrow[0].is_untouched);
}

/// The same where the disk takes some and not all.
#[test]
fn the_one_before_goes_only_when_the_new_one_is_there() {
    let computer = Computer::default();
    let file = write(&computer.slides().begins(None), &about("Water", 1)).file;
    let mut too_much = about("Water", 2);
    too_much.slides[0].notes = "a".repeat(17_000_000);
    let store = store(&computer);
    assert!(!store.put(Version::new(file, b"so much", too_much, false)));
    assert_eq!(store.all()[0].presentation.slides.len(), 2);
    let tomorrow = computer.slides().begins(None).kept();
    assert_eq!(tomorrow[0].presentation.slides.len(), 1);
}

#[test]
fn only_the_last_ones_are_kept() {
    let computer = Computer::default();
    let slides = computer.slides();
    for number in 1..=MOST + 2 {
        write(&slides.begins(None), &about(&format!("Water {number}"), 1));
    }
    let known = slides.begins(None).kept();
    assert_eq!(known.len(), MOST);
    assert_eq!(known.last().unwrap().presentation.name, "Water 3");
    assert_eq!(kept(&computer).len(), MOST);
    assert_eq!(computer.files("documents").len(), MOST + 2);
}

/// In a script that takes three bytes for a letter.
#[test]
fn also_the_fullest_presentation_is_kept() {
    let computer = Computer::default();
    let line = "ज".repeat(200);
    let full = Slide {
        title: line.clone(),
        under: line.clone(),
        columns: vec![
            Column {
                title: line.clone(),
                points: vec![line; 8],
            };
            3
        ],
        notes: "ज\n".repeat(1_500),
        ..Slide::default()
    };
    let presentation = Presentation {
        slides: vec![full; MOST_SLIDES],
        ..about("Water", 0)
    };
    let file = computer.documents().join("Water.pptx");
    fs::write(&file, "so much").unwrap();
    let store = || Store::new(computer.0.root.join("kept"));
    let version = Version::new(file, b"so much", presentation, false);
    store().put(version);
    assert!(store().all().first().is_some_and(|it| it.is_untouched()));
}

#[cfg(unix)]
#[test]
fn only_the_person_can_read_what_is_kept() {
    use std::os::unix::fs::PermissionsExt;
    let computer = Computer::default();
    let command = computer.slides().begins(None);
    *computer.0.newest.lock().unwrap() = Some(picture(4, sand));
    command.newest_picture().unwrap().unwrap();
    write(&command, &about("Water", 1));
    let folder = computer.0.root.join("openctrl/slides");
    let pictures = folder.join("pictures");
    let inside = |folder: &Path| -> Vec<_> {
        let files = fs::read_dir(folder).unwrap();
        files.map(|it| it.unwrap().path()).collect()
    };
    let mut all = vec![folder.clone(), pictures.clone()];
    all.extend(inside(&folder).into_iter().chain(inside(&pictures)));
    assert_eq!(all.len(), 5);
    for path in all {
        let rights = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(rights & 0o077, 0, "{path:?}");
    }
}

/// After an update back to this openctrl, or after a fault of the disk.
#[test]
fn what_it_cannot_read_is_left_alone_and_never_overwritten() {
    let computer = Computer::default();
    let folder = computer.0.root.join("openctrl/slides");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("7.json"), r#"{"version": 2, "new": "words"}"#).unwrap();
    fs::write(folder.join("3.json"), "half of").unwrap();
    let slides = computer.slides();
    assert!(slides.begins(None).kept().is_empty());
    write(&slides.begins(None), &about("Water", 1));
    assert_eq!(kept(&computer), ["3.json", "7.json", "8.json"]);
    let newer = fs::read(folder.join("7.json")).unwrap();
    assert!(newer.ends_with(b"words\"}"));
}

#[test]
fn a_picture_stays_as_long_as_it_is_on_a_slide() {
    let computer = Computer::default();
    let command = computer.slides().begins(None);
    let put = |seed: u32| {
        *computer.0.newest.lock().unwrap() = Some(picture(4, |it| sand(it + seed)));
        command.newest_picture().unwrap().unwrap()
    };
    let (used, unused) = (put(1), put(2));
    let mut with_picture = about("Water", 1);
    with_picture.slides[0].picture = Some(Picture::Kept(used.clone()));
    write(&command, &with_picture);
    let pictures = || computer.files("openctrl/slides/pictures");
    let folder = computer.0.root.join("openctrl/slides/pictures");
    computer.slides().begins(None).kept();
    assert_eq!(pictures().len(), 2, "somebody may be about to use it");
    for name in [&used, &unused] {
        let file = fs::File::options().write(true).open(folder.join(name));
        let long_ago = SystemTime::now() - Duration::from_secs(25 * 3_600);
        file.unwrap().set_modified(long_ago).unwrap();
    }
    computer.slides().begins(None).kept();
    assert_eq!(pictures(), [used]);
}

/// It comes from the AI.
#[test]
fn the_name_of_a_picture_leads_nowhere_else() {
    let computer = Computer::default();
    let kept = Store::new(computer.0.root.join("openctrl/slides"));
    let name = kept.put_picture(b"a picture").unwrap();
    assert_eq!(kept.picture(&name).unwrap(), b"a picture");
    fs::write(computer.documents().join("secret"), "private").unwrap();
    for name in ["../../../documents/secret", "", ".", "/etc/hosts"] {
        assert!(kept.picture(name).is_none(), "{name}");
    }
}
