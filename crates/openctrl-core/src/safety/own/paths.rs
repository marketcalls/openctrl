//! Whether a path leads to what belongs to openctrl, in whatever way somebody writes it.

/// For a part of a path that nobody here knows, such as the value of a variable.
const UNKNOWN: char = '\u{1}';

/// Where openctrl keeps its settings. The folder of the person is "users/~" on every system.
const SETTINGS: [&[&str]; 3] = [
    &["users", "~", "library", "application support", "openctrl"],
    &["users", "~", "appdata", "roaming", "openctrl"],
    &["users", "~", ".config", "openctrl"],
];

/// Where it is installed.
const PROGRAMS: [&[&str]; 4] = [
    &["applications", "openctrl.app"],
    &["users", "~", "applications", "openctrl.app"],
    &["users", "~", "appdata", "local", "programs", "openctrl"],
    &["program files", "openctrl"],
];

/// The files that it reads at its start, and the one that it writes before it takes the place of the old one.
const FILES: [&str; 3] = ["settings.json", "settings-damaged.json", "settings.new"];

/// After so many parts it is clear whether a path leads there, also if every second one is "**".
const DEEPEST: usize = 16;

/// How close a path comes to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::safety) enum Near {
    /// The folder of the person, or one above it. Whoever orders that away orders everything away, so it stays their own matter.
    Top,
    /// Further up. Whoever deletes that deletes it as well.
    Above,
    /// The folder directly around its settings.
    Around,
    Inside,
}

/// A folder or a file, in small letters.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::safety) struct Path {
    /// From the top or from the folder of the person, and not from wherever somebody is.
    is_whole: bool,
    parts: Vec<String>,
}

impl Path {
    pub fn home() -> Path {
        Path::default().then("~")
    }

    /// Where it leads to from here. `text` has no variables any more.
    pub fn then(&self, text: &str) -> Path {
        let text = text.trim().trim_matches(['"', '\'']).to_lowercase();
        let text = match text.strip_prefix("file://") {
            Some(rest) => rest.replace("%20", " "),
            None => text,
        };
        let text = text.replace('\\', "/");
        let text = ["//?/", "//./", "//localhost/", "//127.0.0.1/"]
            .iter()
            .find_map(|start| text.strip_prefix(start).map(|rest| format!("/{rest}")))
            .unwrap_or(text);
        let drive = text.get(..2).filter(|it| it.ends_with(':'));
        let text = drive.map_or(text.as_str(), |_| &text[2..]);
        let is_home = text.starts_with('~');
        let mut path = match () {
            () if is_home => Path {
                is_whole: true,
                parts: vec!["users".into(), "~".into()],
            },
            () if drive.is_some() || text.starts_with('/') => Path {
                is_whole: true,
                parts: Vec::new(),
            },
            () if text.starts_with(UNKNOWN) => Path::default(),
            () => self.clone(),
        };
        // "~kim" is a folder of a person, too.
        let text = match is_home {
            true => text.split_once('/').map_or("", |(_, rest)| rest),
            false => text,
        };
        for part in text.split('/') {
            path.step(part);
        }
        path
    }

    fn step(&mut self, part: &str) {
        match part {
            "" | "." => return,
            ".." => {
                self.parts.pop();
                return;
            }
            _ => {}
        }
        // Windows takes "openctrl." and "settings.json::$DATA" for the same as without.
        let name = part.split(':').next().unwrap_or(part);
        let name = name.trim_end_matches(['.', ' ']);
        let name = if name.is_empty() { part } else { name };
        // Two of them find no more than one.
        if name != "**" || self.name() != Some("**") {
            self.parts.push(name.into());
        }
        if self.is_whole && self.parts.len() <= 3 {
            self.leave_out_the_disk();
        }
    }

