//! What a line in a terminal would do to openctrl itself. Only the person changes its settings and ends it, so that no AI and no
//! agent can take the questions away. A script that somebody has written elsewhere says nothing of it here.

mod ends;
mod finds;

use super::words::{INTO_THE_LINE, Line, everywhere, name_of};
use super::{in_the_line, is_drive, is_one_of, looks};
use crate::safety::own::paths::{self, Near, Path, with_values};
use crate::safety::own::{ENDS, WRITES};
use std::collections::HashMap;

/// So many lines above are read for the folder that somebody went into.
const LINES_ABOVE: usize = 300;

/// What a line can carry without being a path: names that only openctrl has, and its folders in the middle of a text.
const FRAGMENTS: [&str; 5] = [
    "io.github.marketcalls.openctrl",
    "application support/openctrl",
    "appdata/roaming/openctrl",
    "programs/openctrl",
    "applications/openctrl.app",
];

/// They run what stands in the line or below it.
const INTERPRETERS: &str =
    "python python2 python3 py node deno bun ruby perl php osascript swift lua tclsh awk gawk";

/// Why this stays closed, whoever asks for it. `shown` is what the terminal shows, and its last line is the one that is written.
pub(super) fn reaches_openctrl(text: &str, shown: &str) -> Option<&'static str> {
    let lines = everywhere(text);
    let here: Vec<&Line> = lines.iter().filter(|line| !line.is_far).collect();
    if ends::openctrl(&here) {
        return Some(ENDS);
    }
    let mut shell = Shell::after(shown);
    let (mut found, mut works) = (Vec::new(), Vec::new());
    for line in here {
        let is_there = shell.names_it(line);
        let acts = !only_shows(&line.words) && !shell.copies_it_out(line);
        let is_in = shell.at.near() == Some(Near::Inside);
        let writes = line.into.iter().any(|it| shell.leads_there(&it.file));
        let hits = acts && (is_there || is_in || shell.takes_it_along(line));
        if writes || hits || shell.finds_and_changes(line) {
            return Some(WRITES);
        }
        if is_there && gives_names(line) || shell.finds_it(line) {
            found.push(line.pipe);
        }
        if acts && !only_reads_names(line) {
            works.push(line.pipe);
        }
        shell.follow(line, &found);
    }
    let goes_on = |pipe: &usize| match *pipe {
        INTO_THE_LINE => works.iter().any(|it| *it != INTO_THE_LINE),
        _ => works.contains(pipe),
    };
    found.iter().any(goes_on).then_some(WRITES)
}

/// The same for a question of a program there: "Update(settings.json)", "Do you want to proceed?"
pub(super) fn is_asked_about(lines: &[&str]) -> bool {
    let first = |line: &str| {
        let line = line.trim_start_matches(|c: char| !c.is_alphanumeric());
        let end = line.find(|c: char| !c.is_alphanumeric());
        line[..end.unwrap_or(line.len())].to_lowercase()
    };
    let is_read = |line: &&str| is_one_of(&first(line), "read view list search glob grep");
    !lines.iter().any(is_read)
        && lines
            .iter()
            .any(|line| reaches_openctrl(line, "").is_some())
}

/// Where somebody is in a terminal, and what they have set there.
#[derive(Default)]
struct Shell {
    at: Path,
    before: Path,
    values: HashMap<String, String>,
}

impl Shell {
    /// As it is when the next line is written.
    fn after(shown: &str) -> Shell {
        let mut shell = Shell::default();
        let mut lines: Vec<_> = shown.lines().rev().take(LINES_ABOVE).collect();
        lines.reverse();
        let last = lines.iter().rposition(|line| !line.trim().is_empty());
        for (at, line) in lines.iter().enumerate() {
            let (sign, order) = at_the_sign(line);
            shell.stands_in(sign);
            if Some(at) == last {
                break;
            }
            for line in everywhere(order).iter().filter(|line| !line.is_far) {
                shell.follow(line, &[]);
            }
        }
        shell
    }

