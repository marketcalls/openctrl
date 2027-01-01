use super::*;
use openctrl_core::album::Album;
use openctrl_picture::About;

/// Somebody who never takes a picture finds nothing new in their folder.
#[test]
fn making_it_touches_nothing() {
    let folder = std::env::temp_dir().join(format!("openctrl-pictures-{}", std::process::id()));
    let store = Store::new(&folder);
    store.rests();
    assert!(!folder.exists());
}

/// Above all it never says that something is kept, saved or deleted that is not.
#[test]
fn what_does_not_work_yet_says_so() {
    let store = Store::new(Path::new("nowhere"));
    let picture = Finished {
        picture: Arc::new(Pixmap::new(2, 1).unwrap()),
        scale: 1.0,
        about: Arc::new(About::default()),
    };
    for told in [
        store.copy(&picture),
        store.save(None, &picture, &SaveAs::default()),
        store.print(&picture, &Signal::default()),
        store.delete(&[]),
        store.bring_back(),
    ] {
        assert_eq!(told, Err(NOT_YET.into()));
    }
    assert_eq!(store.search(&Search::default()), Err(NOT_YET.into()));
}

/// "Take a screenshot" saves it at once, and only then the library hears of it.
#[test]
fn a_screenshot_is_in_the_library_as_the_file_that_it_is() {
    let folder = std::env::temp_dir().join(format!("openctrl-saved-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("Screenshot 2027-01-01 at 10.42.07.png");
    let png = openctrl_picture::file::png(&Pixmap::new(30, 20).unwrap(), 2.0).unwrap();
    std::fs::write(&file, png).unwrap();
    let store = Store::new(&folder);
    let time = [2027, 1, 1, 10, 42, 7];
    let id = store.keep_saved(&file, time).unwrap();
    let album = Album::open(&folder.join("pictures"));
    let entry = album.get(&id).unwrap();
    assert_eq!(entry.file.as_ref(), Some(&file));
    assert_eq!((entry.width, entry.height), (30, 20));
    assert_eq!(entry.taken, time);
    assert!(entry.bytes > 0 && entry.original.is_none());
    // Nobody can read what it shows, and it may be a password.
    assert!(entry.words.is_empty());

    // It went away in the meantime, or is no picture.
    std::fs::write(&file, "GIF").unwrap();
    assert!(store.keep_saved(&file, time).is_err());
    std::fs::remove_file(&file).unwrap();
    assert!(store.keep_saved(&file, time).is_err());
    std::fs::remove_dir_all(&folder).unwrap();
}
