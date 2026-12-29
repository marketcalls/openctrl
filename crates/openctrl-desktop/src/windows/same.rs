//! Which of the open windows belong to the app that a person means.
//!
//! One app can have many windows, in one process or in one for each. And one process can show the windows of many apps: a part of
//! Windows draws the frame around every app from the store, also while the app itself is asleep.

use super::names::{is_from_store, is_made_of_a_website, program_name};
use openctrl_core::screen::{Running, Target};

/// What is known about an open window. `W` is how the system names it.
#[derive(Clone, Debug)]
pub struct Shown<W> {
    pub window: W,
    pub app: Running,
    /// The entry of the Start menu that the window says it belongs to, in small letters. Empty if it says none.
    pub entry: String,
    /// The id of the program itself. In a console it is another one than that of the app.
    pub inside: String,
    /// What the makers of the program call it.
    pub program: String,
    /// The file of the program.
    pub file: String,
}

/// An app of the Start menu. Without an id if other windows of its program are something else.
#[derive(Clone, Debug)]
pub struct Listed {
    pub name: String,
    pub id: String,
    /// What the Start menu itself knows it by, in small letters.
    pub entry: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Meant<W> {
    /// With all of its windows, from the front to the back.
    One(Running, Vec<W>),
    Several,
    Nobody,
}

impl<W> Shown<W> {
    /// Its program is a browser and says nothing about which app it is.
    fn is_website(&self) -> bool {
        is_made_of_a_website(&self.entry, &self.app.id)
    }

    /// By what the makers wrote into the program, or by its file.
    fn is_called(&self, name: &str) -> bool {
        let is_it = |it: &str| !it.is_empty() && it.to_lowercase() == name.trim().to_lowercase();
        let files = [self.app.id.as_str(), self.file.as_str()].map(program_name);
        is_it(&self.app.name) || !self.is_website() && files.iter().any(|it| is_it(it))
    }

    fn is(&self, listed: &Listed) -> bool {
        if !self.entry.is_empty() && self.entry == listed.entry {
            return true;
        }
        let is_known = !listed.id.is_empty() && !runs_others(&listed.id) && !self.is_website();
        is_known && [&self.app.id, &self.inside].contains(&&listed.id)
    }

