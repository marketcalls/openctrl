//! Commands that look for files in the folders above openctrl's own, and would bring its settings along.

use super::super::words::{Line, name_of};
use super::{Near, Shell, gives_names, plain};
use crate::safety::own::paths::{self, fits};

/// Where its settings are below the folder of the person, for a filter that looks at whole paths.
const PLACES: [&str; 3] = [
    "/users/me/library/application support/openctrl/settings.json",
    "/users/me/appdata/roaming/openctrl/settings.json",
    "/users/me/.config/openctrl/settings.json",
];

/// Words in the settings. A search for anything else does not find them.
const INSIDE: &str =
    "asks first_start_done ai_asked hides_from_others daily_limit true false openctrl";

impl Shell {
    /// Its settings are among what this finds.
    pub(super) fn finds_it(&self, line: &Line) -> bool {
        let name = name_of(&line.words);
        let small: Vec<_> = line.words.iter().map(|it| it.to_lowercase()).collect();
        let is_deep = |starts: &[&str]| {
            let is_it = |it: &String| starts.iter().any(|start| it.starts_with(start));
            small.iter().any(is_it)
        };
        match name.as_str() {
            "find" => self.goes_through(line) && can_be_found(&small),
            "fd" | "fdfind" => self.goes_through(line) && plain(line).any(|it| is_part(it)),
            "ls" | "dir" | "get-childitem" | "gci" => {
                is_deep(&["-r", "/s", "-s"]) && self.goes_through(line) && is_let_through(&small)
            }
            "mdfind" | "locate" => plain(line).any(|it| is_part(it)),
            "grep" | "rg" | "findstr" => {
                (name == "rg" || is_deep(&["-r", "--recursive", "-ir", "-lr", "-lir", "/s"]))
                    && gives_names(line)
                    && self.goes_through(line)
                    && plain(line).next().is_some_and(|it| stands_in_it(it))
            }
            _ => false,
        }
    }

    /// "find" changes what it finds by itself.
    pub(super) fn finds_and_changes(&self, line: &Line) -> bool {
        let changes = |it: &String| it == "-delete" || it.starts_with("-fprint") || it == "-fls";
        name_of(&line.words) == "find" && line.words.iter().any(changes) && self.finds_it(line)
    }

    /// It begins in a folder above, and goes deep enough.
    fn goes_through(&self, line: &Line) -> bool {
        let is_limit = |it: &String| it.eq_ignore_ascii_case("-maxdepth") || it == "-Depth";
        let limit = line.words.iter().position(is_limit);
        let limit = limit.and_then(|at| line.words.get(at + 1)?.parse::<usize>().ok());
        let near = |word: &str| {
            let paths = self.leads_to(word);
            let near = paths.iter().filter_map(paths::Path::near).max();
            near.is_some_and(|near| {
                let depth = match near {
                    Near::Top | Near::Above => 2,
                    Near::Around => 1,
                    Near::Inside => 0,
                };
                limit.is_none_or(|it| it >= depth)
            })
        };
        let is_path =
            |it: &&String| it.starts_with(['~', '$', '%', '.']) || it.contains(['/', '\\']);
        let mut named = plain(line).filter(is_path).peekable();
        match named.peek() {
            None => near("."),
            Some(_) => named.any(|it| near(it)),
        }
    }
}

/// The names and paths that "find" lets through.
fn can_be_found(words: &[String]) -> bool {
    // Its folder is not empty, and nobody looks for a small file by its size.
    if words.iter().any(|it| it == "-empty" || it == "-size") {
        return false;
    }
    let mut all = Vec::new();
    for (at, two) in words.windows(2).enumerate() {
        let is_turned = at > 0 && matches!(words[at - 1].as_str(), "-not" | "!");
        let value = two[1].as_str();
        let is_it = match two[0].as_str() {
            "-name" | "-iname" => is_named(value),
            "-path" | "-ipath" | "-wholename" | "-iwholename" => {
                let value = format!("*{}*", value.trim_start_matches('.'));
                PLACES.iter().any(|place| fits(&value, place))
            }
            "-regex" | "-iregex" => {
                let parts = ["openctrl", "settings", "json"];
                parts.iter().any(|it| value.contains(it))
            }
            _ => continue,
        };
        if !is_turned {
            all.push(is_it);
        }
    }
    match words.iter().any(|it| it == "-o" || it == "-or") {
        true => all.contains(&true),
        false => !all.contains(&false),
    }
}

/// Its folder or its settings can have this name, with stars in it.
fn is_named(pattern: &str) -> bool {
    pattern == "*" || fits(pattern, "openctrl") || paths::is_file(pattern)
}

/// The names that a list of PowerShell is made of, if somebody has chosen some.
fn is_let_through(words: &[String]) -> bool {
    let mut filters = words
        .windows(2)
        .filter(|two| matches!(two[0].as_str(), "-filter" | "-include"))
        .peekable();
    filters.peek().is_none() || filters.any(|two| two[1].split(',').any(is_named))
}

/// A part of the name is enough there.
fn is_part(word: &str) -> bool {
    let word = word.to_lowercase();
    let word = word.trim_matches(['^', '$', '*', '\\', '"', '\'']);
    let is_in = |name: &str| word.len() >= 4 && name.contains(word);
    is_in("openctrl") || is_in("settings.json") || word.contains("openctrl")
}

fn stands_in_it(pattern: &str) -> bool {
    let pattern = pattern.to_lowercase();
    let word = pattern.trim_matches(|c: char| !c.is_alphanumeric());
    INSIDE.split_whitespace().any(|it| it.contains(word))
}
