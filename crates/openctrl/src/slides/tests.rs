//! What becomes of the files. Every test has folders and a trash of its own, and no app opens.

mod back;
mod keeping;

use super::fake::{Computer, studio};
use super::{OneCommand, OnlyTells, Slides, called, file_name, has_this_name};
use openctrl_core::folder::Folder;
use openctrl_core::screen::{Signal, Trouble};
use openctrl_core::slides::{
    Kept, MOST_SLIDES, NotWritten, Picture, Presentation, Presenter, Slide, Written,
};
use openctrl_picture::Pixmap;
use openctrl_ui::Finished;
use std::fs;
use std::path::Path;
use std::sync::Arc;

fn slide(title: &str) -> Slide {
    Slide {
        title: title.into(),
        ..Slide::default()
    }
}

/// With so many slides.
fn about(name: &str, slides: usize) -> Presentation {
    Presentation {
        name: name.into(),
        look: Default::default(),
        slides: (1..=slides)
            .map(|it| slide(&format!("Part {it}")))
            .collect(),
        ..Presentation::default()
    }
}

fn write(command: &OneCommand, presentation: &Presentation) -> Written {
    command
        .write(presentation, None, false, &Signal::default())
        .unwrap()
}

/// The newest one gets so many slides.
fn change(slides: &Arc<Slides>, many: usize) -> (Written, OneCommand) {
    let command = slides.begins(None);
    let newest = newest(&command);
    let changed = about(&newest.presentation.name, many);
    let signal = Signal::default();
    let written = command.write(&changed, Some(&newest), false, &signal);
    (written.unwrap(), command)
}

fn newest(command: &OneCommand) -> Kept {
    command.kept().into_iter().next().unwrap()
}

fn is_presentation(file: &Path) -> bool {
    fs::read(file).unwrap().starts_with(b"PK")
}

#[test]
fn a_new_one_goes_into_the_documents_under_its_name() {
    let computer = Computer::default();
    let command = computer.slides().begins(None);
    assert!(command.did().is_none());
    let written = write(&command, &about("Water in the city", 2));
    assert_eq!(
        written.file,
        computer.documents().join("Water in the city.pptx")
    );
    assert!(is_presentation(&written.file) && !written.is_beside);
    assert_eq!(computer.files("documents"), ["Water in the city.pptx"]);
    assert!(command.did().is_some() && computer.opened().is_empty());
    assert_eq!(command.folder_of(&written.file), Some(Folder::Documents));
    // The person has moved their documents since then.
    let elsewhere = computer.0.root.join("old/Water.pptx");
    assert_eq!(command.folder_of(&elsewhere), None);
}

#[test]
fn a_file_of_somebody_else_stays_and_the_new_one_comes_beside_it() {
    let computer = Computer::default();
    let theirs = computer.documents().join("Water.pptx");
    fs::write(&theirs, "made by hand").unwrap();
    let command = computer.slides().begins(None);
    let written = write(&command, &about("Water", 1));
    assert_eq!(called(&written.file), "Water (2)");
    assert!(written.is_beside);
    assert_eq!(fs::read(&theirs).unwrap(), b"made by hand");
}

/// A long presentation comes in portions.
#[test]
fn the_next_portion_goes_into_the_same_file() {
    let computer = Computer::default();
    let command = computer.slides().begins(None);
    let signal = Signal::default();
    for many in [10, 20, 30] {
        let before = command.kept().into_iter().next();
        let goes_on = many < 30;
        let written = command.write(&about("Water", many), before.as_ref(), goes_on, &signal);
        assert!(!written.unwrap().is_beside);
        let now = newest(&command);
        assert_eq!(
            (now.presentation.slides.len(), now.goes_on),
            (many, goes_on)
        );
        assert_eq!(command.did().unwrap().still_grows(), goes_on);
    }
    assert_eq!(computer.files("documents"), ["Water.pptx"]);
}

