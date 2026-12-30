//! Which programs belong to an app. A browser is many of them, and any one can play the sound or use the microphone.

use crate::microphone::Program;
use openctrl_core::screen::Running;
use std::path::{Path, PathBuf};

/// These parts of the Mac record a film of the screen together with what the person says to it. That is no talk with others.
const RECORD_THE_SCREEN: [&str; 3] = [
    "com.apple.replayd",
    "com.apple.screencapture",
    "com.apple.screencaptureui",
];

/// Whether people may be talking to each other in this app, because it uses a microphone itself. `recorders` are the programs that
/// do so right now, each with the app that it was started from. In doubt it is one: the system runs some calls itself, and then
/// nobody can tell for whom.
pub fn is_in_a_call(
    app: &Running,
    file: Option<&Path>,
    recorders: &[(Program, Option<Running>)],
) -> bool {
    recorders.iter().any(|(program, owner)| {
        let id = program.id.as_deref().unwrap_or_default();
        if RECORD_THE_SCREEN.contains(&id) {
            return false;
        }
        let is_known = owner.as_ref().is_some_and(|owner| !owner.id.is_empty());
        !is_known || is_part_of(app, file, program, owner.as_ref())
    })
}

/// `file` is what the app itself runs.
pub fn is_part_of(
    app: &Running,
    file: Option<&Path>,
    program: &Program,
    owner: Option<&Running>,
) -> bool {
    let is_named = |id: &str| {
        let id = id.to_lowercase();
        let rest = id.strip_prefix(&app.id.to_lowercase());
        !app.id.is_empty() && rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    };
    let is_same_file = file.is_some() && file == program.file.as_deref();
    let whole = file.and_then(whole_app);
    let is_inside = whole.is_some_and(|whole| {
        let file = program.file.as_deref();
        file.is_some_and(|file| file.starts_with(&whole))
    });
    program.pid == app.pid
        || is_same_file
        || is_inside
        || program.id.as_deref().is_some_and(is_named)
        || owner.is_some_and(|owner| owner.pid == app.pid || is_named(&owner.id))
}

/// The outermost app on a Mac that this program is in. The helpers of a browser are apps inside of it.
fn whole_app(program: &Path) -> Option<PathBuf> {
    let folders = program.ancestors().skip(1);
    let apps = folders.filter(|it| it.extension().is_some_and(|end| end == "app"));
    apps.last().map(Path::to_path_buf)
}

