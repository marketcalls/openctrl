//! What openctrl still knows later.

use super::*;
use crate::slides::kept::MOST;
use openctrl_core::slides::Column;
use std::time::{Duration, SystemTime};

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

/// Whoever deletes it does not want that it stays anywhere.
#[test]
fn the_content_goes_with_the_file() {
    let computer = Computer::default();
    let slides = computer.slides();
    let written = write(&slides.begins(None), &about("Water", 1));
    write(&slides.begins(None), &about("Air", 1));
    fs::remove_file(written.file).unwrap();
    assert_eq!(slides.begins(None).kept().len(), 1);
    assert_eq!(kept(&computer).len(), 1);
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
    let store = || crate::slides::kept::Kept::new(computer.0.root.join("kept"));
    let version = crate::slides::version::Version::new(file, b"so much", presentation, false);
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
    command.newest_picture().unwrap();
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
        command.newest_picture().unwrap()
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
    let kept = crate::slides::kept::Kept::new(computer.0.root.join("openctrl/slides"));
    let name = kept.put_picture(b"a picture").unwrap();
    assert_eq!(kept.picture(&name).unwrap(), b"a picture");
    fs::write(computer.documents().join("secret"), "private").unwrap();
    for name in ["../../../documents/secret", "", ".", "/etc/hosts"] {
        assert!(kept.picture(name).is_none(), "{name}");
    }
}
