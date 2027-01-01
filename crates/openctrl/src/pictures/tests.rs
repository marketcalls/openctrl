use super::*;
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