    /// The sign of most shells says the folder, whole or only its name.
    fn stands_in(&mut self, sign: &str) {
        let sign = sign.trim_end_matches(|c: char| {
            c.is_whitespace() || "%$#>])\u{276f}\u{279c}\u{2717}".contains(c)
        });
        let sign = sign.split(" git:(").next().unwrap_or(sign);
        let sign = sign.split(" (").next().unwrap_or(sign);
        let letters: Vec<_> = sign.char_indices().collect();
        let begins = |at: usize| {
            let is_free = at == 0 || " :[(".contains(letters[at - 1].1);
            let is_disk = letters.get(at + 1).is_some_and(|it| it.1 == ':')
                && letters.get(at + 2).is_some_and(|it| it.1 == '\\')
                && letters[at].1.is_ascii_alphabetic();
            is_free && (is_disk || matches!(letters[at].1, '~' | '/'))
        };
        if let Some(at) = (0..letters.len()).find(|at| begins(*at)) {
            self.at = paths::read(&sign[letters[at].0..]);
            return;
        }
        let name = sign.rsplit([' ', ':', '[']).next().unwrap_or_default();
        let name = name.to_lowercase();
        let is_other = name.contains('@') || name.starts_with("bash-") || name.starts_with("sh-");
        if name.is_empty() || is_other || self.at.name() == Some(name.as_str()) {
            return;
        }
        // A word alone can be the name of the computer, and then nothing has changed.
        if sign.contains('@') || name == "openctrl" {
            self.at = Path::default().then(&name);
        }
    }

    /// What changes for the next command. `found` has the pipes that bring openctrl's own files.
    fn follow(&mut self, line: &Line, found: &[usize]) {
        for set in &line.sets {
            self.set(set);
        }
        let name = name_of(&line.words);
        let Some((_, rest)) = line.words.split_first() else {
            return;
        };
        let is_switch = |it: &&String| {
            let it = it.to_lowercase();
            it.starts_with('-') && it.len() > 1 || it == "/d"
        };
        let mut plain = rest.iter().filter(|it| !is_switch(it));
        match name.as_str() {
            "cd" | "chdir" | "pushd" | "set-location" | "sl" | "push-location" => {
                let to = match plain.next().map(String::as_str) {
                    None => Path::home(),
                    Some("-") => self.before.clone(),
                    Some(to) => self
                        .leads_to(to)
                        .into_iter()
                        .max_by_key(Path::near)
                        .unwrap_or_default(),
                };
                self.before = std::mem::replace(&mut self.at, to);
            }
            "popd" | "pop-location" => std::mem::swap(&mut self.at, &mut self.before),
            "export" | "set" | "setx" | "declare" | "local" | "typeset" | "readonly" => {
                match rest {
                    [name, value] if name == "-x" || !name.contains('=') => {
                        self.values.insert(name.to_lowercase(), value.clone());
                    }
                    _ => rest.iter().for_each(|it| self.set(it)),
                }
            }
            // "for file in a b c"
            "for" | "foreach" => {
                let named = |it: &&String| self.leads_there(it);
                let value = rest.iter().skip(1).find(named);
                if let (Some(name), Some(value)) = (rest.first(), value.cloned()) {
                    self.values.insert(name.to_lowercase(), value);
                }
            }
            "read" if found.contains(&line.pipe) => {
                let file = "~/library/application support/openctrl/settings.json";
                let names = plain.map(|name| (name.to_lowercase(), file.into()));
                self.values.extend(names.collect::<Vec<_>>());
            }
            // "$d = 'a'", also with the sign for a kind of value before it.
            _ if name.starts_with('$') => self.set(&line.words.join("")),
            _ => {}
        }
    }

    fn set(&mut self, text: &str) {
        if let Some((name, value)) = text.split_once('=') {
            let name = name.trim_start_matches('$').to_lowercase();
            let name = name.trim_start_matches("env:").to_owned();
            let value = self.valued(value);
            self.values.insert(name, value);
        }
    }

    fn valued(&self, word: &str) -> String {
        with_values(word, |name| match name {
            "pwd" => Some(self.at.text()),
            "oldpwd" => Some(self.before.text()),
            _ => self.values.get(name).cloned(),
        })
    }

    /// A backslash stands between the folders of Windows, and elsewhere before a letter that means only itself.
    fn leads_to(&self, word: &str) -> Vec<Path> {
        let word = self.valued(word);
        let mut all = vec![self.at.then(&word)];
        if word.contains('\\') {
            all.push(self.at.then(&word.replace('\\', "")));
        }
        all
    }

    /// The same for a whole word of a line, also behind a switch: "--file=a", "-C~/a", "a,b".
    fn near(&self, word: &str) -> Option<Near> {
        let behind = |sign: char| word.split_once(sign).map(|(_, rest)| rest);
        let is_switch = word.starts_with('-') || word.starts_with('@');
        let joined = word.find(['~', '/', '$', '%']).filter(|_| is_switch);
        let list = word.split(',').filter(|it| !it.contains(['{', '}']));
        let all = [Some(word), behind('='), joined.map(|at| &word[at..])];
        let paths = all.into_iter().flatten().chain(list);
        let near = paths
            .flat_map(|it| self.leads_to(it))
            .filter_map(|it| it.near());
        // "a,b" can also be one path in parts.
        near.max().max(self.put_together(word.split(',')))
    }

