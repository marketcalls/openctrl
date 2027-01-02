//! Programs that run another one: on another computer, in a container, from a package or from a file.

use super::super::is_one_of;
use super::Line;

/// What such a program is told to run.
pub(super) enum Order {
    /// A line for a shell.
    Text(String),
    Words(Vec<String>),
}

/// They only stand before the program. YOLO mode does not look behind them, because what safe mode asks about needs no order there.
pub(super) const ALSO_BEFORE: [&str; 9] = [
    "npx", "bunx", "pnpx", "uvx", "watch", "setsid", "gtimeout", "noglob", "unbuffer",
];

/// Switches with a value behind them, by program.
const OF_SSH: &str = "-B -b -c -D -E -e -F -I -i -J -L -l -m -O -o -p -Q -R -S -W -w";
const OF_CONTAINERS: &str = "-e --env --env-file -u --user -w --workdir -v --volume -p --publish --name --network --entrypoint \
    --mount -m --memory --cpus -h --hostname -l --label --platform --gpus --add-host --device --pull --restart --index \
    --detach-keys --project-name --file";

/// The first word behind them belongs to the program itself, and the rest is what it runs.
const RUNNERS: &[(&str, &str)] = &[
    ("pnpm", "dlx exec"),
    ("yarn", "dlx exec"),
    ("npm", "exec x"),
    ("bun", "x"),
    ("bundle", "exec"),
    ("poetry", "run"),
    ("uv", "run"),
    ("pipenv", "run"),
    ("pdm", "run"),
    ("rye", "run"),
    ("hatch", "run"),
    ("pipx", "run"),
    ("mise", "exec"),
    ("conda", "run"),
    ("doppler", "run"),
    ("railway", "run"),
    ("heroku", "run"),
    ("direnv", "exec"),
    ("aws-vault", "exec"),
];

const SHELLS: &str = "sh bash zsh dash fish ksh";

/// Whoever reads a program from a file.
const READERS: &str = "sh bash zsh dash fish ksh source . python python2 python3 py node deno bun ruby perl php tsx ts-node \
    cscript wscript go powershell pwsh";

/// What it runs is not on this computer.
pub(super) fn is_far(name: &str) -> bool {
    const FAR: &str = "ssh docker podman nerdctl docker-compose kubectl oc adb vagrant fly flyctl gcloud heroku railway";
    is_one_of(name, FAR)
}

pub(super) fn told(name: &str, line: &Line) -> Vec<Order> {
    let words = &line.words;
    let small: Vec<_> = words.iter().map(|it| it.to_lowercase()).collect();
    let place = |list: &str| small.iter().position(|it| is_one_of(it, list));
    let text = |words: &[String]| vec![Order::Text(words.join(" "))];
    let rest = |words: &[String]| vec![Order::Words(words.to_vec())];
    let mut found = match name {
        "ssh" => text(behind(&words[1..], OF_SSH)),
        "docker" | "podman" | "nerdctl" | "docker-compose" => match place("exec run") {
            Some(at) if at < 4 => rest(behind(&words[at + 1..], OF_CONTAINERS)),
            _ => Vec::new(),
        },
        "kubectl" | "oc" => place("--").map_or(Vec::new(), |at| rest(&words[at + 1..])),
        "adb" => place("shell").map_or(Vec::new(), |at| text(&words[at + 1..])),
        "vagrant" | "fly" | "flyctl" => place("-c").map_or(Vec::new(), |at| text(&words[at + 1..])),
        "gcloud" => {
            let order = words.iter().find_map(|it| it.strip_prefix("--command="));
            let order = order
                .or_else(|| place("--command").and_then(|at| Some(words.get(at + 1)?.as_str())));
            order.map_or(Vec::new(), |it| vec![Order::Text(it.into())])
        }
        "wsl" => {
            let is_switch = |it: &&String| it.starts_with('-');
            let has_value = words.get(1).filter(is_switch).is_some()
                && small
                    .get(1)
                    .is_some_and(|it| is_one_of(it, "-d -u --distribution --user"));
            text(words.get(3..).filter(|_| has_value).unwrap_or_default())
        }
        "fd" | "fdfind" => {
            place("-x --exec --exec-batch").map_or(Vec::new(), |at| rest(&words[at + 1..]))
        }
        "osascript" => scripts_of(&words[1..].join("\n")),
        "start-process" | "saps" => {
            let is_name = |it: &&String| !it.starts_with('-');
            let all: Vec<_> = words[1..].iter().filter(is_name).cloned().collect();
            text(&all)
        }
        _ => Vec::new(),
    };
    found.extend(behind_a_runner(name, words, &small));
    found.extend(from_a_file(name, words, &small));
    let reads = is_one_of(name, SHELLS) || name == "ssh";
    found.extend(line.told.clone().filter(|_| reads).map(Order::Text));
    found
}

/// What stands behind the switches and the name of a computer, a container or an image.
fn behind<'a>(words: &'a [String], with_value: &str) -> &'a [String] {
    let mut at = 0;
    while let Some(word) = words.get(at).filter(|it| it.starts_with('-')) {
        at += 1 + usize::from(is_one_of(word, with_value));
    }
    words.get(at + 1..).unwrap_or_default()
}

fn behind_a_runner(name: &str, words: &[String], small: &[String]) -> Option<Order> {
    let (_, orders) = RUNNERS.iter().find(|(it, _)| *it == name)?;
    let at = small.iter().take(4).position(|it| is_one_of(it, orders))?;
    let behind = &words[at + 1..];
    let sign = behind.iter().position(|it| it == "--");
    let begin = match sign {
        Some(sign) => sign + 1,
        None => behind.iter().take_while(|it| it.starts_with('-')).count(),
    };
    Some(Order::Words(behind[begin..].to_vec()))
}

/// The file with the program, and what it gets: "manage.py flush" in "python manage.py flush".
fn from_a_file(name: &str, words: &[String], small: &[String]) -> Option<Order> {
    let is_python = name.starts_with("python") && !name.contains('-');
    if !is_python && !is_one_of(name, READERS) {
        return None;
    }
    let mut at = 1;
    while let Some(switch) = small.get(at).filter(|it| it.starts_with('-')) {
        match switch.as_str() {
            "-m" if is_python => return Some(Order::Words(words[at + 1..].to_vec())),
            "-file" | "-f" if name.starts_with('p') => {}
            // The program stands in the line itself, or nothing of it runs.
            "-c" | "-e" | "-command" | "-s" => return None,
            "-n" if is_one_of(name, SHELLS) => return None,
            "-executionpolicy" | "-ep" => at += 1,
            _ => {}
        }
        at += 1;
    }
    let runs = |it: &String| is_one_of(it, "run");
    at += usize::from(is_one_of(name, "go deno bun") && small.get(at).is_some_and(runs));
    Some(Order::Words(words.get(at..)?.to_vec()))
}

/// The lines for a shell inside a script: `do shell script "rm -rf old"`.
fn scripts_of(text: &str) -> Vec<Order> {
    let parts = text.split("do shell script").skip(1);
    let between = parts.filter_map(|it| it.split('"').nth(1));
    between.map(|it| Order::Text(it.into())).collect()
}
