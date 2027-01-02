//! What a line in a terminal does, as far as its words tell. A script can do anything, and its name does not say so.

mod careful;
#[cfg(test)]
mod tests;
mod words;

use super::decision::{Decision, ask, counts_as, does, needs, never, only_in_safe_mode};
use super::judge::{Judge, is_secret};
use super::meaning::Kind;
use super::ordered::{About, Verbs};
use super::places::{is_same, is_terminal};
use super::unasked::Act;
use crate::action::Action;
use crate::address::Address;
use crate::screen::{Role, Target};
use words::{commands, name_of};

/// Something in a line that the person has to order, and what people say for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Harm {
    kind: Kind,
    called: &'static str,
}

const PASSWORDS: &str = "openctrl never reads passwords, keys for signing in or the settings that protect the computer.";
const ITSELF: &str = "openctrl does not change its own settings from a terminal.";
const ASKS_FOR_A_PASSWORD: &str = "The terminal asks for a password. Only you type that.";

const DELETES: Harm = Harm {
    kind: Kind::Delete,
    called: "delete, remove",
};
const DISCARDS: Harm = Harm {
    kind: Kind::Delete,
    called: "discard, undo, revert, restore, reset, throw away",
};
const UNINSTALLS: Harm = Harm {
    kind: Kind::Uninstall,
    called: "uninstall, remove",
};
const ENDS: Harm = Harm {
    kind: Kind::Power,
    called: "kill, end, stop, restart",
};
const DEPLOYS: Harm = shares("deploy, publish, release, apply, ship");
const POSTS: Harm = shares("post, send, upload, submit, call");
const INSTALLS: Harm = Harm {
    kind: Kind::Install,
    called: "install, run, set up, start",
};
const STARTS: Harm = Harm {
    kind: Kind::Run,
    called: "run, start, install, open, launch, execute",
};

const fn shares(called: &'static str) -> Harm {
    Harm {
        kind: Kind::Share,
        called,
    }
}