#[test]
fn a_change_goes_into_its_file_if_nobody_has_worked_on_it() {
    let computer = Computer::default();
    let slides = computer.slides();
    let first = write(&slides.begins(None), &about("Water", 1));
    let (second, _) = change(&slides, 2);
    assert!(second.file == first.file && !second.is_beside);

    fs::write(&first.file, "changed by hand").unwrap();
    let command = slides.begins(None);
    assert!(!newest(&command).is_untouched);
    let (third, _) = change(&slides, 3);
    assert_eq!(called(&third.file), "Water (2)");
    assert!(third.is_beside);
    assert_eq!(fs::read(&first.file).unwrap(), b"changed by hand");

    // From now on, that is the file of it.
    let (fourth, _) = change(&slides, 4);
    assert!(fourth.file == third.file && !fourth.is_beside);
}

/// The apps for presentations put such a file beside it. On a Mac, nothing else would keep openctrl from writing there.
#[test]
fn a_file_that_an_app_shows_stays_as_it_is() {
    let computer = Computer::default();
    let slides = computer.slides();
    let first = write(&slides.begins(None), &about("Water", 1));
    let before = fs::read(&first.file).unwrap();
    fs::write(first.file.with_file_name("~$Water.pptx"), "").unwrap();
    let (second, _) = change(&slides, 2);
    assert!(second.is_beside);
    assert_eq!(fs::read(&first.file).unwrap(), before);
}

/// The system can keep openctrl out of the documents.
#[test]
fn if_the_documents_are_shut_it_goes_into_the_next_folder() {
    let computer = Computer::default();
    fs::remove_dir(computer.documents()).unwrap();
    fs::write(computer.documents(), "no folder").unwrap();
    let command = computer.slides().begins(None);
    let written = write(&command, &about("Water", 1));
    assert_eq!(written.file, computer.0.root.join("downloads/Water.pptx"));
    assert_eq!(command.folder_of(&written.file), Some(Folder::Downloads));
}

#[test]
fn without_any_folder_the_person_hears_what_they_can_do() {
    let computer = Computer::default();
    fs::remove_dir(computer.documents()).unwrap();
    fs::remove_dir(computer.0.root.join("downloads")).unwrap();
    let command = computer.slides().begins(None);
    let written = command.write(&about("Water", 1), None, false, &Signal::default());
    let Err(NotWritten::Trouble(Trouble::Failed(why))) = written else {
        panic!("it is nowhere");
    };
    assert!(
        why.contains("Allow openctrl") || why.contains("allow openctrl"),
        "{why}"
    );
    assert!(command.did().is_none() && command.kept().is_empty());
}

/// Of what the system says, the AI gets 200 letters.
#[test]
fn every_reason_fits_into_what_the_ai_gets() {
    use std::io::ErrorKind::*;
    for kind in [
        StorageFull,
        PermissionDenied,
        NotFound,
        AlreadyExists,
        TimedOut,
    ] {
        let why = super::in_words(&kind.into());
        assert!(why.chars().count() <= 200, "{why}");
        assert!(why.to_lowercase().contains("say"), "{why}");
    }
}

/// So that the numbers of the slides are those that everybody sees.
#[test]
fn what_became_several_slides_is_told_and_kept_like_that() {
    let computer = Computer::default();
    let command = computer.slides().begins(None);
    let mut long = about("Water", 2);
    long.slides[0].points = vec!["It runs down from the hills into the town. ".repeat(4); 8];
    let written = write(&command, &long);
    assert!(!written.divided.is_empty() && written.presentation.slides.len() > 2);
    assert!(newest(&command).presentation == written.presentation);
}

#[test]
fn what_would_have_too_many_slides_is_not_written_at_all() {
    let computer = Computer::default();
    let slides = computer.slides();
    write(&slides.begins(None), &about("Water", 1));
    let command = slides.begins(None);
    let before = newest(&command);
    let mut long = about("Water", MOST_SLIDES);
    long.slides[0].points = vec!["It runs down from the hills into the town. ".repeat(4); 8];
    let written = command.write(&long, Some(&before), false, &Signal::default());
    let Err(NotWritten::TooMany(many)) = written else {
        panic!("there are too many");
    };
    assert!(many > MOST_SLIDES && command.did().is_none());
    assert!(newest(&command) == before);
}

