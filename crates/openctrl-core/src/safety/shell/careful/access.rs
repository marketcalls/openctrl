//! Who may see or do something: rights of a file, the firewall, a sign-in, a program from elsewhere.

use super::{Command, SERVICES, is_one_of, stem};
use crate::safety::shell::looks;

/// Files that say who may come in.
const DOORS: [&str; 4] = [
    "authorized_keys",
    "/etc/sudoers",
    "/etc/pam.d",
    "/etc/ssh/sshd_config",
];

const INSTALLERS: &str =
    "pkg mpkg msi msix msixbundle appx appxbundle appinstaller deb rpm mobileconfig";

const LOADS: &str = "curl wget iwr irm invoke-webrequest invoke-restmethod";
const RUNS: &str = "sh bash zsh dash fish ksh source . eval python python3 node perl ruby php iex invoke-expression powershell pwsh";

impl Command<'_> {
    pub(super) fn changes_access(&self) -> bool {
        self.changes_rights()
            || self.opens_the_firewall()
            || self.installs()
            || self.lets_somebody_in()
            || self.signs_in_or_out()
            || self.gives_a_role()
    }

    fn changes_rights(&self) -> bool {
        let has = |list: &str| {
            self.rest
                .iter()
                .any(|it| list.split_whitespace().any(|word| it.starts_with(word)))
        };
        match self.name.as_str() {
            "chmod" => self.plain.first().is_some_and(|it| opens_to_others(it)),
            "chown"
            | "chgrp"
            | "setfacl"
            | "takeown"
            | "set-acl"
            | "set-executionpolicy"
            | "unblock-file"
            | "setenforce"
            | "aa-disable"
            | "aa-teardown"
            | "aa-complain" => true,
            "icacls" | "cacls" => has("/grant /deny /remove /setowner /reset /inheritance /g /p"),
            // The sign of the system that a file came from the internet.
            "xattr" => {
                let clears = |it: &String| it.starts_with('-') && it.contains('c');
                self.has("-d") && self.rest.iter().any(|it| it.contains("quarantine"))
                    || self.rest.iter().any(clears)
            }
            _ => false,
        }
    }

    fn opens_the_firewall(&self) -> bool {
        let only_lists = self.has("-l -s --list --list-rules -nl -vl -sr -sa -si -ss")
            || self.says("status list show app");
        match self.name.as_str() {
            "ufw" | "nft" => !self.plain.is_empty() && !only_lists,
            "iptables" | "ip6tables" | "pfctl" => !self.rest.is_empty() && !only_lists,
            "firewall-cmd" => self
                .rest
                .iter()
                .any(|it| it.starts_with("--add") || it.starts_with("--remove")),
            "socketfilterfw" => self
                .rest
                .iter()
                .any(|it| it.starts_with("--set") || it.starts_with("--add")),
            name => name.contains("-netfirewall") && !name.starts_with("get-"),
        }
    }

    /// Without the stores of packages, because nobody gets anything done if each of them asks.
    fn installs(&self) -> bool {
        const OPENS: &str = "open xdg-open start-process saps invoke-item ii explorer";
        let ending = |it: &str| it.rsplit_once('.').map(|(_, ending)| ending.to_owned());
        let is_installer = |it: &str| {
            let is_named_so = || {
                let name = it.rsplit(['/', '\\']).next().unwrap_or(it);
                it.ends_with(".exe")
                    && (stem(name).contains("setup") || stem(name).contains("install"))
            };
            ending(it).is_some_and(|it| is_one_of(&it, INSTALLERS)) || is_named_so()
        };
        let program = self.line.words.first().map(|it| it.to_lowercase());
        let begins = |start: &str| self.rest.iter().any(|it| it.starts_with(start));
        match self.name.as_str() {
            "installer" => begins("-pkg"),
            "msiexec" => begins("/i") || begins("/p") || begins("/a"),
            "dpkg" => self.has("-i --install"),
            "rpm" => begins("-i") || begins("-u") || begins("--install") || begins("--upgrade"),
            "profiles" => self.has("-i install"),
            "add-appxpackage" | "runas" => true,
            _ => {
                let as_administrator = self.is("start-process saps") && self.has("runas");
                let opened = self.is(OPENS) && self.plain.iter().any(|it| is_installer(it));
                as_administrator || opened || program.is_some_and(|it| is_installer(&it))
            }
        }
    }

    fn lets_somebody_in(&self) -> bool {
        let to_a_door = |it: &str| DOORS.iter().any(|door| it.contains(door));
        let writes = self.line.into.iter().any(|it| to_a_door(&it.file));
        let touches = self.rest.iter().any(|it| to_a_door(it)) && !looks(&self.line.words);
        let is_told = writes || touches;
        is_told
            || match self.name.as_str() {
                "ssh-copy-id"
                | "new-smbshare"
                | "grant-smbshareaccess"
                | "enable-psremoting"
                | "gpasswd"
                | "groupadd"
                | "groupmod"
                | "adduser"
                | "addgroup"
                | "deluser"
                | "delgroup"
                | "createuser"
                | "new-localgroup"
                | "add-localgroupmember"
                | "remove-localgroupmember"
                | "localtunnel"
                | "lt" => true,
                "dseditgroup" => self.has("edit create delete"),
                "systemsetup" => self.has("-setremotelogin -setremoteappleevents"),
                "sharing" => self.has("-a -e -r"),
                "net" => self.says("share") && self.plain.len() > 1,
                // Others reach this computer through it.
                "ngrok" => self.says("http tcp tls start tunnel"),
                "cloudflared" => self.says("tunnel") && !self.says("list info"),
                "tailscale" => self.says("funnel serve") && !self.says("status"),
                "code" | "code-insiders" => self.says("tunnel"),
                "ssh" => self.line.words.iter().any(|it| it.starts_with("-R")),
                _ => false,
            }
    }

    fn signs_in_or_out(&self) -> bool {
        (self.is(SERVICES) || self.is("npm pnpm yarn"))
            && (self.says("login logout signin signout adduser")
                || self.steps.first().is_some_and(|it| it == "sign-in"))
    }

    fn gives_a_role(&self) -> bool {
        const SQL: &str = "sqlite3 psql mysql mariadb mongosh mongo sqlcmd";
        const IN_SQL: [&str; 6] = [
            "grant ",
            "revoke ",
            "create user",
            "create role",
            "alter user",
            "alter role",
        ];
        const WHO: &str = "owner owners member members team teams user users role roles access permission permissions policy token \
            tokens collaborators collaborator ssh-key gpg-key deploy-key keys rolebinding clusterrolebinding";
        const CHANGES: &str = "add create set attach update remove delete rm revoke rotate transfer invite grant public";
        let in_a_cloud = || {
            let changes = |it: &String| {
                let starts = [
                    "add-", "set-", "attach-", "put-", "create-", "update-", "delete-", "detach-",
                    "remove-",
                ];
                starts.iter().any(|start| it.starts_with(start))
            };
            self.steps.iter().any(|it| it == "iam") && self.steps.iter().any(changes)
                || self
                    .steps
                    .iter()
                    .any(|it| it.contains("-iam-policy") && !it.starts_with("get-"))
        };
        let code = || self.code();
        self.is(SQL) && IN_SQL.iter().any(|it| code().contains(it))
            || (self.is(SERVICES) || self.is("npm pnpm yarn"))
                && (self.says("grant revoke invite")
                    || self.says(WHO) && self.says(CHANGES)
                    || in_a_cloud())
    }
}