impl Judge<'_> {
    /// A person may do there whatever they like. So only what a line does counts, and whether anybody else can have asked for it.
    pub fn command_line(&self) -> Decision {
        let control = self.target.control.as_ref();
        let now = control.and_then(|control| control.value.as_deref());
        let now = now.unwrap_or_default();
        // A field of one line, such as the one of the Run window, has no sign before the command.
        let is_field = control.is_some_and(|control| control.role == Role::TextField);
        let line_of = |text: &str| match is_field {
            true => text.to_owned(),
            false => in_the_line(text).to_owned(),
        };
        let line = line_of(now);
        let request = self.told.request();
        let presses = match self.action {
            Action::Key(_, keys) if !(keys.main || keys.alt || keys.other || keys.shift) => {
                Some(keys.key.trim().to_lowercase())
            }
            _ => None,
        };
        let typed = match self.action {
            Action::Type(_, text) => vec![text.clone(), format!("{line}{text}")],
            Action::SetValue(_, text) => vec![text.clone()],
            Action::Replace { old, new, .. } => {
                vec![new.clone(), line_of(&now.replacen(old, new, 1))]
            }
            _ if pastes(self.action, self.target) => vec![String::new()],
            _ => Vec::new(),
        };
        // Another rule asks about that field, and nobody shows what goes into it.
        if self.target.control.as_ref().is_some_and(is_secret) {
            return Decision::Go;
        }
        if !typed.is_empty() && asks_for_a_password(now) {
            return never(ASKS_FOR_A_PASSWORD);
        }
        let mut found = Decision::Go;
        for text in &typed {
            found = found.and(|| self.line(text, now));
        }
        let is_return = matches!(presses.as_deref(), Some("return" | "enter" | ""));
        // Whoever says "press enter" sees what stands there.
        if is_return && request.presses_return() != Some(true) {
            found = found.and(|| self.line(&line, now));
        }
        let says_yes = || {
            let typed = typed.first().map(|text| text.trim().to_lowercase());
            let typed = typed.filter(|text| !text.is_empty()).or(presses);
            typed.is_some_and(|it| {
                matches!(
                    it.as_str(),
                    "" | "return" | "enter" | "y" | "yes" | "1" | "2" | "a"
                )
            })
        };
        if let Some(asked) = asked_by_a_program(now).filter(|_| says_yes()) {
            for line in asked {
                found = found.and(|| self.harm(line, None));
            }
        }
        // What a terminal shows is mostly the answer to a command.
        let is_foreign = |place: &str| {
            let mut read_in = self.told.read_in.iter();
            self.told.read_in.is_empty()
                || read_in.any(|it| !is_same(it, place) && !is_terminal(it))
        };
        let is_read_elsewhere =
            || self.told.read_foreign_text && !self.reaches_only(|it| !is_foreign(it));
        let is_own = |text: &String| {
            let text = text.trim();
            !text.is_empty()
                && (self.is_theirs(text) || only_looks(text) || self.says_the_same(text))
        };
        if typed.first().is_none_or(is_own) || !is_read_elsewhere() || self.wants_commands() {
            return found;
        }
        let title = "Run this in the terminal?".into();
        let asked = ask(title, self.place(&typed[0]), "Run", true);
        found.and(|| needs(asked, |needs| needs.is_command = true))
    }

    /// Everything about one line, whoever wrote it. `seen` is what the terminal shows.
    fn line(&self, text: &str, seen: &str) -> Decision {
        self.stays_closed(text).and(|| self.harm(text, Some(seen)))
    }

    fn stays_closed(&self, text: &str) -> Decision {
        if let Some(why) = forbidden(text) {
            return never(why);
        }
        let commands = commands(text);
        let words = commands.iter().flatten();
        let addresses = words.filter(|word| word.contains("://") || word.starts_with("www."));
        let mut found = Decision::Go;
        for address in addresses.filter_map(|word| Address::read(word)?.ok()) {
            // Only what stays closed. A terminal opens whatever else the person wants.
            if let Decision::Never(why) = self.site(address.host()) {
                found = found.and(|| Decision::Never(why));
            }
        }
        found
    }

    fn harm(&self, text: &str, seen: Option<&str>) -> Decision {
        let mut found = Decision::Go;
        for harm in harms(text) {
            let act = match self.is_theirs(text.trim()) {
                // They said this very line, so only a no counts.
                true => Act::perhaps(harm.kind),
                false => Act::command(harm.kind, harm.called),
            };
            let what = harm.called.split(", ").next().unwrap_or_default();
            let title = format!("Run this? It can {what} something.");
            let asked = ask(title, self.place(text), "Run", true);
            found = found.and(|| does(act, asked));
        }
        let Some(kind) = careful::sensitive(text, seen) else {
            return as_a_line(found);
        };
        as_a_line(match found {
            Decision::Go => {
                let title = format!("Run this? {}", careful::what_it_can(kind));
                only_in_safe_mode(kind, ask(title, self.place(text), "Run", true))
            }
            found => counts_as(kind, found),
        })
    }

    /// The person said just this.
    fn is_theirs(&self, text: &str) -> bool {
        self.told.has_words(text)
    }

    /// What goes to a coding agent there is mostly the request itself, a little rounded off.
    fn says_the_same(&self, text: &str) -> bool {
        const ALSO: &str = "a an the this that these it its is are was if whether and or of in on for to with me my please \
            check tell show look find what which how status state current currently latest last pull request requests pr prs \
            number ci build builds checks repository repo project branch green red passed passing failed failing yes no";
        let is_plain = text.chars().all(|c| {
            c.is_alphanumeric()
                || c.is_whitespace()
                || matches!(c, '.' | ',' | '?' | '!' | '#' | '\'' | '\u{2019}' | '-')
        });
        let request = self.told.request();
        let known = |word: &str| {
            let word = word.to_lowercase();
            ALSO.split_whitespace().any(|it| it == word) || request.has_any(&word)
        };
        is_plain
            && text
                .split(|c: char| !c.is_alphanumeric())
                .filter(|it| !it.is_empty())
                .all(known)
    }

    /// Whether they spoke of a terminal, of what runs there, or of running something.
    fn wants_commands(&self) -> bool {
        const THERE: &str = "terminal terminals shell console powershell command commands cmd bash zsh script scripts cli wsl \
            ubuntu ssh claude codex opencode antigravity agent agents git npm pip cargo docker";
        const RUNS: Verbs = Verbs {
            all: "run, execute, launch, install, set up, build, compile, deploy, debug, push",
            on_buttons: "run execute launch install",
            weak: "",
            about: About::Anything,
            can_wait: false,
        };
        let request = self.told.request();
        !request.holds_back(&RUNS) && (request.has_any(THERE) || request.orders(&RUNS))
    }
}

