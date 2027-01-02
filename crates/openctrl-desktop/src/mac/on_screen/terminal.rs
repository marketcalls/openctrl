//! In a terminal of the system: one of its own, beside the one that the person may have open.

use super::*;
use openctrl_core::screen::Control;
use std::fs;
use std::os::unix::fs::PermissionsExt;

const TERMINAL: &str = "com.apple.Terminal";
/// Neither the settings nor the history of the person's own shell.
const SHELL: &str = "#!/bin/zsh -f\nexport PS1='%% '; cd /; clear; exec /bin/zsh -f\n";

struct Shell {
    mac: Mac,
    pid: u32,
    folder: PathBuf,
}

fn all() -> Vec<u32> {
    let found = system::running_from(Path::new("/System/Applications/Utilities/Terminal.app"));
    found.into_iter().map(|it| it.pid).collect()
}

impl Shell {
    fn open() -> Shell {
        let folder = env::temp_dir().join(format!("openctrl-shell-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let script = folder.join("shell.command");
        fs::write(&script, SHELL).unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        let before = all();
        let mut open = Command::new("open");
        open.args(["-n", "-a", "Terminal"]).arg(&script);
        // It leaves the windows alone that the other one wants to open again.
        open.args(["--args", "-ApplePersistenceIgnoreState", "YES"]);
        assert!(open.status().unwrap().success());
        let end = Instant::now() + PATIENCE;
        let pid = loop {
            if let Some(pid) = all().into_iter().find(|it| !before.contains(it)) {
                break pid;
            }
            assert!(Instant::now() < end, "no second terminal");
            thread::sleep(Duration::from_millis(50));
        };
        let mut mac = Mac::new(&folder.join("switched"));
        mac.only = Some(pid);
        let mut shell = Shell { mac, pid, folder };
        shell.until(|text| text.trim_end().ends_with('%'));
        shell
    }

    fn text(look: &Look) -> Option<&Control> {
        look.controls.iter().find(|it| it.role == Role::TextArea)
    }

    fn until(&mut self, is_so: impl Fn(&str) -> bool) -> Look {
        let end = Instant::now() + PATIENCE;
        loop {
            let look = self.mac.look(false);
            if let Ok(look) = look.as_ref()
                && let Some(text) = Shell::text(look)
                && is_so(text.value.as_deref().unwrap_or_default())
            {
                return look.clone();
            }
            assert!(Instant::now() < end, "it did not come: {look:#?}");
            thread::sleep(Duration::from_millis(50));
        }
    }

    fn run(&mut self, action: impl Fn(ControlId) -> Action) -> Result<Option<String>, Trouble> {
        let look = self.mac.look(false)?;
        assert_eq!(look.front.id, TERMINAL);
        assert_eq!(look.front.pid, self.pid);
        let action = action(Shell::text(&look).unwrap().id);
        let target = self.mac.find(&action, &look)?;
        self.mac.act(approve(&action, &target), &Signal::default())
    }

    fn enter(&mut self, line: &str) {
        let typed = self.run(|it| Action::Type(it, line.into()));
        assert_eq!(typed, Ok(None), "{line}");
        self.until(|text| text.trim_end().ends_with(line));
        let pressed = self.run(|it| Action::Key(it, keys("return", false)));
        assert_eq!(pressed, Ok(None), "{line}");
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        let _ = Command::new("kill")
            .args(["-9", &self.pid.to_string()])
            .status();
        let _ = fs::remove_dir_all(&self.folder);
    }
}

#[test]
#[ignore = "opens a terminal"]
fn a_command_is_typed_run_and_read_in_a_terminal() {
    let mut shell = Shell::open();
    shell.enter("echo sum $((40 + 2))");
    shell.until(|text| text.ends_with("\nsum 42\n%"));

    // Far more than its window shows, and more than a look shows.
    shell.enter("seq 1 6000; echo CI is green");
    let look = shell.until(|text| text.ends_with("\n6000\nCI is green\n%"));
    let shown = Shell::text(&look).unwrap().value.clone().unwrap();
    assert!(!shown.contains("sum 42"));
    let read = shell.run(Action::ReadText).unwrap().unwrap();
    assert!(read.ends_with("\n6000\nCI is green\n%"), "{read}");
    assert!(read.contains("\n4000\n") && !read.contains("sum 42"));

    // Whoever watches it sees every new line, although it has the focus.
    let window = look.window.unwrap().id;
    shell.enter("sleep 1; echo over at last");
    let watched = |shell: &mut Shell| shell.mac.texts_in(window).unwrap().join("\n");
    assert!(!watched(&mut shell).contains("\nover at last"));
    let end = Instant::now() + PATIENCE;
    while !watched(&mut shell).contains("\nover at last") {
        assert!(Instant::now() < end);
        thread::sleep(Duration::from_millis(100));
    }

    // While something is written there without an end, keys still arrive.
    shell.enter(
        "i=0; while read -t 0.05 -k 1 x; [ -z \"$x\" ]; do echo busy $((i++)); done; echo stopped",
    );
    shell.until(|text| text.contains("\nbusy 9\n"));
    let pressed = shell.run(|it| Action::Key(it, keys("q", false)));
    assert_eq!(pressed, Ok(None));
    shell.until(|text| text.contains("stopped\n"));
}