#[test]
fn what_cannot_be_written_is_told_with_the_number_of_the_slide() {
    let computer = Computer::default();
    let command = computer.slides().begins(None);
    let mut with_picture = about("Water", 2);
    with_picture.slides[1].picture = Some(Picture::Kept("0123abcd".into()));
    let written = command.write(&with_picture, None, false, &Signal::default());
    let Err(NotWritten::Refused(why)) = written else {
        panic!("there is no such picture");
    };
    assert!(why.starts_with("Slide 2:"), "{why}");
    assert!(computer.files("documents").is_empty());
}

#[test]
fn after_stop_there_is_no_file() {
    let computer = Computer::default();
    let command = computer.slides().begins(None);
    let signal = Signal::default();
    signal.stop();
    let written = command.write(&about("Water", 1), None, false, &signal);
    assert!(matches!(
        written,
        Err(NotWritten::Trouble(Trouble::Stopped))
    ));
    assert!(computer.files("documents").is_empty() && command.did().is_none());
}

/// A name comes from the AI, and it is no way out of the folder.
#[test]
fn every_name_becomes_one_that_a_file_can_have() {
    for name in [
        "../../Water",
        "Water/Air",
        "con",
        "???",
        "",
        "\u{202e}xtpp",
        "जल",
    ] {
        let computer = Computer::default();
        let command = computer.slides().begins(None);
        let written = write(&command, &about(name, 1));
        assert_eq!(
            written.file.parent(),
            Some(&*computer.documents()),
            "{name}"
        );
        assert!(!written.is_beside, "{name}");
        assert_eq!(called(&written.file), file_name(name));
    }
    assert_eq!(file_name("???"), "Presentation");
}

#[test]
fn a_file_that_openctrl_wrote_opens_in_the_app() {
    let computer = Computer::default();
    let command = computer.slides().begins(None);
    let written = write(&command, &about("Water", 1));
    let app = command.app_for(None).unwrap();
    command
        .open(&written.file, &app, &Signal::default())
        .unwrap();
    assert_eq!(computer.opened(), ["Water in Slide Studio"]);
}

#[test]
fn nothing_opens_that_openctrl_has_not_written_or_in_an_app_that_stays_closed() {
    let computer = Computer::default();
    let command = computer.slides().begins(None);
    let theirs = computer.documents().join("Theirs.pptx");
    fs::write(&theirs, "made by hand").unwrap();
    let signal = Signal::default();
    let opened = command.open(&theirs, &studio(), &signal);
    assert!(matches!(opened, Err(Trouble::Failed(why)) if why.contains("only open")));

    let written = write(&command, &about("Water", 1));
    computer.0.hidden.lock().unwrap().push(studio().id);
    let opened = command.open(&written.file, &studio(), &signal);
    assert!(matches!(opened, Err(Trouble::Failed(_))));
    assert!(computer.opened().is_empty());
}

/// The AI begins while the person still speaks, and they may say something else.
#[test]
fn while_the_person_speaks_nothing_is_written_and_nothing_opens() {
    let computer = Computer::default();
    let slides = computer.slides();
    let written = write(&slides.begins(None), &about("Water", 1));
    let early = OnlyTells(slides.begins(None));
    let signal = Signal::default();
    let again = early.write(&about("Air", 1), None, false, &signal);
    assert!(matches!(again, Err(NotWritten::Trouble(Trouble::Stopped))));
    assert!(early.open(&written.file, &studio(), &signal).is_err());
    assert!(early.kept().len() == 1 && early.app_for(None) == Some(studio()));
    assert_eq!(computer.files("documents"), ["Water.pptx"]);
    assert!(computer.opened().is_empty());
}

fn picture(side: u32, color: impl Fn(u32) -> [u8; 4]) -> Finished {
    let mut pixels = Pixmap::new(side, side).unwrap();
    for (number, pixel) in (0..).zip(pixels.data_mut().as_chunks_mut::<4>().0) {
        *pixel = color(number);
    }
    Finished {
        picture: Arc::new(pixels),
        scale: 2.0,
        about: Default::default(),
        hidden: Vec::new(),
    }
}