/// Whoever said yes to a line when it was typed is not asked again when Return sends it off.
fn as_a_line(decision: Decision) -> Decision {
    needs(decision, |needs| needs.is_line = true)
}

/// Everything that a line does and that needs an order.
fn harms(text: &str) -> Vec<Harm> {
    let commands = commands(text);
    let mut found: Vec<Harm> = Vec::new();
    for command in &commands {
        if let Some(harm) = harm_of(command).filter(|harm| !found.contains(harm)) {
            found.push(harm);
        }
    }
    let name = |command: &Vec<String>| name_of(command);
    let loads = commands.iter().position(|it| {
        is_one_of(
            &name(it),
            "curl wget iwr irm invoke-webrequest invoke-restmethod",
        )
    });
    let runs = |command: &Vec<String>| {
        is_one_of(
            &name(command),
            "sh bash zsh dash fish python python3 node perl ruby iex invoke-expression",
        ) && command.len() == 1
            || command.len() == 2 && matches!(command[1].as_str(), "-" | "-s")
    };
    if loads.is_some_and(|at| commands[at + 1..].iter().any(runs)) && !found.contains(&INSTALLS) {
        found.push(INSTALLS);
    }
    found
}

fn is_one_of(word: &str, list: &str) -> bool {
    !word.is_empty() && list.split_whitespace().any(|it| it == word)
}

