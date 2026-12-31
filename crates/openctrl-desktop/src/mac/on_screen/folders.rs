//! In the file manager that the person uses too: only windows that were not there before are closed again, and nothing in a folder
//! is read out.

use super::*;
use openctrl_core::folder::Folder;

fn windows_of(app: &Element) -> Vec<Element> {
    app.many("AXWindows")
}

#[test]
#[ignore = "opens folders"]
fn a_folder_of_the_person_opens_in_front() {
    let notes = env::temp_dir().join(format!("openctrl-{}-folders", std::process::id()));
    let mut mac = Mac::new(&notes);
    let look = Look::default();
    let mut titles = Vec::new();
    for folder in [Folder::Downloads, Folder::Trash] {
        let action = Action::OpenFolder(folder);
        let target = mac.find(&action, &look).unwrap();
        assert_eq!(target.app.id, "com.apple.finder");
        let pid = system::running_from(Path::new("/System/Library/CoreServices/Finder.app"));
        let manager = Element::app(pid[0].pid);
        let before = windows_of(&manager);
        let done = mac.act(approve(&action, &target), &Signal::default());
        assert_eq!(done, Ok(None), "{folder:?}");
        thread::sleep(Duration::from_millis(600));
        assert_eq!(mac.front_pid().ok(), Some(pid[0].pid));
        let front = manager.one("AXFocusedWindow").unwrap();
        titles.push(front.text("AXTitle").unwrap_or_default());
        if !before.contains(&front) {
            let close = front.one("AXCloseButton").unwrap();
            close.perform("AXPress").unwrap();
        }
    }
    println!("{titles:?}");
    assert_ne!(titles[0], titles[1]);
    assert!(titles.iter().all(|title| !title.is_empty()), "{titles:?}");
}