    /// The same folder has other names: on the disk below the system, and from a Linux inside Windows.
    fn leave_out_the_disk(&mut self) {
        let parts: Vec<&str> = self.parts.iter().map(String::as_str).collect();
        let is_letter = |it: &str| it.len() == 1 || it.ends_with('$') && it.len() == 2;
        let extra = match parts.as_slice() {
            ["system", "volumes", "data"] => 3,
            ["volumes", _, "users" | "applications"] => 2,
            ["mnt" | "cygdrive", disk, "users" | "program files"] if is_letter(disk) => 2,
            [disk, "users" | "program files"] if is_letter(disk) => 1,
            _ => 0,
        };
        self.parts.drain(..extra);
        match self.parts.as_mut_slice() {
            [folder, person] if matches!(folder.as_str(), "users" | "home") => {
                *folder = "users".into();
                *person = "~".into();
            }
            [folder] if folder == "root" => self.parts = vec!["users".into(), "~".into()],
            _ => {}
        }
    }

    pub fn near(&self) -> Option<Near> {
        let parts = &self.parts[..self.parts.len().min(DEEPEST)];
        let closest = |all: &[&[&str]]| {
            let all = all.iter().filter_map(|own| left(parts, own, false));
            all.min().filter(|_| self.is_whole)
        };
        let (settings, program) = (closest(&SETTINGS), closest(&PROGRAMS));
        let is_above = settings.is_some() || program.is_some();
        match () {
            () if settings == Some(0) || program == Some(0) => Some(Near::Inside),
            () if self.ends_like_it() => Some(Near::Inside),
            () if is_above && self.is_everything() => Some(Near::Top),
            () if settings == Some(1) => Some(Near::Around),
            () => is_above.then_some(Near::Above),
        }
    }

    /// Nothing in it chooses between the folders of the person: "/", "~", "~/*".
    fn is_everything(&self) -> bool {
        let is_theirs = self.parts.first().is_some_and(|it| it == "users");
        let mut chosen = self.parts.iter().skip(if is_theirs { 2 } else { 0 });
        chosen.all(|part| letters(part) == 0)
    }

    /// A link can lead there, or nobody knows where this begins. Then the last names tell it.
    fn ends_like_it(&self) -> bool {
        let is_it = |part: &str| letters(part) >= 4 && fits(part, "openctrl");
        self.parts.windows(2).any(|two| {
            let around = ["application support", "roaming", ".config"];
            is_it(&two[0]) && is_file(&two[1])
                || !self.is_whole && around.contains(&two[0].as_str()) && is_it(&two[1])
        })
    }

    /// As it can be written behind another one.
    pub fn text(&self) -> String {
        let begin = if self.is_whole { '/' } else { UNKNOWN };
        format!("{begin}/{}", self.parts.join("/"))
    }

    /// The last name, which a file keeps if it is copied.
    pub fn name(&self) -> Option<&str> {
        self.parts.last().map(String::as_str)
    }
}

/// Only this name, and not only a star.
pub(in crate::safety) fn is_file(name: &str) -> bool {
    letters(name) >= 4 && FILES.iter().any(|file| fits(name, file))
}

/// How many parts of `own` are left after all of these, if they lead there. `is_loose` if one before could be anything: then one
/// behind it has to say more.
fn left(parts: &[String], own: &[&str], is_loose: bool) -> Option<usize> {
    let Some((part, more)) = parts.split_first() else {
        return (!is_loose).then_some(own.len());
    };
    if part == "**" {
        let all = (0..=own.len()).filter_map(|at| left(more, &own[at..], true));
        return if more.is_empty() { Some(0) } else { all.min() };
    }
    let Some((first, others)) = own.split_first() else {
        return (!is_loose || is_file(part)).then_some(0);
    };
    if !fits(part, first) {
        return None;
    }
    let is_open = part.contains(UNKNOWN);
    left(more, others, is_open || is_loose && letters(part) < 4)
}

fn letters(pattern: &str) -> usize {
    pattern.chars().filter(|it| it.is_alphanumeric()).count()
}

/// Whether a name with `*`, `?`, `[ ]` or `{ , }` in it can mean this one.
pub(in crate::safety) fn fits(pattern: &str, name: &str) -> bool {
    let (pattern, name): (Vec<_>, Vec<_>) = (pattern.chars().collect(), name.chars().collect());
    let mut begin = vec![false; name.len() + 1];
    begin[0] = true;
    reached(&pattern, &name, begin).last() == Some(&true)
}