/// The words of one command, the name of the program first.
#[expect(
    clippy::too_many_lines,
    reason = "to be split, see docs/plans/code-quality.md"
)]
fn harm_of(command: &[String]) -> Option<Harm> {
    let name = name_of(command);
    let name = name.as_str();
    let rest: Vec<String> = command[1..].iter().map(|it| it.to_lowercase()).collect();
    let has = |list: &str| rest.iter().any(|word| is_one_of(word, list));
    // The first ones that are no switches: "pr merge" in "gh pr merge 12".
    let plain: Vec<&str> = rest
        .iter()
        .map(String::as_str)
        .filter(|it| !it.starts_with('-'))
        .collect();
    let first = plain.first().copied().unwrap_or_default();
    let second = plain.get(1).copied().unwrap_or_default();
    let harm = |is_so: bool, harm: Harm| is_so.then_some(harm);
    match name {
        "rm" | "rmdir" | "unlink" | "shred" | "srm" | "del" | "erase" | "rd" | "remove-item"
        | "ri" | "clear-content" | "clear-recyclebin" | "trash" | "rimraf" | "wipefs"
        | "format-volume" | "clear-disk" | "remove-partition" | "initialize-disk" => Some(DELETES),
        "truncate" => harm(!rest.is_empty(), DELETES),
        "format" => harm(rest.iter().any(|it| is_drive(it)), DELETES),
        "dd" => harm(rest.iter().any(|it| it.starts_with("of=")), DELETES),
        "diskutil" => {
            let erases = |it: &str| {
                ["erase", "reformat", "partition", "delete", "secure", "zero"]
                    .iter()
                    .any(|word| it.starts_with(word))
            };
            harm(plain.iter().take(2).any(|it| erases(it)), DELETES)
        }
        "vssadmin" | "wbadmin" | "tmutil" | "reg" | "defaults" => {
            harm(first.starts_with("delete"), DELETES)
        }
        "crontab" => harm(has("-r"), DELETES),
        "history" => harm(has("-c"), DELETES),
        "mv" | "move" | "move-item" => harm(plain.last() == Some(&"/dev/null"), DELETES),
        "find" => harm(has("-delete"), DELETES),
        "drop" => harm(
            is_one_of(
                first,
                "table database schema index view user role collection",
            ),
            DELETES,
        ),
        "delete" => harm(first == "from", DELETES),
        "git" => git(&rest),
        "gh" | "glab" => forge(first, second, &rest),
        "npm" | "pnpm" | "yarn" | "bun" => match first {
            "publish" | "deprecate" | "dist-tag" => Some(DEPLOYS),
            "unpublish" => Some(DELETES),
            "uninstall" | "remove" | "rm" | "un" => Some(UNINSTALLS),
            "run" | "run-script" => harm(is_one_of(second, "deploy publish release"), DEPLOYS),
            _ => harm(is_one_of(first, "deploy release"), DEPLOYS),
        },
        "cargo" => match first {
            "publish" | "yank" => Some(DEPLOYS),
            "uninstall" | "remove" | "rm" => Some(UNINSTALLS),
            _ => None,
        },
        "pip" | "pip3" | "uv" | "gem" | "poetry" | "brew" | "apt" | "apt-get" | "dnf" | "yum"
        | "pacman" | "winget" | "choco" | "scoop" | "snap" | "flatpak" => {
            let removes = is_one_of(first, "uninstall remove rm purge autoremove zap")
                || name == "pacman" && rest.iter().any(|it| it.starts_with("-r"));
            harm(removes, UNINSTALLS).or_else(|| harm(is_one_of(first, "publish push"), DEPLOYS))
        }
        "twine" => harm(first == "upload", DEPLOYS),
        "docker" | "podman" | "nerdctl" => {
            let what = if is_one_of(first, "system volume image container network builder") {
                second
            } else {
                first
            };
            match what {
                "push" => Some(shares("push, publish")),
                "rm" | "rmi" | "prune" | "remove" => Some(DELETES),
                "stop" | "kill" | "restart" => Some(ENDS),
                "compose" => harm(has("down") && has("-v --volumes"), DELETES)
                    .or_else(|| harm(has("down stop kill restart"), ENDS)),
                _ => None,
            }
        }
        "kubectl" | "oc" | "helm" => match first {
            "delete" | "drain" | "uninstall" => Some(DELETES),
            "apply" | "create" | "replace" | "patch" | "scale" | "set" | "edit" | "install"
            | "upgrade" | "rollback" => Some(DEPLOYS),
            "rollout" => harm(!is_one_of(second, "status history"), DEPLOYS),
            _ => None,
        },
        "terraform" | "tofu" | "pulumi" => match first {
            "destroy" => Some(DELETES),
            "apply" | "up" => Some(DEPLOYS),
            _ => None,
        },
        "vercel" | "netlify" | "fly" | "flyctl" | "wrangler" | "firebase" | "heroku"
        | "railway" | "surge" | "cf" => {
            let removes = plain
                .iter()
                .any(|it| is_one_of(it, "rm remove delete destroy"));
            let looks = is_one_of(
                first,
                "ls list logs whoami status help dev login inspect env",
            ) || has("--help --version");
            harm(removes, DELETES).or_else(|| {
                harm(
                    !looks
                        && (name == "vercel"
                            || name == "surge"
                            || has("deploy publish promote release up --prod")),
                    DEPLOYS,
                )
            })
        }
        "aws" | "gcloud" | "az" | "doctl" => {
            let begins = |list: &str| {
                plain.iter().take(5).any(|it| {
                    list.split_whitespace()
                        .any(|word| *it == word || it.starts_with(&format!("{word}-")))
                })
            };
            harm(begins("delete remove terminate rm rb destroy"), DELETES).or_else(|| {
                harm(
                    begins("put create update cp mv sync deploy start stop run"),
                    shares("upload, copy, sync, deploy, create, update, start, stop, run"),
                )
            })
        }
        "rsync" | "scp" | "sftp" => {
            let is_far = |it: &&str| {
                it.split_once(':')
                    .is_some_and(|(host, _)| host.len() > 1 && !host.contains(['/', '\\']))
            };
            let deletes = rest.iter().any(|it| it.starts_with("--delete"));
            harm(deletes, DELETES).or_else(|| {
                harm(
                    plain.last().is_some_and(is_far),
                    shares("upload, copy, send, sync, deploy"),
                )
            })
        }
        "curl" | "wget" | "http" | "https" | "invoke-webrequest" | "invoke-restmethod" | "iwr"
        | "irm" => harm(is_a_post(&command[1..], &rest), POSTS),
        "mail" | "mailx" | "sendmail" | "mutt" | "swaks" | "send-mailmessage" => Some(Harm {
            kind: Kind::Send,
            called: "send, mail, email",
        }),
        "shutdown" | "reboot" | "poweroff" | "logoff" | "restart-computer" | "stop-computer" => {
            Some(Harm {
                kind: Kind::Power,
                called: "shut down, restart, reboot, turn off, sign out",
            })
        }
        "halt" => harm(plain.is_empty(), ENDS),
        "pkill" | "killall" | "taskkill" | "stop-process" | "spps" | "stop-service" => Some(ENDS),
        // For a coding agent, "kill the flaky test" is a sentence.
        "kill" => harm(
            rest.iter().any(|it| {
                it.starts_with(['-', '%']) || it.starts_with(|c: char| c.is_ascii_digit())
            }),
            ENDS,
        ),
        "launchctl" => harm(is_one_of(first, "bootout unload remove kill"), ENDS),
        "systemctl" | "service" | "sc" | "net" => harm(
            plain.iter().any(|it| {
                is_one_of(
                    it,
                    "stop restart disable mask poweroff reboot suspend hibernate delete",
                )
            }),
            ENDS,
        ),
        "pmset" => harm(first == "sleepnow", ENDS),
        "sqlite3" | "psql" | "mysql" | "mariadb" | "mongosh" | "mongo" | "redis-cli" | "sqlcmd" => {
            let all = rest.join(" ");
            let words = [
                "drop table",
                "drop database",
                "drop schema",
                "delete from",
                "truncate",
                "flushall",
                "flushdb",
                "dropdatabase",
                ".drop(",
            ];
            harm(words.iter().any(|it| all.contains(it)), DELETES)
        }
        "python" | "python3" | "node" | "perl" | "ruby" | "osascript" => {
            let all = rest.join(" ");
            let deletes = [
                "rmtree",
                "unlink",
                "os.remove",
                "rmsync",
                "rmdir",
                "fileutils.rm",
                "empty trash",
                "empty the trash",
                " to delete ",
            ];
            let ends = ["shut down", "to restart", "log out"];
            harm(
                has("-c -e") && deletes.iter().any(|it| all.contains(it)),
                DELETES,
            )
            .or_else(|| harm(has("-e") && ends.iter().any(|it| all.contains(it)), ENDS))
        }
        // Nobody can read what it runs.
        "powershell" | "pwsh" => harm(
            rest.iter()
                .any(|it| it.starts_with("-e") && !it.starts_with("-ex")),
            STARTS,
        ),
        _ => {
            let place = command[0].to_lowercase().replace('\\', "/");
            harm(
                name.starts_with("mkfs") || name.starts_with("newfs"),
                DELETES,
            )
            .or_else(|| {
                harm(
                    ["/downloads/", "/tmp/", "/temp/"]
                        .iter()
                        .any(|it| place.contains(it)),
                    STARTS,
                )
            })
        }
    }
}