/// Like a photo of sand: pixels beside each other are nearly alike, but never the same.
fn sand(number: u32) -> [u8; 4] {
    // Mixed well, or the file would find a pattern in it.
    let mixed = [2_654_435_761, 2_246_822_507, 3_266_489_909];
    let mixed = mixed.iter().fold(number, |it, by: &u32| {
        let it = it.wrapping_mul(*by);
        it ^ (it >> 15)
    });
    let [red, green, blue, _] = mixed.to_be_bytes();
    [200 + red % 32, 170 + green % 32, 120 + blue % 32, 255]
}

#[test]
fn the_newest_picture_stands_on_a_slide() {
    let computer = Computer::default();
    let command = computer.slides().begins(None);
    assert!(command.newest_picture().unwrap().is_none());
    *computer.0.newest.lock().unwrap() = Some(picture(40, |_| [10, 200, 30, 255]));
    let name = command.newest_picture().unwrap().unwrap();
    assert_eq!(command.newest_picture().unwrap().as_ref(), Some(&name));
    let mut with_picture = about("Water", 1);
    let plain = write(&command, &with_picture);
    with_picture.slides[0].picture = Some(Picture::Kept(name));
    let with_it = write(&command, &with_picture);
    let size = |it: &Written| fs::metadata(&it.file).unwrap().len();
    assert!(size(&with_it) > size(&plain));
}

/// A photo as it comes from the library would make the file slow.
#[test]
fn a_large_photo_becomes_a_smaller_file() {
    let large = picture(1_600, sand);
    let whole = openctrl_picture::file::png(&large.picture, 2.0).unwrap();
    let photo = super::for_a_slide(&large).unwrap();
    println!("{} bytes became {}", whole.len(), photo.len());
    assert!(photo.starts_with(&[0xff, 0xd8]) && photo.len() < whole.len());
    let drawing = super::for_a_slide(&picture(1_200, |_| [10, 200, 30, 255])).unwrap();
    assert!(drawing.starts_with(b"\x89PNG"));
    // A photo has no way to say that one can look through it.
    let glass = super::for_a_slide(&picture(1_600, |it| sand(it).map(|it| it / 2))).unwrap();
    assert!(glass.starts_with(b"\x89PNG"));
}

/// Otherwise the AI would say that there is no picture, and the person sees one.
#[test]
fn a_picture_that_cannot_be_put_aside_is_told() {
    let computer = Computer::default();
    let command = computer.slides().begins(None);
    *computer.0.newest.lock().unwrap() = Some(picture(4, sand));
    fs::create_dir_all(computer.0.root.join("openctrl")).unwrap();
    fs::write(computer.0.root.join("openctrl/slides"), "in the way").unwrap();
    let Err(Trouble::Failed(why)) = command.newest_picture() else {
        panic!("it is nowhere");
    };
    assert!(why.contains("picture could not be put aside"), "{why}");
}

/// Somebody can say the ending as well, and the AI writes it.
#[test]
fn a_name_gets_its_ending_once() {
    for (name, file) in [
        ("Water pollution.pptx", "Water pollution"),
        ("Budget.PPTX", "Budget"),
        ("Notes.ppt", "Notes"),
        ("Water.pptx.pptx", "Water"),
        (".pptx", "Presentation"),
        ("Version 2.0", "Version 2.0"),
    ] {
        let computer = Computer::default();
        let written = write(&computer.slides().begins(None), &about(name, 1));
        assert_eq!(called(&written.file), file, "{name}");
        assert!(!written.is_beside, "{name}");
    }
}

/// The AI would hear that there was a file with this name already.
#[test]
fn a_name_that_was_cut_off_is_still_the_name() {
    for (file, name, is_it) in [
        ("Water.pptx", "Water", true),
        ("Water (2).pptx", "Water", false),
        ("Water in the ci.pptx", "Water in the city", true),
        ("Water in the ci (2).pptx", "Water in the city", false),
    ] {
        assert_eq!(has_this_name(Path::new(file), name), is_it, "{file}");
    }
}
