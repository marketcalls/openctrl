//! In the settings of the system: a copy of their own, beside the one that the person may have open. Nothing is changed there, and
//! no failure shows more than the names of pages, because the names of networks and devices are private.

use super::*;

const SETTINGS: &str = "/System/Applications/System Settings.app";

struct Pages {
    mac: Mac,
    pid: u32,
}

fn all() -> Vec<u32> {
    let found = system::running_from(Path::new(SETTINGS));
    found.into_iter().map(|it| it.pid).collect()
}

/// The first thing below this one for which it is true.
fn find(inside: &Element, is_it: &impl Fn(&Element) -> bool) -> Option<Element> {
    if is_it(inside) {
        return Some(inside.clone());
    }
    let children = inside.many("AXChildren");
    children.iter().find_map(|it| find(it, is_it))
}

fn is_marked(mark: &str) -> impl Fn(&Element) -> bool {
    move |it: &Element| {
        it.text("AXIdentifier")
            .is_some_and(|it| it.starts_with(mark))
    }
}

impl Pages {
    fn open() -> Pages {
        let before = all();
        let mut open = Command::new("open");
        assert!(open.args(["-n", SETTINGS]).status().unwrap().success());
        let end = Instant::now() + PATIENCE;
        let pid = loop {
            if let Some(pid) = all().into_iter().find(|it| !before.contains(it)) {
                break pid;
            }
            assert!(Instant::now() < end, "no second one");
            thread::sleep(Duration::from_millis(50));
        };
        let notes = env::temp_dir().join(format!("openctrl-{pid}-switched"));
        let mut mac = Mac::new(&notes);
        mac.only = Some(pid);
        Pages { mac, pid }
    }

    fn until(&mut self, title: &str) -> Look {
        let end = Instant::now() + PATIENCE;
        loop {
            let look = self.mac.look(false);
            let window = look.as_ref().ok().and_then(|it| it.window.clone());
            if window.as_ref().is_some_and(|it| it.title == title) {
                return look.unwrap();
            }
            let title = window.map(|it| it.title);
            assert!(Instant::now() < end, "it stands on {title:?}");
            thread::sleep(Duration::from_millis(50));
        }
    }

    fn window(&self) -> Element {
        let app = Element::app(self.pid);
        let end = Instant::now() + PATIENCE;
        loop {
            if let Some(window) = app.many("AXWindows").into_iter().next() {
                return window;
            }
            assert!(Instant::now() < end, "no window");
            thread::sleep(Duration::from_millis(50));
        }
    }

    fn press_row(&mut self, look: &Look, name: &str) -> Result<Option<String>, Trouble> {
        let is_it = |it: &&Control| it.role == Role::Row && it.name == name;
        let row = look.controls.iter().find(is_it).expect("no such row");
        let press = Action::Press(row.id);
        let target = self.mac.find(&press, look)?;
        self.mac.act(approve(&press, &target), &Signal::default())
    }

    /// Without the rules, because they keep openctrl away from the page about privacy.
    fn select(&self, mark: &str) {
        let is_row = |it: &Element| {
            it.text("AXRole").as_deref() == Some("AXRow") && find(it, &is_marked(mark)).is_some()
        };
        let row = find(&self.window(), &is_row).expect("the row is not there");
        row.set("AXSelected", &Value::Flag(true)).unwrap();
    }
}

impl Drop for Pages {
    fn drop(&mut self) {
        let pid = self.pid.to_string();
        let _ = Command::new("kill").arg(pid).status();
    }
}

#[test]
#[ignore = "needs a screen that nobody uses"]
fn a_page_about_privacy_is_told_from_the_one_with_the_same_name() {
    let mut pages = Pages::open();
    pages.window();
    thread::sleep(A_WHILE);
    pages.select("com.apple.Sound-Settings");
    let end = Instant::now() + PATIENCE;
    loop {
        // As before each step of a task.
        let settled = pages.mac.settle(LONG);
        let look = pages.until("System Settings > Sound");
        match pages.press_row(&look, "Bluetooth") {
            Ok(_) => break,
            // A page can go on building itself without saying so. Half of one is never pressed, and the step begins again.
            Err(Trouble::Gone | Trouble::Slow) if Instant::now() < end => {
                println!("the page changed once more, although it was {settled:?}");
            }
            Err(trouble) => panic!("{trouble:?}"),
        }
    }
    pages.until("System Settings > Bluetooth");

    pages.select("com.apple.settings.PrivacySecurity");
    pages.until("System Settings > Privacy & Security");
    // Its entries come after the title, and some of them are made again a moment later.
    pages.mac.settle(LONG);
    let end = Instant::now() + PATIENCE;
    let press = |it: Element| it.perform("AXPress").is_ok();
    while !find(&pages.window(), &is_marked("Bluetooth_Navigator")).is_some_and(press) {
        assert!(Instant::now() < end, "no entry Bluetooth");
        thread::sleep(Duration::from_millis(50));
    }
    pages.until("System Settings > Privacy & Security > Bluetooth");
}