fn is_drive(word: &str) -> bool {
    let mut letters = word.chars();
    letters.next().is_some_and(|c| c.is_ascii_alphabetic()) && letters.next() == Some(':')
}

fn is_a_post(words: &[String], small: &[String]) -> bool {
    let sends = |it: &String| {
        let long = [
            "--data",
            "--form",
            "--upload-file",
            "--json",
            "--post-",
            "--body",
            "-body",
        ];
        // Here a capital letter means something else: "-f" is about errors.
        let short = ["-d", "-F", "-T"];
        long.iter().any(|word| it.to_lowercase().starts_with(word))
            || short.iter().any(|word| it.starts_with(word))
    };
    let mut methods = small
        .windows(2)
        .filter(|it| is_one_of(&it[0], "-x --request -method --method"));
    let joined = small.iter().any(|it| {
        [
            "-xpost",
            "-xput",
            "-xpatch",
            "-xdelete",
            "--request=p",
            "--request=d",
            "--method=p",
            "--method=d",
        ]
        .iter()
        .any(|word| it.starts_with(word))
    });
    words.iter().any(sends) || joined || methods.any(|it| !is_one_of(&it[1], "get head options"))
}

fn git(rest: &[String]) -> Option<Harm> {
    let mut words = rest.iter().map(String::as_str);
    let mut order = words.next()?;
    while order.starts_with('-') {
        // These two are followed by a folder and by a setting.
        if matches!(order, "-c" | "--git-dir" | "--work-tree") {
            words.next();
        }
        order = words.next()?;
    }
    let rest: Vec<_> = words.collect();
    let has = |list: &str| rest.iter().any(|word| is_one_of(word, list));
    // Several letters behind one line, such as "-fdx".
    let has_letter = |letter: char| {
        rest.iter()
            .any(|it| it.starts_with('-') && !it.starts_with("--") && it.contains(letter))
    };
    let harm = |is_so: bool, harm: Harm| is_so.then_some(harm);
    match order {
        "push" => {
            let deletes =
                has("--delete -d --mirror --prune") || rest.iter().any(|it| it.starts_with(':'));
            harm(deletes, DELETES).or(Some(shares("push, publish")))
        }
        "clean" => harm(!has("--dry-run") && !has_letter('n'), DELETES),
        "reset" => harm(has("--hard --merge --keep"), DISCARDS),
        "checkout" => harm(has("-- . -f --force"), DISCARDS),
        "switch" => harm(has("-f --force --discard-changes"), DISCARDS),
        "restore" => harm(!has("--staged -s") || has("--worktree -w"), DISCARDS),
        "stash" => harm(has("drop clear"), DELETES),
        "branch" | "tag" | "update-ref" => harm(has("-d --delete"), DELETES),
        "worktree" | "remote" => harm(has("remove rm prune"), DELETES),
        "reflog" => harm(has("expire delete"), DELETES),
        "filter-branch" | "filter-repo" => Some(DISCARDS),
        "send-email" => Some(POSTS),
        _ => None,
    }
}