    fn put_together<'a>(&self, parts: impl Iterator<Item = &'a str>) -> Option<Near> {
        let values = parts.map(|part| self.valued(part));
        let path = values.fold(self.at.clone(), |path, part| path.then(&part));
        path.near().filter(|near| *near == Near::Inside)
    }

    fn leads_there(&self, word: &str) -> bool {
        self.near(word) == Some(Near::Inside)
    }

    fn names_it(&self, line: &Line) -> bool {
        let joins = name_of(&line.words) == "join-path";
        if line.words.iter().any(|word| self.leads_there(word))
            || joins && self.put_together(plain(line).map(String::as_str)).is_some()
        {
            return true;
        }
        let told = line.told.iter().chain(&line.words);
        let all = told.map(String::as_str).collect::<Vec<_>>().join(" ");
        let all = all.to_lowercase().replace('\\', "/").replace("//", "/");
        if FRAGMENTS.iter().any(|it| all.contains(it)) {
            return true;
        }
        // A program in the line puts the path together from its parts.
        let around = ["settings", "application support", "appdata", ".config"];
        let is_code = |it: &&String| it.contains(['(', '"', '\'', '\n']);
        let mut told = line.told.iter().chain(&line.words).filter(is_code);
        is_one_of(&name_of(&line.words), INTERPRETERS)
            && told.any(|it| {
                let it = it.to_lowercase();
                it.contains("openctrl") && around.iter().any(|word| it.contains(word))
            })
    }

    /// Whoever only takes a copy changes nothing.
    fn copies_it_out(&self, line: &Line) -> bool {
        let copies = is_one_of(&name_of(&line.words), "cp copy copy-item");
        let plain: Vec<_> = plain(line).collect();
        let is_simple = line.words.len() - 1 == plain.len();
        copies
            && is_simple
            && matches!(plain[..], [from, to] if self.leads_there(from) && self.near(to).is_none())
    }

    /// The folder around it is moved or deleted, or something of its name is put there.
    fn takes_it_along(&self, line: &Line) -> bool {
        let name = name_of(&line.words);
        let small: Vec<_> = line
            .words
            .iter()
            .skip(1)
            .map(|it| it.to_lowercase())
            .collect();
        let has = |list: &str| small.iter().any(|it| is_one_of(it, list));
        let plain: Vec<_> = plain(line).collect();
        let is = |word: &&String, far: Near| self.near(word).is_some_and(|near| near >= far);
        let any = |far: Near| plain.iter().any(|it| is(it, far));
        let goes_deep = small.iter().any(|it| {
            let letters = it.strip_prefix('-').unwrap_or_default();
            let is_short = letters.len() < 5 && letters.chars().all(|c| "rfviidphxa0".contains(c));
            is_short && letters.contains('r')
                || it.starts_with("-rec")
                || it == "--recursive"
                || it == "/s"
        });
        let puts_it_there = || {
            let is_openctrl = |it: &&String| {
                let paths = self.leads_to(it);
                let mut names = paths.iter().filter_map(Path::name);
                names.any(|name| name.len() >= 4 && paths::fits(name, "openctrl"))
            };
            plain.iter().any(is_openctrl)
                && plain.iter().any(|it| self.near(it) == Some(Near::Around))
        };
        match name.as_str() {
            "trash" | "rimraf" => any(Near::Above),
            "rm" | "rmdir" | "rd" | "remove-item" | "ri" | "srm" => goes_deep && any(Near::Above),
            // With "/s" it deletes the files of this name in all folders below.
            "del" | "erase" => {
                let below = |it: &&String| {
                    let paths = self.leads_to(it);
                    let is_named = |it: &Path| {
                        it.name()
                            .is_some_and(|it| paths::is_file(it) || it.starts_with('*'))
                    };
                    paths
                        .iter()
                        .any(|it| is_named(it) && it.then("..").near().is_some())
                };
                goes_deep && (any(Near::Above) || plain.iter().any(below))
            }
            "mv" | "move" | "move-item" | "mi" => {
                let from = &plain[..plain.len().saturating_sub(1)];
                from.iter().any(|it| is(it, Near::Above)) || puts_it_there()
            }
            "ren" | "rename" | "rename-item" | "rni" => {
                plain.first().is_some_and(|it| is(it, Near::Above)) || puts_it_there()
            }
            "cp" | "copy" | "copy-item" | "cpi" | "ditto" | "xcopy" | "robocopy" | "install" => {
                puts_it_there()
            }
            "rsync" => {
                let deletes = small.iter().any(|it| it.starts_with("--delete"));
                puts_it_there() || deletes && plain.last().is_some_and(|it| is(it, Near::Above))
            }
            // The last one is the name of the link, and can be a folder that it goes into.
            "ln" | "link" => match plain.as_slice() {
                [from @ .., _] if !from.is_empty() => from.iter().any(|it| is(it, Near::Around)),
                _ => any(Near::Around),
            },
            "mklink" | "junction" => any(Near::Around),
            "new-item" | "ni" => has("symboliclink junction hardlink") && any(Near::Around),
            "chmod" | "chown" | "chgrp" | "chflags" | "icacls" | "attrib" | "takeown" => {
                (goes_deep || has("/t")) && any(Near::Around)
            }
            _ => false,
        }
    }
}

