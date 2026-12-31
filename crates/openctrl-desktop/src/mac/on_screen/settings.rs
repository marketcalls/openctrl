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
    let look = pages.until("System Settings > Sound");
    let row = look
        .controls
        .iter()
        .find(|it| it.role == Role::Row && it.name == "Bluetooth");
    let press = Action::Press(row.expect("no row Bluetooth").id);
    let target = pages.mac.find(&press, &look).unwrap();
    pages
        .mac
        .act(approve(&press, &target), &Signal::default())
        .unwrap();
    pages.until("System Settings > Bluetooth");

    pages.select("com.apple.settings.PrivacySecurity");
    pages.until("System Settings > Privacy & Security");
    // The page has its title before it has its entries.
    let entry = || find(&pages.window(), &is_marked("Bluetooth_Navigator"));
    let end = Instant::now() + PATIENCE;
    while entry().is_none() {
        assert!(Instant::now() < end, "no entry Bluetooth");
        thread::sleep(Duration::from_millis(50));
    }
    entry().unwrap().perform("AXPress").unwrap();
    pages.until("System Settings > Privacy & Security > Bluetooth");
}
