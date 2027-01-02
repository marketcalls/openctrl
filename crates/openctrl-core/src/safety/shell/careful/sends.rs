//! What leaves the computer: a message, a file, a new version for others.

use super::{Command, SERVICES, has_part, is_far, is_one_of, stem};

/// Programs that are there for nothing else.
const SENDERS: &str = "msmtp ssmtp neomutt s-nail nail himalaya blat telegram-send slackcat wall xdotool ydotool cliclick gh-pages \
    semantic-release release-it np ansible-playbook";

/// They build, and they publish what they have built.
const BUILDERS: &str = "mvn mvnw gradle gradlew sbt lein ant lerna changeset gem twine poetry uv flit hatch maturin anaconda kamal \
    capistrano";

/// Programs that run what a project has given a name to.
const RUN_TARGETS: &str =
    "make gmake just task rake cap nx turbo gulp grunt npm pnpm yarn bun deno composer ant";

/// What stands behind these is the name of a package or of something else, and not of a task.
const ABOUT_PACKAGES: &str = "add install i ci create init new view info search show why outdated remove update up upgrade test";

const PUBLISHES: &str = "deploy publish push submit release promote ship upload perform";

/// In a name these always mean it, as in "run-deploy".
const ALWAYS: &str = "deploy publish undeploy";
/// These only in front: "build-release" builds.
const IN_FRONT: &str = "push release submit upload send ship promote";
/// A name with one of these only looks, tries or writes down.
const HARMLESS: &str = "note notes check test tests build local dry dryrun preview status log logs list docs changelog lint plan \
    help example examples watch";

impl Command<'_> {
    /// `knows_files` is not so if the name of a file may stand here alone.
    pub(super) fn sends(&self, knows_files: bool) -> bool {
        self.is(SENDERS)
            || self.name.starts_with("send-")
            || self.publishes()
            || self.is_a_request()
            || self.puts_it_there()
            || self.works_other_apps()
            || knows_files && self.is_a_script() && publishes_by_name(stem(&self.name))
    }

    fn publishes(&self) -> bool {
        let is_task = || {
            let first = self.plain.first().map_or("", String::as_str);
            let mut tasks = self.plain.iter().take(4);
            !is_one_of(first, ABOUT_PACKAGES) && tasks.any(|it| publishes_by_name(it))
        };
        let is_gradle = || {
            self.steps
                .iter()
                .any(|it| it.starts_with("publish") && !it.contains("local"))
        };
        (self.is(SERVICES) || self.is(BUILDERS))
            && self.says(PUBLISHES)
            && !self.is("hub tea gh glab")
            || self.is(RUN_TARGETS) && is_task()
            || self.is("gradle gradlew") && is_gradle()
            || self.is("hub tea") && self.says("pull-request create fork merge push")
            || self.is("fastlane") && self.says("beta deliver pilot supply")
            || self.is("signal-cli") && self.has("send")
            || self.is("svn") && self.says("commit ci import")
            || self.is("hg jj") && self.says("push")
            || self.has("--push") && self.is("docker podman buildx")
    }

    /// `http` takes the kind of request as a word, and sends as soon as there is something like "item=8".
    fn is_a_request(&self) -> bool {
        let is_field = |it: &String| it.contains('=') && !it.contains("==") && !it.contains("://");
        self.is("http https xh xhs")
            && (self
                .plain
                .iter()
                .take(1)
                .any(|it| is_one_of(it, "post put patch"))
                || self.plain.iter().any(is_field))
    }

    fn puts_it_there(&self) -> bool {
        let begins = |start: &str| self.rest.iter().any(|it| it.starts_with(start));
        let goes_far = || self.plain.last().is_some_and(|it| is_far(it));
        let to_a_computer = |it: &str| it.starts_with("/dev/tcp/") || it.starts_with("/dev/udp/");
        match self.name.as_str() {
            "gsutil" | "bq" | "rclone" | "mc" | "s3cmd" | "s5cmd" => {
                self.says("cp mv rsync copy copyto sync move moveto mirror put") && goes_far()
            }
            "ftp" | "lftp" | "sftp" => {
                self.code().contains("put ") || self.code().contains("mirror -r")
            }
            // Whoever only looks whether somebody is there, or waits for others, sends nothing.
            "nc" | "ncat" | "netcat" => {
                self.plain.len() > 1
                    && !self
                        .rest
                        .iter()
                        .any(|it| it.starts_with('-') && it.contains(['z', 'l']))
            }
            "invoke-webrequest" | "invoke-restmethod" | "iwr" | "irm" => {
                begins("-infile") || begins("-form")
            }
            "curl" => begins("--mail-"),
            _ => self.line.into.iter().any(|it| to_a_computer(&it.file)),
        }
    }

    /// A script presses keys or sends a message there, and no other rule sees it.
    fn works_other_apps(&self) -> bool {
        const DOES: [&str; 4] = ["send ", "keystroke ", "key code ", "click "];
        self.is("osascript") && DOES.iter().any(|it| self.code().contains(it))
    }
}

/// "deploy:prod", "release.sh", but not "release-notes" and "build-release"
fn publishes_by_name(name: &str) -> bool {
    let first = name
        .split(|c: char| !c.is_alphanumeric())
        .find(|it| !it.is_empty());
    (has_part(name, ALWAYS) || first.is_some_and(|it| is_one_of(it, IN_FRONT)))
        && !has_part(name, HARMLESS)
}