/// "777", "a+rw" and "u+s", but not "+x" and "755": everybody may run a program, and read it, by themselves.
fn opens_to_others(rights: &str) -> bool {
    if rights.bytes().all(|it| it.is_ascii_digit()) {
        let special = rights.len() > 3 && !rights.starts_with(['0', '1']);
        let others = rights
            .bytes()
            .last()
            .is_some_and(|it| matches!(it, b'2' | b'3' | b'6' | b'7'));
        return special || others;
    }
    rights.split(',').any(|part| {
        let Some(at) = part.find(['+', '=']) else {
            return false;
        };
        let (who, what) = part.split_at(at);
        who.contains(['o', 'a']) && what.contains(['r', 'w']) || what.contains('s')
    })
}

/// `curl ... | sh`, `bash <(curl ...)`, `sh -c "$(curl ...)"` and `curl -o i.sh ... && sh i.sh`
pub(super) fn runs_what_it_loads(commands: &[Command]) -> bool {
    let loads = |it: &Command| it.is(LOADS) || it.name == ".downloadstring";
    let Some(at) = commands.iter().position(loads) else {
        return false;
    };
    // "$" stands for what another command prints.
    let is_printed = |it: &Command| {
        let first = it.rest.iter().find(|it| !it.starts_with('-'));
        it.is(RUNS) && first.is_some_and(|it| it == "$") || it.is("iex invoke-expression")
    };
    let is_fed = |it: &Command| {
        let begin = it.rest.first().map_or("-", String::as_str);
        it.is(RUNS) && it.plain.is_empty() && is_one_of(begin, "- -s")
            || it.is(RUNS) && begin == "-s"
    };
    let loaded = &commands[at].rest;
    let is_loaded = |it: &Command| {
        let program = it
            .line
            .words
            .first()
            .map(|it| it.to_lowercase())
            .unwrap_or_default();
        let file = program.rsplit(['/', '\\']).next().unwrap_or_default();
        let is_it = |word: &String| word == file || word.ends_with(&format!("/{file}"));
        file.contains('.') && it.is_a_script() && loaded.iter().any(is_it)
    };
    commands.iter().any(is_printed)
        || commands[at + 1..]
            .iter()
            .any(|it| is_fed(it) || is_loaded(it))
}