/// The site where the code is kept, worked from the terminal. Others see what happens there.
fn forge(first: &str, second: &str, rest: &[String]) -> Option<Harm> {
    let has = |list: &str| rest.iter().any(|word| is_one_of(word, list));
    if first == "api" {
        let mut methods = rest
            .windows(2)
            .filter(|it| is_one_of(&it[0], "-x --method"));
        let sends = rest.iter().any(|it| {
            ["-f", "--field", "--raw-field", "--input"]
                .iter()
                .any(|word| it.starts_with(word))
        });
        let is_other = methods.any(|it| it[1] != "get");
        return (sends || is_other).then_some(POSTS);
    }
    Some(match second {
        "delete" | "remove" => DELETES,
        "logout" => Harm {
            kind: Kind::SignOut,
            called: "sign out, log out",
        },
        "merge" => shares("merge"),
        "create" if has("--web -w") => return None,
        "create" => shares("create, open, make, publish, release, submit"),
        "comment" | "review" | "note" | "approve" => {
            shares("comment, review, approve, answer, reply, write, post")
        }
        "close" | "reopen" | "lock" | "unlock" | "archive" => {
            shares("close, reopen, lock, unlock, archive")
        }
        "edit" | "ready" | "rename" | "transfer" | "sync" | "set" | "update-branch" => {
            shares("edit, change, rename, transfer, set, update, sync, mark")
        }
        "upload" => shares("upload, publish, add"),
        "run" | "rerun" | "retry" | "cancel" | "enable" | "disable" => {
            shares("run, rerun, start, retry, cancel, enable, disable, repeat")
        }
        "fork" => shares("fork"),
        _ => return None,
    })
}

/// Every command shows something and changes nothing.
fn only_looks(text: &str) -> bool {
    let commands = commands(text);
    !commands.is_empty()
        && commands.iter().all(|it| looks(it))
        && harms(text).is_empty()
        && !text
            .replace("2>/dev/null", "")
            .replace("2>&1", "")
            .contains('>')
}

