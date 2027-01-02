//! What safe mode asks about in a line, whoever ordered it: it deletes, sends, pays or changes who may do something. YOLO mode leaves
//! a line out only for what the parent module knows, because these here need no order.

mod access;
mod deletes;
mod sends;
#[cfg(test)]
mod tests;

use super::words::{Line, everywhere, name_of};
use super::{harm_of, in_the_line, is_one_of};
use crate::address::Address;
use crate::safety::Sensitive;
use crate::safety::leads_to::done_by;
use crate::safety::meaning::Kind;

/// Programs that work a service, a cloud, a database or a store of packages. What they are told to do stands in plain words behind
/// their name.
const SERVICES: &str = "\
    heroku supabase vercel netlify fly flyctl wrangler firebase railway surge cf render dokku eas eas-cli serverless sls sst \
    amplify cdk copilot eb sam aws gcloud gsutil bq az azd doctl hcloud linode-cli vultr-cli scw ibmcloud oci kubectl oc helm \
    minikube kind k3d eksctl argocd flux terraform tofu terragrunt pulumi vault consul etcdctl nomad redis-cli turso pscale neon \
    neonctl planetscale docker podman nerdctl docker-compose gh glab hub tea conda mamba micromamba pyenv rbenv nvm fnm asdf \
    mise rustup flutter pod rails rake artisan manage.py django-admin mix dotnet prisma sequelize sequelize-cli knex typeorm \
    ecto s3cmd s5cmd b2 mc rclone restic borg zfs zpool btrfs vagrant multipass limactl colima virsh vboxmanage prlctl xcrun adb \
    rabbitmqadmin rabbitmqctl kafka-topics nats pm2 shopify twilio huggingface-cli hf mas port tailscale cloudflared ngrok \
    php-artisan nuget fastlane snapcraft vsce ovsx sentry-cli";

/// Names of programs that are also the first word of a sentence. Whoever writes to a coding agent in a terminal begins like that.
const ALSO_WORDS: &str = "make just task cap mix fly surge render amplify copilot kind port flux consul wall act mail nail hub";

/// Nothing happens yet, or somebody only wants to know how it works.
const ONLY_TRIES: &str =
    "--dry-run --dryrun --help --version -whatif --noop --syntax-check --list-hosts";

/// What a line may do to others or to what is there. `seen` is what the terminal shows. Nothing if the line only stands in a question
/// of a program there: then it can be the name of a file.
pub(super) fn sensitive(text: &str, seen: Option<&str>) -> Option<Sensitive> {
    use Sensitive::{ChangesAccess, Deletes, Pays, Sends};
    let lines = everywhere(text);
    let commands: Vec<_> = lines.iter().map(Command::of).collect();
    let mut found = Vec::new();
    for it in &commands {
        if it.only_tries() || it.is_a_sentence() {
            continue;
        }
        let known = harm_of_line(it.line);
        let does = [
            (it.pays(), Pays),
            (it.deletes(seen), Deletes),
            (it.changes_access(), ChangesAccess),
            (it.sends(seen.is_some()), Sends),
        ];
        let does = does.into_iter().filter(|(is_so, _)| *is_so);
        found.extend(known.into_iter().chain(does.map(|(_, kind)| kind)));
        found.extend(it.leads_to());
    }
    if access::runs_what_it_loads(&commands) {
        found.push(ChangesAccess);
    }
    if let Some(printed) = printed_for_a_shell(&commands) {
        found.extend(sensitive(&printed, seen));
    }
    // The one that says most about it.
    let all = [Pays, Deletes, ChangesAccess, Sends];
    all.into_iter().find(|kind| found.contains(kind))
}

/// What the person reads about it.
pub(super) fn what_it_can(kind: Sensitive) -> &'static str {
    match kind {
        Sensitive::Sends => "It can send something.",
        Sensitive::Pays => "It can cost money.",
        Sensitive::Deletes => "It can delete something.",
        Sensitive::ChangesAccess => "It can change who may see or do something.",
    }
}

/// The same that safe mode makes of these kinds everywhere else. Ending or starting a program is none of the four.
fn harm_of_line(line: &Line) -> Option<Sensitive> {
    let harm = line.words.first().and_then(|_| harm_of(&line.words))?;
    match harm.kind {
        Kind::Delete | Kind::Uninstall => Some(Sensitive::Deletes),
        Kind::Install | Kind::SignOut => Some(Sensitive::ChangesAccess),
        Kind::Send | Kind::Share => Some(Sensitive::Sends),
        _ => None,
    }
}

/// `echo "rm -rf old" | sh`
fn printed_for_a_shell(commands: &[Command]) -> Option<String> {
    let is_bare =
        |it: &Command| is_one_of(&it.name, "sh bash zsh dash fish ksh") && it.plain.is_empty();
    let prints = |it: &&Command| is_one_of(&it.name, "echo printf cat write-output");
    commands.iter().any(is_bare).then_some(())?;
    let mut all = commands.iter().filter(prints);
    all.find_map(|it| {
        it.line
            .told
            .clone()
            .or_else(|| it.line.words.get(1).map(|_| it.line.words[1..].join(" ")))
    })
}

