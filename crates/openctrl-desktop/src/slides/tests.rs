use super::*;
use std::cell::Cell;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

/// A folder that is gone afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let name = format!("openctrl-test-{}-slides-{name}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
        let file = self.0.join(name);
        fs::write(&file, text).unwrap();
        file
    }

    fn all(&self) -> Vec<(String, String)> {
        let files = fs::read_dir(&self.0).unwrap().map(Result::unwrap);
        let mut all: Vec<_> = files
            .map(|it| {
                let name = it.file_name().to_string_lossy().into_owned();
                (name, fs::read_to_string(it.path()).unwrap())
            })
            .collect();
        all.sort();
        all
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn running(name: &str, id: &str) -> Running {
    Running {
        name: name.into(),
        id: id.into(),
        pid: 0,
    }
}

/// As a Mac names them, and then as Windows does.
fn computers() -> [Vec<Running>; 2] {
    [
        vec![
            running("Lantern", "com.example.lantern"),
            running("Example Deck Studio", "com.example.deck"),
            running("Preview", "com.apple.Preview"),
        ],
        vec![
            running("Lantern 2027", "lantern.exe"),
            running("Deck", "example.deck_8wekyb3d8bbwe!app"),
            running("Pick an app", "OpenWith.exe"),
        ],
    ]
}

fn chosen(wished: Option<&str>, apps: &[Running]) -> Option<String> {
    choose(wished, apps.to_vec()).map(|app| app.id)
}

#[test]
fn without_a_wish_it_is_the_app_that_the_system_would_take() {
    for apps in computers() {
        assert_eq!(chosen(None, &apps).as_ref(), Some(&apps[0].id));
    }
}

#[test]
fn the_app_that_the_person_names_comes_first_and_an_unknown_name_changes_nothing() {
    for apps in computers() {
        for name in ["deck", "the Deck app", "Deck."] {
            assert_eq!(
                chosen(Some(name), &apps),
                Some(apps[1].id.clone()),
                "{name}"
            );
        }
        assert_eq!(chosen(Some("lantern"), &apps), Some(apps[0].id.clone()));
        for name in ["Somethingelse", "", "the app", "take a screenshot"] {
            assert_eq!(
                chosen(Some(name), &apps),
                Some(apps[0].id.clone()),
                "{name}"
            );
        }
    }
}

/// Such an app shows the slides and lets nobody change them, and the other one only asks which app to take.
#[test]
fn an_app_that_only_previews_files_does_not_count() {
    for mut apps in computers() {
        apps.rotate_right(1);
        assert_eq!(chosen(None, &apps).as_ref(), Some(&apps[1].id));
        let name = apps[0].name.clone();
        assert_eq!(chosen(Some(&name), &apps).as_ref(), Some(&apps[1].id));
        assert_eq!(chosen(None, &apps[..1]), None, "{name}");
    }
    let office = "Microsoft.MicrosoftOfficeHub_8wekyb3d8bbwe!Microsoft.MicrosoftOfficeHub";
    assert_eq!(chosen(None, &[running("Hub", office)]), None);
    assert_eq!(chosen(None, &[running("Nobody", "")]), None);
    assert_eq!(chosen(Some("deck"), &[]), None);
}

/// People say such a name instead of "presentation". One that only previews files is none of them.
#[test]
fn every_app_that_changes_presentations_is_named() {
    for apps in computers() {
        let all: Vec<_> = apps[..2].iter().map(|it| it.name.clone()).collect();
        assert_eq!(names(apps), all);
    }
}

/// Only asks, and prints what this computer says.
#[test]
fn the_system_can_be_asked_which_app_it_takes() {
    let apps = apps::for_files(ENDING);
    println!(
        "{apps:?}\nso it is {:?} of {:?}",
        app(None),
        names_of_apps()
    );
    assert!(apps.iter().all(|it| !it.id.is_empty() && it.pid == 0));
    assert!(app(None).is_none_or(|app| apps.contains(&app)));
    assert_eq!(apps::for_files("no-app-opens-this"), []);
}

fn no_app() -> Running {
    running("Nobody", "example.there.is.no.such.app")
}

#[test]
fn only_a_file_that_is_a_presentation_is_handed_over() {
    let folder = Folder::new("handed");
    let file = folder.file("Water.pptx", "slides");
    let handed = Cell::new(None);
    let open = |file: &Path, app: &Running, signal: &Signal| {
        handed.set(None);
        let hand_over = |file: &Path| {
            handed.set(Some(file.to_path_buf()));
            Ok(())
        };
        (open_by(file, app, signal, hand_over), handed.take())
    };
    let signal = Signal::default();
    assert_eq!(
        open(&file, &no_app(), &signal),
        (Ok(()), Some(file.clone()))
    );
    // Without an app, the folder opens.
    let nobody = Running::default();
    assert_eq!(open(&file, &nobody, &signal), (Ok(()), Some(file.clone())));

    let other = folder.file("Water.command", "anything");
    let gone = folder.0.join("Air.pptx");
    for file in [&other, &gone, &folder.0] {
        let (why, handed) = open(file, &no_app(), &signal);
        assert!(matches!(why, Err(Trouble::Failed(_))), "{why:?}");
        assert_eq!(handed, None);
    }
    for app in &computers().map(|it| it[2].clone()) {
        let (why, handed) = open(&file, app, &signal);
        assert!(matches!(why, Err(Trouble::Failed(_))), "{app:?}");
        assert_eq!(handed, None);
    }
    signal.stop();
    let stopped = (Err(Trouble::Stopped), None);
    assert_eq!(open(&file, &no_app(), &signal), stopped);
}

/// Goes the whole way to the system, which knows no such app.
#[test]
fn an_app_that_is_gone_opens_nothing() {
    let folder = Folder::new("gone");
    let file = folder.file("Water.pptx", "slides");
    let opened = open(&file, &no_app(), &Signal::default());
    assert_eq!(opened, Err(Trouble::Gone));
}

#[test]
fn the_places_for_new_files_are_folders_of_the_person() {
    let folders = folders();
    println!("{folders:?}");
    assert!(folders.len() >= 2);
    assert!(folders.iter().all(|(_, place)| place.is_absolute()));
    let home = (
        openctrl_core::folder::Folder::Home,
        std::env::home_dir().unwrap(),
    );
    assert!(folders.contains(&home), "{home:?}");
}

#[test]
fn a_new_one_takes_no_place_that_is_taken() {
    let folder = Folder::new("new");
    folder.file("Water.pptx", "of somebody else");
    let file = write_new(&folder.0, "Water", b"new").unwrap();
    assert_eq!(file, folder.0.join("Water (2).pptx"));
    let expected = [
        ("Water (2).pptx", "new"),
        ("Water.pptx", "of somebody else"),
    ];
    assert_eq!(folder.all(), expected.map(|(a, b)| (a.into(), b.into())));
}

#[test]
fn a_file_is_replaced_only_if_nobody_has_worked_on_it() {
    let folder = Folder::new("over");
    let file = folder.file("Water.pptx", "old");
    let over = |ours| write_over(&file, "Water", b"new", move || ours).unwrap();
    assert_eq!(over(false), folder.0.join("Water (2).pptx"));
    assert_eq!(fs::read_to_string(&file).unwrap(), "old");
    assert_eq!(over(true), file);
    let expected = [("Water (2).pptx", "new"), ("Water.pptx", "new")];
    assert_eq!(folder.all(), expected.map(|(a, b)| (a.into(), b.into())));
}

/// Whoever types into the slides at this moment would lose it at the next save, because the app writes what it has.
#[test]
fn a_file_that_an_app_shows_stays_as_it_is() {
    for sign in ["~$Water.pptx", ".~lock.Water.pptx#"] {
        let folder = Folder::new("shown");
        let file = folder.file("Water.pptx", "old");
        let sign = folder.file(sign, "");
        let new = write_over(&file, "Water", b"new", || true).unwrap();
        assert_eq!(new, folder.0.join("Water (2).pptx"));
        assert_eq!(fs::read_to_string(&file).unwrap(), "old");
        // The app is done, but only after a moment.
        thread_removes(sign);
        assert_eq!(write_over(&file, "Water", b"new", || true).unwrap(), file);
    }
}

fn thread_removes(sign: PathBuf) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(100));
        fs::remove_file(sign).unwrap();
    });
}

#[test]
fn a_file_that_was_deleted_meanwhile_comes_back_under_its_name() {
    let folder = Folder::new("deleted");
    let file = folder.0.join("Water (2).pptx");
    let new = write_over(&file, "Water", b"new", || true).unwrap();
    assert_eq!(new, folder.0.join("Water.pptx"));
    let nowhere = write_over(&file.join("none/Water.pptx"), "Water", b"new", || true);
    assert!([ErrorKind::NotFound, ErrorKind::NotADirectory].contains(&nowhere.unwrap_err().kind()));
    assert_eq!(folder.all().len(), 1, "nothing half stays behind");
}

/// Windows says it itself, whatever the app puts beside the file.
#[cfg(windows)]
#[test]
fn a_file_that_an_app_has_locked_stays_as_it_is() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = Folder::new("locked");
    let file = folder.file("Water.pptx", "old");
    let held = fs::File::options()
        .read(true)
        .share_mode(1)
        .open(&file)
        .unwrap();
    let new = write_over(&file, "Water", b"new", || true).unwrap();
    assert_eq!(new, folder.0.join("Water (2).pptx"));
    drop(held);
    assert_eq!(fs::read_to_string(&file).unwrap(), "old");
}