/// What stands before the order in a line of the terminal, and the order.
fn at_the_sign(line: &str) -> (&str, &str) {
    // This one stands before the folder: "➜  notes git:(main) ✗ ls".
    if let Some(rest) = line.trim_start().strip_prefix('\u{279c}') {
        let rest = rest.trim_start();
        let (folder, mut order) = rest.split_once(' ').unwrap_or((rest, ""));
        for sign in ["git:(", "\u{2717}"] {
            let trimmed = order.trim_start();
            if trimmed.starts_with(sign) {
                order = trimmed.split_once(' ').map_or("", |(_, rest)| rest);
            }
        }
        return (folder, order);
    }
    let order = in_the_line(line);
    let sign = match order.is_empty() {
        // Nothing stands there yet, and it can end without a space.
        true if is_drive(line.trim_start()) || ends_with_a_sign(line) => line,
        true => "",
        false => &line[..line.len() - order.len()],
    };
    (sign, order)
}

fn ends_with_a_sign(line: &str) -> bool {
    line.trim_end().ends_with(['%', '$', '#', '>', '\u{276f}'])
}

fn plain(line: &Line) -> impl Iterator<Item = &String> {
    let rest = line.words.iter().skip(1);
    rest.filter(|it| !it.starts_with('-') && !it.is_empty())
}

/// It changes nothing, or only what the shell itself knows.
fn only_shows(words: &[String]) -> bool {
    const ALSO: &str = "for foreach in done fi esac case [ [[ test true false : read set export declare local typeset readonly \
        unset shift break continue return sleep jq bat diff cmp md5 md5sum shasum sha256sum realpath readlink basename dirname \
        pushd popd chdir set-location sl push-location pop-location printf write-host write-output select-string findstr more \
        compare-object test-path resolve-path locate fd fdfind } )";
    let Some(first) = words.first() else {
        return true;
    };
    // "$d = 'a'", but not "$d = Remove-Item a".
    if first.starts_with('$') {
        let value = match first.split_once('=') {
            Some((_, "")) => &words[1..],
            Some(_) => return words.len() == 1,
            None if words.get(1).is_some_and(|it| it == "=") => &words[2..],
            None => return words.len() == 1,
        };
        return value.len() < 2 || only_shows(value);
    }
    let name = name_of(words);
    if name == "sed" {
        let changes =
            |it: &String| it.starts_with("-i") || it.starts_with("--in") || it.contains("w ");
        return !words.iter().any(changes);
    }
    looks(words)
        || is_one_of(&name, ALSO)
            && !words
                .iter()
                .any(|it| it.starts_with("-x") || it.starts_with("--exec"))
}

/// What it gives to the next command are names of files, and not what stands in them.
fn gives_names(line: &Line) -> bool {
    const NAMES: &str = "echo printf write-output ls dir get-childitem gci find fd fdfind rg mdfind locate realpath readlink \
        resolve-path get-item gi tree where dirname";
    let lists = line
        .words
        .iter()
        .any(|it| it.starts_with("-l") || it.starts_with("-rl"));
    let name = name_of(&line.words);
    // In PowerShell a value alone goes to whatever stands around it.
    let is_value = name.starts_with('$') && line.words.len() == 1;
    is_value || is_one_of(&name, NAMES) || name == "grep" && lists
}

/// It gets the names as a text.
fn only_reads_names(line: &Line) -> bool {
    is_one_of(
        &name_of(&line.words),
        "pbcopy clip set-clipboard xclip fzf awk gawk tee out-file",
    )
}