/// One command, as the rules here read it.
struct Command<'a> {
    line: &'a Line,
    /// Without its folder and without the version behind it, as in "gh-pages@latest".
    name: String,
    /// Everything behind the name, in small letters.
    rest: Vec<String>,
    /// What of it is no switch.
    plain: Vec<String>,
    /// The first of these, in parts: "apps" and "destroy" in "apps:destroy". An order of a service stands among them.
    steps: Vec<String>,
}

impl Command<'_> {
    fn of(line: &Line) -> Command<'_> {
        /// So deep a service sorts its orders: "compute instances delete web".
        const DEEPEST: usize = 4;
        let name = name_of(&line.words);
        let name = match name.split_once('@') {
            Some((name, _)) if !name.is_empty() => name.to_owned(),
            _ => name,
        };
        let rest: Vec<_> = line
            .words
            .iter()
            .skip(1)
            .map(|it| it.to_lowercase())
            .collect();
        let plain: Vec<_> = rest
            .iter()
            .filter(|it| !it.starts_with('-') && !it.is_empty())
            .cloned()
            .collect();
        let steps = plain
            .iter()
            .take(DEEPEST)
            .flat_map(|it| it.split([':', '.']));
        Command {
            line,
            name,
            steps: steps.filter(|it| !it.is_empty()).map(Into::into).collect(),
            rest,
            plain,
        }
    }

    fn is(&self, list: &str) -> bool {
        is_one_of(&self.name, list)
    }

    fn has(&self, list: &str) -> bool {
        self.rest.iter().any(|it| is_one_of(it, list))
    }

    fn says(&self, list: &str) -> bool {
        self.steps.iter().any(|it| is_one_of(it, list))
    }

    /// One of the first two begins like this, as in "purchase-reserved-instances". Later ones can be names.
    fn begins(&self, list: &str) -> bool {
        let first = self.steps.iter().take(2);
        first
            .into_iter()
            .any(|it| list.split_whitespace().any(|word| it.starts_with(word)))
    }

    /// The code that stands in the line itself.
    fn code(&self) -> String {
        let told = self.line.told.as_deref().unwrap_or_default();
        format!("{} {told}", self.rest.join(" ")).to_lowercase()
    }

    fn only_tries(&self) -> bool {
        self.has(ONLY_TRIES)
    }

    /// "make the release notes shorter"
    fn is_a_sentence(&self) -> bool {
        const LITTLE: &str = "the a an it this that these my your our please and sure me us";
        self.is(ALSO_WORDS) && self.has(LITTLE)
    }

    fn pays(&self) -> bool {
        const STORES: &str = "stripe paypal razorpay braintree square adyen";
        const MONEY: &str = "refunds refund payment_intents payments payment charges payouts transfers invoices subscriptions \
            topups orders checkout quotes post delete";
        const DOES: &str = "create confirm capture pay finalize cancel update send void reverse approve refund post delete";
        const COINS: &str = "bitcoin-cli litecoin-cli dogecoin-cli lncli lightning-cli solana spl-token cast near monero-wallet-cli \
            cardano-cli";
        self.is(STORES) && self.begins(MONEY) && self.says(DOES)
            || self.is(COINS) && self.begins("send transfer pay withdraw")
            || self.is(SERVICES) && self.begins("purchase-")
            || self.is_a_script() && has_part(stem(&self.name), "pay refund payout charge purchase")
    }

    /// An address that does it by being opened.
    fn leads_to(&self) -> Option<Sensitive> {
        const OPENS: &str = "curl wget http https xh iwr irm invoke-webrequest invoke-restmethod open xdg-open start start-process \
            explorer";
        let all = &self.line.words;
        let is_opened = self.is(OPENS) || all.first().is_some_and(|it| it.contains("://"));
        let addresses = all.iter().filter(|it| is_opened && it.contains("://"));
        addresses
            .filter_map(|it| done_by(&Address::read(it)?.ok()?))
            .map(|it| it.kind)
            .next()
    }

    /// A file that somebody wrote: "./deploy.sh", and "deploy.py" in "python deploy.py".
    fn is_a_script(&self) -> bool {
        const ENDINGS: &str =
            "sh bash zsh fish py js mjs cjs ts mts rb pl php ps1 bat cmd command go lua r";
        let word = self.line.words.first().map_or("", String::as_str);
        let ending = word
            .rsplit_once('.')
            .map_or("", |(_, ending)| ending)
            .to_lowercase();
        !word.contains("://") && (word.contains(['/', '\\']) || is_one_of(&ending, ENDINGS))
    }
}

/// The name without its ending.
fn stem(name: &str) -> &str {
    name.split_once('.').map_or(name, |(stem, _)| stem)
}

/// Whether one of these words is a part of it: "deploy" in "deploy-prod".
fn has_part(name: &str, list: &str) -> bool {
    name.split(|c: char| !c.is_alphanumeric())
        .any(|it| is_one_of(it, list))
}

/// Another computer, as in "kim@server:/srv" and "gs://shop". "C:\notes" is a folder here.
fn is_far(word: &str) -> bool {
    word.contains("://")
        || word
            .split_once(':')
            .is_some_and(|(host, _)| host.len() > 1 && !host.contains(['/', '\\']))
}
