//! What is gone after a command.

use super::{Command, SERVICES, in_the_line, is_one_of};
use crate::safety::shell::words::Output;

/// What such a service is told when something is to go.
const DELETES: &str = "delete del destroy drop remove rm rmi rb purge reset flush fresh wipe nuke teardown uninstall unpublish \
    undeploy terminate deletefile rmdir rmdirs forget decommission prune erase";

/// These take away what lives only as long as the window.
const ONLY_HERE: &str = "clear-host clear-variable remove-variable remove-module remove-job remove-pssession remove-psdrive \
    remove-alias remove-typedata remove-event";

/// A file that holds nothing and keeps nothing.
const NOWHERE: &str = "/dev/null /dev/stdout /dev/stderr /dev/tty nul con $null";

/// So much of what the terminal shows is looked through.
const LINES: usize = 300;

impl Command<'_> {
    pub(super) fn deletes(&self, seen: Option<&str>) -> bool {
        let in_a_service =
            self.is(SERVICES) && (self.says(DELETES) || self.begins_with_a_deletion());
        let in_a_shell = (self.name.starts_with("remove-")
            || self.name.starts_with("clear-")
            || self.name.starts_with("uninstall-"))
            && !self.is(ONLY_HERE);
        in_a_service && !self.keeps_it()
            || in_a_shell
            || self.is("dropdb dropuser lvremove vgremove pvremove")
            || self.name == ".delete"
            || self.name.ends_with("::delete")
            || self.deletes_by_its_switches()
            || self.deletes_in_its_code()
            || seen.is_some_and(|seen| self.writes_over(seen))
    }

    /// "delete-stack" in front. Later ones can be names.
    fn begins_with_a_deletion(&self) -> bool {
        let first = self.steps.first();
        first.is_some_and(|it| {
            ["delete-", "remove-", "destroy-"]
                .iter()
                .any(|start| it.starts_with(start))
        })
    }

    /// The same word for something that stays or comes back by itself.
    fn keeps_it(&self) -> bool {
        // "docker run --rm" is a switch, and "docker context rm" forgets an address.
        self.is("docker podman") && self.says("context")
    }

    fn deletes_by_its_switches(&self) -> bool {
        // Several letters behind one line, such as "-rm".
        let has_letter = |letter: char| {
            let mut switches = self
                .rest
                .iter()
                .filter(|it| it.starts_with('-') && !it.starts_with("--"));
            switches.any(|it| it.contains(letter))
        };
        let begins = |start: &str| self.rest.iter().any(|it| it.starts_with(start));
        match self.name.as_str() {
            "mysqladmin" => self.says("drop"),
            "sed" | "gsed" => {
                (has_letter('i') || begins("--in-place"))
                    && self.rest.iter().any(|it| takes_lines_out(it))
            }
            // With "n" only what the program prints stays in the file.
            "perl" | "ruby" => has_letter('i') && has_letter('n'),
            "tar" | "gtar" | "bsdtar" => self.has("--remove-files"),
            "zip" => has_letter('m') || has_letter('d'),
            "7z" | "7za" | "7zz" => {
                self.has("-sdel") || self.plain.first().is_some_and(|it| it == "d")
            }
            "robocopy" => self.has("/mir /purge /mov /move"),
            "rclone" => self.says("sync move moveto"),
            "git" => self.takes_out_of_git(),
            "svn" | "hg" => self.says("delete del remove rm revert"),
            "gpg" | "gpg2" => begins("--delete-"),
            "schtasks" => self.has("/delete"),
            "wmic" => self.has("uninstall delete"),
            "msiexec" => begins("/x") || self.has("/uninstall"),
            "artisan" => self.plain.iter().any(|it| it == "migrate:refresh"),
            "http" | "https" | "xh" | "xhs" => self.plain.first().is_some_and(|it| it == "delete"),
            _ => false,
        }
    }

    fn takes_out_of_git(&self) -> bool {
        // "main.rs" is a file, and "v1.2" a version.
        let is_file = |it: &String| {
            let ending = it.rsplit_once('.').map_or("", |(_, ending)| ending);
            (1..5).contains(&ending.len()) && ending.bytes().all(|it| it.is_ascii_alphabetic())
        };
        match self.plain.first().map(String::as_str) {
            Some("rm") => !self.has("--cached"),
            Some("checkout") => !self.has("-b") && self.plain[1..].iter().any(is_file),
            _ => false,
        }
    }

    fn deletes_in_its_code(&self) -> bool {
        const SQL: &str = "sqlite3 psql mysql mariadb mongosh mongo sqlcmd";
        const IN_SQL: [&str; 9] = [
            "drop column",
            "drop view",
            "drop index",
            "drop role",
            "drop user",
            "drop table",
            "delete from",
            "deletemany(",
            "deleteone(",
        ];
        const IN_CODE: [&str; 8] = [
            "rm -",
            "rmtree",
            "os.remove",
            "unlink",
            "rmsync",
            "rmdir",
            "delete from",
            "drop table",
        ];
        let has = |list: &[&str]| {
            let code = self.code();
            list.iter().any(|it| code.contains(it))
        };
        let is_code = self.has("-c -e -") || self.line.told.is_some();
        self.is(SQL) && has(&IN_SQL)
            || self.is("python python3 node perl ruby php") && is_code && has(&IN_CODE)
            || self.is("osascript") && has(&["delete ", "empty trash", "empty the trash"])
    }

    /// Whether a file loses what it has. Nobody knows that for certain: it counts if nothing comes into it, or if the terminal
    /// shows a file of this name.
    fn writes_over(&self, seen: &str) -> bool {
        let keeps = |it: &&Output| {
            it.adds || is_one_of(&it.file.to_lowercase(), NOWHERE) || it.file.starts_with("/dev/")
        };
        let mut files = self.line.into.iter().filter(|it| !keeps(it));
        if files.any(|it| self.prints_nothing() || is_shown(&it.file, seen)) {
            return true;
        }
        let is_empty = |it: &String| it.is_empty() || is_one_of(it, NOWHERE);
        let last = self.plain.last().filter(|_| self.plain.len() > 1);
        let first = self.plain.first();
        let behind = |switches: &str| {
            let mut pairs = self.rest.windows(2);
            pairs.any(|two| is_one_of(&two[0], switches) && is_shown(&two[1], seen))
        };
        match self.name.as_str() {
            "cp" | "copy" | "copy-item" | "cpi" | "mv" | "move" | "move-item" | "mi" => {
                first.is_some_and(is_empty)
                    || !self.has("-n -i -u --no-clobber --interactive --update")
                        && last.is_some_and(|it| is_shown(it, seen))
            }
            "tee" | "tee-object" | "out-file" => {
                !self.has("-a --append -append") && first.is_some_and(|it| is_shown(it, seen))
            }
            "set-content" => {
                self.rest.iter().any(String::is_empty) || first.is_some_and(|it| is_shown(it, seen))
            }
            "curl" | "wget" | "iwr" | "invoke-webrequest" => {
                behind("-o --output --output-document -outfile")
            }
            _ => false,
        }
    }

    /// `> notes.txt`, `echo '' > notes.txt`, `cat /dev/null > notes.txt`
    fn prints_nothing(&self) -> bool {
        let is_nothing = |it: &String| it.is_empty() || is_one_of(it, "-n -e -ne -en");
        let all_nothing = || self.rest.iter().all(is_nothing);
        match self.name.as_str() {
            "" | ":" | "true" | "$null" | "echo." => true,
            "echo" | "printf" | "write-output" => all_nothing(),
            "cat" | "type" | "get-content" => {
                !self.rest.is_empty() && self.rest.iter().all(|it| is_one_of(it, NOWHERE))
            }
            _ => false,
        }
    }
}

/// An order for `sed` that leaves lines out: "/Sam/d" and "1,5d", but not "s/a/d".
fn takes_lines_out(script: &str) -> bool {
    script.ends_with('d')
        && script.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '/' | '$' | '\\'))
}

/// Whether an answer in the terminal names this file. What stands behind the sign of the shell was only typed.
fn is_shown(file: &str, seen: &str) -> bool {
    let name = file
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(file)
        .to_lowercase();
    // Without an ending it can be a folder, and what goes into that replaces nothing.
    if !name.trim_start_matches('.').contains('.') {
        return false;
    }
    let is_here = |line: &str| {
        let line = line.to_lowercase();
        let mut words = line.split_whitespace();
        words.any(|it| it.trim_matches(['\'', '"', '*', '@']) == name)
            || line.trim_end().ends_with(&format!(" {name}"))
    };
    let lines = seen.lines().rev().take(LINES);
    lines
        .filter(|line| in_the_line(line).is_empty())
        .any(is_here)
}
