//! In the file manager of the system, with a folder of its own.

use super::*;
use std::fs;
use std::process;

/// The window with this folder. It is closed at the end, whatever happens.
struct Folder {
    mac: Mac,
    place: PathBuf,
    name: String,
}

impl Folder {
    fn open(files: &[&str]) -> Folder {
        let name = format!("openctrl-names-{}", process::id());
        let place = env::temp_dir().join(&name);
        fs::create_dir_all(&place).unwrap();
        for file in files {
            fs::write(place.join(file), "Room 4 at ten\n").unwrap();
        }
        assert!(Command::new("open").arg(&place).status().unwrap().success());
        let found = Command::new("pgrep").args(["-x", "Finder"]).output();
        let pid = String::from_utf8(found.unwrap().stdout).unwrap();
        let mut mac = Mac::new(&env::temp_dir().join(format!("{name}-switched")));
        mac.only = Some(pid.trim().parse().unwrap());
        let mut folder = Folder { mac, place, name };
        folder.until(|look| look.controls.iter().any(|it| it.name.contains(files[0])));
        folder
    }

    fn until(&mut self, is_so: impl Fn(&Look) -> bool) -> Look {
        let end = Instant::now() + PATIENCE;
        loop {
            let look = self.mac.look(false);
            let is_here = |look: &Look| {
                let window = look.window.as_ref();
                window.is_some_and(|it| it.title == self.name)
            };
            if let Ok(look) = look.as_ref()
                && is_here(look)
                && is_so(look)
            {
                return look.clone();
            }
            assert!(Instant::now() < end, "it did not come: {look:#?}");
            thread::sleep(Duration::from_millis(50));
        }
    }

    fn run(&mut self, look: &Look, action: Action) -> Result<Option<String>, Trouble> {
        let target = self.mac.find(&action, look)?;
        self.mac.act(approve(&action, &target), &Signal::default())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Ok(look) = self.mac.look(false)
            && look.window.as_ref().is_some_and(|it| it.title == self.name)
            && let Some(close) = look.controls.iter().find(|it| it.name == "Close window")
        {
            let _ = self.run(&look, Action::Press(close.id));
        }
        let _ = fs::remove_dir_all(&self.place);
    }
}

#[test]
#[ignore = "needs a screen"]
fn a_file_gets_another_name() {
    let mut folder = Folder::open(&["draft-notes.txt", "old-notes.txt"]);
    let look = folder.until(|_| true);
    let file = |it: &&Control| it.name == "draft-notes.txt" && it.role != Role::Text;
    let file = look.controls.iter().find(file).unwrap().id;
    assert_eq!(folder.run(&look, Action::Press(file)), Ok(None));
    let look = folder.until(|_| true);
    let file = |it: &&Control| it.name == "draft-notes.txt" && it.role != Role::Text;
    let file = look.controls.iter().find(file).unwrap().id;
    let done = folder.run(&look, Action::Key(file, keys("return", false)));
    assert_eq!(done, Ok(None));
    let is_field = |it: &Control| it.role == Role::TextField && it.focused;
    let look = folder.until(|look| look.controls.iter().any(is_field));
    let field = look.controls.iter().find(|it| is_field(it)).unwrap().id;
    let typed = folder.run(&look, Action::Type(field, "meeting-notes".into()));
    assert_eq!(typed, Ok(None));
    let look = folder.until(|look| look.controls.iter().any(is_field));
    let field = look.controls.iter().find(|it| is_field(it)).unwrap().id;
    let done = folder.run(&look, Action::Key(field, keys("return", false)));
    assert_eq!(done, Ok(None));
    let end = Instant::now() + PATIENCE;
    while !folder.place.join("meeting-notes.txt").is_file() {
        assert!(Instant::now() < end, "it still has its old name");
        thread::sleep(Duration::from_millis(50));
    }
    assert!(folder.place.join("old-notes.txt").is_file());
}