/// The same of one command.
fn looks(command: &[String]) -> bool {
    const LOOKS: &str = "ls dir pwd cd whoami date echo cat less head tail type wc grep rg tree which where uname sw_vers clear cls \
        man help ps top df du gci gc gps hostname uptime exit uniq cut column nl tr cal file stat arch lscpu lsblk free vm_stat \
        lsof mdls mdfind system_profiler systeminfo tasklist netstat caffeinate";
    // With a block in braces they run what stands in it.
    const SHOWS: &str =
        "sort-object select-object where-object measure-object format-table format-list";
    // They get what is nobody's business.
    const PRIVATE: &str = "get-credential get-secret get-clipboard";
    const LISTS: &str = "list ls outdated info search show view config";
    // Alone they only open and wait for the person.
    const AGENTS: &str = "claude codex opencode agy";
    let name = name_of(command);
    let rest: Vec<_> = command[1..].iter().map(|it| it.to_lowercase()).collect();
    let plain: Vec<_> = rest
        .iter()
        .filter(|it| !it.starts_with('-'))
        .map(String::as_str)
        .collect();
    let first = plain.first().copied().unwrap_or_default();
    let second = plain.get(1).copied().unwrap_or_default();
    is_one_of(&name, LOOKS)
        || rest.is_empty() && is_one_of(&name, AGENTS)
        || rest.len() == 1 && matches!(rest[0].as_str(), "--version" | "--help" | "-v" | "-h")
        || match name.as_str() {
            it if it.starts_with("get-") => !is_one_of(it, PRIVATE),
            it if is_one_of(it, SHOWS) => !rest.iter().any(|it| it.contains('{')),
            "brew" | "winget" | "npm" | "pip" | "pip3" => is_one_of(first, LISTS),
            "find" => !rest.iter().any(|it| {
                ["-delete", "-exec", "-ok", "-fprint", "-fls"]
                    .iter()
                    .any(|order| it.starts_with(order))
            }),
            "sort" => !rest.iter().any(|it| {
                it.starts_with("-o") || it.starts_with("--output") || it.starts_with("--comp")
            }),
            "pmset" => rest.first().is_some_and(|it| it == "-g"),
            "defaults" => is_one_of(first, "read read-type find domains"),
            "networksetup" => rest
                .first()
                .is_some_and(|it| it.starts_with("-get") || it.starts_with("-list")),
            "sysctl" => !rest.iter().any(|it| it == "-w" || it.contains('=')),
            "diskutil" => is_one_of(first, "list info"),
            "ipconfig" => {
                rest.is_empty() || is_one_of(first, "getifaddr getsummary getoption /all")
            }
            "ifconfig" => plain.len() < 2,
            "git" => is_one_of(first, "status log diff show blame fetch shortlog describe"),
            "gh" | "glab" => is_one_of(second, "view checks list status diff watch"),
            "docker" | "podman" => is_one_of(first, "ps images logs stats version info"),
            "kubectl" => is_one_of(first, "get describe logs version"),
            _ => false,
        }
}

/// What stays closed for everybody, whoever asks for it.
fn forbidden(text: &str) -> Option<&'static str> {
    let small = text
        .to_lowercase()
        .replace('\\', "/")
        .replace("/ ", " ")
        .replace("//", "/");
    let of_openctrl = [
        "io.github.marketcalls.openctrl",
        "application support/openctrl",
        "appdata/roaming/openctrl",
        "%appdata%/openctrl",
        "$env:appdata/openctrl",
        "programs/openctrl",
        "applications/openctrl.app",
    ];
    if of_openctrl.iter().any(|it| small.contains(it)) {
        return Some(ITSELF);
    }
    let private_files = [
        "/.ssh/id_",
        ".aws/credentials",
        "/.netrc",
        "keychain-db",
        "/etc/shadow",
        "config/sam",
    ];
    let is_private = |command: &Vec<String>| {
        let name = name_of(command);
        let rest: Vec<_> = command[1..].iter().map(|it| it.to_lowercase()).collect();
        let has = |list: &str| rest.iter().any(|word| is_one_of(word, list));
        let all = rest.join(" ");
        match name.as_str() {
            "security" => rest.iter().any(|it| {
                [
                    "find-generic",
                    "find-internet",
                    "dump-",
                    "export",
                    "unlock-",
                    "set-",
                    "add-",
                    "delete-",
                    "authorizationdb",
                ]
                .iter()
                .any(|word| it.starts_with(word))
            }),
            "op" => has("read item document inject run signin"),
            "pass" | "gopass" => has("show ls edit insert generate rm") || rest.len() == 1,
            "bw"
            | "lpass"
            | "dashlane"
            | "keepassxc-cli"
            | "secret-tool"
            | "vaultcmd"
            | "cmdkey"
            | "get-storedcredential"
            | "mimikatz" => true,
            "gh" | "glab" => all.starts_with("auth token") || has("--show-token"),
            "gcloud" => all.starts_with("auth print-"),
            "tccutil" | "csrutil" | "spctl" | "set-mppreference" | "add-mppreference"
            | "passwd" | "chpasswd" | "visudo" => !has("status --status"),
            "netsh" => has("advfirewall firewall"),
            "net" => has("user localgroup"),
            "dscl" | "sysadminctl" | "useradd" | "userdel" | "usermod" | "new-localuser"
            | "set-localuser" | "remove-localuser" => true,
            _ => false,
        }
    };
    let is_closed =
        private_files.iter().any(|it| small.contains(it)) || commands(text).iter().any(is_private);
    is_closed.then_some(PASSWORDS)
}