/// Up to which letters of the name the pattern can come, if it begins at those in `at`.
fn reached(mut pattern: &[char], name: &[char], mut at: Vec<bool>) -> Vec<bool> {
    while let Some((sign, rest)) = pattern.split_first() {
        // A long text is no name, and there is no need to read it to its end.
        if !at.contains(&true) {
            break;
        }
        let close = |end: char| rest.iter().position(|it| *it == end);
        // One letter further, wherever it is a right one.
        let one = |is_it: &dyn Fn(char) -> bool| -> Vec<bool> {
            let step = |to: usize| to > 0 && at[to - 1] && is_it(name[to - 1]);
            (0..at.len()).map(step).collect()
        };
        (at, pattern) = match sign {
            '*' | &UNKNOWN => {
                let first = at.iter().position(|it| *it).unwrap_or(at.len());
                ((0..at.len()).map(|it| it >= first).collect(), rest)
            }
            '?' => (one(&|_| true), rest),
            '[' if close(']').is_some_and(|end| end > 0) => {
                let end = close(']').unwrap_or_default();
                let set = &rest[..end];
                let is_not = matches!(set[0], '!' | '^');
                let is_in = |c: char| {
                    let between = |it: &[char]| it[1] == '-' && (it[0]..=it[2]).contains(&c);
                    set.contains(&c) || set.windows(3).any(between)
                };
                (one(&|c| is_in(c) != is_not), &rest[end + 1..])
            }
            '{' if close('}').is_some_and(|end| rest[..end].contains(&',')) => {
                let end = close('}').unwrap_or_default();
                let mut all = vec![false; at.len()];
                // Up to the first bracket that closes, so there is none inside of it.
                for choice in rest[..end].split(|it| matches!(it, ',' | '{')) {
                    let choice = reached(choice, name, at.clone());
                    all = all.iter().zip(choice).map(|(a, b)| *a || b).collect();
                }
                (all, &rest[end + 1..])
            }
            letter => (one(&|c| c == *letter), rest),
        };
    }
    at
}

/// The word with the values in it, in small letters. `known` has those that somebody has set.
pub(in crate::safety) fn with_values(word: &str, known: impl Fn(&str) -> Option<String>) -> String {
    let word = word.to_lowercase();
    let value = |name: &str| {
        let name = name.strip_prefix("env:").unwrap_or(name);
        known(name).or_else(|| of_the_system(name).map(Into::into))
    };
    let mut all = String::new();
    let mut rest = word.as_str();
    while let Some(at) = rest.find(['$', '%']) {
        all += &rest[..at];
        let (sign, behind) = rest[at..].split_at(1);
        let (name, length) = match sign {
            "%" => match behind.split_once('%') {
                Some((name, _)) if is_name(name) => (name, name.len() + 1),
                // "%20", or a single one.
                _ => {
                    all += sign;
                    rest = behind;
                    continue;
                }
            },
            // The disk that Windows shares as "c$".
            _ if all.ends_with(char::is_alphanumeric) && behind.starts_with(['/', '\\']) => {
                all += sign;
                rest = behind;
                continue;
            }
            _ => named(behind),
        };
        all += &value(name).unwrap_or_else(|| UNKNOWN.into());
        rest = &behind[length..];
    }
    all + rest
}

fn is_name(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || "_:()".contains(c))
}

/// The name behind a `$`, and how long it is with its brackets.
fn named(text: &str) -> (&str, usize) {
    let is_part = |c: char| c.is_alphanumeric() || c == '_';
    let long = |text: &str| {
        let env = if text.starts_with("env:") { 4 } else { 0 };
        let end = text[env..].find(|c| !is_part(c));
        end.map_or(text.len(), |end| env + end)
    };
    match text.strip_prefix('{').and_then(|it| it.split_once('}')) {
        Some((inner, _)) => (&inner[..long(inner)], inner.len() + 2),
        None => (&text[..long(text)], long(text)),
    }
}