    /// Whether both windows belong to one app. If in doubt they do not, because all of its windows are closed together.
    fn is_same_app(&self, other: &Shown<W>) -> bool {
        if self.is_website() || other.is_website() {
            return self.entry == other.entry;
        }
        let (a, b) = (&self.app, &other.app);
        // Only the maker of an app from the store can give it its id.
        if a.id != b.id || is_from_store(&a.id) {
            return a.id == b.id;
        }
        // Any program can have the same file name as another one.
        let is_known = !a.id.is_empty() && !runs_others(&self.inside);
        a.name == b.name && self.inside == other.inside && (is_known || a.pid == b.pid)
    }
}

/// Programs that do nothing by themselves. What they run can be anything, and nothing here says what it is.
pub fn runs_others(id: &str) -> bool {
    matches!(
        id,
        "java.exe"
            | "javaw.exe"
            | "python.exe"
            | "pythonw.exe"
            | "electron.exe"
            | "rundll32.exe"
            | "mmc.exe"
            | "mshta.exe"
            | "wscript.exe"
    )
}

/// Whether a wait still looks at the window that was judged. Nothing is sent to it, and that it changes is what the wait is for.
pub fn is_same_window(judged: &Target, now: &Target) -> bool {
    let id = |it: &Target| it.window.as_ref().map(|it| it.id);
    judged.app == now.app && id(judged) == id(now)
}

/// `open` are the windows from the front to the back, and `listed` is what the Start menu has under this name.
pub fn meant<W: Copy>(open: &[Shown<W>], name: &str, listed: Option<&Listed>) -> Meant<W> {
    let is_it = |it: &&Shown<W>| it.is_called(name) || listed.is_some_and(|listed| it.is(listed));
    let mut found = open.iter().filter(is_it);
    let Some(first) = found.next() else {
        return Meant::Nobody;
    };
    if !found.all(|it| first.is_same_app(it)) {
        return Meant::Several;
    }
    let windows = open.iter().filter(|it| first.is_same_app(it));
    // The rules compare it with the name that the person used.
    let name = match listed {
        Some(listed) if !first.is_called(name) => listed.name.clone(),
        _ => first.app.name.clone(),
    };
    let app = Running {
        name,
        ..first.app.clone()
    };
    Meant::One(app, windows.map(|it| it.window).collect())
}

/// The same for an app that is ended by force. A browser can show nothing but apps that it made out of websites, and then only
/// this reaches it. Closing it by its name would close those, so there it is not running.
pub fn meant_to_end<W: Copy>(open: &[Shown<W>], name: &str, listed: Option<&Listed>) -> Meant<W> {
    match meant(open, name, listed) {
        Meant::Nobody => {}
        found => return found,
    }
    let name = name.trim().to_lowercase();
    let is_it = |it: &&Shown<W>| {
        let files = [it.app.id.as_str(), it.file.as_str()].map(program_name);
        let is_called = |known: &str| !known.is_empty() && known.to_lowercase() == name;
        let is_listed = |listed: &Listed| !listed.id.is_empty() && listed.id == it.inside;
        it.is_website()
            && (is_called(&it.program)
                || files.iter().any(|it| is_called(it))
                || listed.is_some_and(is_listed))
    };
    let all: Vec<_> = open.iter().filter(is_it).collect();
    let Some(first) = all.first() else {
        return Meant::Nobody;
    };
    if all.iter().any(|it| it.inside != first.inside) {
        return Meant::Several;
    }
    let app = Running {
        name: first.program.clone(),
        ..first.app.clone()
    };
    Meant::One(app, all.iter().map(|it| it.window).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::screen::{Window, WindowId};

    const CALCULATOR: &str = "example.calculator_8wekyb3d8bbwe!app";
    const CLOCK: &str = "example.clock_8wekyb3d8bbwe!app";
    /// The process that draws the frames.
    const FRAMES: u32 = 50;

    fn shown(window: u32, pid: u32, name: &str, id: &str, file: &str) -> Shown<u32> {
        let app = Running {
            name: name.into(),
            id: id.into(),
            pid,
        };
        Shown {
            window,
            app,
            entry: String::new(),
            inside: id.into(),
            program: name.into(),
            file: format!("C:\\Programs\\{file}"),
        }
    }

    fn listed(name: &str, id: &str) -> Option<Listed> {
        Some(Listed {
            name: name.into(),
            id: id.into(),
            entry: String::new(),
        })
    }

    /// The name and the process of the app, and its windows.
    fn one(open: &[Shown<u32>], name: &str, id: &str) -> Option<(String, u32, Vec<u32>)> {
        match meant(open, name, listed(name, id).as_ref()) {
            Meant::One(app, windows) => Some((app.name, app.pid, windows)),
            _ => None,
        }
    }

    #[test]
    fn an_app_is_known_by_its_name_in_the_start_menu() {
        let open = [
            shown(1, 7, "Example Letters", "letterapp.exe", "LETTERAPP.EXE"),
            shown(2, 8, "Windows Explorer", "explorer.exe", "explorer.exe"),
        ];
        let folders = Some(("File Explorer".to_string(), 8, vec![2]));
        assert_eq!(one(&open, "File Explorer", "explorer.exe"), folders);
        let letters = Some(("Letters".to_string(), 7, vec![1]));
        assert_eq!(one(&open, "Letters", "letterapp.exe"), letters);
        // As before, by what the makers wrote into the program and by its file. An AI knows it by these.
        for name in ["windows explorer", "Explorer"] {
            let found = meant(&open, name, None);
            assert!(
                matches!(found, Meant::One(app, _) if app.name == "Windows Explorer"),
                "{name}"
            );
        }
        assert_eq!(one(&open, "Notes", "notes.exe"), None);
        // An entry that opens one folder has no id here. The windows of the other folders stay open.
        assert_eq!(one(&open, "Invoices", ""), None);
    }

    #[test]
    fn an_app_with_a_process_for_each_window_is_one_app() {
        let open = [
            shown(1, 7, "Paint", "paint.exe", "paint.exe"),
            shown(2, 8, "Notes", "notes.exe", "notes.exe"),
            shown(3, 9, "Paint", "paint.exe", "paint.exe"),
        ];
        let all = Some(("Paint".to_string(), 7, vec![1, 3]));
        assert_eq!(one(&open, "Paint", "paint.exe"), all);
    }

    /// While they are asleep, the frames of all of them belong to one process.
    #[test]
    fn an_app_from_the_store_does_not_take_the_others_with_it() {
        let asleep = |window, name: &str, id: &str| Shown {
            inside: String::new(),
            ..shown(window, FRAMES, name, id, "frame.exe")
        };
        let open = [
            asleep(1, "Calculator", CALCULATOR),
            asleep(2, "Clock", CLOCK),
            // Nobody knows what these are.
            asleep(3, "Letter", ""),
            asleep(4, "Order", ""),
            // One that is awake has a process of its own.
            shown(5, 9, "calculator.exe", CALCULATOR, "calculator.exe"),
        ];
        let calculators = Some(("Calculator".to_string(), FRAMES, vec![1, 5]));
        assert_eq!(one(&open, "Calculator", CALCULATOR), calculators);
        let letter = Some(("Letter".to_string(), FRAMES, vec![3]));
        assert_eq!(one(&open, "Letter", "letter.exe"), letter);
    }

    /// Closing the wrong one can lose somebody's work.
    #[test]
    fn two_apps_that_only_look_like_one_stay_two() {
        let several = |open: &[Shown<u32>], name: &str, id: &str| {
            meant(open, name, listed(name, id).as_ref()) == Meant::Several
        };
        // The same file name in two folders, by different makers.
        let launchers = [
            shown(1, 7, "Example Games", "start.exe", "start.exe"),
            shown(2, 8, "Sam's Radio", "start.exe", "start.exe"),
        ];
        assert!(several(&launchers, "Games", "start.exe"));
        // A program that only runs others says nothing about which one.
        let runners = [
            shown(1, 7, "Example Platform", "javaw.exe", "javaw.exe"),
            shown(2, 8, "Example Platform", "javaw.exe", "javaw.exe"),
        ];
        assert!(several(&runners, "Example Platform", "platform.exe"));
        assert_eq!(one(&runners[..1], "Drawings", "javaw.exe"), None);
        let single = Some(("Example Platform".to_string(), 7, vec![1]));
        assert_eq!(one(&runners[..1], "Example Platform", "x.exe"), single);
        // One is called so in the Start menu and the other calls itself so.
        let mails = [
            shown(1, 7, "Mail", "post.exe", "post.exe"),
            shown(2, 8, "Example Letters", "letters.exe", "letters.exe"),
        ];
        assert!(several(&mails, "Mail", "letters.exe"));
    }

    /// Both run in the program of the browser. Closing the wrong one can lose what is half written there.
    #[test]
    fn an_app_that_a_browser_made_out_of_a_website_is_an_app_of_its_own() {
        const MAIL: &str = "browser._crx_abc";
        let open = [
            made_of_a_website(shown(1, 7, "Mail", "browser.exe", "browser.exe"), MAIL),
            Shown {
                entry: "browser".into(),
                ..shown(2, 7, "Example Browser", "browser.exe", "browser.exe")
            },
            // The same browser with the bookmarks of somebody else.
            Shown {
                entry: "browser.userdata.profile1".into(),
                ..shown(3, 7, "Example Browser", "browser.exe", "browser.exe")
            },
            made_of_a_website(
                shown(4, 7, "Chat", "browser.exe", "browser.exe"),
                "browser._crx_def",
            ),
        ];
        // Its entry starts the browser with something particular, so it has no id.
        let mail = Listed {
            entry: MAIL.into(),
            ..listed("Mail", "").unwrap()
        };
        let browser = Listed {
            entry: "browser".into(),
            ..listed("Browser", "browser.exe").unwrap()
        };
        let found = |name, listed: Option<&Listed>| match meant(&open, name, listed) {
            Meant::One(app, windows) => (app.name, windows),
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(found("Mail", Some(&mail)), ("Mail".into(), vec![1]));
        // Also as it calls itself, and without the Start menu.
        assert_eq!(found("mail", None), ("Mail".into(), vec![1]));
        let browsers = vec![2, 3];
        let named = found("Browser", Some(&browser));
        assert_eq!(named, ("Example Browser".into(), browsers.clone()));
        let named = found("Example Browser", None);
        assert_eq!(named, ("Example Browser".into(), browsers));
        // The entry knows it by another name than the window.
        let post = Listed {
            name: "Post".into(),
            ..mail
        };
        assert_eq!(found("Post", Some(&post)), ("Post".into(), vec![1]));
        // Without a window of its own, the browser is not running, and the others stay open.
        let nobody = meant(&open[..1], "Browser", Some(&browser));
        assert_eq!(nobody, Meant::Nobody);
        // Whoever ends it by force means all that is open in it.
        let ends = |open: &[Shown<u32>], name, listed| match meant_to_end(open, name, listed) {
            Meant::One(app, windows) => (app.name, windows),
            other => panic!("{name}: {other:?}"),
        };
        let only_apps = [open[0].clone(), open[3].clone()];
        let whole = ("Example Browser".to_string(), vec![1, 4]);
        for name in ["example browser", "browser"] {
            assert_eq!(ends(&only_apps, name, None), whole, "{name}");
        }
        assert_eq!(ends(&only_apps, "Surf", Some(&browser)), whole);
        // One of them by its name is still only that one.
        assert_eq!(ends(&only_apps, "Mail", None), ("Mail".into(), vec![1]));
        assert_eq!(ends(&open, "Browser", None).1, [2, 3]);
        for name in ["Notes", ""] {
            assert_eq!(meant_to_end(&only_apps, name, None), Meant::Nobody);
        }
        // What nobody could find out is no name and no id.
        let unknown = Shown {
            program: String::new(),
            inside: String::new(),
            ..only_apps[0].clone()
        };
        for (name, listed) in [("", None), ("Surf", listed("Surf", ""))] {
            let found = meant_to_end(std::slice::from_ref(&unknown), name, listed.as_ref());
            assert_eq!(found, Meant::Nobody);
        }
        // Two browsers that call themselves the same.
        let other = Shown {
            inside: "other.exe".into(),
            app: Running {
                id: "other.exe".into(),
                ..only_apps[1].app.clone()
            },
            ..only_apps[1].clone()
        };
        let two = [only_apps[0].clone(), other];
        let found = meant_to_end(&two, "Example Browser", None);
        assert_eq!(found, Meant::Several);
    }

    fn made_of_a_website(window: Shown<u32>, entry: &str) -> Shown<u32> {
        Shown {
            entry: entry.into(),
            program: "Example Browser".into(),
            ..window
        }
    }

    #[test]
    fn a_page_that_is_still_loading_can_be_waited_for() {
        let shown = |window, pid, title: &str| Target {
            app: Running {
                pid,
                ..Running::default()
            },
            window: Some(Window {
                id: WindowId(window),
                title: title.into(),
                ..Window::default()
            }),
            around: vec![title.into()],
            ..Target::default()
        };
        let judged = shown(1, 7, "Loading");
        assert!(is_same_window(&judged, &shown(1, 7, "Opening hours")));
        // Nobody has judged these.
        assert!(!is_same_window(&judged, &shown(2, 7, "Loading")));
        assert!(!is_same_window(&judged, &shown(1, 8, "Loading")));
    }

    #[test]
    fn a_console_is_known_by_the_program_inside_and_no_other_one_goes_with_it() {
        let console = |window, pid, name: &str, file: &str| Shown {
            inside: file.into(),
            ..shown(window, pid, name, "conhost.exe", file)
        };
        let open = [
            console(1, 7, "Example Command Line", "cmd.exe"),
            console(2, 8, "Example Server", "server.exe"),
        ];
        let line = Some(("Command Line".to_string(), 7, vec![1]));
        assert_eq!(one(&open, "Command Line", "cmd.exe"), line);
    }
}
