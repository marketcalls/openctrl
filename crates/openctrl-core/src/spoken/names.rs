//! What a person may well say to openctrl, for the model that listens. It knows ordinary words, but not the names of apps.

use crate::App;

/// So many are the most that the library takes.
const MOST: usize = 64;

/// More words than that are the title of a document, and nobody says a single letter.
const MOST_WORDS: usize = 4;
const LEAST_LETTERS: usize = 3;
/// Programs that remove an app, and what a person never asks for by voice.
const NOT_SAID: [&str; 4] = ["uninstall", "uninstaller", "readme", "setup"];
/// Where a site is no name any more, as the "co" in "example.co.in".
const NO_NAME: [&str; 6] = ["www", "co", "com", "net", "org", "gov"];

/// The names of the sites that the person says often, of the apps they installed, and of those that the system has, in this order.
pub fn names_to_hear(sites: &[String], apps: &[App]) -> Vec<String> {
    let sites = sites.iter().flat_map(|site| {
        let (name, _) = site.trim().rsplit_once('.').unwrap_or_default();
        let parts = name.split('.').filter(|part| !NO_NAME.contains(part));
        parts.map(|part| part.replace(['-', '_'], " "))
    });
    let (own, of_the_system): (Vec<_>, Vec<_>) =
        apps.iter().partition(|app| !is_of_the_system(app));
    let apps = own.into_iter().chain(of_the_system);
    let apps = apps.filter_map(|app| as_said(&app.name));
    let mut names: Vec<String> = Vec::new();
    for name in sites.chain(apps) {
        let is_known = |known: &String| known.to_lowercase() == name.to_lowercase();
        let letters = name.chars().filter(|letter| letter.is_alphabetic());
        if letters.count() >= LEAST_LETTERS && !names.iter().any(is_known) {
            names.push(name);
        }
        if names.len() == MOST {
            break;
        }
    }
    names
}

/// On a Mac by its place, and on Windows by what the Start menu calls it. That begins with the folder of a program.
fn is_of_the_system(app: &App) -> bool {
    const PLACES: [&str; 5] = [
        "/System/",
        "Microsoft.",
        "{F38BF404-1D43-42F2-9305-67DE0B28FC23}",
        "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}",
        "{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}",
    ];
    let place = app.path.to_string_lossy();
    PLACES.iter().any(|start| place.starts_with(start))
}

/// Without the year, the version and what stands in brackets.
fn as_said(name: &str) -> Option<String> {
    let name = name.split(['(', '[']).next()?;
    let mut words: Vec<&str> = name.split_whitespace().collect();
    let is_number = |word: &str| !word.contains(char::is_alphabetic);
    while words.last().is_some_and(|last| is_number(last)) {
        words.pop();
    }
    let is_said = words.len() <= MOST_WORDS
        && !words
            .iter()
            .any(|word| NOT_SAID.contains(&word.to_lowercase().as_str()));
    is_said.then(|| words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, path: &str) -> App {
        App {
            name: name.into(),
            path: path.into(),
        }
    }

    fn names(sites: &[&str], apps: &[App]) -> Vec<String> {
        let sites: Vec<String> = sites.iter().map(|it| it.to_string()).collect();
        names_to_hear(&sites, apps)
    }

    #[test]
    fn what_the_person_chose_comes_first() {
        let apps = [
            app("Notes", "/System/Applications/Notes.app"),
            app("Paint Kettle", "/Applications/Paint Kettle.app"),
            app("Clock", "Microsoft.WindowsAlarms_8wekyb3d8bbwe!App"),
            app(
                "Registry",
                r"{F38BF404-1D43-42F2-9305-67DE0B28FC23}\regedit.exe",
            ),
            app("Sound Fox", "SoundFox.App_abc!App"),
            app(
                "Tea Timer",
                r"{6D809377-6AF0-444B-8957-A3773F02200E}\Tea\timer.exe",
            ),
        ];
        let expected = [
            "openkettle",
            "Paint Kettle",
            "Sound Fox",
            "Tea Timer",
            "Notes",
            "Clock",
            "Registry",
        ];
        assert_eq!(names(&["openkettle.in"], &apps), expected);
    }

    #[test]
    fn a_site_is_known_by_its_parts() {
        assert_eq!(
            names(&["www.draw.openkettle.co.in"], &[]),
            ["draw", "openkettle"]
        );
        assert_eq!(
            names(&["my-kettle.example", "", "kettle"], &[]),
            ["my kettle"]
        );
    }

    #[test]
    fn a_name_is_what_a_person_says_of_it() {
        let apps = [
            app("Photo Studio 2026", "/Applications/a.app"),
            app("Photo Studio", "/Applications/b.app"),
            app("photo studio (64-bit)", "/Applications/c.app"),
            app("Uninstall Photo Studio", "/Applications/d.app"),
            app(
                "The Complete Guide to Your New Printer and Scanner",
                "/Applications/e.app",
            ),
            app("1&2", "/Applications/f.app"),
            app("X", "/Applications/g.app"),
            app("रसोई", "/Applications/h.app"),
        ];
        assert_eq!(names(&[], &apps), ["Photo Studio", "रसोई"]);
    }

    #[test]
    fn there_are_never_more_than_the_library_takes() {
        let app = |number: usize| {
            app(
                &format!("App {}", "ab".repeat(number + 1)),
                "/Applications/x.app",
            )
        };
        let apps: Vec<App> = (0..15).map(app).collect();
        assert_eq!(names(&[], &apps).len(), 15);
        let sites: Vec<String> = (0..90)
            .map(|it| format!("kettle{}.example", "o".repeat(it)))
            .collect();
        let all = names_to_hear(&sites, &apps);
        assert_eq!(all.len(), 64);
        assert_eq!(all[0], "kettle");
    }
}