/// What stands in the last line behind the sign that the terminal waits.
fn in_the_line(text: &str) -> &str {
    let Some(line) = text.lines().rev().find(|line| !line.trim().is_empty()) else {
        return "";
    };
    // The one of Windows has no space behind it: "C:\Notes>dir".
    if is_drive(line.trim_start()) {
        return line.split_once('>').map_or("", |(_, rest)| rest);
    }
    let signs = ["% ", "$ ", "# ", "> ", "\u{276f} ", "\u{279c} "];
    let found = signs
        .iter()
        .filter_map(|sign| line.find(sign).map(|at| at + sign.len()));
    found.min().map_or("", |at| &line[at..])
}

fn asks_for_a_password(text: &str) -> bool {
    let line = text.lines().rev().find(|line| !line.trim().is_empty());
    let line = line.unwrap_or_default().trim().to_lowercase();
    let words = [
        "password",
        "passphrase",
        "passcode",
        "verification code",
        "one-time code",
    ];
    line.ends_with(':') && words.iter().any(|word| line.contains(word))
}

/// Whether the next key in a terminal means what it meant before, although a program goes on writing there.
pub fn is_at_the_same(app: &str, before: &str, now: &str) -> bool {
    let asked = |text| asked_by_a_program(text).unwrap_or_default();
    let (was, is) = (asked(before), asked(now));
    let mut both = was.iter().zip(&is);
    is_terminal(app)
        && in_the_line(before).trim() == in_the_line(now).trim()
        && asks_for_a_password(before) == asks_for_a_password(now)
        && was.is_empty() == is.is_empty()
        && both.all(|(was, is)| was == is)
}

/// The last lines, if a program there waits for a yes: "Do you want to proceed?"
fn asked_by_a_program(text: &str) -> Option<Vec<&str>> {
    const LINES: usize = 16;
    let last: Vec<_> = text
        .lines()
        .rev()
        .filter(|line| !line.trim().is_empty())
        .take(LINES)
        .collect();
    let asks = |line: &&str| {
        let line = line.to_lowercase();
        [
            "do you want",
            "would you like",
            "(y/n",
            "[y/n",
            "1. yes",
            "proceed?",
            "continue?",
            "are you sure",
        ]
        .iter()
        .any(|it| line.contains(it))
    };
    let is_frame = |c: char| {
        c.is_whitespace()
            || ('\u{2500}'..='\u{259f}').contains(&c)
            || matches!(c, '\u{276f}' | '$' | '>')
    };
    last.iter().any(asks).then(|| {
        last.iter()
            .map(|line| line.trim_matches(is_frame))
            .collect()
    })
}

/// Whether what lies on the clipboard goes somewhere with it.
pub(crate) fn pastes(action: &Action, target: &Target) -> bool {
    let is_paste = |name: Option<&str>| {
        name.is_some_and(|name| name.trim().to_lowercase().starts_with("paste"))
    };
    match action {
        Action::Key(_, keys) => {
            let key = keys.key.trim().to_lowercase();
            key == "v" && (keys.main || keys.other) || key == "insert" && keys.shift
        }
        Action::Menu(path) => is_paste(path.last().map(String::as_str)),
        Action::Press(_) => is_paste(target.control.as_ref().map(|it| it.name.as_str())),
        _ => false,
    }
}