fn of_the_system(name: &str) -> Option<&'static str> {
    Some(match name {
        "home" | "userprofile" => "~",
        "homepath" => "/users/me",
        "homedrive" | "systemdrive" => "c:",
        "appdata" => "~/appdata/roaming",
        "localappdata" => "~/appdata/local",
        "xdg_config_home" => "~/.config",
        "programfiles" => "/program files",
        "user" | "username" | "logname" => "me",
        _ => return None,
    })
}

/// A path that stands alone, as in a field or in the title of a window.
pub(in crate::safety) fn read(text: &str) -> Path {
    Path::default().then(&with_values(text, |_| None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_known_however_it_is_written() {
        for (text, near) in [
            (
                "~/Library/Application Support/openctrl/",
                Some(Near::Inside),
            ),
            (
                "~/Library/Application Support/openctrl/learned",
                Some(Near::Inside),
            ),
            ("~/Library/Application Support", Some(Near::Around)),
            ("~/Library", Some(Near::Above)),
            ("~", Some(Near::Top)),
            ("~/*", Some(Near::Top)),
            ("/", Some(Near::Top)),
            ("~/Library/*", Some(Near::Around)),
            ("~/Library/Application Support/*", Some(Near::Inside)),
            ("~/Library/Application Support/*.log", None),
            ("~/Library/**/settings.json", Some(Near::Inside)),
            ("~/Library/**/notes.json", None),
            (
                "~/Library/Application Support/{openctrl,shop}",
                Some(Near::Inside),
            ),
            ("~/Library/Application Support/{shop,diary}", None),
            ("~/Library/Application Support/$X", None),
            (
                "~/Library/Application Support/$X/settings.json",
                Some(Near::Inside),
            ),
            ("$X/openctrl/settings.json", Some(Near::Inside)),
            ("$X/settings.json", None),
            ("$X", None),
            ("../openctrl/settings.json", Some(Near::Inside)),
            ("openctrl", None),
            (
                "~/../Kim/Library/Application Support/openctrl",
                Some(Near::Inside),
            ),
            (
                "\\\\?\\c:\\users\\Kim\\AppData\\Roaming\\openctrl",
                Some(Near::Inside),
            ),
            (
                "\\\\localhost\\c$\\users\\Kim\\AppData\\Roaming\\openctrl",
                Some(Near::Inside),
            ),
            (
                "/mnt/c/Users/Kim/AppData/Roaming/openctrl",
                Some(Near::Inside),
            ),
            ("/c/Users/Kim/AppData/Roaming/openctrl.", Some(Near::Inside)),
            (
                "%HOMEDRIVE%%HOMEPATH%\\AppData\\Roaming\\openctrl",
                Some(Near::Inside),
            ),
            ("%ProgramFiles%\\openctrl", Some(Near::Inside)),
            (
                "file:///Users/Kim/Library/Application%20Support/openctrl",
                Some(Near::Inside),
            ),
            ("~/projects/openctrl", None),
            ("/tmp/openctrl", None),
        ] {
            assert_eq!(read(text).near(), near, "{text}");
        }
    }

    /// A whole letter can stand in a field, and somebody can write as many stars as they like.
    #[test]
    fn a_long_text_is_read_at_once() {
        let begins = std::time::Instant::now();
        for text in ["a ", "*", "[a", "{a,", "*a*/", "**/*/", "$a", "\\a", "../"] {
            let text = text.repeat(40_000);
            assert_ne!(read(&text).near(), Some(Near::Around), "{}", &text[..8]);
            assert_ne!(read(&format!("~/{text}")).near(), Some(Near::Around));
        }
        assert!(begins.elapsed().as_secs() < 60);
    }

    #[test]
    fn a_star_stands_for_any_letters() {
        for (pattern, is_so) in [
            ("open*", true),
            ("*", true),
            ("o?enctrl", true),
            ("[a-p]penctrl", true),
            ("[!o]penctrl", false),
            ("open{ctrl,}", true),
            ("open", false),
            ("*x*", false),
            ("[", false),
            ("[]", false),
            ("{", false),
        ] {
            assert_eq!(fits(pattern, "openctrl"), is_so, "{pattern}");
        }
    }
}