/// The first of the processes that run the same program one below the other. On Windows this one stands for all of a browser, and
/// its window can belong to any of them. `parent` is who started a process.
#[cfg(any(target_os = "windows", test))]
pub fn root(
    process: u32,
    parent: impl Fn(u32) -> Option<u32>,
    is_same: impl Fn(u32) -> bool,
) -> u32 {
    /// More than any real chain, and an end for one that leads in a circle.
    const MOST: usize = 20;
    let mut root = process;
    for _ in 0..MOST {
        match parent(root).filter(|it| *it != 0 && *it != process && is_same(*it)) {
            Some(parent) => root = parent,
            None => break,
        }
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, pid: u32) -> Running {
        Running {
            name: "Example".into(),
            id: id.into(),
            pid,
        }
    }

    fn program(pid: u32, file: &str, id: Option<&str>) -> Program {
        Program {
            pid,
            file: (!file.is_empty()).then(|| file.into()),
            id: id.map(Into::into),
        }
    }

    const BROWSER: &str = "/Apps/Browser.app/Contents/MacOS/Browser";
    const HELPER: &str =
        "/Apps/Browser.app/Contents/Frameworks/Helper.app/Contents/MacOS/Browser Helper";

    fn is_call(recorders: &[(Program, Option<Running>)]) -> bool {
        let browser = app("org.example.browser", 7);
        is_in_a_call(&browser, Some(Path::new(BROWSER)), recorders)
    }

    #[test]
    fn an_app_that_records_itself_may_be_in_a_call() {
        let browser = || Some(app("org.example.browser", 7));
        assert!(!is_call(&[]));
        assert!(is_call(&[(program(7, BROWSER, None), browser())]));
        // Another process of it, started by the first one or not.
        assert!(is_call(&[(program(9, "", None), browser())]));
        let other = || Some(app("org.example.other", 9));
        assert!(is_call(&[(program(9, HELPER, None), other())]));
        assert!(is_call(&[(program(9, BROWSER, None), other())]));
        let named = program(9, "", Some("Org.Example.Browser.helper"));
        assert!(is_call(&[(named, other())]));
        let helper = Some(app("org.example.browser.helper", 9));
        assert!(is_call(&[(program(9, "", None), helper)]));
    }

    #[test]
    fn whoever_records_beside_it_does_not_matter() {
        let recorder = || {
            let file = "/Apps/Recorder.app/Contents/MacOS/Recorder";
            let id = "org.example.browserrecorder";
            (program(9, file, Some(id)), Some(app(id, 9)))
        };
        assert!(!is_call(&[recorder()]));
        let own = (
            program(7, BROWSER, None),
            Some(app("org.example.browser", 7)),
        );
        assert!(is_call(&[recorder(), own]));
        for id in RECORD_THE_SCREEN {
            assert!(
                !is_call(&[(program(9, "/usr/bin/x", Some(id)), None)]),
                "{id}"
            );
        }
    }

    /// The system itself runs some calls, and the pages of one browser.
    #[test]
    fn a_program_of_which_nobody_knows_the_app_counts() {
        let call = program(9, "/usr/libexec/avconferenced", None);
        assert!(is_call(&[(call, None)]));
        assert!(is_call(&[(program(9, "", None), None)]));
        assert!(is_call(&[(program(9, "", None), Some(app("", 9)))]));
    }

    /// Each of these is enough, because the system does not always tell all of them.
    #[test]
    fn a_program_belongs_to_an_app_by_its_number_its_file_or_its_name() {
        let is_part = |file: &str, program: &Program, owner: Option<Running>| {
            let browser = app("org.example.browser", 7);
            is_part_of(&browser, Some(Path::new(file)), program, owner.as_ref())
        };
        assert!(is_part(BROWSER, &program(7, "", None), None));
        assert!(!is_part(BROWSER, &program(9, "", None), None));
        let started = Some(app("org.example.other", 7));
        assert!(is_part(BROWSER, &program(9, "", None), started));
        // Not on a Mac
        let file = "C:/Apps/browser.exe";
        assert!(is_part(file, &program(9, file, None), None));
        assert!(!is_part(file, &program(9, "C:/Apps/other.exe", None), None));
        // The window belongs to a helper.
        assert!(is_part(HELPER, &program(9, BROWSER, None), None));
    }

    #[test]
    fn two_apps_without_a_file_or_a_name_are_not_the_same() {
        let nameless = app("", 7);
        let other = program(9, "", Some("org.example.other"));
        let owner = app("org.example.other", 9);
        assert!(!is_part_of(&nameless, None, &other, Some(&owner)));
        let nothing = program(9, "", None);
        assert!(!is_part_of(&nameless, None, &nothing, None));
        assert!(!is_part_of(&nameless, None, &nothing, Some(&app("", 9))));
    }

    #[test]
    fn the_first_process_stands_for_all_of_a_browser() {
        // 3 is the desktop, 7 the browser, 8 and 9 are its parts.
        let parents = [(9, 8), (8, 7), (7, 3), (3, 0)];
        let parent = |pid: u32| parents.iter().find(|it| it.0 == pid).map(|it| it.1);
        let same = |pid: u32| (7..=9).contains(&pid);
        assert_eq!(root(9, parent, same), 7);
        assert_eq!(root(7, parent, same), 7);
        assert_eq!(root(3, parent, |_| true), 3);
        // A number that was given to another program since can make a circle.
        let circle = |pid: u32| Some(if pid == 8 { 9 } else { 8 });
        assert!([8, 9].contains(&root(9, circle, |_| true)));
    }
}
