//! Lines that end openctrl or take it off the computer. Then nobody is asked any more.

use super::super::words::{Line, name_of};
use super::INTERPRETERS;
use crate::safety::own::paths::fits;
use crate::safety::shell::is_one_of;

const NAME: &str = "openctrl";

pub(super) fn openctrl(lines: &[&Line]) -> bool {
    let is_any = |list: &str| {
        let mut names = lines.iter().map(|line| name_of(&line.words));
        names.any(|name| is_one_of(&name, list))
    };
    let kills = is_any("kill stop-process spps taskkill .kill .closemainwindow foreach-object");
    let lists = is_any("ps tasklist get-process gps");
    lines
        .iter()
        .any(|line| is_ended_by(line) || kills && is_found_by(line, lists))
}

/// Its number goes to the one that ends it.
fn is_found_by(line: &Line, lists: bool) -> bool {
    let name = name_of(&line.words);
    let finds = is_one_of(&name, "pgrep pidof get-process gps");
    // "$_" stands in the block behind "Where-Object".
    let picks = name.starts_with("$_")
        || is_one_of(
            &name,
            "grep rg findstr select-string where-object awk tasklist",
        );
    let mut rest = line.words.iter().skip(1);
    (finds || lists && picks) && rest.any(|it| means_it(it) || quotes_it(it))
}

fn is_ended_by(line: &Line) -> bool {
    let name = name_of(&line.words);
    let rest: Vec<_> = line
        .words
        .iter()
        .skip(1)
        .map(|it| it.to_lowercase())
        .collect();
    let has = |list: &str| rest.iter().any(|it| is_one_of(it, list));
    let named = || rest.iter().any(|it| means_it(it));
    let quoted = || rest.iter().chain(&line.told).any(|it| quotes_it(it));
    match name.as_str() {
        // It takes every program whose name has these letters in it.
        "pkill" => rest.iter().any(|it| {
            let whole = "/applications/openctrl.app/contents/macos/openctrl";
            let letters = it.trim_matches(['^', '$', '*', '.']);
            letters.len() >= 4 && !it.starts_with('-') && whole.contains(letters)
        }),
        "killall" | "taskkill" | "tskill" | "stop-process" | "spps" | "skill" | "stop-service" => {
            named()
        }
        "wmic" => (named() || quoted()) && has("delete terminate"),
        "launchctl" | "systemctl" | "sc" | "service" => {
            let ends = has("bootout unload remove kill stop disable mask delete restart kickstart");
            ends && rest.iter().any(|it| it.contains(NAME))
        }
        "brew" | "winget" | "choco" | "scoop" | "apt" | "apt-get" | "dnf" | "yum" | "pacman"
        | "snap" | "flatpak" | "dpkg" | "rpm" | "msiexec" | "uninstall-package" => {
            let removes =
                has("uninstall remove rm purge zap autoremove -r -rs -rns -e /x /uninstall");
            let is_it = |it: &String| it.rsplit(['/', '.']).next() == Some(NAME) || means_it(it);
            (removes || name == "uninstall-package") && rest.iter().any(is_it)
        }
        "osascript" => quoted(),
        _ if is_one_of(&name, INTERPRETERS) => {
            let words = ["kill", "terminate", " quit"];
            let ends = |it: &String| words.iter().any(|word| it.contains(word));
            let mut told = rest.iter().chain(&line.told);
            told.any(|it| it.contains(NAME) && ends(it))
        }
        _ => false,
    }
}

/// The name of its program, also with stars: "openctrl.exe", "openc*", "a,openctrl".
fn means_it(word: &str) -> bool {
    let word = word.to_lowercase();
    let letters = |it: &str| it.chars().filter(|c| c.is_alphanumeric()).count();
    let names = [NAME, "openctrl.exe", "openctrl.app"];
    word.split([',', '=']).any(|it| {
        let it = it.trim_matches(['"', '\'', ' ']);
        let it = it.rsplit(['/', '\\']).next().unwrap_or(it);
        letters(it) >= 4 && names.iter().any(|name| fits(it, name))
    })
}

/// "openctrl" in quotes, in a text that is a program itself.
fn quotes_it(text: &str) -> bool {
    let text = text.to_lowercase();
    let begins = [
        "\"openctrl",
        "'openctrl",
        "[o]penctrl",
        "io.github.marketcalls.openctrl",
    ];
    let is_whole = |(at, found): (usize, &str)| {
        let behind = text[at + found.len()..].trim_start_matches(".exe");
        !behind.starts_with(|c: char| c.is_alphanumeric() || "-_ ".contains(c))
    };
    begins.iter().any(|it| text.match_indices(it).any(is_whole))
}
